//! The account of a NanoGPT key: the balance and the subscription's usage windows.
//!
//! - balance: `POST /api/check-balance`, the key in `x-api-key`;
//!   https://docs.nano-gpt.com/api-reference/endpoint/check-balance
//! - usage: `GET /api/subscription/v1/usage`, the key as a bearer token;
//!   https://docs.nano-gpt.com/api-reference/endpoint/subscription-usage
//!
//! Both on the origin of the provider's base URL, where duskcode sends the key anyway.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde_json::{Map, Value, json};

use crate::broker::Broker;

/// A window's name is shown, so it is held to plain short words.
const MAX_NAME: usize = 40;

/// The `ok` of `account`: `balance` and `usage`.
pub fn read(broker: &Broker, base_url: &str, key: &str) -> Result<Value> {
    let origin = origin(base_url)?;
    let balance = ask(
        broker,
        "POST",
        &format!("{origin}/api/check-balance"),
        &[("x-api-key", key)],
        "the balance",
    )?;
    // A key without a subscription still has a balance: a usage that cannot be read
    // shows no windows rather than no account.
    let usage = ask(
        broker,
        "GET",
        &format!("{origin}/api/subscription/v1/usage"),
        &[("Authorization", &format!("Bearer {key}"))],
        "the usage",
    )
    .and_then(|usage| windows(&usage, now_ms()))
    .unwrap_or_default();
    Ok(json!({"balance": balance_of(&balance)?, "usage": usage}))
}

/// `https://host[:port]` of the provider's base URL.
fn origin(base_url: &str) -> Result<String> {
    let rest = base_url
        .strip_prefix("https://")
        .context("NanoGPT is reached over https")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    ensure!(
        !host.is_empty() && !host.contains('@'),
        "the provider's address has no plain host"
    );
    Ok(format!("https://{host}"))
}

fn ask(
    broker: &Broker,
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    what: &str,
) -> Result<Value> {
    let answer = broker.send(method, url, headers)?;
    match answer.status {
        200..=299 => {}
        401 | 403 => bail!("the key may not read {what}"),
        // The broker's own refusals and NanoGPT's outages.
        502..=504 => bail!(crate::unavailable(format!(
            "NanoGPT answered {}",
            answer.status
        ))),
        status => bail!("NanoGPT answered {status} for {what}"),
    }
    serde_json::from_slice(&answer.body).map_err(|_| anyhow!("{what} is not JSON"))
}

/// `usd_balance` is a string with eight decimals; cents are enough to show.
fn balance_of(value: &Value) -> Result<Value> {
    let unknown = || anyhow!("the answer has no balance in the expected place");
    let left = match &value["usd_balance"] {
        Value::String(text) => text.trim().parse::<f64>().map_err(|_| unknown())?,
        Value::Number(number) => number.as_f64().ok_or_else(unknown)?,
        _ => return Err(unknown()),
    };
    ensure!(left.is_finite(), unknown());
    Ok(json!({"left": format!("{left:.2}"), "currency": "USD"}))
}

/// The subscription's windows: each limit `limits.<name>` that is set has a counter
/// `<name>` with `used`, `percentUsed` (a fraction) and `resetAt` (Unix ms). The name
/// says the window and the unit: `dailyInputTokens`, `weeklyInputTokens`, `dailyImages`.
/// A counter marked `degraded` has no numbers and is left out rather than shown empty;
/// an inactive subscription has none.
fn windows(value: &Value, now_ms: u64) -> Result<Vec<Value>> {
    let state = value["state"].as_str();
    if value["active"] == Value::Bool(false) || state == Some("inactive") {
        return Ok(Vec::new());
    }
    let limits = value["limits"]
        .as_object()
        .context("the answer has no usage in the expected place")?;
    let Some(answer) = value.as_object() else {
        return Ok(Vec::new());
    };
    Ok(limits
        .iter()
        .filter_map(|(name, limit)| window(name, limit.as_u64()?, answer, now_ms))
        .collect())
}

fn window(name: &str, limit: u64, answer: &Map<String, Value>, now_ms: u64) -> Option<Value> {
    let counter = answer.get(name)?.as_object()?;
    if counter.get("degraded").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let used = counter.get("used").and_then(Value::as_f64);
    let used_percent = match counter.get("percentUsed").and_then(Value::as_f64) {
        Some(fraction) => fraction * 100.,
        None if limit > 0 => used? / limit as f64 * 100.,
        None => return None,
    };
    let (window, minutes, rest) = if let Some(rest) = name.strip_prefix("daily") {
        ("daily".to_owned(), Some(1_440), rest)
    } else if let Some(rest) = name.strip_prefix("weekly") {
        ("weekly".to_owned(), Some(10_080), rest)
    } else if let Some(rest) = name.strip_prefix("monthly") {
        ("monthly".to_owned(), None, rest)
    } else {
        (plain_name(name)?, None, "")
    };
    let unit = match rest {
        _ if rest.ends_with("Tokens") => Some("tokens"),
        _ if rest.ends_with("Images") => Some("images"),
        _ if rest.ends_with("Requests") => Some("requests"),
        _ => None,
    };
    let amount = unit.zip(used).map(
        |(unit, used)| json!({"used": used.max(0.).round() as u64, "limit": limit, "unit": unit}),
    );
    let resets_in = counter
        .get("resetAt")
        .and_then(Value::as_u64)
        .map(|ms| (ms / 1_000).saturating_sub(now_ms / 1_000));
    let mut shown = json!({"name": window, "minutes": minutes, "used_percent": used_percent,
        "resets_in": resets_in});
    if let Some(amount) = amount {
        shown["amount"] = amount;
    }
    Some(shown)
}

/// A name NanoGPT gave, as plain words: `searchRequests` is kept, anything with other
/// characters or too long is not shown.
fn plain_name(name: &str) -> Option<String> {
    (!name.is_empty()
        && name.len() <= MAX_NAME
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    .then(|| name.to_owned())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000;

    /// The example of https://docs.nano-gpt.com/api-reference/management-api, with the
    /// resets five and fifty hours ahead.
    fn example() -> Value {
        let in_hours = |hours: u64| NOW + hours * 3_600_000;
        json!({"active": true, "state": "active",
            "limits": {"dailyInputTokens": 1000000, "weeklyInputTokens": 6000000,
                "dailyImages": 10},
            "dailyInputTokens": {"used": 250000, "remaining": 750000, "percentUsed": 0.25,
                "resetAt": in_hours(5)},
            "weeklyInputTokens": {"used": 1500000, "remaining": 4500000, "percentUsed": 0.25,
                "resetAt": in_hours(50)},
            "dailyImages": {"used": 2, "remaining": 8, "percentUsed": 0.2,
                "resetAt": in_hours(5)},
            "period": {"currentPeriodEnd": "2026-10-05T00:00:00.000Z"}})
    }

    #[test]
    fn reads_the_balance_in_cents() {
        // https://docs.nano-gpt.com/api-reference/endpoint/check-balance
        let answer = json!({"usd_balance": "129.46956147", "nano_balance": "26.71801147",
            "nanoDepositAddress": "nano_1gx3"});
        assert_eq!(
            balance_of(&answer).unwrap(),
            json!({"left": "129.47", "currency": "USD"})
        );
        assert!(balance_of(&json!({"error": 400, "message": "no"})).is_err());
        assert!(balance_of(&json!({"usd_balance": "NaN"})).is_err());
    }

    #[test]
    fn reads_the_subscription_windows() {
        let windows = windows(&example(), NOW).unwrap();
        assert_eq!(windows.len(), 3, "{windows:?}");
        let find = |name: &str, unit: &str| {
            windows
                .iter()
                .find(|w| w["name"] == name && w["amount"]["unit"] == unit)
                .unwrap_or_else(|| panic!("{name} {unit} in {windows:?}"))
        };
        let day = find("daily", "tokens");
        assert_eq!(
            *day,
            json!({"name": "daily", "minutes": 1440, "used_percent": 25.0,
                "resets_in": 18000,
                "amount": {"used": 250000, "limit": 1000000, "unit": "tokens"}})
        );
        assert_eq!(find("weekly", "tokens")["minutes"], 10080);
        assert_eq!(find("daily", "images")["amount"]["limit"], 10);
    }

    #[test]
    fn leaves_out_what_it_cannot_count() {
        let mut answer = example();
        // Not configured, degraded counters, and an inactive subscription.
        answer["limits"]["dailyImages"] = Value::Null;
        answer["weeklyInputTokens"] =
            json!({"used": null, "remaining": null, "percentUsed": null, "degraded": true});
        let found = windows(&answer, NOW).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["name"], "daily");

        let over = json!({"limits": {"dailyInputTokens": 100},
            "dailyInputTokens": {"used": 130, "percentUsed": 1.3}});
        let found = windows(&over, NOW).unwrap();
        assert_eq!(found[0]["used_percent"], 130.0);
        assert_eq!(found[0]["resets_in"], Value::Null);

        let inactive = json!({"active": false, "state": "inactive", "limits": {}});
        assert!(windows(&inactive, NOW).unwrap().is_empty());
        assert!(windows(&json!({"error": "no"}), NOW).is_err());

        let odd = json!({"limits": {"<b>x</b>": 5}, "<b>x</b>": {"used": 1, "percentUsed": 0.2}});
        assert!(windows(&odd, NOW).unwrap().is_empty());
    }

    #[test]
    fn the_key_goes_only_to_the_providers_origin() {
        assert_eq!(
            origin("https://nano-gpt.com/api/v1").unwrap(),
            "https://nano-gpt.com"
        );
        assert_eq!(
            origin("https://api.nano-gpt.com/api/v1/").unwrap(),
            "https://api.nano-gpt.com"
        );
        assert!(origin("http://nano-gpt.com/api/v1").is_err());
        assert!(origin("https://user@evil.example/").is_err());
    }
}
