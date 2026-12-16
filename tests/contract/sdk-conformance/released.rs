//! What the SDKs of an earlier release may lack when they play the scenarios against this server.
//!
//! The golden files are those of the SDKs in this checkout. An SDK of a release cannot return a field that was
//! added to the API after it, nor write a workflow option it has no method for. `released/<tag>.json` names each
//! such addition with the scenarios it appears in and its reason, so every other difference is a failure. An
//! allowance that its scenarios no longer need is a failure too. `README.md`, "The SDKs of the last release".

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

/// The file `released/<tag>.json`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct File {
    release: String,
    #[serde(default)]
    absent_fields: Vec<AbsentField>,
    #[serde(default)]
    absent_options: Vec<AbsentOption>,
    /// Read by `scripts/check-released-scenarios.py`, which compares the files themselves.
    #[serde(default)]
    changed_files: Value,
}

/// A field of the observations (what the SDK returned to the caller) that the release does not know.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AbsentField {
    field: String,
    scenarios: BTreeSet<String>,
    reason: String,
}

/// An option of one workflow that the builders of the release do not have, and leave out of the document.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AbsentOption {
    option: String,
    scenario: String,
    workflow: String,
    reason: String,
}

impl AbsentOption {
    fn name(&self) -> String {
        format!("{} of {}", self.option, self.workflow)
    }
}

#[derive(Debug, Default)]
pub struct Allowances {
    file: Option<File>,
    /// (scenario, field or option of a workflow) of every allowance that was needed.
    used: BTreeSet<(String, String)>,
}

impl Allowances {
    /// Those of the release named in `SAGAT_SDK_RELEASE`; none when the SDKs are the ones of this checkout.
    pub fn from_env(suite: &Path) -> Self {
        let Ok(release) = std::env::var("SAGAT_SDK_RELEASE") else {
            return Self::default();
        };
        let path = suite.join("released").join(format!("{release}.json"));
        let file = if path.exists() {
            read(&path)
        } else {
            File {
                release: release.clone(),
                ..File::default()
            }
        };
        assert_eq!(file.release, release, "{}", path.display());
        Self::of(file)
    }

    fn of(file: File) -> Self {
        Self {
            file: Some(file),
            used: BTreeSet::new(),
        }
    }

    pub fn are_of_a_release(&self) -> bool {
        self.file.is_some()
    }

    /// The golden result, without the allowed fields that the SDK did not return.
    pub fn result(&mut self, scenario: &str, mut expected: Value, actual: &Value) -> Value {
        for allowance in self.file.iter().flat_map(|file| &file.absent_fields) {
            if allowance.scenarios.contains(scenario)
                && let (Some(golden), Some(found)) =
                    (expected.get_mut("observations"), actual.get("observations"))
                && remove_absent(golden, found, &allowance.field)
            {
                self.used
                    .insert((scenario.to_owned(), allowance.field.clone()));
            }
        }
        expected
    }

    /// The golden documents, without the allowed options that the builders did not write.
    pub fn documents(&mut self, scenario: &str, mut expected: Value, written: &Value) -> Value {
        for allowance in self.file.iter().flat_map(|file| &file.absent_options) {
            if allowance.scenario != scenario {
                continue;
            }
            let pointer = |part: &str| format!("/{part}/{}", allowance.workflow);
            let mut needed = false;
            if let (Some(golden), Some(found)) = (
                expected.pointer_mut(&pointer("workflows")),
                written.pointer(&pointer("workflows")),
            ) {
                needed |= remove_absent(golden, found, &allowance.option);
            }
            // The canonical text is compared byte for byte, so the option is removed from the text too.
            if let (Some(golden), Some(found)) = (
                expected.pointer_mut(&pointer("canonical")),
                written.pointer(&pointer("canonical")),
            ) && let (Some(mut document), Some(other)) = (parsed(golden), parsed(found))
                && remove_absent(&mut document, &other, &allowance.option)
            {
                *golden = Value::String(super::canonical(&document));
                needed = true;
            }
            if needed {
                self.used.insert((scenario.to_owned(), allowance.name()));
            }
        }
        expected
    }

    /// The allowances that a scenario of `played` was given and did not need.
    pub fn stale(&self, played: &[String]) -> Vec<String> {
        let Some(file) = &self.file else {
            return Vec::new();
        };
        declared(file)
            .into_iter()
            .filter(|(scenario, _)| played.contains(scenario))
            .filter(|allowance| !self.used.contains(allowance))
            .map(|(scenario, what)| {
                format!(
                    "released/{}.json allows {what:?} in {scenario}, which did not need it: remove it",
                    file.release
                )
            })
            .collect()
    }
}

fn read(path: &Path) -> File {
    let bytes =
        std::fs::read(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    serde_json::from_slice(&bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn parsed(text: &Value) -> Option<Value> {
    serde_json::from_str(text.as_str()?).ok()
}

fn declared(file: &File) -> Vec<(String, String)> {
    let fields = file.absent_fields.iter().flat_map(|allowance| {
        allowance
            .scenarios
            .iter()
            .map(|scenario| (scenario.clone(), allowance.field.clone()))
    });
    let options = file
        .absent_options
        .iter()
        .map(|allowance| (allowance.scenario.clone(), allowance.name()));
    fields.chain(options).collect()
}

/// Removes `field` from every object of `expected` whose counterpart in `actual` has no such field. A field that
/// is there with another value stays, and so does one whose object is missing.
fn remove_absent(expected: &mut Value, actual: &Value, field: &str) -> bool {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            let mut removed = !actual.contains_key(field) && expected.remove(field).is_some();
            for (key, value) in expected.iter_mut() {
                if let Some(other) = actual.get(key) {
                    removed |= remove_absent(value, other, field);
                }
            }
            removed
        }
        (Value::Array(expected), Value::Array(actual)) => expected
            .iter_mut()
            .zip(actual)
            .fold(false, |removed, (value, other)| {
                remove_absent(value, other, field) || removed
            }),
        _ => false,
    }
}

/// An allowance for `scenario` that nothing has needed.
#[cfg(test)]
pub fn unused_allowance(scenario: &str) -> Allowances {
    let mut file = File::default();
    file.absent_fields.push(AbsentField {
        field: "added".to_owned(),
        scenarios: BTreeSet::from([scenario.to_owned()]),
        reason: "added later".to_owned(),
    });
    Allowances::of(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn allowances() -> Allowances {
        Allowances::of(
            serde_json::from_value(json!({
                "release": "v0.2.0",
                "absentFields": [{"field": "failureCode", "scenarios": ["failures", "other"], "reason": "added later"}],
                "absentOptions": [{"option": "added", "scenario": "builders", "workflow": "new-option", "reason": "added later"}],
            }))
            .expect("allowances"),
        )
    }

    fn golden() -> Value {
        json!({
            "observations": [{"id": "get", "result": {"status": "FAILED", "failureCode": "NO_STOCK"}}],
            "serverState": [{"failureCode": "NO_STOCK"}],
        })
    }

    #[test]
    fn a_field_the_release_does_not_know_is_not_asked_of_it() {
        let mut allowances = allowances();
        let actual = json!({
            "observations": [{"id": "get", "result": {"status": "FAILED"}}],
            "serverState": [{"failureCode": "NO_STOCK"}],
        });
        assert_eq!(allowances.result("failures", golden(), &actual), actual);
    }

    #[test]
    fn a_field_with_another_value_still_differs() {
        let actual = json!({
            "observations": [{"id": "get", "result": {"status": "FAILED", "failureCode": "OTHER"}}],
            "serverState": [{"failureCode": "NO_STOCK"}],
        });
        assert_eq!(allowances().result("failures", golden(), &actual), golden());
    }

    #[test]
    fn a_field_missing_from_what_the_server_holds_still_differs() {
        let actual = json!({
            "observations": [{"id": "get", "result": {"status": "FAILED"}}],
            "serverState": [{}],
        });
        assert_ne!(allowances().result("failures", golden(), &actual), actual);
    }

    #[test]
    fn a_scenario_without_the_allowance_is_compared_in_full() {
        let actual = json!({"observations": [{"id": "get", "result": {"status": "FAILED"}}], "serverState": []});
        assert_eq!(allowances().result("unlisted", golden(), &actual), golden());
    }

    fn built(new_option: Value, plain: Value) -> Value {
        json!({
            "workflows": {"new-option": new_option, "plain": plain},
            "canonical": {
                "new-option": super::super::canonical(&new_option),
                "plain": super::super::canonical(&plain),
            },
        })
    }

    #[test]
    fn an_option_the_builders_do_not_have_is_not_asked_of_them() {
        let golden = built(json!({"a": 1, "added": true, "z": 2}), json!({"n": 1}));
        let written = built(json!({"a": 1, "z": 2}), json!({"n": 1}));
        let mut allowances = allowances();
        assert_eq!(allowances.documents("builders", golden, &written), written);
        assert!(allowances.stale(&["builders".to_owned()]).is_empty());
    }

    #[test]
    fn another_difference_in_the_same_workflow_still_differs() {
        let golden = built(json!({"a": 1, "added": true, "z": 2}), json!({"n": 1}));
        let written = built(json!({"a": 1, "z": 3}), json!({"n": 1}));
        assert_eq!(
            allowances().documents("builders", golden, &written),
            built(json!({"a": 1, "z": 2}), json!({"n": 1}))
        );
    }

    #[test]
    fn the_option_is_asked_in_every_other_workflow_and_scenario() {
        let golden = built(json!({"added": true}), json!({"added": true}));
        let written = built(json!({}), json!({}));
        assert_eq!(
            allowances().documents("builders", golden.clone(), &written),
            built(json!({}), json!({"added": true}))
        );
        assert_eq!(
            allowances().documents("unlisted", golden.clone(), &written),
            golden
        );
    }

    #[test]
    fn an_allowance_a_played_scenario_did_not_need_is_reported() {
        let mut allowances = allowances();
        let without = json!({"observations": [{"id": "get", "result": {"status": "FAILED"}}]});
        allowances.result("failures", golden(), &without);
        allowances.result("other", golden(), &golden());
        let played = ["failures".to_owned(), "other".to_owned()];
        let stale = allowances.stale(&played);
        assert_eq!(stale.len(), 1, "{stale:?}");
        assert!(stale[0].contains("in other"), "{stale:?}");
        // The builders scenario was not played, so nothing is known about its allowance.
        assert!(allowances.stale(&["failures".to_owned()]).is_empty());
    }

    #[test]
    fn an_option_one_workflow_needs_does_not_hide_that_another_does_not() {
        let mut allowances = allowances();
        let file = allowances.file.as_mut().expect("file");
        file.absent_options.push(AbsentOption {
            option: "added".to_owned(),
            scenario: "builders".to_owned(),
            workflow: "plain".to_owned(),
            reason: "added later".to_owned(),
        });
        let golden = built(json!({"added": true}), json!({"n": 1}));
        let written = built(json!({}), json!({"n": 1}));
        allowances.documents("builders", golden, &written);
        let stale = allowances.stale(&["builders".to_owned()]);
        assert_eq!(stale.len(), 1, "{stale:?}");
        assert!(stale[0].contains("added of plain"), "{stale:?}");
    }

    #[test]
    fn the_sdks_of_this_checkout_have_no_allowance() {
        let mut none = Allowances::default();
        let without = json!({"observations": [{"id": "get", "result": {"status": "FAILED"}}]});
        assert_eq!(none.result("failures", golden(), &without), golden());
        assert!(none.stale(&["failures".to_owned()]).is_empty());
    }

    #[test]
    fn every_release_file_names_its_tag_real_scenarios_and_a_reason() {
        let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("contract/sdk-conformance");
        let mut count = 0;
        for entry in std::fs::read_dir(suite.join("released")).expect("released") {
            let path = entry.expect("entry").path();
            let file = read(&path);
            assert_eq!(
                path.file_stem().and_then(|stem| stem.to_str()),
                Some(file.release.as_str())
            );
            for (scenario, what) in declared(&file) {
                let found = suite.join("scenarios").join(format!("{scenario}.json"));
                assert!(found.exists(), "{what}: there is no scenario {scenario}");
            }
            let reasons = file.absent_fields.iter().map(|a| &a.reason);
            for reason in reasons.chain(file.absent_options.iter().map(|a| &a.reason)) {
                assert!(!reason.trim().is_empty(), "{}", path.display());
            }
            count += 1;
        }
        assert!(count > 0, "no release file was read");
    }
}
