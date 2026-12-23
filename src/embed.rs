//! Chromeless pages of the panel, for an iframe in the host app.

use crate::kernel::error::{Error, Result};
use crate::ActiveAdmin;

/// Path segments the panel already uses, so an embed prefix can't take them.
/// Its own pages besides these start with `_`.
const TAKEN: &[&str] = &[
    "api",
    "static",
    "pictures",
    "status",
    "custom.css",
    "custom.js",
];

/// `/embed` or `embed`, stored without the leading slash.
pub(crate) fn normalize_route(path: &str) -> Result<String, String> {
    let route = path.strip_prefix('/').unwrap_or(path);
    if route.is_empty()
        || route.contains('/')
        || matches!(route, "." | "..")
        || !route
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte))
    {
        return Err(format!("`{path}` is not one path segment such as `/embed`"));
    }
    if TAKEN.contains(&route) || route.starts_with('_') {
        return Err(format!("`{path}` is already a path of the panel"));
    }
    Ok(route.to_string())
}

/// One `frame-ancestors` source: `'self'`, `'none'`, or an http(s) origin.
pub(crate) fn valid_ancestor(source: &str) -> bool {
    if matches!(source, "'self'" | "'none'") {
        return true;
    }
    if source.is_empty()
        || source.contains(|c: char| c.is_whitespace() || matches!(c, ';' | ',' | '*' | '\''))
    {
        return false;
    }
    let Some(rest) = source
        .strip_prefix("https://")
        .or_else(|| source.strip_prefix("http://"))
    else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    let (host, port) = rest
        .split_once(':')
        .map(|(host, port)| (host, Some(port)))
        .unwrap_or((rest, None));
    if host.is_empty()
        || host.starts_with('.')
        || host.ends_with('.')
        || !host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
    {
        return false;
    }
    port.is_none_or(|port| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Whether `uri_path` is the embed prefix or a page under it.
pub(crate) fn is_embed_path(base: &str, route: &str, uri_path: &str) -> bool {
    let Some(rest) = uri_path.strip_prefix(base) else {
        return false;
    };
    let rest = rest.trim_start_matches('/');
    rest == route
        || rest
            .strip_prefix(route)
            .is_some_and(|tail| tail.starts_with('/'))
}

impl ActiveAdmin {
    pub(crate) fn check_embed(&self) -> Result<()> {
        if self.embed_ancestors.is_some() && self.embed_route.is_none() {
            return Err(Error::Message(
                "activeadmin: `embed_ancestors` needs `embed_route`".into(),
            ));
        }
        let Some(path) = &self.embed_route else {
            return Ok(());
        };
        let route = crate::embed::normalize_route(path)
            .map_err(|error| Error::Message(format!("activeadmin: `embed_route`: {error}")))?;
        if self.resources.iter().any(|resource| resource.name == route) {
            return Err(Error::Message(format!(
                "activeadmin: `embed_route`: `{path}` is already a resource"
            )));
        }
        if let Some(ancestors) = &self.embed_ancestors {
            if ancestors.is_empty() {
                return Err(Error::Message(
                    "activeadmin: `embed_ancestors`: name at least one source".into(),
                ));
            }
            if ancestors.iter().any(|source| source == "'none'") && ancestors.len() > 1 {
                return Err(Error::Message(
                    "activeadmin: `embed_ancestors`: `'none'` stands alone".into(),
                ));
            }
            for source in ancestors {
                if !crate::embed::valid_ancestor(source) {
                    return Err(Error::Message(format!(
                        "activeadmin: `embed_ancestors`: `{source}` is not `'self'`, `'none'` or an origin"
                    )));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_is_one_safe_segment() {
        assert_eq!(normalize_route("/embed").unwrap(), "embed");
        assert_eq!(normalize_route("embed").unwrap(), "embed");
        assert!(normalize_route("").is_err());
        assert!(normalize_route("/").is_err());
        assert!(normalize_route("/embed/products").is_err());
        assert!(normalize_route("/api").is_err());
        assert!(normalize_route("/_roles").is_err());
        assert!(normalize_route("/_developer").is_err());
        assert!(normalize_route("/embed products").is_err());
    }

    #[test]
    fn ancestors_are_self_none_or_an_origin() {
        assert!(valid_ancestor("'self'"));
        assert!(valid_ancestor("'none'"));
        assert!(valid_ancestor("https://shop.example"));
        assert!(valid_ancestor("http://localhost:3000"));
        assert!(!valid_ancestor("*"));
        assert!(!valid_ancestor("https://shop.example;"));
        assert!(!valid_ancestor(
            "https://shop.example https://other.example"
        ));
        assert!(!valid_ancestor("shop.example"));
        assert!(!valid_ancestor(""));
    }

    #[test]
    fn only_the_prefix_and_its_pages_are_embedded() {
        assert!(is_embed_path("/admin", "embed", "/admin/embed"));
        assert!(is_embed_path("/admin", "embed", "/admin/embed/products"));
        assert!(!is_embed_path("/admin", "embed", "/admin/embedded"));
        assert!(!is_embed_path("/admin", "embed", "/admin/products"));
        assert!(is_embed_path("", "embed", "/embed/products"));
    }
}
