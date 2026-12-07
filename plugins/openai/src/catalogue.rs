//! The models a ChatGPT plan may use, and how much of the plan is used: one GET of the
//! model catalogue answers both, the list in its body and the plan's usage windows in
//! its `x-codex-{primary,secondary}-{used-percent,window-minutes,reset-after-seconds,
//! reset-at}` headers.

use std::collections::BTreeMap;

use anyhow::{Result, anyhow, bail, ensure};
use reqwest::{
    StatusCode,
    blocking::Client,
    header::{ACCEPT, HeaderMap},
};
use serde::{Deserialize, Serialize};

use crate::{
    sign_in::{self, Credential, RESOURCE, limited, now, unsent},
    signed_out, unavailable,
};

const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
/// The longest usage window a plan has is about a month.
const MAX_PLAN_WINDOW: u64 = 31 * 24 * 60 * 60;
/// Longer than any number, duration or timestamp a server writes.
const MAX_VALUE_BYTES: usize = 40;

#[derive(Deserialize)]
struct Catalogue {
    /// The plan's list; `data` is how the same endpoint answers an API key.
    #[serde(default, alias = "data")]
    models: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(alias = "id")]
    slug: String,
    visibility: Option<String>,
    context_window: Option<u64>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Model {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
}

/// One window of the plan: the share used, the window's length and the wait until it is
/// empty again.
#[derive(Debug, PartialEq, Serialize)]
pub struct Window {
    pub name: String,
    pub minutes: Option<u64>,
    pub used_percent: f64,
    pub resets_in: Option<u64>,
}

/// What one look at the catalogue gave, and the record to keep when the tokens were
/// renewed on the way.
pub struct Looked {
    pub models: Vec<Model>,
    pub usage: Vec<Window>,
    pub renewed: Option<Credential>,
}

/// Asks for the catalogue, with tokens renewed first when they are about to end, and once
/// more when the server refused them.
pub fn look(http: &Client, mut credential: Credential) -> Result<Looked> {
    let mut renewed = false;
    if credential.stale() {
        credential = sign_in::refresh(http, &credential)?;
        renewed = true;
    }
    let response = loop {
        let response = http
            .get(format!("{RESOURCE}/models"))
            .bearer_auth(&credential.access_token)
            .header(ACCEPT, "application/json")
            .send()
            .map_err(unsent)?;
        if response.status() != StatusCode::UNAUTHORIZED {
            break response;
        }
        // The token was renewed once and refused again: there is no key to change here.
        if renewed {
            bail!(signed_out(
                "ChatGPT did not accept the sign-in; sign in again"
            ));
        }
        credential = sign_in::refresh(http, &credential)?;
        renewed = true;
    };
    let status = response.status();
    if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
        bail!(unavailable(format!(
            "OpenAI did not list the models ({status})"
        )));
    }
    ensure!(
        status.is_success(),
        "OpenAI refused to list the models ({status})"
    );
    let usage = windows(response.headers());
    let catalogue: Catalogue = serde_json::from_slice(&limited(response, MAX_BODY_BYTES)?)
        .map_err(|_| anyhow!("invalid provider model catalogue JSON"))?;
    Ok(Looked {
        models: models(catalogue)?,
        usage,
        renewed: renewed.then_some(credential),
    })
}

fn models(catalogue: Catalogue) -> Result<Vec<Model>> {
    let mut models = BTreeMap::new();
    for model in catalogue.models {
        // Only what the account's own picker lists.
        if model
            .visibility
            .as_deref()
            .is_some_and(|shown| shown != "list")
        {
            continue;
        }
        ensure!(
            !model.slug.trim().is_empty() && !model.slug.chars().any(char::is_control),
            "provider returned an empty or invalid model ID"
        );
        models.insert(model.slug, model.context_window);
    }
    Ok(models
        .into_iter()
        .map(|(id, context_window)| Model { id, context_window })
        .collect())
}

/// The plan's windows the headers state; one that cannot be read is left out.
fn windows(headers: &HeaderMap) -> Vec<Window> {
    ["primary", "secondary"]
        .into_iter()
        .filter_map(|which| plan_window(headers, which))
        .collect()
}

/// One of the plan's windows; the reset comes as seconds to wait or, from newer servers,
/// as a Unix time. Each part is checked: a share from 0 to 1000 percent, a window and a
/// wait of at most `MAX_PLAN_WINDOW`.
fn plan_window(headers: &HeaderMap, which: &str) -> Option<Window> {
    let value = |part: &str| value(headers, &format!("x-codex-{which}-{part}"));
    let used: f64 = value("used-percent")?.parse().ok()?;
    if !(0.0..=1000.0).contains(&used) {
        return None;
    }
    let minutes = value("window-minutes")
        .and_then(count)
        .filter(|minutes| (1..=MAX_PLAN_WINDOW / 60).contains(minutes));
    let wait = value("reset-after-seconds")
        .and_then(count)
        .or_else(|| {
            let at = value("reset-at").and_then(count)?;
            Some(at.saturating_sub(u64::try_from(now()).ok()?))
        })
        .filter(|wait| *wait <= MAX_PLAN_WINDOW);
    let name = match minutes {
        Some(300) => "5h",
        Some(1440) => "daily",
        Some(10_080) => "weekly",
        _ => which,
    };
    Some(Window {
        name: name.to_owned(),
        minutes,
        used_percent: used,
        resets_in: wait,
    })
}

/// A header as short plain text; anything else is not a usage window.
fn value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let text = headers.get(name)?.to_str().ok()?.trim();
    (!text.is_empty() && text.len() <= MAX_VALUE_BYTES).then_some(text)
}

fn count(text: &str) -> Option<u64> {
    let digits = text.bytes().all(|byte| byte.is_ascii_digit());
    text.parse::<u64>().ok().filter(|_| digits)
}

#[cfg(test)]
mod tests {
    use reqwest::header::{HeaderName, HeaderValue};

    use super::*;

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(name, value)| {
                (
                    HeaderName::from_bytes(name.as_bytes()).unwrap(),
                    HeaderValue::from_str(value).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn reads_the_chatgpt_plan_headers() {
        let week = now() as u64 + 3 * 24 * 3600;
        let read = windows(&headers(&[
            ("x-codex-primary-used-percent", "5.0"),
            ("x-codex-primary-window-minutes", "300"),
            ("x-codex-primary-reset-after-seconds", "7800"),
            ("x-codex-secondary-used-percent", "100"),
            ("x-codex-secondary-window-minutes", "10080"),
            ("x-codex-secondary-reset-at", &week.to_string()),
        ]));
        let [short, long] = read.as_slice() else {
            panic!("two windows: {read:?}");
        };
        assert_eq!(
            short,
            &Window {
                name: "5h".into(),
                minutes: Some(300),
                used_percent: 5.0,
                resets_in: Some(7800),
            }
        );
        assert_eq!((long.name.as_str(), long.used_percent), ("weekly", 100.0));
        assert!(matches!(long.resets_in, Some(259_190..=259_200)));

        // A window that cannot be read is left out; one without a length goes by its name.
        for bad in ["", "-1", "nan", "inf", "1e9", "abc", "1001"] {
            assert_eq!(
                windows(&headers(&[("x-codex-primary-used-percent", bad)])),
                []
            );
        }
        let bare = windows(&headers(&[
            ("x-codex-secondary-used-percent", "12.5"),
            ("x-codex-secondary-window-minutes", "soon"),
        ]));
        assert_eq!(
            bare,
            [Window {
                name: "secondary".into(),
                minutes: None,
                used_percent: 12.5,
                resets_in: None,
            }]
        );
    }

    #[test]
    fn the_catalogue_keeps_what_the_picker_lists() {
        let catalogue: Catalogue = serde_json::from_str(
            r#"{"models":[{"slug":"gpt-5.5","visibility":"list","context_window":400000},
                {"slug":"hidden","visibility":"hide"},{"slug":"gpt-5.4"}]}"#,
        )
        .unwrap();
        assert_eq!(
            models(catalogue).unwrap(),
            [
                Model {
                    id: "gpt-5.4".into(),
                    context_window: None
                },
                Model {
                    id: "gpt-5.5".into(),
                    context_window: Some(400_000)
                },
            ]
        );
        let keyed: Catalogue = serde_json::from_str(r#"{"data":[{"id":"gpt-4.1"}]}"#).unwrap();
        assert_eq!(models(keyed).unwrap()[0].id, "gpt-4.1");
    }
}
