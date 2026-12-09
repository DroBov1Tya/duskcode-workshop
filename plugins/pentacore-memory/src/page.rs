//! The page: its files are inside this program and are served to the web view under
//! `dusk://app/`, a protocol of its own. No listener, no port, no sign-in.

use std::borrow::Cow;

use wry::http::{Request, Response, StatusCode, header};

pub const SCHEME: &str = "dusk";
pub const HOST: &str = "app";
/// The only document that may talk to this program.
pub const ROOT: &str = "dusk://app/";

/// Project Graph's stylesheet is the look; `memory.css` adds what this page has of its own.
const STYLE: &[u8] = include_bytes!("../../project-graph/web/graph.css");
const OWN_STYLE: &[u8] = include_bytes!("../web/memory.css");
const START: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/page/start.js"));
const BINDINGS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/page/pentacore_memory_ui.js"));
const PROGRAM: &[u8] = include_bytes!(concat!(
    env!("OUT_DIR"),
    "/page/pentacore_memory_ui_bg.wasm"
));

/// Only what this program serves loads or runs, and nothing is framed. The system does
/// not hold a web view to the plugin's network rules, so this policy is what keeps the
/// page to itself. No picture is loaded.
const POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; \
    style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self'; \
    connect-src 'self'; base-uri 'none'; form-action 'none'; frame-src 'none'; \
    frame-ancestors 'none'; object-src 'none'";

/// The document, with the key its messages to this program carry.
fn document(key: &str) -> Vec<u8> {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"color-scheme\" content=\"light dark\">\n\
         <meta name=\"page-key\" content=\"{key}\">\n\
         <meta name=\"page-version\" content=\"{}\">\n\
         <title>PentaCore</title>\n<link rel=\"stylesheet\" href=\"/graph.css\">\n\
         <link rel=\"stylesheet\" href=\"/memory.css\">\n\
         <script type=\"module\" src=\"/start.js\"></script>\n</head>\n<body></body>\n</html>\n",
        env!("CARGO_PKG_VERSION")
    )
    .into_bytes()
}

pub fn serve(key: &str, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let uri = request.uri();
    let path = if uri.host() == Some(HOST) {
        uri.path()
    } else {
        ""
    };
    let found: Option<(&str, Cow<'static, [u8]>)> = match path {
        "/" => Some(("text/html; charset=utf-8", document(key).into())),
        "/graph.css" => Some(("text/css; charset=utf-8", STYLE.into())),
        "/memory.css" => Some(("text/css; charset=utf-8", OWN_STYLE.into())),
        "/start.js" => Some(("text/javascript; charset=utf-8", START.into())),
        "/pentacore_memory_ui.js" => Some(("text/javascript; charset=utf-8", BINDINGS.into())),
        "/pentacore_memory_ui_bg.wasm" => Some(("application/wasm", PROGRAM.into())),
        _ => None,
    };
    let (status, kind, body) = match found {
        Some((kind, body)) => (StatusCode::OK, kind, body),
        None => (
            StatusCode::NOT_FOUND,
            "text/plain; charset=utf-8",
            Cow::Borrowed(&b"not found"[..]),
        ),
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, kind)
        .header(header::CONTENT_SECURITY_POLICY, POLICY)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::REFERRER_POLICY, "no-referrer")
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .unwrap_or_default()
}

/// Hands `message`, a line of JSON, to the page as text, if the document is ours.
pub fn deliver(message: &str) -> String {
    // A JSON string is also a string of script.
    let text = serde_json::Value::from(message).to_string();
    format!(
        "if(location.protocol==='{SCHEME}:'&&location.host==='{HOST}'&&location.pathname==='/')\
         window.__pageDeliver?.({text})"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(uri: &str) -> Response<Cow<'static, [u8]>> {
        serve("k", &Request::builder().uri(uri).body(Vec::new()).unwrap())
    }

    #[test]
    fn serves_the_page_with_the_policy_and_nothing_else() {
        let page = get("dusk://app/");
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()[header::CONTENT_SECURITY_POLICY], POLICY);
        assert_eq!(
            get("dusk://app/pentacore_memory_ui_bg.wasm").headers()[header::CONTENT_TYPE],
            "application/wasm"
        );
        for missing in [
            "dusk://app/../Cargo.toml",
            "dusk://other/",
            "dusk://app/x.js",
        ] {
            assert_eq!(get(missing).status(), StatusCode::NOT_FOUND, "{missing}");
        }
    }
}
