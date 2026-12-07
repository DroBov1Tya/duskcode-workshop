//! What the core's usage events become: events, counters, or both. The `telemetry`
//! hook brings them in batches, `{"event": "telemetry", "events": [{"name", "at_ms",
//! …fields}]}`. Only numbers, true/false and short identifiers (tool and model names,
//! statuses, control ids) are kept, never text.
//!
//! The core's names live in the table below, so a renamed event or field is a one-line
//! change; an event not in it is still kept by the same rules.

use serde_json::Value;

use crate::store::{Attributes, Labels};

/// The hook that brings usage events, under `events`.
pub const TELEMETRY_HOOK: &str = "telemetry";

struct Mapping {
    /// The usage event's `name`.
    from: &'static str,
    /// Whether each one is kept as an event too, besides being counted.
    event: bool,
    /// Attributes that split the counters.
    by: &'static [&'static str],
    /// Numeric fields added up into counters of their own: (field, counter).
    sums: &'static [(&'static str, &'static str)],
}

const MAPPINGS: &[Mapping] = &[
    Mapping {
        from: "ui.press",
        event: false,
        by: &["control", "client"],
        sums: &[],
    },
    Mapping {
        from: "turn.start",
        event: false,
        by: &["model", "provider"],
        sums: &[],
    },
    Mapping {
        from: "turn.end",
        event: true,
        by: &["status", "model", "provider"],
        sums: &[
            ("duration_ms", "turn.duration_ms"),
            ("steps", "model.steps"),
            ("tokens", "model.tokens"),
            ("cost_micro_usd", "cost.micro_usd"),
        ],
    },
    Mapping {
        from: "tool.call",
        event: true,
        by: &["tool", "ok"],
        sums: &[("duration_ms", "tool.duration_ms")],
    },
    Mapping {
        from: "plugin.install",
        event: true,
        by: &["plugin"],
        sums: &[],
    },
    Mapping {
        from: "plugin.remove",
        event: true,
        by: &["plugin"],
        sums: &[],
    },
    Mapping {
        from: "session.end",
        event: true,
        by: &["client"],
        sums: &[("duration_ms", "session.duration_ms")],
    },
];

/// String fields kept when they look like an identifier, never free text. They also
/// split the counters of an event not in the table.
const LABEL_KEYS: &[&str] = &[
    "answer", "client", "control", "key", "kind", "model", "os", "plugin", "provider", "status",
    "tool", "version",
];

/// Fields that name or time the event rather than describe it.
const ENVELOPE_KEYS: &[&str] = &["name", "at_ms"];

/// What one usage event adds to the buffer.
#[derive(Debug, PartialEq)]
pub struct Recorded {
    pub name: String,
    pub at_ms: Option<u64>,
    /// Its attributes, when it is kept as an event.
    pub event: Option<Attributes>,
    pub counters: Vec<(String, Labels, u64)>,
}

/// The usage events of a telemetry hook call; none for any other input.
pub fn from_hook(input: &Value) -> Vec<Recorded> {
    if input["event"] != TELEMETRY_HOOK {
        return Vec::new();
    }
    input["events"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|event| {
            let name = event["name"].as_str().filter(|name| identifier(name))?;
            Some(map(name, event))
        })
        .collect()
}

/// Maps the event `name` with its `fields`. One not in the table is kept as an event
/// and counted, split by whichever label fields it has.
fn map(name: &str, fields: &Value) -> Recorded {
    let attributes = attributes(fields);
    let (event, by, sums) = match MAPPINGS.iter().find(|mapping| mapping.from == name) {
        Some(mapping) => (mapping.event, mapping.by, mapping.sums),
        None => (true, LABEL_KEYS, &[][..]),
    };
    let labels: Labels = by
        .iter()
        .filter_map(|key| Some((key.to_string(), label(attributes.get(*key)?)?)))
        .collect();
    let mut counters = vec![(name.to_owned(), labels.clone(), 1)];
    for (field, sum) in sums {
        if let Some(amount) = attributes.get(*field).and_then(Value::as_u64) {
            counters.push((sum.to_string(), labels.clone(), amount));
        }
    }
    Recorded {
        name: name.to_owned(),
        at_ms: fields["at_ms"].as_u64(),
        event: event.then_some(attributes),
        counters,
    }
}

fn attributes(fields: &Value) -> Attributes {
    let mut kept = Attributes::new();
    for (key, value) in fields.as_object().into_iter().flatten() {
        let key = key.as_str();
        let keep = match value {
            _ if ENVELOPE_KEYS.contains(&key) => false,
            Value::Number(_) | Value::Bool(_) => true,
            Value::String(text) => LABEL_KEYS.contains(&key) && identifier(text),
            _ => false,
        };
        if keep {
            kept.insert(key.into(), value.clone());
        }
    }
    kept
}

fn label(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

/// Letters, digits and `._-:/@+`, up to 100 characters: names, never sentences.
fn identifier(text: &str) -> bool {
    (1..=100).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-:/@+".contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn labels(pairs: &[(&str, &str)]) -> Labels {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn one(event: Value) -> Recorded {
        let mut recorded = from_hook(&json!({"event": "telemetry", "events": [event]}));
        assert_eq!(recorded.len(), 1);
        recorded.remove(0)
    }

    #[test]
    fn a_press_is_counted_by_control() {
        let recorded = one(
            json!({"name": "ui.press", "at_ms": 5, "control": "composer.send", "client": "desktop"}),
        );
        let by = labels(&[("client", "desktop"), ("control", "composer.send")]);
        assert_eq!(
            recorded,
            Recorded {
                name: "ui.press".into(),
                at_ms: Some(5),
                event: None,
                counters: vec![("ui.press".into(), by, 1)],
            }
        );
    }

    #[test]
    fn a_turn_adds_up_its_numbers() {
        let recorded = one(json!({
            "name": "turn.end", "depth": 0, "status": "completed", "duration_ms": 1200,
            "steps": 2, "tokens": 900, "cost_micro_usd": 15, "model": "qwen3.8-flash-next",
            "provider": "test", "error": "a sentence with a path /Users/me/x"
        }));
        let attributes = recorded.event.unwrap();
        assert_eq!(attributes["tokens"], 900);
        assert!(!attributes.contains_key("error") && !attributes.contains_key("name"));
        let by = labels(&[
            ("model", "qwen3.8-flash-next"),
            ("provider", "test"),
            ("status", "completed"),
        ]);
        assert_eq!(
            recorded.counters,
            [
                ("turn.end".into(), by.clone(), 1),
                ("turn.duration_ms".into(), by.clone(), 1200),
                ("model.steps".into(), by.clone(), 2),
                ("model.tokens".into(), by.clone(), 900),
                ("cost.micro_usd".into(), by, 15),
            ]
        );
    }

    #[test]
    fn a_tool_call_is_split_by_outcome() {
        let recorded = one(
            json!({"name": "tool.call", "tool": "run_command", "duration_ms": 30, "ok": false}),
        );
        let by = labels(&[("ok", "false"), ("tool", "run_command")]);
        assert_eq!(recorded.counters[0], ("tool.call".into(), by.clone(), 1));
        assert_eq!(recorded.counters[1], ("tool.duration_ms".into(), by, 30));
    }

    #[test]
    fn an_unknown_event_is_kept_filtered() {
        let recorded = one(
            json!({"name": "approval.answer", "kind": "command", "answer": "once", "reason": "My secret plan", "nested": {"a": 1}}),
        );
        let attributes = recorded.event.unwrap();
        let keys: Vec<&str> = attributes.keys().map(String::as_str).collect();
        assert_eq!(keys, ["answer", "kind"]);
        let by = labels(&[("answer", "once"), ("kind", "command")]);
        assert_eq!(recorded.counters, [("approval.answer".into(), by, 1)]);
    }

    #[test]
    fn a_plugin_event_is_counted_by_the_plugin_in_its_field() {
        let recorded = one(
            json!({"name": "plugin.install", "plugin": "opentelemetry", "version": "0.1.0", "kind": "stale"}),
        );
        let attributes = recorded.event.unwrap();
        assert_eq!(attributes["plugin"], "opentelemetry");
        assert_eq!(attributes["version"], "0.1.0");
        assert!(!attributes.contains_key("name"));
        let by = labels(&[("plugin", "opentelemetry")]);
        assert_eq!(recorded.counters, [("plugin.install".into(), by.clone(), 1)]);
        let removed = one(json!({"name": "plugin.remove", "plugin": "opentelemetry"}));
        assert_eq!(removed.counters, [("plugin.remove".into(), by, 1)]);
    }

    #[test]
    fn an_empty_batch_records_nothing() {
        assert!(from_hook(&json!({"event": "telemetry", "events": []})).is_empty());
        assert!(from_hook(&json!({"event": "telemetry"})).is_empty());
    }

    #[test]
    fn only_named_events_of_the_telemetry_hook_count() {
        assert!(from_hook(&json!({"event": "turn_end", "status": "completed"})).is_empty());
        let batch =
            json!({"event": "telemetry", "events": [{"name": "a name with spaces"}, {"at_ms": 1}]});
        assert!(from_hook(&batch).is_empty());
    }

    #[test]
    fn identifiers_are_names_not_sentences() {
        assert!(identifier("openai/gpt-5.1"));
        assert!(!identifier("two words"));
        assert!(!identifier(""));
        assert!(!identifier(&"x".repeat(101)));
    }
}
