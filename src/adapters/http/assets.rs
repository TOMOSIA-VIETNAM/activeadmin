//! The built interface (`cd frontend && npm run build`), embedded in the binary,
//! and the app's own scripts and stylesheet.

use std::hash::{DefaultHasher, Hasher};

use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use include_dir::{include_dir, Dir};

use super::{error::Error, AppState};
use crate::csp;

static UI: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/frontend/dist");

const JAVASCRIPT: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";

/// Keep it, but ask each time whether it has changed.
const ASK_FIRST: &str = "no-cache";

/// `response` for a file whose address stays the same when it changes, as
/// every one of the interface's does: sent only if the browser hasn't got this
/// version.
fn unless_known(request: &HeaderMap, body: Vec<u8>, mut response: Response) -> Response {
    let mut hasher = DefaultHasher::new();
    hasher.write(&body);
    // Weak, as it holds however the body is compressed on the way.
    let tag = format!("\"{:016x}\"", hasher.finish());
    let known = request
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|seen| seen.trim().trim_start_matches("W/") == tag);
    if known {
        *response.status_mut() = StatusCode::NOT_MODIFIED;
    } else {
        *response.body_mut() = body.into();
    }
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, ASK_FIRST.parse().expect("a header"));
    let tag = format!("W/{tag}").parse().expect("a header");
    headers.insert(header::ETAG, tag);
    response
}

/// What the app's scripts call to register their components and pages.
const REGISTRY: &str = "window.activeadmin = {
  fields: Object.create(null),
  field(name, component) { this.fields[name] = component; },
  pages: {},
  page(key, page) { this.pages[key] = page; },
  slots: Object.create(null),
  slot(key, slot) { this.slots[key] = slot; },
  views: Object.create(null),
  view(key, view) { this.views[key] = view; },
  cards: Object.create(null),
  card(key, component) { this.cards[key] = component; },
};
// The name it had before.
window.station = window.activeadmin;
";

/// The app's scripts, each in its own scope.
pub(super) async fn custom(State(state): State<AppState>, request: HeaderMap) -> Response {
    let active_admin = &state.active_admin;
    let registered = active_admin
        .plugins
        .fields
        .iter()
        .map(|renderer| renderer.script("field"))
        .chain(
            active_admin
                .plugins
                .views
                .iter()
                .map(|renderer| renderer.script("view")),
        );
    let scripts: String = registered
        .chain(active_admin.scripts.iter().cloned())
        .map(|script| format!(";(() => {{\n{script}\n}})();\n"))
        .collect();
    let response = [(header::CONTENT_TYPE, JAVASCRIPT)].into_response();
    unless_known(
        &request,
        format!("{REGISTRY}{scripts}").into_bytes(),
        response,
    )
}

/// A stylesheet supplied by the app, shared by every panel page.
pub(super) async fn style(
    State(state): State<AppState>,
    request: HeaderMap,
) -> Result<Response, Error> {
    let mut css = String::new();
    for style in &state.active_admin.plugins.styles {
        css.push_str(style);
        css.push('\n');
    }
    css.push_str(state.active_admin.style.as_deref().unwrap_or_default());
    css.push_str(&state.active_admin.appearance.css());
    if css.is_empty() {
        return Err(Error::NotFound);
    }
    let headers = [
        (header::CONTENT_TYPE, CSS),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    Ok(unless_known(
        &request,
        css.into_bytes(),
        headers.into_response(),
    ))
}

pub(super) async fn ui(
    State(state): State<AppState>,
    uri: Uri,
    request: HeaderMap,
) -> Result<Response, Error> {
    let base = state.active_admin.base();
    let path = uri
        .path()
        .strip_prefix(base)
        .ok_or(Error::NotFound)?
        .trim_start_matches('/');
    // What the API doesn't answer isn't a page.
    if path == "api" || path.starts_with("api/") {
        return Err(Error::NotFound);
    }
    // Any address but a file's is a page of the panel.
    let path = if path.starts_with("static/") {
        path
    } else {
        "index.html"
    };
    let file = UI.get_file(path).ok_or(Error::NotFound)?;
    let content_type = match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => JAVASCRIPT,
        Some("css") => CSS,
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    };
    let mut body = file.contents().to_vec();
    // For this page only, which the styles the editors add to it carry.
    let nonce = (path == "index.html" && state.active_admin.csp.is_some()).then(csp::nonce);
    let embedded = path == "index.html" && state.active_admin.is_embed_path(uri.path());
    if path == "index.html" {
        let appearance = &state.active_admin.appearance;
        let embed = state
            .active_admin
            .embed_route
            .as_deref()
            .map(|route| format!(" data-activeadmin-embed=\"{route}\""))
            .unwrap_or_default();
        // Rsbuild emits relative entry URLs and infers the lazy chunk prefix
        // from the entry script. Make entry URLs absolute for deep links.
        let mut page = String::from_utf8_lossy(&body)
            .replace("src=\"static/", &format!("src=\"{base}/static/"))
            .replace("href=\"static/", &format!("href=\"{base}/static/"))
            .replacen(
                "<html>",
                &format!(
                    "<html {} data-activeadmin-path=\"{base}\"{embed}>",
                    appearance.attributes()
                ),
                1,
            );
        if let Some(favicon) = &appearance.favicon {
            let favicon = favicon.replace('&', "&amp;");
            page = page.replacen(
                "</head>",
                &format!("<link rel=\"icon\" href=\"{favicon}\"></head>"),
                1,
            );
        }
        if let Some(nonce) = &nonce {
            // Where the editors look for it.
            page = page.replacen(
                "<head>",
                &format!("<head><meta name=\"csp-nonce\" content=\"{nonce}\">"),
                1,
            );
        }
        if !state.active_admin.scripts.is_empty() || state.active_admin.plugins.has_renderers() {
            // Deferred scripts run in order, so this one goes before the panel's.
            page = page.replacen(
                "<head>",
                &format!("<head><script defer src=\"{base}/custom.js\"></script>"),
                1,
            );
        }
        if state.active_admin.style.is_some()
            || !state.active_admin.plugins.styles.is_empty()
            || appearance.has_palette()
        {
            page = page.replacen(
                "</head>",
                &format!("<link rel=\"stylesheet\" href=\"{base}/custom.css\"></head>"),
                1,
            );
        }
        body = page.into_bytes();
    }
    let mut response = [
        (header::CONTENT_TYPE, content_type),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ]
    .into_response();
    if !embedded {
        // No other page may frame the panel and trick someone into clicking.
        response
            .headers_mut()
            .insert(header::X_FRAME_OPTIONS, "DENY".parse().expect("a header"));
    }
    if let (Some(policy), Some(nonce)) = (&state.active_admin.csp, &nonce) {
        let policy = if embedded {
            policy.header_for(nonce, &state.active_admin.embed_ancestors_value())
        } else {
            policy.header(nonce)
        }
        .parse()
        .expect("a header");
        response
            .headers_mut()
            .insert(header::CONTENT_SECURITY_POLICY, policy);
    } else if embedded {
        let policy = format!(
            "frame-ancestors {}",
            state.active_admin.embed_ancestors_value()
        )
        .parse()
        .expect("a header");
        response
            .headers_mut()
            .insert(header::CONTENT_SECURITY_POLICY, policy);
    }
    Ok(unless_known(&request, body, response))
}
