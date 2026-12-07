//! The two wire formats of a batch: one plain JSON document, or OTLP/HTTP JSON
//! (an ExportMetricsServiceRequest for the counters and an ExportLogsServiceRequest for
//! the events).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::store::{Batch, Counter};

pub const SCHEMA: &str = "duskcode.telemetry/1";
const SCOPE: &str = "duskcode.opentelemetry";
/// OTLP's AGGREGATION_TEMPORALITY_DELTA: each batch carries what happened since the last.
const DELTA: u8 = 1;
/// OTLP's AGGREGATION_TEMPORALITY_CUMULATIVE: running totals from a fixed start.
const CUMULATIVE: u8 = 2;
/// OTLP's SEVERITY_NUMBER_INFO.
const INFO: u8 = 9;

/// Who sends a batch.
pub struct Sender<'a> {
    pub batch_id: &'a str,
    pub install_id: &'a str,
    pub app_version: Option<&'a str>,
    pub sent_at_ms: u64,
}

pub fn plain(batch: &Batch, sender: &Sender) -> Value {
    let events: Vec<Value> = batch
        .events
        .iter()
        .map(|event| {
            json!({
                "seq": event.seq,
                "name": event.name,
                "at": rfc3339(event.at_ms),
                "attributes": event.attributes,
            })
        })
        .collect();
    json!({
        "schema": SCHEMA,
        "batch_id": sender.batch_id,
        "sent_at": rfc3339(sender.sent_at_ms),
        "app_version": sender.app_version,
        "plugin_version": env!("CARGO_PKG_VERSION"),
        "install_id": sender.install_id,
        "window": {"start": rfc3339(batch.start_ms), "end": rfc3339(batch.end_ms)},
        "cumulative": batch.cumulative,
        "dropped": batch.dropped,
        "events": events,
        "counters": batch.counters,
    })
}

/// The counters and the dropped count as monotonic sums, delta or cumulative as the
/// batch is; none when both are empty.
pub fn otlp_metrics(batch: &Batch, sender: &Sender) -> Option<Value> {
    if batch.counters.is_empty() && batch.dropped == 0 {
        return None;
    }
    let mut by_name: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for counter in &batch.counters {
        by_name.entry(&counter.name).or_default().push(point(
            batch,
            counter.value,
            &counter_attributes(counter),
        ));
    }
    let temporality = if batch.cumulative { CUMULATIVE } else { DELTA };
    let mut metrics: Vec<Value> = by_name
        .into_iter()
        .map(|(name, points)| sum(&format!("duskcode.{name}"), unit(name), temporality, points))
        .collect();
    if batch.dropped > 0 {
        let point = point(batch, batch.dropped, &[]);
        let dropped = sum("duskcode.telemetry.dropped", "1", temporality, vec![point]);
        metrics.push(dropped);
    }
    Some(json!({"resourceMetrics": [{
        "resource": resource(sender),
        "scopeMetrics": [{"scope": scope(), "metrics": metrics}],
    }]}))
}

/// The events as log records named by `eventName`; none when there are no events.
pub fn otlp_logs(batch: &Batch, sender: &Sender) -> Option<Value> {
    if batch.events.is_empty() {
        return None;
    }
    let records: Vec<Value> = batch
        .events
        .iter()
        .map(|event| {
            let name = format!("duskcode.{}", event.name);
            let mut attributes = vec![
                key_value("event.name", &json!(name)),
                key_value("duskcode.seq", &json!(event.seq)),
            ];
            attributes.extend(
                event
                    .attributes
                    .iter()
                    .map(|(key, value)| key_value(key, value)),
            );
            json!({
                "timeUnixNano": nanos(event.at_ms),
                "observedTimeUnixNano": nanos(event.at_ms),
                "severityNumber": INFO,
                "severityText": "INFO",
                "eventName": name,
                "body": {"stringValue": name},
                "attributes": attributes,
            })
        })
        .collect();
    Some(json!({"resourceLogs": [{
        "resource": resource(sender),
        "scopeLogs": [{"scope": scope(), "logRecords": records}],
    }]}))
}

fn resource(sender: &Sender) -> Value {
    let mut attributes = vec![
        key_value("service.name", &json!("duskcode")),
        key_value("service.instance.id", &json!(sender.install_id)),
    ];
    if let Some(version) = sender.app_version {
        attributes.push(key_value("service.version", &json!(version)));
    }
    json!({"attributes": attributes})
}

fn scope() -> Value {
    json!({"name": SCOPE, "version": env!("CARGO_PKG_VERSION")})
}

fn sum(name: &str, unit: &str, temporality: u8, points: Vec<Value>) -> Value {
    json!({
        "name": name,
        "unit": unit,
        "sum": {"aggregationTemporality": temporality, "isMonotonic": true, "dataPoints": points},
    })
}

fn point(batch: &Batch, value: u64, attributes: &[Value]) -> Value {
    json!({
        "attributes": attributes,
        "startTimeUnixNano": nanos(batch.start_ms),
        "timeUnixNano": nanos(batch.end_ms),
        "asInt": value.min(i64::MAX as u64).to_string(),
    })
}

fn counter_attributes(counter: &Counter) -> Vec<Value> {
    counter
        .attributes
        .iter()
        .map(|(key, value)| key_value(key, &json!(value)))
        .collect()
}

fn unit(name: &str) -> &'static str {
    if name.ends_with("_ms") { "ms" } else { "1" }
}

/// An OTLP KeyValue; 64-bit integers travel as strings, as the JSON mapping says.
fn key_value(key: &str, value: &Value) -> Value {
    let any = match value {
        Value::Bool(flag) => json!({"boolValue": flag}),
        Value::Number(number) if number.is_f64() => json!({"doubleValue": number}),
        Value::Number(number) => json!({"intValue": number.to_string()}),
        Value::String(text) => json!({"stringValue": text}),
        other => json!({"stringValue": other.to_string()}),
    };
    json!({"key": key, "value": any})
}

fn nanos(ms: u64) -> String {
    (u128::from(ms) * 1_000_000).to_string()
}

/// `2026-12-07T09:30:00.250Z` from milliseconds since 1970.
pub fn rfc3339(ms: u64) -> String {
    let seconds = ms / 1000;
    let (year, month, day) = civil_from_days((seconds / 86_400) as i64);
    let in_day = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        in_day / 3600,
        in_day % 3600 / 60,
        in_day % 60,
        ms % 1000
    )
}

/// Howard Hinnant's days-to-date algorithm for the proleptic Gregorian calendar.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Attributes, Event, Labels};

    fn batch() -> Batch {
        Batch {
            events: vec![Event {
                seq: 7,
                name: "turn.end".into(),
                at_ms: 1_765_100_000_250,
                attributes: Attributes::from([
                    ("status".into(), json!("completed")),
                    ("tokens".into(), json!(900)),
                ]),
            }],
            counters: vec![
                Counter {
                    name: "ui.press".into(),
                    attributes: Labels::from([("control".into(), "composer.send".into())]),
                    value: 3,
                },
                Counter {
                    name: "turn.duration_ms".into(),
                    attributes: Labels::new(),
                    value: 1200,
                },
            ],
            dropped: 2,
            start_ms: 1_765_100_000_000,
            end_ms: 1_765_100_300_000,
            cumulative: false,
        }
    }

    const SENDER: Sender = Sender {
        batch_id: "b-1",
        install_id: "i-1",
        app_version: Some("0.80.0"),
        sent_at_ms: 1_765_100_300_000,
    };

    #[test]
    fn plain_is_one_simple_document() {
        let body = plain(&batch(), &SENDER);
        assert_eq!(body["schema"], SCHEMA);
        assert_eq!(body["sent_at"], "2025-12-07T09:38:20.000Z");
        assert_eq!(body["dropped"], 2);
        assert_eq!(
            body["events"][0],
            json!({"seq": 7, "name": "turn.end", "at": "2025-12-07T09:33:20.250Z",
                   "attributes": {"status": "completed", "tokens": 900}})
        );
        assert_eq!(
            body["counters"][0],
            json!({"name": "ui.press", "attributes": {"control": "composer.send"}, "value": 3})
        );
    }

    #[test]
    fn plain_matches_its_schema_file() {
        let schema: Value =
            serde_json::from_str(include_str!("../schema/plain-batch.schema.json")).unwrap();
        let example: Value =
            serde_json::from_str(include_str!("../schema/plain-batch.example.json")).unwrap();
        let required = schema["required"].as_array().unwrap();
        let documented = schema["properties"].as_object().unwrap();
        for body in [plain(&batch(), &SENDER), example] {
            for key in body.as_object().unwrap().keys() {
                assert!(documented.contains_key(key), "{key} is not in the schema");
            }
            for key in required {
                assert!(
                    body.get(key.as_str().unwrap()).is_some(),
                    "{key} is missing"
                );
            }
        }
    }

    #[test]
    fn metrics_are_delta_sums() {
        let body = otlp_metrics(&batch(), &SENDER).unwrap();
        let scope = &body["resourceMetrics"][0]["scopeMetrics"][0];
        let names: Vec<&str> = scope["metrics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|metric| metric["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "duskcode.turn.duration_ms",
                "duskcode.ui.press",
                "duskcode.telemetry.dropped"
            ]
        );
        let press = &scope["metrics"][1];
        assert_eq!(press["sum"]["aggregationTemporality"], 1);
        assert_eq!(press["sum"]["isMonotonic"], true);
        let point = &press["sum"]["dataPoints"][0];
        assert_eq!(point["asInt"], "3");
        assert_eq!(point["startTimeUnixNano"], "1765100000000000000");
        assert_eq!(
            point["attributes"][0],
            json!({"key": "control", "value": {"stringValue": "composer.send"}})
        );
        assert_eq!(scope["metrics"][0]["unit"], "ms");
    }

    #[test]
    fn events_are_named_log_records() {
        let body = otlp_logs(&batch(), &SENDER).unwrap();
        let record = &body["resourceLogs"][0]["scopeLogs"][0]["logRecords"][0];
        assert_eq!(record["eventName"], "duskcode.turn.end");
        assert_eq!(record["timeUnixNano"], "1765100000250000000");
        let attributes = record["attributes"].as_array().unwrap();
        assert!(attributes.contains(
            &json!({"key": "event.name", "value": {"stringValue": "duskcode.turn.end"}})
        ));
        assert!(attributes.contains(&json!({"key": "tokens", "value": {"intValue": "900"}})));
        let resource = &body["resourceLogs"][0]["resource"]["attributes"];
        assert!(
            resource
                .as_array()
                .unwrap()
                .contains(&json!({"key": "service.version", "value": {"stringValue": "0.80.0"}}))
        );
    }

    #[test]
    fn running_totals_are_cumulative_sums() {
        let batch = Batch {
            cumulative: true,
            ..batch()
        };
        let body = otlp_metrics(&batch, &SENDER).unwrap();
        let metrics = body["resourceMetrics"][0]["scopeMetrics"][0]["metrics"]
            .as_array()
            .unwrap();
        for metric in metrics {
            assert_eq!(metric["sum"]["aggregationTemporality"], 2);
            let point = &metric["sum"]["dataPoints"][0];
            assert_eq!(point["startTimeUnixNano"], "1765100000000000000");
        }
        // Plain carries the totals as they are, over the window from the fixed start.
        let plain = plain(&batch, &SENDER);
        assert_eq!(plain["counters"][0]["value"], 3);
        assert_eq!(plain["cumulative"], true);
        assert_eq!(plain["window"]["start"], "2025-12-07T09:33:20.000Z");
    }

    #[test]
    fn nothing_to_say_sends_nothing() {
        let empty = Batch {
            events: vec![],
            counters: vec![],
            dropped: 0,
            start_ms: 0,
            end_ms: 0,
            cumulative: false,
        };
        assert!(otlp_metrics(&empty, &SENDER).is_none());
        assert!(otlp_logs(&empty, &SENDER).is_none());
    }

    #[test]
    fn dates_are_utc() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(rfc3339(951_782_400_000), "2000-02-29T00:00:00.000Z");
        assert_eq!(rfc3339(4_102_444_799_999), "2099-12-31T23:59:59.999Z");
    }
}
