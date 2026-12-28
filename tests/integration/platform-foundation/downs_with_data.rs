//! Every down migration added after 0.2.0 is run with the data it must not lose (plan of versions of 2026-12-12).
//!
//! A down either refuses while rows exist that the older schema cannot hold, or loses nothing. `downs.rs` says which;
//! here each row is written in the schema of its version and the down is run, inside a transaction that is rolled back.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use sagat_infra_postgres::MIGRATOR;
use sqlx::{AssertSqlSafe, Connection, PgConnection, Row as _};

use crate::downs::{VALID, cases, conditions, downs, guard, reads};
use crate::support::fresh_db;

/// A value for a column that has no default, by its type.
fn by_type(kind: &str) -> &'static str {
    match kind {
        "uuid" => "gen_random_uuid()",
        "text" => "'x'",
        "smallint" | "integer" | "bigint" => "1",
        "boolean" => "false",
        "timestamp with time zone" => "now()",
        "bytea" => "decode(repeat('00', 32), 'hex')",
        "jsonb" => "'{}'",
        "text[]" => "ARRAY['x']",
        "integer[]" => "ARRAY[0]",
        "xid8" => "pg_current_xact_id()",
        other => panic!("add a value for a column of type {other}"),
    }
}

async fn execute(conn: &mut PgConnection, sql: String) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(AssertSqlSafe(sql))
        .execute(conn)
        .await
        .map(drop)
}

/// Writes one row: the columns of the case, then those of `VALID`, then every other column without a default by type.
/// Triggers and foreign keys are off, so the row stands alone; the checks of the table hold.
async fn write(
    conn: &mut PgConnection,
    table: &str,
    case: &[(&str, String)],
) -> Result<(), String> {
    let columns: Vec<(String, String, bool)> = sqlx::query(
        "SELECT attname::text, format_type(atttypid, atttypmod), \
                attnotnull AND NOT atthasdef AND attidentity = '' AND attgenerated = '' \
           FROM pg_attribute WHERE attrelid = to_regclass($1) AND attnum > 0 AND NOT attisdropped ORDER BY attnum",
    )
    .bind(format!("public.{table}"))
    .fetch_all(&mut *conn)
    .await
    .expect("columns")
    .iter()
    .map(|row| (row.get(0), row.get(1), row.get(2)))
    .collect();
    for (name, _) in case {
        assert!(
            columns.iter().any(|(column, _, _)| column == name),
            "{table} has no column {name}"
        );
    }
    let valid = VALID
        .iter()
        .find(|(name, _)| *name == table)
        .map_or(&[][..], |(_, columns)| columns);
    let row: Vec<(&str, String)> = columns
        .iter()
        .filter_map(|(column, kind, required)| {
            let given = case
                .iter()
                .find(|(name, _)| name == column)
                .map(|(_, value)| value.clone());
            let given = given.or_else(|| {
                valid
                    .iter()
                    .find(|(name, _)| name == column)
                    .map(|(_, value)| (*value).to_owned())
            });
            given
                .or_else(|| required.then(|| by_type(kind).to_owned()))
                .map(|value| (column.as_str(), value))
        })
        .collect();
    // The handover is one row that the migration wrote, and it changes.
    let sql = if table == "schedule_trigger_handover" {
        let set: Vec<String> = row
            .iter()
            .filter(|(c, _)| *c != "only_row")
            .map(|(c, v)| format!("{c} = {v}"))
            .collect();
        format!("UPDATE {table} SET {}", set.join(", "))
    } else {
        let (names, values): (Vec<_>, Vec<_>) = row.into_iter().unzip();
        format!(
            "INSERT INTO {table} ({}) VALUES ({})",
            names.join(", "),
            values.join(", ")
        )
    };
    // A trigger that is `ENABLE ALWAYS` fires in the replica role too. The caller rolls all of it back.
    let off = format!(
        "ALTER TABLE {table} DISABLE TRIGGER USER; SET LOCAL session_replication_role = replica"
    );
    execute(conn, off).await.expect("no triggers");
    execute(conn, sql.clone())
        .await
        .map_err(|error| format!("{error}: {sql}"))?;
    execute(
        conn,
        "SET LOCAL session_replication_role = origin".to_owned(),
    )
    .await
    .expect("triggers");
    Ok(())
}

/// The values each column may hold, from its checks (`column = ANY (ARRAY[...])` and `column <@ ARRAY[...]`).
async fn allowed(conn: &mut PgConnection) -> BTreeMap<(String, String), BTreeSet<String>> {
    let list = Regex::new(r"\(*(\w+)\)* (?:= ANY \(|<@ )\(*ARRAY\[([^\]]*)\]").expect("regex");
    let value = Regex::new(r"'([^']+)'").expect("regex");
    let checks: Vec<(String, String)> = sqlx::query_as(
        "SELECT conrelid::regclass::text, pg_get_constraintdef(oid) FROM pg_constraint \
          WHERE contype = 'c' AND connamespace = 'public'::regnamespace",
    )
    .fetch_all(conn)
    .await
    .expect("checks");
    let mut found: BTreeMap<_, BTreeSet<String>> = BTreeMap::new();
    for (table, check) in &checks {
        for part in list.captures_iter(check) {
            let values = value.captures_iter(&part[2]).map(|v| v[1].to_owned());
            found
                .entry((table.clone(), part[1].to_owned()))
                .or_default()
                .extend(values);
        }
    }
    found
}

/// Every column with its type, default and nullability, and every constraint. A constraint that the older schema had not
/// validated may come back validated or not.
async fn shape(conn: &mut PgConnection) -> BTreeSet<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT c.relname || '.' || a.attname || ' ' || format_type(a.atttypid, a.atttypmod) \
                || ' ' || coalesce(pg_get_expr(d.adbin, d.adrelid), '-') || ' not null: ' || a.attnotnull \
           FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid \
           LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum \
          WHERE c.relnamespace = 'public'::regnamespace AND c.relkind IN ('r', 'p') \
            AND a.attnum > 0 AND NOT a.attisdropped \
         UNION ALL \
         SELECT conrelid::regclass || '.' || conname || ' ' || replace(pg_get_constraintdef(oid), ' NOT VALID', '') \
           FROM pg_constraint WHERE connamespace = 'public'::regnamespace AND conrelid <> 0",
    )
    .fetch_all(conn)
    .await
    .expect("the shape of the schema")
    .into_iter()
    .collect()
}

#[tokio::test]
async fn every_guard_of_a_down_refuses_for_each_row_it_protects_and_for_nothing_else() {
    let db = fresh_db().await;
    let mut conn = db.pool.acquire().await.expect("connection");
    let downs = downs();
    let cases = cases();
    let mut wrong = Vec::new();

    let mut ups: Vec<_> = MIGRATOR
        .iter()
        .filter(|m| m.migration_type.is_up_migration())
        .collect();
    ups.sort_by_key(|m| m.version);
    let mut before = BTreeMap::new();
    let mut existed = BTreeSet::new();
    let mut shape_before = BTreeSet::new();
    let mut new_values = 0;
    for up in ups {
        if downs.contains_key(&up.version) {
            before = allowed(&mut conn).await;
            shape_before = shape(&mut conn).await;
            existed = sqlx::query_scalar::<_, String>(
                "SELECT tablename::text FROM pg_tables WHERE schemaname = 'public'",
            )
            .fetch_all(&mut *conn)
            .await
            .expect("tables")
            .into_iter()
            .collect();
        }
        execute(&mut conn, up.sql.as_str().to_owned())
            .await
            .unwrap_or_else(|error| panic!("{}: {error}", up.version));
        let Some(down) = downs.get(&up.version) else {
            continue;
        };
        let version = up.version;
        let conditions = conditions(&guard(down));

        // A value that the older check refuses needs a row of that table with it: the down is then seen to refuse it.
        for ((table, column), values) in allowed(&mut conn).await {
            let Some(old) = before.get(&(table.clone(), column.clone())) else {
                continue;
            };
            for value in values.difference(old) {
                new_values += 1;
                let quoted = format!("'{value}'");
                let written = cases.iter().any(|(of, name, columns)| {
                    *of == version
                        && *name == table
                        && columns
                            .iter()
                            .any(|(c, v)| *c == column && v.contains(&quoted))
                });
                if !written {
                    wrong.push(format!(
                        "{version} allows {value} in {table}.{column}, and no case writes it there"
                    ));
                }
            }
        }

        // Nothing is stored yet, so nothing is refused, and the columns and constraints are as they were.
        let mut tx = conn.begin().await.expect("begin");
        if let Err(error) = execute(&mut tx, down.clone()).await {
            wrong.push(format!("{version} refuses on an empty database: {error}"));
        } else {
            let after = shape(&mut tx).await;
            for line in shape_before.symmetric_difference(&after) {
                wrong.push(format!("{version}: the down does not restore {line}"));
            }
        }
        tx.rollback().await.expect("rollback");

        // An ordinary row of a table that was there before is not refused, whatever the guard says of the table. The
        // handover table has its one row already.
        let tables: BTreeSet<String> = conditions
            .iter()
            .map(|condition| reads(condition).0)
            .filter(|table| table != "schedule_trigger_handover")
            .filter(|table| existed.contains(table))
            .collect();
        for table in tables {
            let mut tx = conn.begin().await.expect("begin");
            if let Err(error) = write(&mut tx, &table, &[]).await {
                wrong.push(format!("{version}: the ordinary row is not valid: {error}"));
            } else if let Err(error) = execute(&mut tx, down.clone()).await {
                wrong.push(format!(
                    "{version} refuses an ordinary row of {table}: {error}"
                ));
            } else {
                let count = format!("SELECT count(*) FROM {table}");
                let left: i64 = sqlx::query_scalar(AssertSqlSafe(count))
                    .fetch_one(&mut *tx)
                    .await
                    .expect("the table");
                if left != 1 {
                    wrong.push(format!(
                        "{version} leaves {left} rows of {table}, not the ordinary one"
                    ));
                }
            }
            tx.rollback().await.expect("rollback");
        }

        let mut alone = BTreeSet::new();
        for (_, table, columns) in cases.iter().filter(|(of, _, _)| *of == version) {
            let mut tx = conn.begin().await.expect("begin");
            if let Err(error) = write(&mut tx, table, columns).await {
                wrong.push(format!(
                    "{version}: the row of a case is not valid: {error}"
                ));
                tx.rollback().await.expect("rollback");
                continue;
            }
            let mut held = Vec::new();
            for (index, condition) in conditions.iter().enumerate() {
                let query = format!("SELECT EXISTS ({condition})");
                let holds: bool = sqlx::query_scalar(AssertSqlSafe(query))
                    .fetch_one(&mut *tx)
                    .await
                    .expect("condition");
                if holds {
                    held.push(index);
                }
            }
            if let [only] = held[..] {
                alone.insert(only);
            }
            match execute(&mut tx, down.clone()).await {
                Ok(()) => wrong.push(format!("{version} loses a row of {table} {columns:?}")),
                Err(error) => {
                    let code = error
                        .as_database_error()
                        .and_then(|e| e.code().map(|c| c.into_owned()));
                    if code.as_deref() != Some("55000") {
                        wrong.push(format!(
                            "{version} fails on a row of {table} {columns:?} with {error}"
                        ));
                    }
                }
            }
            tx.rollback().await.expect("rollback");
        }
        for (index, condition) in conditions.iter().enumerate() {
            if !alone.contains(&index) {
                wrong.push(format!(
                    "{version}: no case makes this condition hold alone: {condition}"
                ));
            }
        }
    }
    for (version, table, _) in &cases {
        if !downs.contains_key(version) {
            wrong.push(format!(
                "the case {version} {table} is of no migration after 0.2.0"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(
        new_values >= 33,
        "only {new_values} new values were found: the checks are not read as they were"
    );
}
