//! The page: its files are inside this program and are served to the web view under
//! `dusk://app/`, a protocol of its own. No listener, no port, no sign-in.

use std::borrow::Cow;

use wry::http::{Request, Response, StatusCode, header};

use crate::Interface;

pub const SCHEME: &str = "dusk";
pub const HOST: &str = "app";
/// The only document that may talk to this program.
pub const ROOT: &str = "dusk://app/";

/// The styles every interface's page shares, beside the components that use them.
const BASE: &[u8] = include_bytes!("../../interface-ui/web/base.css");
/// The one line that starts the page's module; the policy allows no script written into
/// the document itself.
const START: &[u8] =
    b"import init from \"./page.js\";\ninit({ module_or_path: \"/page_bg.wasm\" });\n";

/// Only what this program serves loads or runs, and nothing is framed. The system does
/// not hold a web view to the plugin's network rules, so this policy is what keeps the
/// page to itself. Pictures of a chat are shown from memory (`blob:`).
const POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; \
    style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self' blob:; \
    connect-src 'self'; base-uri 'none'; form-action 'none'; frame-src 'none'; \
    frame-ancestors 'none'; object-src 'none'";

/// The document, with the key its messages to this program carry.
fn document(interface: &Interface, key: &str) -> Vec<u8> {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"color-scheme\" content=\"light dark\">\n\
         <meta name=\"interface-key\" content=\"{key}\">\n\
         <meta name=\"interface-version\" content=\"{}\">\n\
         <title>{}</title>\n<link rel=\"stylesheet\" href=\"/base.css\">\n\
         <link rel=\"stylesheet\" href=\"/style.css\">\n\
         <script type=\"module\" src=\"/start.js\"></script>\n</head>\n<body></body>\n</html>\n",
        interface.version, interface.title
    )
    .into_bytes()
}

pub fn serve(
    interface: &'static Interface,
    key: &str,
    request: &Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let uri = request.uri();
    let path = if uri.host() == Some(HOST) {
        uri.path()
    } else {
        ""
    };
    let found: Option<(&str, Cow<'static, [u8]>)> = match path {
        "/" => Some(("text/html; charset=utf-8", document(interface, key).into())),
        "/base.css" => Some(("text/css; charset=utf-8", BASE.into())),
        "/style.css" => Some(("text/css; charset=utf-8", interface.style.into())),
        "/start.js" => Some(("text/javascript; charset=utf-8", START.into())),
        "/page.js" => Some(("text/javascript; charset=utf-8", interface.bindings.into())),
        "/page_bg.wasm" => Some(("application/wasm", interface.program.into())),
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
         window.__duskDeliver?.({text})"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST: Interface = Interface {
        name: "test",
        title: "Test",
        version: "0.0.0",
        style: b"",
        bindings: b"",
        program: b"",
    };

    fn get(uri: &str) -> Response<Cow<'static, [u8]>> {
        serve(
            &TEST,
            "k",
            &Request::builder().uri(uri).body(Vec::new()).unwrap(),
        )
    }

    #[test]
    fn serves_the_page_with_the_policy_and_nothing_else() {
        let page = get("dusk://app/");
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()[header::CONTENT_SECURITY_POLICY], POLICY);
        assert_eq!(
            get("dusk://app/page_bg.wasm").headers()[header::CONTENT_TYPE],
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
