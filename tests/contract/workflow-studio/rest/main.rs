//! What feature 007 added to the REST contract (`x-implemented: '007'`) against the live API
//! (T007-032): every response must use a documented status, conform to the documented schema and
//! carry the documented headers.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "../../../support/mod.rs"]
mod support;

mod capabilities;
mod conformance;

#[test]
fn the_known_audit_actions_equal_the_domain_actions() {
    use sagat_domain::audit::AuditAction;
    let mut codes: Vec<_> = AuditAction::ALL
        .iter()
        .map(|action| action.as_str())
        .collect();
    codes.sort_unstable();
    assert!(
        codes.windows(2).all(|pair| pair[0] != pair[1]),
        "duplicate audit code"
    );
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../frontend/apps/studio/src/api/audit-actions.json");
    let expected = serde_json::to_string_pretty(&codes).expect("audit codes") + "\n";
    if std::env::var("SAGAT_CONTRACT_BASELINE_BLESS").as_deref() == Ok("1") {
        std::fs::write(&file, &expected).expect("write audit codes");
    }
    assert_eq!(
        std::fs::read_to_string(file).expect("Studio audit actions"),
        expected
    );
}
