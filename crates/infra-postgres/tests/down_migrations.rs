//! A down migration loses nothing unsaid (plan of versions of 2026-12-12). These tests need no database, so they run on
//! every pull request that changes this crate and fail until a new migration is in `downs.rs`. What each guard does with
//! real rows is proved by `downs_with_data.rs` of `integration_platform_foundation`.
#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;

use regex::Regex;

#[path = "../../../tests/integration/platform-foundation/downs.rs"]
#[allow(dead_code)]
mod downs;

use downs::{LOST, cases, conditions, downs as all, dropped, guard};

#[test]
fn every_table_a_guard_reads_has_a_row_that_proves_it() {
    let from = Regex::new(r"(?i)\bFROM\s+(?:public\.)?(\w+)").expect("regex");
    let cases = cases();
    let mut missing = Vec::new();
    for (version, down) in all() {
        for condition in conditions(&guard(&down)) {
            let table = from.captures(&condition).expect("a table")[1].to_owned();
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
fn everything_a_down_drops_is_protected_by_its_guard_or_said_to_be_no_loss() {
    let mut unexplained = Vec::new();
    let mut explained: BTreeSet<(i64, String)> = LOST
        .iter()
        .map(|(version, what, _)| (*version, (*what).to_owned()))
        .collect();
    assert_eq!(
        explained.len(),
        LOST.len(),
        "an entry of LOST is there twice"
    );
    for (version, down) in all() {
        let guard = guard(&down);
        for what in dropped(&down) {
            let name = what.rsplit('.').next().unwrap_or_default();
            let named = Regex::new(&format!(r"\b{name}\b"))
                .expect("regex")
                .is_match(&guard);
            if !named && !explained.remove(&(version, what.clone())) {
                unexplained.push(format!(
                    "{version} drops {what}: its guard does not name it, and LOST does not say why"
                ));
            }
        }
    }
    assert!(unexplained.is_empty(), "{}", unexplained.join("\n"));
    assert!(
        explained.is_empty(),
        "entries of LOST that nothing needs: {explained:?}"
    );
}

#[test]
fn the_readers_of_a_down_see_its_guard_and_what_it_drops() {
    let down = "DO $guard$ BEGIN IF EXISTS (SELECT 1 FROM a WHERE f(b) IN ('x')) OR EXISTS (SELECT 1 FROM c) THEN \
                RAISE EXCEPTION 'kept'; END IF; END $guard$; DO $g$ BEGIN REVOKE x; END $g$; \
                CREATE FUNCTION f() AS $$ BEGIN IF EXISTS (SELECT 1 FROM z) THEN RAISE EXCEPTION 'no'; END IF; END $$; \
                DROP TABLE a, public.c CASCADE; ALTER TABLE t DROP COLUMN one, DROP COLUMN IF EXISTS two;";
    assert_eq!(
        conditions(&guard(down)),
        ["SELECT 1 FROM a WHERE f(b) IN ('x')", "SELECT 1 FROM c"]
    );
    let names: Vec<String> = dropped(down).into_iter().collect();
    assert_eq!(names, ["a", "c", "t.one", "t.two"]);
}
