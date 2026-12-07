//! Sending a batch. The buffer is copied under the lock and the lock is let go while
//! the request is out, so hooks keep recording; afterwards only what the receiver took
//! is removed.

use std::{io::Read, time::Duration};

use anyhow::{Context, Result, bail};
use reqwest::{
    Proxy, Url,
    blocking::Client,
    header::{CONTENT_TYPE, HeaderName, HeaderValue},
    redirect::Policy,
};
use serde_json::Value;

use crate::{
    format::{self, Sender},
    settings::{Format, Settings},
    store::{Batch, Data, Part, now_ms},
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How much of a receiver's answer is read: enough for an OTLP receipt or an error.
const MAX_ANSWER_BYTES: u64 = 64 * 1024;
/// Answers that refuse the batch itself (malformed, too large), which OTLP says not to
/// retry; any other failure keeps the batch for a retry.
const REFUSED: &[u16] = &[400, 413, 422];

/// How requests leave: through the core's broker, as every plugin program must, or
/// straight out, for trying a receiver from a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Broker,
    Direct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// A hook call: only when the schedule says so.
    Scheduled,
    /// Send now: whenever there is something to send.
    Manual,
}

/// One request of a batch and the parts it carries.
struct Request {
    url: Url,
    body: Value,
    parts: &'static [Part],
}

struct Job<'a> {
    settings: &'a Settings,
    batch: Batch,
    install_id: String,
    app_version: Option<String>,
}

/// Sends what is waiting, if `trigger` calls for it, and says what was sent. A failed
/// send is recorded for the panel and retried later, and is also the error returned.
pub fn deliver(data: &Data, settings: &Settings, route: Route, trigger: Trigger) -> Result<String> {
    if settings.collector_url.is_empty() {
        bail!("set the collector URL first");
    }
    let started = now_ms();
    let job = data.with(|state| {
        let due = match trigger {
            Trigger::Scheduled => state.delivery.due(settings.interval_secs, started),
            Trigger::Manual => true,
        };
        if !due {
            return Ok(Err("Not due yet."));
        }
        if state.delivery.busy(started) {
            return Ok(Err("A send is already under way."));
        }
        if state.is_empty() {
            return Ok(Err("Nothing to send."));
        }
        state.delivery.start(started);
        Ok(Ok(Job {
            batch: state.snapshot(started, !settings.reset_after_send),
            install_id: state.install_id.clone(),
            app_version: state.app_version.clone(),
            settings,
        }))
    })?;
    let job = match job {
        Ok(job) => job,
        Err(skipped) => return Ok(skipped.into()),
    };
    let outcomes = send(&job, route);
    let finished = now_ms();
    data.with(|state| {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        for (parts, outcome) in &outcomes {
            match outcome {
                Ok(warning) => {
                    parts
                        .iter()
                        .for_each(|part| state.commit(&job.batch, *part));
                    warnings.extend(warning.clone());
                }
                Err(error) => errors.push(format!("{error:#}")),
            }
        }
        let join = |lines: Vec<String>| (!lines.is_empty()).then(|| lines.join("; "));
        let (error, warning) = (join(errors), join(warnings));
        state
            .delivery
            .finish(finished, error.clone(), warning.clone());
        if let Some(error) = error {
            bail!("Not sent: {error}");
        }
        let sent = format!(
            "Sent {} events and {} counters",
            job.batch.events.len(),
            job.batch.counters.len()
        );
        Ok(match warning {
            Some(warning) => format!("{sent}, but {warning}."),
            None => format!("{sent}."),
        })
    })
}

fn send(job: &Job, route: Route) -> Vec<(&'static [Part], Result<Option<String>>)> {
    let requests = match requests(job) {
        Ok(requests) => requests,
        Err(error) => return vec![(&[], Err(error))],
    };
    let client = match client(route) {
        Ok(client) => client,
        Err(error) => return vec![(&[], Err(error))],
    };
    requests
        .into_iter()
        .map(|request| {
            let outcome = post(&client, &request, job.settings.header());
            (request.parts, outcome)
        })
        .collect()
}

fn requests(job: &Job) -> Result<Vec<Request>> {
    let batch_id = uuid::Uuid::new_v4().to_string();
    let sender = Sender {
        batch_id: &batch_id,
        install_id: &job.install_id,
        app_version: job.app_version.as_deref(),
        sent_at_ms: now_ms(),
    };
    let url = Url::parse(&job.settings.collector_url)?;
    Ok(match job.settings.format {
        Format::Plain => vec![Request {
            url,
            body: format::plain(&job.batch, &sender),
            parts: &[Part::Events, Part::Counters],
        }],
        Format::Otlp => {
            let metrics = format::otlp_metrics(&job.batch, &sender).map(|body| Request {
                url: signal_url(&url, "metrics"),
                body,
                parts: &[Part::Counters],
            });
            let logs = format::otlp_logs(&job.batch, &sender).map(|body| Request {
                url: signal_url(&url, "logs"),
                body,
                parts: &[Part::Events],
            });
            metrics.into_iter().chain(logs).collect()
        }
    })
}

/// `<base>/v1/<signal>`, as OTEL_EXPORTER_OTLP_ENDPOINT is read; a URL that already
/// names a signal's path is taken as its base.
pub fn signal_url(endpoint: &Url, signal: &str) -> Url {
    let mut url = endpoint.clone();
    let path = endpoint.path().trim_end_matches('/');
    let base = ["/v1/metrics", "/v1/logs", "/v1/traces"]
        .iter()
        .find_map(|suffix| path.strip_suffix(suffix))
        .unwrap_or(path);
    url.set_path(&format!("{base}/v1/{signal}"));
    url
}

fn client(route: Route) -> Result<Client> {
    let builder = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .timeout(REQUEST_TIMEOUT);
    let builder = match route {
        Route::Direct => builder,
        Route::Broker => {
            let proxy = std::env::var("DUSKCODE_PLUGIN_PROXY")
                .context("no broker: the plugin has no network permission")?;
            let token = std::env::var("DUSKCODE_PLUGIN_PROXY_TOKEN").context("no broker token")?;
            builder.proxy(Proxy::all(proxy)?.basic_auth("dusk", &token))
        }
    };
    Ok(builder.build()?)
}

/// Posts one request. A 2xx answer is success; an OTLP partial success is success too,
/// since the spec forbids sending the batch again, and comes back as a warning. So is
/// an answer in `REFUSED`: the same batch would be refused again.
fn post(
    client: &Client,
    request: &Request,
    header: Option<(&str, &str)>,
) -> Result<Option<String>> {
    let mut builder = client
        .post(request.url.clone())
        .header(CONTENT_TYPE, "application/json")
        .body(request.body.to_string());
    if let Some((name, value)) = header {
        let mut value = HeaderValue::from_str(value)?;
        value.set_sensitive(true);
        builder = builder.header(HeaderName::from_bytes(name.as_bytes())?, value);
    }
    let response = builder
        .send()
        .map_err(|error| anyhow::anyhow!("{}: {}", request.url, without_url(error)))?;
    let status = response.status();
    let mut answer = Vec::new();
    response.take(MAX_ANSWER_BYTES).read_to_end(&mut answer)?;
    if status.is_success() {
        return Ok(partial_success(&answer));
    }
    let text = String::from_utf8_lossy(&answer);
    let text: String = text.trim().chars().take(200).collect();
    let said = format!("{} answered HTTP {}: {text}", request.url, status.as_u16());
    if REFUSED.contains(&status.as_u16()) {
        return Ok(Some(format!("{said}; the batch was dropped")));
    }
    bail!(said)
}

/// The error and its causes, without the URL that the caller already names.
fn without_url(error: reqwest::Error) -> String {
    let error = error.without_url();
    let mut text = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(cause) = source {
        text = format!("{text}: {cause}");
        source = cause.source();
    }
    text
}

/// What an OTLP receipt says it rejected, if anything.
fn partial_success(answer: &[u8]) -> Option<String> {
    let receipt: Value = serde_json::from_slice(answer).ok()?;
    let partial = receipt.get("partialSuccess")?;
    let rejected = ["rejectedDataPoints", "rejectedLogRecords"]
        .iter()
        .find_map(|key| match &partial[*key] {
            Value::String(text) => text.parse::<u64>().ok(),
            other => other.as_u64(),
        })
        .unwrap_or(0);
    let message = partial["errorMessage"].as_str().unwrap_or_default();
    (rejected > 0 || !message.is_empty())
        .then(|| format!("the collector rejected {rejected} items: {message}"))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{
        settings::key,
        store::{Attributes, Labels, tests::temp_dir},
    };
    use serde_json::json;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::mpsc,
        thread,
    };

    /// A receiver that answers each request with the next of `answers` and passes on
    /// each request's path and body.
    pub fn receiver(
        answers: Vec<(u16, &'static str)>,
    ) -> (String, mpsc::Receiver<(String, Value)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for (status, answer) in answers {
                let (mut socket, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(socket.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let path = line.split(' ').nth(1).unwrap().to_owned();
                let mut size = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header == "\r\n" {
                        break;
                    }
                    if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:")
                    {
                        size = value.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; size];
                reader.read_exact(&mut body).unwrap();
                tx.send((path, serde_json::from_slice(&body).unwrap()))
                    .unwrap();
                write!(
                    socket,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    answer.len()
                )
                .unwrap();
            }
        });
        (address, rx)
    }

    pub fn settings(url: &str, format: &str) -> Settings {
        let values = [(key::COLLECTOR_URL, url), (key::FORMAT, format)];
        Settings::from_values(&values.map(|(k, v)| (k.to_owned(), v.to_owned())).into()).unwrap()
    }

    fn waiting() -> Data {
        let data = Data::new(temp_dir());
        data.with(|state| {
            state.push_event("turn.end", Attributes::new(), 1);
            let labels = Labels::from([("control".into(), "composer.send".into())]);
            state.add("ui.press", labels, 2);
            Ok(())
        })
        .unwrap();
        data
    }

    fn manual(data: &Data, settings: &Settings) -> Result<String> {
        deliver(data, settings, Route::Direct, Trigger::Manual)
    }

    #[test]
    fn a_failure_keeps_everything_and_backs_off() {
        let (address, _rx) = receiver(vec![(503, "busy")]);
        let (data, settings) = (waiting(), settings(&address, "plain"));
        let error = manual(&data, &settings).unwrap_err().to_string();
        assert!(error.contains("HTTP 503: busy"), "{error}");
        data.with(|state| {
            assert_eq!((state.events.len(), state.counters.len()), (1, 1));
            let delivery = &state.delivery;
            assert_eq!(delivery.failures, 1);
            let pause = delivery.retry_at_ms - delivery.last_attempt_ms;
            assert!((30_000..35_000).contains(&pause), "{delivery:?}");
            assert!(delivery.last_error.as_deref().unwrap().contains("503"));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn a_plain_batch_is_taken_out_after_2xx() {
        let (address, rx) = receiver(vec![(200, "")]);
        let (data, settings) = (waiting(), settings(&format!("{address}/ingest"), "plain"));
        assert_eq!(
            manual(&data, &settings).unwrap(),
            "Sent 1 events and 1 counters."
        );
        let (path, body) = rx.recv().unwrap();
        assert_eq!(path, "/ingest");
        assert_eq!(body["counters"][0]["value"], 2);
        data.with(|state| {
            assert!(state.is_empty());
            assert_eq!(state.delivery.failures, 0);
            assert!(state.delivery.last_success_ms > 0);
            Ok(())
        })
        .unwrap();
        assert_eq!(manual(&data, &settings).unwrap(), "Nothing to send.");
    }

    #[test]
    fn otlp_parts_succeed_and_fail_apart() {
        let receipt = r#"{"partialSuccess":{"rejectedDataPoints":"1","errorMessage":"bad point"}}"#;
        let (address, rx) = receiver(vec![(200, receipt), (500, "")]);
        let (data, settings) = (waiting(), settings(&address, "otlp"));
        let error = manual(&data, &settings).unwrap_err().to_string();
        assert!(error.contains("HTTP 500"), "{error}");
        assert_eq!(rx.recv().unwrap().0, "/v1/metrics");
        assert_eq!(rx.recv().unwrap().0, "/v1/logs");
        data.with(|state| {
            assert!(
                state.counters.is_empty(),
                "partial success is not sent again"
            );
            assert_eq!(state.events.len(), 1, "failed logs stay");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn without_reset_counters_keep_running_totals() {
        let (address, rx) = receiver(vec![(200, ""), (200, "")]);
        let mut settings = settings(&address, "plain");
        settings.reset_after_send = false;
        let data = waiting();
        manual(&data, &settings).unwrap();
        let first = rx.recv().unwrap().1;
        data.with(|state| {
            assert!(state.events.is_empty(), "events go after a taken send");
            state.add(
                "ui.press",
                Labels::from([("control".into(), "composer.send".into())]),
                1,
            );
            Ok(())
        })
        .unwrap();
        manual(&data, &settings).unwrap();
        let second = rx.recv().unwrap().1;
        assert_eq!(
            (first["cumulative"].clone(), second["cumulative"].clone()),
            (json!(true), json!(true))
        );
        assert_eq!(first["counters"][0]["value"], 2);
        assert_eq!(second["counters"][0]["value"], 3);
        assert_eq!(second["events"], json!([]));
        assert_eq!(first["window"]["start"], second["window"]["start"]);
    }

    #[test]
    fn a_refused_batch_is_dropped_not_retried() {
        let (address, _rx) = receiver(vec![(400, "bad batch")]);
        let (data, settings) = (waiting(), settings(&address, "plain"));
        manual(&data, &settings).unwrap();
        data.with(|state| {
            assert!(state.is_empty());
            assert_eq!(state.delivery.failures, 0);
            let problem = state.delivery.last_error.as_deref().unwrap();
            assert!(
                problem.ends_with("HTTP 400: bad batch; the batch was dropped"),
                "{problem}"
            );
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn receipts_report_rejections() {
        assert_eq!(partial_success(b"{}"), None);
        assert_eq!(partial_success(b"not json"), None);
        assert_eq!(partial_success(br#"{"partialSuccess":{}}"#), None);
        assert_eq!(
            partial_success(br#"{"partialSuccess":{"rejectedLogRecords":2}}"#).unwrap(),
            "the collector rejected 2 items: "
        );
    }

    #[test]
    fn signal_paths_follow_the_base() {
        let url = |text: &str| Url::parse(text).unwrap();
        for (base, want) in [
            ("http://h:4318", "http://h:4318/v1/logs"),
            ("http://h:4318/", "http://h:4318/v1/logs"),
            ("https://h/otel/v1/metrics", "https://h/otel/v1/logs"),
            ("https://h/otel/", "https://h/otel/v1/logs"),
        ] {
            assert_eq!(signal_url(&url(base), "logs").as_str(), want);
        }
    }
}
