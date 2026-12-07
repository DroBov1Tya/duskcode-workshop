//! Records Dusk Code's usage from its hooks and sends it, in batches, to a URL the
//! user sets: plain JSON or OTLP/HTTP JSON.
//!
//! - `opentelemetry hook`: the telemetry hook: records a batch of usage events from
//!   stdin, and sends when the interval has passed.
//! - `opentelemetry panel`: the status page under Settings → Plugins.
//! - `opentelemetry send [--direct]`: sends now; `--direct` skips the core's broker,
//!   for trying a receiver from a terminal.
//! - `opentelemetry clear`: throws away everything waiting to be sent.

mod delivery;
mod events;
mod format;
mod panel;
mod send;
mod settings;
mod store;

use std::io;

use anyhow::{Result, bail};
use serde_json::Value;

use crate::{
    events::Recorded,
    send::{Route, Trigger},
    settings::Settings,
    store::{Data, State, now_ms},
};

/// The usage event whose `version` is Dusk Code's.
const APP_START: &str = "app.start";

fn main() -> Result<()> {
    let data = Data::from_env()?;
    let settings = Settings::from_env();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["hook"] => hook(&data, &settings?),
        ["panel"] => {
            let mut panel = panel::Panel::new(&data, settings, Route::Broker);
            panel::run(io::stdin().lock(), io::stdout().lock(), &mut panel)
        }
        ["send"] => send_now(&data, &settings?, Route::Broker),
        ["send", "--direct"] => send_now(&data, &settings?, Route::Direct),
        ["clear"] => data.with(|state| {
            state.clear(now_ms());
            Ok(())
        }),
        _ => bail!("usage: opentelemetry hook | panel | send [--direct] | clear"),
    }
}

/// Records the usage events of a telemetry hook call, then sends if the interval has
/// passed.
fn hook(data: &Data, settings: &Settings) -> Result<()> {
    let input: Value = serde_json::from_reader(io::stdin().lock())?;
    if settings.collector_url.is_empty() {
        return Ok(());
    }
    data.with(|state| {
        let now = now_ms();
        for recorded in events::from_hook(&input) {
            record(state, recorded, now);
        }
        Ok(())
    })?;
    // A failure is kept for the panel and retried later; it is not the hook's.
    let _ = send::deliver(data, settings, Route::Broker, Trigger::Scheduled);
    Ok(())
}

fn record(state: &mut State, recorded: Recorded, now: u64) {
    let Recorded {
        name,
        at_ms,
        event,
        counters,
    } = recorded;
    let at = at_ms.unwrap_or(now);
    // The core hands events over a few seconds late; the window covers them.
    state.window_start_ms = state.window_start_ms.min(at);
    if let Some(attributes) = event {
        if name == APP_START {
            state.app_version = attributes
                .get("version")
                .and_then(Value::as_str)
                .map(str::to_owned);
        }
        state.push_event(&name, attributes, at);
    }
    for (counter, labels, amount) in counters {
        state.add(&counter, labels, amount);
    }
}

fn send_now(data: &Data, settings: &Settings, route: Route) -> Result<()> {
    println!("{}", send::deliver(data, settings, route, Trigger::Manual)?);
    Ok(())
}
