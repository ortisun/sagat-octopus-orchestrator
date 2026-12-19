//! A down migration loses nothing unsaid (plan of versions of 2026-12-12). These tests need no database, so they run on
//! every pull request that changes this crate and fail until a new migration is in `downs.rs`. What each guard does with
//! real rows is proved by `downs_with_data.rs` of `integration_platform_foundation`.
#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::path::Path;

#[path = "../../../tests/integration/platform-foundation/downs.rs"]
#[allow(dead_code)]
mod downs;

use downs::{
    Fate, NOTHING_STORED, UNGUARDED, cases, conditions, downs as all, guard, protects, reads,
    touched,
};

#[test]
fn every_down_is_declared() {
    let guarded: BTreeSet<i64> = cases().iter().map(|(version, _, _)| *version).collect();
    let said: BTreeSet<i64> = UNGUARDED.iter().map(|(version, _, _)| *version).collect();
    let nothing: BTreeSet<i64> = NOTHING_STORED.iter().map(|(version, _)| *version).collect();
    let versions: BTreeSet<i64> = all().into_keys().collect();
    for version in &versions {
        let stored = guarded.contains(version) || said.contains(version);
        assert!(
            stored != nothing.contains(version),
            "{version}: declare it in CASES or UNGUARDED, or else in NOTHING_STORED"
        );
    }
    for version in guarded.iter().chain(&said).chain(&nothing) {
        assert!(
            versions.contains(version),
            "{version} is declared and is no migration after 0.2.0"
        );
    }
}

#[test]
fn every_table_a_guard_reads_has_a_row_that_proves_it() {
    let cases = cases();
    let mut missing = Vec::new();
    for (version, down) in all() {
        for condition in conditions(&guard(&down)) {
            let (table, _) = reads(&condition);
            if !cases
                .iter()
                .any(|(of, name, _)| *of == version && *name == table)
            {
                missing.push(format!(
                    "{version}: add a row of {table} to CASES, for {condition}"
                ));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn every_refusal_of_a_down_has_the_code_an_operator_and_a_test_can_read() {
    for (version, down) in all() {
        let guard = guard(&down);
        let refusals = guard.matches("RAISE EXCEPTION").count();
        let codes = guard.matches("'object_not_in_prerequisite_state'").count()
            + guard.matches("'55000'").count();
        assert_eq!(
            refusals, codes,
            "{version}: a refusal has no ERRCODE object_not_in_prerequisite_state"
        );
    }
}

#[test]
fn what_a_down_does_to_stored_rows_is_protected_in_every_row_or_explained() {
    let mut unexplained = Vec::new();
    let mut explained: BTreeSet<(i64, String)> = UNGUARDED
        .iter()
        .map(|(version, what, _)| (*version, (*what).to_owned()))
        .collect();
    assert_eq!(
        explained.len(),
        UNGUARDED.len(),
        "an entry of UNGUARDED is there twice"
    );
    for (version, down) in all() {
        let conditions = conditions(&guard(&down));
        let (dropped, statements) = touched(&down);
        for what in dropped {
            if !protects(&conditions, &what) && !explained.remove(&(version, what.clone())) {
                unexplained.push(format!("{version} drops {what}, its guard does not protect every row, and UNGUARDED does not say what becomes of it"));
            }
        }
        for (verb, table) in statements {
            let what = format!("{verb} {table}");
            if !protects(&conditions, &table) && !explained.remove(&(version, what.clone())) {
                unexplained.push(format!("{version} has {what}, its guard does not protect every row, and UNGUARDED does not say what becomes of the others"));
            }
        }
    }
    assert!(unexplained.is_empty(), "{}", unexplained.join("\n"));
    assert!(
        explained.is_empty(),
        "entries of UNGUARDED that nothing needs: {explained:?}"
    );
}

#[test]
fn the_runbook_names_everything_a_rollback_loses() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/runbooks/control-plane.md");
    let runbook = std::fs::read_to_string(path).expect("the runbook");
    for (version, what, fate) in UNGUARDED {
        match fate {
            Fate::Safe(reason) => assert!(!reason.is_empty(), "{version} {what}"),
            Fate::Lost(_) => {
                let row = format!("| `{version}` | `{what}` |");
                assert!(
                    runbook.contains(&row),
                    "{row} is not in \"What a rollback loses\""
                );
            }
        }
    }
}

#[test]
fn the_readers_of_a_down_see_its_guard_and_what_it_does() {
    let down = "DO $guard$ BEGIN IF EXISTS (SELECT 1 FROM a WHERE f(b) IN ('x')) OR EXISTS (SELECT 1 FROM c) THEN \
                RAISE EXCEPTION 'kept'; END IF; END $guard$; DO $g$ BEGIN REVOKE x; END $g$; \
                CREATE FUNCTION f() RETURNS void AS $$ BEGIN DELETE FROM z; IF EXISTS (SELECT 1 FROM z) THEN RAISE EXCEPTION 'no'; END IF; END $$; \
                DROP TABLE a, public.c CASCADE; ALTER TABLE t DROP COLUMN one, DROP IF EXISTS two, DROP CONSTRAINT k, ALTER x DROP NOT NULL; \
                DELETE FROM d; TRUNCATE e, e2; UPDATE g SET h = 1; DROP SEQUENCE s; SELECT w(1); GRANT EXECUTE ON FUNCTION f TO x; ALTER TABLE i ALTER j SET NOT NULL; \
                ALTER TABLE k ADD CONSTRAINT l CHECK (m > 0); ALTER TABLE n ALTER o TYPE integer; CREATE UNIQUE INDEX p ON q (r);";
    assert_eq!(
        conditions(&guard(down)),
        ["SELECT 1 FROM a WHERE f(b) IN ('x')", "SELECT 1 FROM c"]
    );
    let (dropped, statements) = touched(down);
    assert_eq!(
        dropped.into_iter().collect::<Vec<_>>(),
        ["a", "c", "t.one", "t.two"]
    );
    let statements: Vec<String> = statements
        .into_iter()
        .map(|(verb, table)| format!("{verb} {table}"))
        .collect();
    assert_eq!(
        statements,
        [
            "ALTER i",
            "ALTER k",
            "ALTER n",
            "CALL SELECT w(",
            "DELETE d",
            "SEQUENCE s",
            "TRUNCATE e",
            "TRUNCATE e2",
            "UNIQUE q",
            "UPDATE g"
        ]
    );
}

#[test]
fn a_guard_that_covers_some_rows_does_not_protect_the_rest() {
    let guard = |text: &str| vec![text.to_owned()];
    assert!(protects(&guard("SELECT 1 FROM a"), "a"));
    assert!(protects(&guard("SELECT 1 FROM a"), "a.b"));
    assert!(!protects(&guard("SELECT 1 FROM a WHERE seen > now()"), "a"));
    assert!(protects(
        &guard("SELECT 1 FROM a WHERE b IS NOT NULL"),
        "a.b"
    ));
    assert!(protects(&guard("SELECT 1 FROM a WHERE b <> 0"), "a.b"));
    assert!(!protects(
        &guard("SELECT 1 FROM a WHERE state = 'OPEN' AND b <> 0"),
        "a.b"
    ));
    assert!(!protects(
        &guard("SELECT 1 FROM a WHERE b <> 0\nand state = 'OPEN'"),
        "a.b"
    ));
    assert!(!protects(
        &guard("SELECT 1 FROM other WHERE b IS NOT NULL"),
        "a.b"
    ));
}
