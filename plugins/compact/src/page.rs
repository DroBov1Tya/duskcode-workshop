//! The page: its files are inside this program and are served to the web view under
//! `dusk://app/`, a protocol of its own. No listener, no port, no sign-in.

use std::borrow::Cow;

use include_dir::{Dir, include_dir};
use wry::http::{Request, Response, StatusCode, header};

static WEB: Dir = include_dir!("$CARGO_MANIFEST_DIR/web");
static LICENSES: Dir = include_dir!("$CARGO_MANIFEST_DIR/licenses");

pub const SCHEME: &str = "dusk";
pub const HOST: &str = "app";
/// The only document that may talk to this program.
pub const ROOT: &str = "dusk://app/";

/// Only what this program serves runs or loads; a frame shows a PDF held in memory or the
/// user's own development server on this machine. The system does not hold a web view to
/// the plugin's network rules, so this policy is what keeps the page to itself.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
    style-src-attr 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; \
    connect-src 'self'; base-uri 'none'; form-action 'none'; \
    frame-src blob: http://localhost:* https://localhost:*; frame-ancestors 'none'; \
    object-src 'none'";

pub fn serve(request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let uri = request.uri();
    let found = (uri.host() == Some(HOST))
        .then(|| file(uri.path()))
        .flatten();
    let (status, kind, body) = match found {
        Some((kind, body)) => (StatusCode::OK, kind, body),
        None => (
            StatusCode::NOT_FOUND,
            "text/plain; charset=utf-8",
            &b"not found"[..],
        ),
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, kind)
        .header(header::CONTENT_SECURITY_POLICY, POLICY)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::REFERRER_POLICY, "no-referrer")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Cow::Borrowed(body))
        .unwrap_or_default()
}

fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let found = match path.strip_prefix("licenses/") {
        Some(notice) => LICENSES.get_file(notice),
        None => WEB.get_file(path),
    }?;
    Some((content_type(path), found.contents()))
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => "text/plain; charset=utf-8",
    }
}

/// The script every document starts with; it gives only the top document at [`ROOT`] the
/// calls to this program, with a key no other frame knows.
pub fn bridge(key: &str) -> String {
    format!(
        "({})({},{},{});",
        include_str!("bridge.js"),
        serde_json::json!(key),
        serde_json::json!("darwin"),
        serde_json::json!(env!("CARGO_PKG_VERSION")),
    )
}

/// Script that hands `message` (JSON, so also script) to the page, if it is ours.
pub fn deliver(message: &str) -> String {
    format!(
        "if(location.protocol==='{SCHEME}:'&&location.host==='{HOST}'&&location.pathname==='/')\
         window.__duskDeliver?.({message})"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(uri: &str) -> Response<Cow<'static, [u8]>> {
        serve(&Request::builder().uri(uri).body(Vec::new()).unwrap())
    }

    #[test]
    fn serves_the_page_and_its_notices_with_the_policy_and_nothing_else() {
        let page = get("dusk://app/");
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(
            page.headers()[header::CONTENT_TYPE],
            "text/html; charset=utf-8"
        );
        assert_eq!(page.headers()[header::CONTENT_SECURITY_POLICY], POLICY);
        assert_eq!(
            get("dusk://app/app.js").headers()[header::CONTENT_TYPE],
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            get("dusk://app/licenses/interface-MIT.txt").status(),
            StatusCode::OK
        );
        for missing in [
            "dusk://app/../Cargo.toml",
            "dusk://app/api/ws",
            "dusk://other/",
        ] {
            assert_eq!(get(missing).status(), StatusCode::NOT_FOUND, "{missing}");
        }
    }
}
