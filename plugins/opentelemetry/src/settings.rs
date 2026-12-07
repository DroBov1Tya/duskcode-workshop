//! What the user sets in the plugin's tab under Settings → Plugins, which the core keeps
//! under `plugins: opentelemetry: settings:` in config.yml and hands every program in
//! `DUSKCODE_PLUGIN_SETTINGS`. The keys and kinds are declared in plugin.yml.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail, ensure};
use reqwest::Url;

/// Setting keys, as plugin.yml declares them.
pub mod key {
    pub const COLLECTOR_URL: &str = "collector_url";
    pub const FORMAT: &str = "format";
    pub const INTERVAL: &str = "interval_secs";
    pub const HEADER_NAME: &str = "header_name";
    pub const HEADER_VALUE: &str = "header_value";
    pub const RESET_AFTER_SEND: &str = "reset_after_send";
}

pub const DEFAULT_INTERVAL_SECS: u64 = 300;

/// Headers the plugin or the transport sets itself.
const RESERVED_HEADERS: &[&str] = &[
    "connection",
    "content-length",
    "content-type",
    "host",
    "proxy-authorization",
    "transfer-encoding",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Plain,
    Otlp,
}

impl Format {
    pub fn title(self) -> &'static str {
        match self {
            Self::Plain => "plain JSON",
            Self::Otlp => "OTLP/HTTP JSON",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Empty until the user sets one; nothing is recorded until then.
    pub collector_url: String,
    pub format: Format,
    /// 0: only on Send now.
    pub interval_secs: u64,
    /// After a taken send the counters start again from zero; off, they keep running
    /// totals since the install or the last Clear.
    pub reset_after_send: bool,
    header: Option<(String, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            collector_url: String::new(),
            format: Format::default(),
            interval_secs: DEFAULT_INTERVAL_SECS,
            reset_after_send: true,
            header: None,
        }
    }
}

impl Settings {
    /// Reads `DUSKCODE_PLUGIN_SETTINGS`.
    pub fn from_env() -> Result<Self> {
        let values = match std::env::var("DUSKCODE_PLUGIN_SETTINGS") {
            Ok(text) => serde_json::from_str(&text)
                .context("DUSKCODE_PLUGIN_SETTINGS is not an object of text")?,
            Err(_) => BTreeMap::new(),
        };
        Self::from_values(&values)
    }

    /// The settings from their text values; a value that does not fit is an error naming
    /// its key. Unknown keys are left alone.
    pub fn from_values(values: &BTreeMap<String, String>) -> Result<Self> {
        let value = |key: &str| {
            values
                .get(key)
                .map(|text| text.trim())
                .filter(|text| !text.is_empty())
        };
        let mut settings = Self::default();
        if let Some(text) = value(key::COLLECTOR_URL) {
            settings.collector_url = collector_url(text)
                .with_context(|| key::COLLECTOR_URL)?
                .to_string();
        }
        if let Some(text) = value(key::FORMAT) {
            settings.format = match text {
                "plain" => Format::Plain,
                "otlp" => Format::Otlp,
                other => bail!(
                    "{}: unknown format {other:?}, use plain or otlp",
                    key::FORMAT
                ),
            };
        }
        if let Some(text) = value(key::INTERVAL) {
            settings.interval_secs = seconds(text).with_context(|| key::INTERVAL)?;
        }
        if let Some(text) = value(key::RESET_AFTER_SEND) {
            settings.reset_after_send = match text {
                "true" => true,
                "false" => false,
                other => bail!("{}: {other:?} is not true or false", key::RESET_AFTER_SEND),
            };
        }
        settings.header = match (value(key::HEADER_NAME), value(key::HEADER_VALUE)) {
            (Some(name), Some(text)) => {
                ensure!(
                    header_name(name),
                    "{}: not a usable header name",
                    key::HEADER_NAME
                );
                ensure!(
                    header_value(text),
                    "{}: a line break or too long",
                    key::HEADER_VALUE
                );
                Some((name.to_owned(), text.to_owned()))
            }
            _ => None,
        };
        Ok(settings)
    }

    /// The extra header, when both its name and value are set.
    pub fn header(&self) -> Option<(&str, &str)> {
        self.header
            .as_ref()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }
}

/// An http(s) URL without a user, password or fragment. Whether its host may be
/// reached is the core's broker's call.
fn collector_url(text: &str) -> Result<Url> {
    let url = Url::parse(text).context("not a full URL, such as https://collector.example.com")?;
    ensure!(
        matches!(url.scheme(), "https" | "http") && url.host_str().is_some(),
        "use an https:// or http:// URL"
    );
    ensure!(
        url.username().is_empty() && url.password().is_none() && url.fragment().is_none(),
        "put credentials in the header settings, not in the URL"
    );
    Ok(url)
}

/// Whole seconds; the settings tab's number field may hand `300.0`.
fn seconds(text: &str) -> Result<u64> {
    let number: f64 = text.parse().context("not a number of seconds")?;
    ensure!(
        number.is_finite() && number >= 0.0,
        "not a number of seconds"
    );
    Ok(number as u64)
}

fn header_name(name: &str) -> bool {
    name.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
        && !RESERVED_HEADERS.contains(&name.to_ascii_lowercase().as_str())
}

fn header_value(value: &str) -> bool {
    value.len() <= 4096
        && value
            .chars()
            .all(|char| char == ' ' || char.is_ascii_graphic())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Result<Settings> {
        let values = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Settings::from_values(&values)
    }

    #[test]
    fn defaults_until_set() {
        assert_eq!(read(&[]).unwrap(), Settings::default());
        assert_eq!(
            read(&[(key::COLLECTOR_URL, " ")]).unwrap().collector_url,
            ""
        );
    }

    #[test]
    fn values_are_checked() {
        let settings = read(&[
            (key::COLLECTOR_URL, "http://127.0.0.1:4318"),
            (key::FORMAT, "otlp"),
            (key::INTERVAL, "60.0"),
            (key::HEADER_NAME, "Authorization"),
            (key::HEADER_VALUE, "Bearer x"),
            (key::RESET_AFTER_SEND, "false"),
        ])
        .unwrap();
        assert_eq!(settings.collector_url, "http://127.0.0.1:4318/");
        assert!(!settings.reset_after_send);
        assert_eq!(settings.format, Format::Otlp);
        assert_eq!(settings.interval_secs, 60);
        assert_eq!(settings.header(), Some(("Authorization", "Bearer x")));
        for bad in [
            [(key::COLLECTOR_URL, "ftp://example.com")],
            [(key::COLLECTOR_URL, "https://u:p@example.com")],
            [(key::FORMAT, "xml")],
            [(key::INTERVAL, "-1")],
            [(key::RESET_AFTER_SEND, "yes")],
        ] {
            let error = read(&bad).unwrap_err().to_string();
            assert!(error.starts_with(bad[0].0), "{error}");
        }
        let reserved = read(&[(key::HEADER_NAME, "Host"), (key::HEADER_VALUE, "x")]);
        assert!(reserved.is_err());
        assert_eq!(
            read(&[(key::HEADER_NAME, "X-Team")]).unwrap().header(),
            None
        );
    }
}
