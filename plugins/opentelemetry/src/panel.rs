//! The plugin's page under Settings → Plugins: where batches go, what is waiting, how
//! the last send went, and Send now / Clear. The settings themselves are edited in the
//! plugin's settings tab, which the core draws from plugin.yml.

use std::io::{BufRead, Write};

use anyhow::Result;
use serde_json::{Value, json};

use crate::{
    format::rfc3339,
    send::{self, Route, Trigger},
    settings::Settings,
    store::{Data, State, now_ms},
};

/// Button ids.
mod action {
    pub const SEND: &str = "send";
    pub const CLEAR: &str = "clear";
    pub const CLEAR_CONFIRM: &str = "clear-confirm";
    pub const CLEAR_CANCEL: &str = "clear-cancel";
}

pub struct Panel<'a> {
    data: &'a Data,
    /// The settings, or why they cannot be used.
    settings: Result<Settings, String>,
    route: Route,
    confirm_clear: bool,
    notice: Option<(String, &'static str)>,
}

/// Answers the core's messages, one JSON object a line, until stdin closes.
pub fn run(input: impl BufRead, mut out: impl Write, panel: &mut Panel) -> Result<()> {
    for line in input.lines() {
        let message: Value = serde_json::from_str(&line?)?;
        let part = message["part"].as_str().unwrap_or_default().to_owned();
        match message["type"].as_str() {
            Some("open") => panel.reset(),
            Some("event") => {
                let widget = message["widget"].as_str().unwrap_or_default();
                if widget == action::SEND {
                    send_line(&mut out, &progress(&part))?;
                }
                panel.on_event(widget, &message["event"]);
            }
            _ => continue,
        }
        send_line(&mut out, &panel.view(&part))?;
    }
    Ok(())
}

fn send_line(out: &mut impl Write, line: &Value) -> Result<()> {
    writeln!(out, "{line}")?;
    out.flush()?;
    Ok(())
}

impl<'a> Panel<'a> {
    pub fn new(data: &'a Data, settings: Result<Settings>, route: Route) -> Self {
        Self {
            data,
            settings: settings.map_err(|error| format!("{error:#}")),
            route,
            confirm_clear: false,
            notice: None,
        }
    }

    fn reset(&mut self) {
        self.confirm_clear = false;
        self.notice = None;
    }

    pub fn on_event(&mut self, widget: &str, event: &Value) {
        let confirming = std::mem::take(&mut self.confirm_clear);
        if event["kind"] != "click" {
            return;
        }
        let outcome = match widget {
            action::SEND => self.send_now(),
            action::CLEAR => {
                self.confirm_clear = true;
                Ok("Clear everything waiting to be sent? This cannot be undone.".into())
            }
            action::CLEAR_CONFIRM if confirming => self.clear(),
            _ => Ok(String::new()),
        };
        self.notice = match outcome {
            Ok(text) if text.is_empty() => None,
            Ok(text) => Some((text, "good")),
            Err(error) => Some((format!("{error:#}"), "danger")),
        };
    }

    fn send_now(&self) -> Result<String> {
        let settings = self
            .settings
            .as_ref()
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        send::deliver(self.data, settings, self.route, Trigger::Manual)
    }

    fn clear(&self) -> Result<String> {
        self.data.with(|state| {
            state.clear(now_ms());
            Ok("Cleared.".into())
        })
    }

    pub fn view(&self, part: &str) -> Value {
        let children = match self.data.with(|state| Ok(state.clone())) {
            Ok(state) => self.page(&state),
            Err(error) => vec![text(&format!("{error:#}"), "danger")],
        };
        json!({"type": "view", "part": part, "root": {"kind": "column", "children": children}})
    }

    fn page(&self, state: &State) -> Vec<Value> {
        let mut children = vec![
            json!({"kind": "text", "text": "OpenTelemetry", "size": "title"}),
            text(
                "Counts and usage events, never message text, tool arguments or paths. Set the collector URL, format, interval and header in this plugin's settings.",
                "muted",
            ),
        ];
        match &self.settings {
            Ok(settings) => {
                children.extend(summary(settings));
                children.push(json!({"kind": "divider"}));
                children.extend(status(state, settings));
            }
            Err(error) => children.push(text(&format!("Settings: {error}"), "danger")),
        }
        children.push(self.buttons(state));
        if let Some((notice, tone)) = &self.notice {
            children.push(text(notice, tone));
        }
        children.push(json!({"kind": "text", "text": format!("Install id: {}", state.install_id), "size": "small", "tone": "muted"}));
        children
    }

    fn buttons(&self, state: &State) -> Value {
        let no_url = self
            .settings
            .as_ref()
            .map_or(true, |settings| settings.collector_url.is_empty());
        let send = json!({"kind": "button", "id": action::SEND, "label": "Send now", "primary": true, "disabled": state.is_empty() || no_url});
        let mut row = vec![send];
        if self.confirm_clear {
            row.extend([
                json!({"kind": "button", "id": action::CLEAR_CONFIRM, "label": "Clear"}),
                json!({"kind": "button", "id": action::CLEAR_CANCEL, "label": "Cancel"}),
            ]);
        } else {
            row.push(json!({"kind": "button", "id": action::CLEAR, "label": "Clear…", "disabled": state.is_empty()}));
        }
        json!({"kind": "row", "children": row})
    }
}

fn summary(settings: &Settings) -> Vec<Value> {
    if settings.collector_url.is_empty() {
        return vec![text("No collector URL set.", "normal")];
    }
    let mut lines = vec![text(
        &format!(
            "Sends {} to {}",
            settings.format.title(),
            settings.collector_url
        ),
        "normal",
    )];
    if let Some((name, _)) = settings.header() {
        lines.push(text(&format!("With the header {name}"), "muted"));
    }
    lines
}

fn status(state: &State, settings: &Settings) -> Vec<Value> {
    let delivery = &state.delivery;
    let mut lines = vec![text(
        &format!(
            "Waiting: {} events, {} counters, {} dropped",
            state.events.len(),
            state.counters.len(),
            state.dropped
        ),
        "normal",
    )];
    lines.push(text(
        &format!("Last sent: {}", when(delivery.last_success_ms)),
        "muted",
    ));
    if let Some(error) = &delivery.last_error {
        lines.push(text(&format!("Last problem: {error}"), "danger"));
    }
    let next = match delivery.next_ms(settings.interval_secs) {
        None => "only with Send now".to_owned(),
        Some(at) if at <= now_ms() => "with the next usage event".to_owned(),
        Some(at) => format!("at the first usage event after {}", rfc3339(at)),
    };
    lines.push(text(&format!("Next automatic send: {next}"), "muted"));
    lines
}

fn when(ms: u64) -> String {
    if ms == 0 { "never".into() } else { rfc3339(ms) }
}

fn progress(part: &str) -> Value {
    json!({"type": "view", "part": part, "root": {"kind": "column", "children": [
        {"kind": "progress", "text": "Sending…"},
    ]}})
}

fn text(content: &str, tone: &str) -> Value {
    json!({"kind": "text", "text": content, "tone": tone})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        send::tests::{receiver, settings},
        store::{Labels, tests::temp_dir},
    };

    /// Feeds `lines` to a panel and gives back the last view's texts and button ids.
    fn drive(data: &Data, settings: Settings, lines: &[Value]) -> (Vec<String>, Vec<String>) {
        let input: String = lines.iter().map(|line| format!("{line}\n")).collect();
        let mut out = Vec::new();
        let mut panel = Panel::new(data, Ok(settings), Route::Direct);
        run(input.as_bytes(), &mut out, &mut panel).unwrap();
        let last = out.split(|b| *b == b'\n').rfind(|l| !l.is_empty()).unwrap();
        let last: Value = serde_json::from_slice(last).unwrap();
        let mut texts = Vec::new();
        let mut buttons = Vec::new();
        collect(&last["root"], &mut texts, &mut buttons);
        (texts, buttons)
    }

    fn collect(node: &Value, texts: &mut Vec<String>, buttons: &mut Vec<String>) {
        match node["kind"].as_str() {
            Some("text") => texts.push(node["text"].as_str().unwrap().into()),
            Some("button") => buttons.push(node["id"].as_str().unwrap().into()),
            _ => {}
        }
        for child in node["children"].as_array().into_iter().flatten() {
            collect(child, texts, buttons);
        }
    }

    fn click(widget: &str) -> Value {
        json!({"type": "event", "part": "telemetry", "widget": widget, "event": {"kind": "click"}})
    }

    fn with_a_press() -> Data {
        let data = Data::new(temp_dir());
        data.with(|state| {
            state.add("ui.press", Labels::new(), 1);
            Ok(())
        })
        .unwrap();
        data
    }

    #[test]
    fn opening_shows_the_settings_and_the_status() {
        let data = with_a_press();
        let open = json!({"type": "open", "part": "telemetry"});
        let (texts, buttons) = drive(&data, settings("https://c.example.com", "otlp"), &[open]);
        let sends = "Sends OTLP/HTTP JSON to https://c.example.com/".to_owned();
        assert!(texts.contains(&sends), "{texts:?}");
        assert!(texts.contains(&"Waiting: 0 events, 1 counters, 0 dropped".into()));
        assert!(texts.contains(&"Next automatic send: with the next usage event".into()));
        assert_eq!(buttons, [action::SEND, action::CLEAR]);
    }

    #[test]
    fn clear_asks_first() {
        let data = with_a_press();
        let any = || settings("https://c.example.com", "plain");
        let is_empty = || data.with(|state| Ok(state.is_empty())).unwrap();
        // A confirm without the question first does nothing.
        let (_, buttons) = drive(&data, any(), &[click(action::CLEAR_CONFIRM)]);
        assert!(buttons.contains(&action::CLEAR.into()));
        assert!(!is_empty());

        let (texts, buttons) = drive(&data, any(), &[click(action::CLEAR)]);
        assert!(buttons.contains(&action::CLEAR_CONFIRM.into()));
        assert!(texts.iter().any(|t| t.contains("cannot be undone")));
        drive(
            &data,
            any(),
            &[click(action::CLEAR), click(action::CLEAR_CANCEL)],
        );
        assert!(!is_empty());

        let confirmed = [click(action::CLEAR), click(action::CLEAR_CONFIRM)];
        let (texts, _) = drive(&data, any(), &confirmed);
        assert!(texts.contains(&"Cleared.".into()));
        assert!(is_empty());
    }

    #[test]
    fn send_now_reports_the_outcome() {
        let (address, rx) = receiver(vec![(200, "{}")]);
        let data = with_a_press();
        let (texts, _) = drive(&data, settings(&address, "plain"), &[click(action::SEND)]);
        assert!(
            texts.contains(&"Sent 0 events and 1 counters.".into()),
            "{texts:?}"
        );
        assert!(texts.contains(&"Waiting: 0 events, 0 counters, 0 dropped".into()));
        assert_eq!(rx.recv().unwrap().1["counters"][0]["value"], 1);
    }

    #[test]
    fn bad_settings_are_shown_and_block_sending() {
        let data = with_a_press();
        let bad = Err(anyhow::anyhow!("format: unknown"));
        let mut panel = Panel::new(&data, bad, Route::Direct);
        panel.on_event(action::SEND, &json!({"kind": "click"}));
        let view = panel.view("telemetry").to_string();
        assert!(view.contains("Settings: format: unknown"), "{view}");
        assert!(!data.with(|state| Ok(state.is_empty())).unwrap());
    }
}
