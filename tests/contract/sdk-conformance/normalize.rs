//! What is compared across SDKs: the results with everything that legitimately differs (ids, instants,
//! trace ids, the SDK's own words) replaced by placeholders.

use std::collections::HashMap;

use regex::Regex;
use serde_json::{Map, Value};

pub struct Normalizer {
    uuid: Regex,
    trace: Regex,
    time: Regex,
    uuids: HashMap<String, usize>,
    traces: HashMap<String, usize>,
    deadlines: HashMap<String, usize>,
    pub(super) starts: HashMap<String, chrono::DateTime<chrono::Utc>>,
    unique: String,
    given_traces: Vec<String>,
}

impl Normalizer {
    pub fn new(unique: &str, given_traces: Vec<String>) -> Self {
        Self {
            uuid: Regex::new(
                r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}",
            )
            .expect("regex"),
            trace: Regex::new(r"\b[0-9a-f]{32}\b").expect("regex"),
            time: Regex::new(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})")
                .expect("regex"),
            uuids: HashMap::new(),
            traces: HashMap::new(),
            deadlines: HashMap::new(),
            starts: HashMap::new(),
            unique: unique.to_owned(),
            given_traces,
        }
    }

    pub fn value(&mut self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.text(text)),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.value(v)).collect()),
            Value::Object(map) => {
                // What is masked is masked where it is known to be the SDK's own: the words of an error (it
                // carries a remediation), the journal counter of a Run. A `message` or a `version` in a payload
                // the scenario sent is compared like any other value.
                let is_error = map.contains_key("remediation");
                let is_run = map.contains_key("runId") && map.contains_key("createdAt");
                // A segment of a chain keeps the chain's original deadline: the same instant, whatever
                // run it belongs to. Its placeholder names the instant, not its distance from this run's
                // creation, so a successor that moved the deadline (or reset it) shows as another one.
                let in_chain = is_run && map.contains_key("chain");
                let deadline_after = if is_run && !in_chain {
                    let arrival = map["runId"].as_str().and_then(|id| self.starts.get(id));
                    deadline_after_start(map, arrival.copied())
                } else {
                    None
                };
                let mut out = Map::new();
                for (key, item) in map {
                    match key.as_str() {
                        // The SDK's own words: present, not compared.
                        "message" if is_error => {
                            let present = item.as_str().is_some_and(|m| !m.is_empty());
                            out.insert(
                                key.clone(),
                                Value::String(if present {
                                    "<text>".into()
                                } else {
                                    "<empty>".into()
                                }),
                            );
                        }
                        // A journal counter: depends on when it was read.
                        "version" if is_run && item.is_number() => {
                            out.insert(key.clone(), Value::String("<n>".into()));
                        }
                        // Keep the existing golden label. The duration starts at the SDK call,
                        // before the server admits the request and creates the run.
                        "deadline" if in_chain && item.is_string() => {
                            let known = self.deadlines.len() + 1;
                            let instant = item.as_str().unwrap_or_default().to_owned();
                            let n = *self.deadlines.entry(instant).or_insert(known);
                            out.insert(key.clone(), Value::String(format!("<chain-deadline:{n}>")));
                        }
                        "deadline" if deadline_after.is_some() => {
                            out.insert(
                                key.clone(),
                                Value::String(format!(
                                    "<createdAt+{}s>",
                                    deadline_after.unwrap_or_default()
                                )),
                            );
                        }
                        _ => {
                            out.insert(key.clone(), self.value(item));
                        }
                    }
                }
                Value::Object(out)
            }
            other => other.clone(),
        }
    }

    fn text(&mut self, text: &str) -> String {
        let mut text = if self.unique.is_empty() {
            text.to_owned()
        } else {
            text.replace(&self.unique, "{{unique}}")
        };
        // Instants first, so that digits inside them are not taken for anything else.
        text = self.time.replace_all(&text, "<time>").into_owned();
        let found: Vec<String> = self
            .uuid
            .find_iter(&text)
            .map(|m| m.as_str().to_lowercase())
            .collect();
        for id in found {
            let next = self.uuids.len() + 1;
            let n = *self.uuids.entry(id.clone()).or_insert(next);
            let pattern = Regex::new(&format!("(?i){}", regex::escape(&id))).expect("regex");
            text = pattern
                .replace_all(&text, format!("<uuid:{n}>"))
                .into_owned();
        }
        let traces: Vec<String> = self
            .trace
            .find_iter(&text)
            .map(|m| m.as_str().to_owned())
            .collect();
        for trace in traces {
            let replacement = if self.given_traces.contains(&trace) {
                "<given-trace>".to_owned()
            } else {
                let next = self.traces.len() + 1;
                format!(
                    "<trace:{}>",
                    *self.traces.entry(trace.clone()).or_insert(next)
                )
            };
            text = text.replace(&trace, &replacement);
        }
        text
    }
}

#[test]
fn deadline_uses_the_first_start_request_even_when_admission_takes_seconds() {
    use serde_json::json;
    let mut normalizer = Normalizer::new("", vec![]);
    let received = "2026-12-26T00:00:00.005Z".parse().expect("arrival");
    normalizer.starts.insert("echo".into(), received);
    let mut run = json!({
        "runId": "echo", "createdAt": "2026-12-26T00:00:01.859Z",
        "deadline": "2026-12-26T01:00:00Z"
    });
    assert_eq!(normalizer.value(&run)["deadline"], "<createdAt+3600s>");
    run["deadline"] = json!("2026-12-26T01:00:02Z");
    assert_eq!(normalizer.value(&run)["deadline"], "<createdAt+3602s>");
    run["deadline"] = json!("2026-12-26T00:00:03.600Z");
    assert_eq!(normalizer.value(&run)["deadline"], "<createdAt+4s>");
    run["runId"] = json!("unrelated");
    assert_eq!(normalizer.value(&run)["deadline"], "<createdAt+2s>");
    run["chain"] = json!({});
    assert_eq!(normalizer.value(&run)["deadline"], "<chain-deadline:1>");
}

/// For a duration supplied by the SDK, compare against the first observed start.
/// For runs created outside this listener, keep using their creation instant.
fn deadline_after_start(
    run: &Map<String, Value>,
    arrival: Option<chrono::DateTime<chrono::Utc>>,
) -> Option<i64> {
    let created = chrono::DateTime::parse_from_rfc3339(run.get("createdAt")?.as_str()?).ok()?;
    let deadline = chrono::DateTime::parse_from_rfc3339(run.get("deadline")?.as_str()?).ok()?;
    let millis =
        (deadline.to_utc() - arrival.unwrap_or_else(|| created.to_utc())).num_milliseconds();
    Some((millis as f64 / 1000.0).round() as i64)
}

/// The part of a runner's output that is compared.
pub fn compared(out: &Value, normalizer: &mut Normalizer) -> Value {
    let mut doc = Map::new();
    for key in [
        "observations",
        "workerLog",
        "faultsApplied",
        "serverState",
        "blobEvidence",
        "databaseEvidence",
        "scheduleInputEvidence",
        "runInputBlobEvidence",
        "scopeEvidence",
        "sourceEvidence",
        "auditEvidence",
        "reviewEvidence",
        "publicationEvidence",
    ] {
        if let Some(value) = out.get(key) {
            doc.insert(key.to_owned(), normalizer.value(value));
        }
    }
    Value::Object(doc)
}

/// The first place two documents differ, as a JSON pointer, with both values.
pub fn first_difference(a: &Value, b: &Value) -> Option<String> {
    fn walk(a: &Value, b: &Value, path: &str) -> Option<String> {
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                for key in x.keys().chain(y.keys()) {
                    let here = format!("{path}/{key}");
                    match (x.get(key), y.get(key)) {
                        (Some(l), Some(r)) => {
                            if let Some(found) = walk(l, r, &here) {
                                return Some(found);
                            }
                        }
                        (l, r) => return Some(format!("{here}: {} != {}", show(l), show(r))),
                    }
                }
                None
            }
            (Value::Array(x), Value::Array(y)) => {
                for i in 0..x.len().max(y.len()) {
                    let here = format!("{path}/{i}");
                    match (x.get(i), y.get(i)) {
                        (Some(l), Some(r)) => {
                            if let Some(found) = walk(l, r, &here) {
                                return Some(found);
                            }
                        }
                        (l, r) => return Some(format!("{here}: {} != {}", show(l), show(r))),
                    }
                }
                None
            }
            (l, r) if l == r => None,
            (l, r) => Some(format!("{path}: {l} != {r}")),
        }
    }
    fn show(v: Option<&Value>) -> String {
        v.map_or_else(|| "(absent)".to_owned(), ToString::to_string)
    }
    walk(a, b, "")
}
