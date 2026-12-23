//! REST API transport shared by the record commands and the MCP server.

use std::{
    collections::HashMap, env, ffi::OsString, future::Future, net::IpAddr, num::NonZeroU64,
    time::Duration,
};

use reqwest::{
    header::{self, HeaderMap, HeaderValue},
    redirect::Policy,
    Client, Method, StatusCode, Url,
};
use serde::Deserialize;
use serde_json::value::RawValue;

const ENGLISH: &str = include_str!("../locales/en.yml");
const VIETNAMESE: &str = include_str!("../locales/vi.yml");

#[derive(Deserialize)]
pub(crate) struct Catalog {
    record_cli: HashMap<String, String>,
    mcp: HashMap<String, String>,
}

impl Catalog {
    pub(crate) fn text(&self, key: &str) -> &str {
        &self.record_cli[key]
    }

    pub(crate) fn mcp(&self, key: &str) -> &str {
        &self.mcp[key]
    }
}

/// The environment's `ACTIVEADMIN_{name}`, or `STATION_{name}` as it was called
/// before, when the first is absent.
pub(crate) fn setting_os(name: &str) -> Option<OsString> {
    ["ACTIVEADMIN", "STATION"]
        .iter()
        .find_map(|prefix| env::var_os(format!("{prefix}_{name}")))
}

pub(crate) fn setting(name: &str) -> Result<String, env::VarError> {
    let value = setting_os(name).ok_or(env::VarError::NotPresent)?;
    value.into_string().map_err(env::VarError::NotUnicode)
}

pub(crate) fn messages() -> (String, Catalog) {
    let locale = setting("LOCALE").unwrap_or_else(|_| "en".into());
    let yaml = if locale.split(['-', '_']).next() == Some("vi") {
        VIETNAMESE
    } else {
        ENGLISH
    };
    let catalog = serde_yaml_ng::from_str(yaml).expect("built-in REST client catalog");
    (locale, catalog)
}

pub(crate) fn run(future: impl Future<Output = Result<(), String>>) -> Result<(), String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| messages().1.text("connection").to_string())?
        .block_on(future)
}

/// Whether `host`, as a URL words it, is this machine.
fn loopback(host: &str) -> bool {
    host == "localhost"
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// Path segments the panel keeps for itself, as `src/id.rs` lists them.
const RESERVED: &[&str] = &[
    "action",
    "actions",
    "bulk",
    "bulk-delete",
    "calendar",
    "date_hierarchy",
    "delete-impact",
    "derive",
    "export",
    "facets",
    "fields",
    "import",
    "new",
    "options",
    "reorder",
    "single",
    "steps",
    "summary",
    "tree",
    "uploads",
    "views",
];

/// A record id as one segment of a path: one that could be taken for something
/// else starts with `~`.
fn segment(id: &str) -> String {
    if id == "." || id == ".." || id.starts_with('~') || RESERVED.contains(&id) {
        format!("~{id}")
    } else {
        id.to_string()
    }
}

/// Whether `id` would lead elsewhere through a proxy that decodes `%2F`.
fn climbs(id: &str) -> bool {
    let mut parts = id.split(['/', '\\']);
    id.contains(['/', '\\']) && parts.any(|part| part == "." || part == "..")
}

#[derive(Default)]
pub(crate) struct Target<'a> {
    record: Option<(&'a str, Option<&'a str>)>,
    pub(crate) page: Option<NonZeroU64>,
    pub(crate) per_page: Option<NonZeroU64>,
}

impl<'a> Target<'a> {
    pub(crate) fn new(
        record: Option<(&'a str, Option<&'a str>)>,
        messages: &Catalog,
    ) -> Result<Self, String> {
        if let Some((name, id)) = record {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            {
                return Err(messages.text("resource").into());
            }
            // A number, a UUID or a string id, as the panel limits it.
            if id.is_some_and(|id| {
                id.is_empty() || id.len() > 254 || id.contains('\0') || climbs(id)
            }) {
                return Err(messages.text("id").into());
            }
        }
        Ok(Self {
            record,
            ..Self::default()
        })
    }

    fn url(&self, base: &Url) -> Url {
        let mut url = base.clone();
        {
            let mut path = url.path_segments_mut().expect("validated HTTP URL");
            path.pop_if_empty();
            match self.record {
                None => {
                    path.push("openapi.json");
                }
                Some((name, id)) => {
                    path.push("resources").push(name);
                    if let Some(id) = id {
                        // `push` percent-encodes it.
                        path.push(&segment(id));
                    }
                }
            }
        }
        if self.page.is_some() || self.per_page.is_some() {
            let mut query = url.query_pairs_mut();
            for (key, value) in [("page", self.page), ("per_page", self.per_page)] {
                if let Some(value) = value {
                    query.append_pair(key, &value.to_string());
                }
            }
        }
        url
    }
}

pub(crate) struct Api {
    base: Url,
    client: Client,
    pub(crate) messages: Catalog,
}

impl Api {
    pub(crate) fn from_env(locale: &str, messages: Catalog) -> Result<Self, String> {
        let invalid = || messages.text("url").to_string();
        let base = setting("URL").map_err(|_| invalid())?;
        let base = Url::parse(&base).map_err(|_| invalid())?;
        if !matches!(base.scheme(), "https" | "http")
            || base.host().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(invalid());
        }
        // The token goes with every request: unencrypted only on this machine.
        if base.scheme() == "http" && !base.host_str().is_some_and(loopback) {
            return Err(messages.text("insecure").into());
        }

        let token = setting("API_TOKEN").map_err(|_| messages.text("token"))?;
        if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(messages.text("token").into());
        }
        let mut token = HeaderValue::from_str(&format!("Bearer {token}"))
            .map_err(|_| messages.text("token"))?;
        token.set_sensitive(true);

        let locale = HeaderValue::from_str(locale).map_err(|_| messages.text("locale"))?;
        let mut headers = HeaderMap::new();
        headers.insert(header::AUTHORIZATION, token);
        headers.insert(header::ACCEPT, HeaderValue::from_static("application/json"));
        headers.insert("x-locale", locale);
        if let Some(proof) = setting_os("MFA_TOKEN") {
            let mut proof = proof
                .to_str()
                .and_then(|proof| HeaderValue::from_str(proof).ok())
                .ok_or_else(|| messages.text("mfa"))?;
            proof.set_sensitive(true);
            headers.insert("x-mfa-token", proof);
        }

        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(Policy::none())
            .default_headers(headers)
            .build()
            .map_err(|_| messages.text("connection"))?;
        Ok(Self {
            base,
            client,
            messages,
        })
    }

    pub(crate) async fn send(
        &self,
        method: Method,
        target: &Target<'_>,
        body: Option<Vec<u8>>,
    ) -> Result<Box<RawValue>, String> {
        let mut request = self.client.request(method, target.url(&self.base));
        if let Some(body) = body {
            request = request
                .header(header::CONTENT_TYPE, "application/json")
                .body(body);
        }
        let unavailable = || self.messages.text("connection").to_string();
        let response = request.send().await.map_err(|_| unavailable())?;
        let status = response.status();
        if status == StatusCode::NO_CONTENT {
            return Ok(serde_json::from_str("null").expect("valid JSON"));
        }
        let bytes = response.bytes().await.map_err(|_| unavailable())?;
        let body: Result<Box<RawValue>, _> = serde_json::from_slice(&bytes);
        if !status.is_success() {
            let mut error = format!(
                "{} (HTTP {})",
                self.messages.text("status"),
                status.as_u16()
            );
            if let Ok(body) = body {
                error.push('\n');
                error.push_str(body.get());
            }
            return Err(error);
        }
        body.map_err(|_| self.messages.text("response_json").into())
    }
}

#[cfg(test)]
mod plain_http {
    use super::{loopback, Url};

    #[test]
    fn is_only_for_this_machine() {
        let local = |url: &str| loopback(Url::parse(url).unwrap().host_str().unwrap());
        for url in [
            "http://localhost:5150/",
            "http://LOCALHOST/",
            "http://127.0.0.1/",
            "http://127.9.8.7/",
            "http://[::1]:5150/",
        ] {
            assert!(local(url), "{url}");
        }
        for url in [
            "http://example.com/",
            "http://localhost.example.com/",
            "http://127.0.0.1.example.com/",
            "http://192.168.1.2/",
            "http://0.0.0.0/",
            "http://[::2]/",
        ] {
            assert!(!local(url), "{url}");
        }
    }
}

#[cfg(test)]
mod record_addresses {
    use super::{climbs, Target, Url};

    #[test]
    fn an_id_stays_one_segment() {
        let base = Url::parse("http://localhost/admin/api/v1").unwrap();
        for (id, segment) in [
            ("42", "42"),
            ("a/b", "a%2Fb"),
            ("100%", "100%25"),
            ("new", "~new"),
            ("..", "~.."),
            ("~x", "~~x"),
        ] {
            assert!(!climbs(id), "{id}");
            let target = Target {
                record: Some(("products", Some(id))),
                ..Target::default()
            };
            assert_eq!(
                target.url(&base).path(),
                format!("/admin/api/v1/resources/products/{segment}")
            );
        }
        for id in ["../openapi.json", "a/../b", "a/..", "./a", "..\\a"] {
            assert!(climbs(id), "{id}");
        }
    }
}

#[cfg(test)]
mod locale_copies {
    /// `cli/locales` is a copy of the library's, because a published crate
    /// cannot read outside its own folder. This stops the two drifting apart.
    #[test]
    fn match_the_librarys_locales() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../locales");
        if !root.is_dir() {
            return; // built from the published package
        }
        for name in ["en.yml", "vi.yml"] {
            let library = std::fs::read_to_string(root.join(name)).unwrap();
            let copy = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("locales")
                    .join(name),
            )
            .unwrap();
            assert!(
                library == copy,
                "cli/locales/{name} differs from locales/{name}: copy it again"
            );
        }
    }
}
