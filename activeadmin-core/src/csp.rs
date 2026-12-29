//! A Content Security Policy for the panel's pages.

use std::collections::BTreeMap;

use base64::Engine;

/// Directives a policy may be given, so a typo is refused rather than ignored
/// by the browser.
const DIRECTIVES: &[&str] = &[
    "connect-src",
    "font-src",
    "frame-src",
    "img-src",
    "media-src",
    "script-src",
    "style-src",
    "worker-src",
];

/// What the panel's pages are allowed to load and run: its own files and
/// nothing else. Pass it to [`ActiveAdmin::csp`](crate::ActiveAdmin::csp).
///
/// ```ignore
/// ActiveAdmin::new("App").csp(Csp::strict().allow("img-src", "https://cdn.example.com"))
/// ```
///
/// There is no `unsafe-inline` and no `unsafe-eval`. Scripts and stylesheets
/// are the panel's own files and yours ([`ActiveAdmin::script`](crate::ActiveAdmin::script),
/// [`ActiveAdmin::style`](crate::ActiveAdmin::style)); the styles the editors add to
/// the page carry a nonce, new for every page.
#[derive(Clone, Debug, Default)]
pub struct Csp {
    extra: BTreeMap<String, Vec<String>>,
}

impl Csp {
    /// The strictest policy the panel runs under: files of its own origin,
    /// images also from `data:` and `blob:` (a picture chosen but not yet
    /// saved), no plugins, no framing, no `<base>`.
    #[must_use]
    pub fn strict() -> Self {
        Self::default()
    }

    /// Also allow `source` (such as `https://cdn.example.com`, or `data:`) in
    /// `directive` (`img-src`, `connect-src`, `font-src`, `frame-src`,
    /// `media-src`, `script-src`, `style-src` or `worker-src`), for what your
    /// app needs, such as uploads kept on another host. `unsafe-inline`,
    /// `unsafe-eval` and the like are refused by `ActiveAdmin::mount`.
    #[must_use]
    pub fn allow(mut self, directive: &str, source: &str) -> Self {
        self.extra
            .entry(directive.to_string())
            .or_default()
            .push(source.to_string());
        self
    }

    /// Why this policy can't be used, if it can't.
    pub fn wrong(&self) -> Option<String> {
        for (directive, sources) in &self.extra {
            if !DIRECTIVES.contains(&directive.as_str()) {
                return Some(format!(
                    "`{directive}` is not a directive to `allow` (one of {})",
                    DIRECTIVES.join(", ")
                ));
            }
            for source in sources {
                let lower = source.to_ascii_lowercase();
                let bare = lower.trim_matches('\'');
                if source.is_empty()
                    || source.contains(|c: char| c.is_whitespace() || c == ';' || c == ',')
                {
                    return Some(format!("`{source}` is not one source in `{directive}`"));
                }
                if bare.starts_with("unsafe-")
                    || bare.starts_with("nonce-")
                    || bare.starts_with("strict-dynamic")
                    || bare == "*"
                    || bare == "wasm-unsafe-eval"
                    || (matches!(directive.as_str(), "script-src" | "style-src") && any_host(bare))
                {
                    return Some(format!(
                        "`{source}` would loosen `{directive}`, which `Csp::strict` is for keeping tight"
                    ));
                }
            }
        }
        None
    }

    /// The `Content-Security-Policy` for one page, whose styles may carry `nonce`.
    pub fn header(&self, nonce: &str) -> String {
        self.header_for(nonce, "'none'")
    }

    /// The same policy, with `frame-ancestors` set for this page.
    pub fn header_for(&self, nonce: &str, ancestors: &str) -> String {
        // What the directive starts from, with what was `allow`ed added to it.
        let directive = |name: &str, base: &str| {
            let added = self.extra.get(name).map(|sources| sources.join(" "));
            match added {
                Some(added) if base == "'none'" => format!("{name} {added}"),
                Some(added) => format!("{name} {base} {added}"),
                None => format!("{name} {base}"),
            }
        };
        [
            "default-src 'none'".to_string(),
            directive("script-src", "'self'"),
            directive("style-src", &format!("'self' 'nonce-{nonce}'")),
            directive("img-src", "'self' data: blob:"),
            directive("font-src", "'self'"),
            directive("connect-src", "'self'"),
            directive("frame-src", "'none'"),
            directive("media-src", "'self'"),
            directive("worker-src", "'self'"),
            "object-src 'none'".to_string(),
            "base-uri 'none'".to_string(),
            "form-action 'self'".to_string(),
            format!("frame-ancestors {ancestors}"),
        ]
        .join("; ")
    }
}

/// Whether a source names no host of its own: a bare scheme such as `data:` or
/// `https:`, or any host, as `https://*` does.
fn any_host(source: &str) -> bool {
    let rest = source.split_once("://").map_or(source, |(_, rest)| rest);
    let host = rest.split(['/', ':']).next().unwrap_or(rest);
    source.ends_with(':') || host == "*"
}

/// A value nobody can guess, for one page.
pub fn nonce() -> String {
    base64::engine::general_purpose::STANDARD_NO_PAD.encode(uuid::Uuid::new_v4().as_bytes())
}
