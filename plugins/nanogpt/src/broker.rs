//! Requests through the core's broker, in absolute form (`POST https://host/path`), the
//! one way the broker puts a key into a request: a TLS tunnel (`CONNECT`) would carry the
//! placeholder as it is. The broker speaks TLS to NanoGPT and answers with the whole
//! response, its length given, then closes.

use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};

/// The broker gives up on the origin after 60 seconds; a call has 45 in all.
const TIMEOUT: Duration = Duration::from_secs(30);
/// An account's answers are a few hundred bytes.
const MAX_ANSWER: u64 = 256 * 1024;

pub struct Broker {
    /// `127.0.0.1:<port>`.
    address: String,
    token: String,
}

/// An answer: its status and body.
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Broker {
    /// The broker the core gave this program, from `DUSKCODE_PLUGIN_PROXY` and its token.
    pub fn from_env() -> Result<Self> {
        let proxy = std::env::var("DUSKCODE_PLUGIN_PROXY")
            .context("no broker: the plugin may not connect")?;
        let token = std::env::var("DUSKCODE_PLUGIN_PROXY_TOKEN").context("no broker token")?;
        Self::at(&proxy, token)
    }

    pub fn at(proxy: &str, token: String) -> Result<Self> {
        let address = proxy
            .strip_prefix("http://")
            .context("the broker is not an http address")?
            .trim_end_matches('/')
            .to_owned();
        Ok(Self { address, token })
    }

    /// Sends `method url` with `headers` and no body, and reads the answer.
    pub fn send(&self, method: &str, url: &str, headers: &[(&str, &str)]) -> Result<Answer> {
        let host = host_of(url)?;
        let mut head = format!(
            "{method} {url} HTTP/1.1\r\nHost: {host}\r\nProxy-Authorization: Basic {}\r\n\
             Accept: application/json\r\nContent-Length: 0\r\nConnection: close\r\n",
            STANDARD.encode(format!("dusk:{}", self.token))
        );
        for (name, value) in headers {
            ensure!(
                !name.contains(['\r', '\n', ':']) && !value.contains(['\r', '\n']),
                "a header is not one line"
            );
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        let mut stream = TcpStream::connect(&self.address)
            .map_err(|_| crate::unavailable("cannot reach the core's broker"))?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        stream.write_all(head.as_bytes())?;
        let mut raw = Vec::new();
        (&mut stream)
            .take(MAX_ANSWER + 1)
            .read_to_end(&mut raw)
            .map_err(|_| crate::unavailable("NanoGPT did not answer in time"))?;
        ensure!(
            raw.len() as u64 <= MAX_ANSWER,
            "NanoGPT's answer is too large"
        );
        parse(&raw)
    }
}

/// `nano-gpt.com` of `https://nano-gpt.com/api/...`.
fn host_of(url: &str) -> Result<&str> {
    let rest = url
        .strip_prefix("https://")
        .context("NanoGPT is reached over https")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    ensure!(
        !host.is_empty() && !host.contains('@'),
        "the address has no plain host"
    );
    Ok(host)
}

fn parse(raw: &[u8]) -> Result<Answer> {
    let end = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .context("the broker's answer has no head")?;
    let head = std::str::from_utf8(&raw[..end]).context("the answer's head is not text")?;
    let status_line = head.lines().next().unwrap_or_default();
    let status: u16 = status_line
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .context("the answer has no status")?;
    let mut body = raw[end + 4..].to_vec();
    let length = head.lines().skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse::<usize>().ok())?
    });
    if let Some(length) = length {
        if body.len() < length {
            bail!(crate::unavailable("NanoGPT's answer broke off"));
        }
        body.truncate(length);
    }
    Ok(Answer { status, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_read_by_its_length() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}extra";
        let answer = parse(raw).unwrap();
        assert_eq!((answer.status, answer.body.as_slice()), (200, &b"{}"[..]));
        assert!(parse(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\n{}").is_err());
        assert!(parse(b"garbage").is_err());
    }

    #[test]
    fn only_a_plain_https_host_is_asked() {
        assert_eq!(
            host_of("https://nano-gpt.com/api/check-balance").unwrap(),
            "nano-gpt.com"
        );
        assert!(host_of("http://nano-gpt.com/api").is_err());
        assert!(host_of("https://user@evil.example/").is_err());
    }
}
