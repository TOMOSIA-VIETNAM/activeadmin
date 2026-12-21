//! Scriptable client for the scoped REST API. The server owns record policies.

use std::{
    collections::HashMap,
    env, fs,
    io::{self, Read, Write},
    num::NonZeroU64,
    time::Duration,
};

use reqwest::{
    blocking::Client,
    header::{self, HeaderValue},
    redirect::Policy,
    Method, StatusCode, Url,
};
use serde::Deserialize;
use serde_json::value::RawValue;

const ENGLISH: &str = include_str!("../../locales/en.yml");
const VIETNAMESE: &str = include_str!("../../locales/vi.yml");

#[derive(Deserialize)]
struct Catalog {
    record_cli: HashMap<String, String>,
}

impl Catalog {
    fn for_locale(locale: &str) -> Self {
        let yaml = if locale.split(['-', '_']).next() == Some("vi") {
            VIETNAMESE
        } else {
            ENGLISH
        };
        serde_yaml_ng::from_str(yaml).expect("built-in record CLI catalog")
    }

    fn text(&self, key: &str) -> &str {
        &self.record_cli[key]
    }
}

struct Command<'a> {
    method: Method,
    record: Option<(&'a str, Option<&'a str>)>,
    input: Option<&'a str>,
    page: Option<NonZeroU64>,
    per_page: Option<NonZeroU64>,
}

impl<'a> Command<'a> {
    fn parse(args: &[&'a str], messages: &Catalog) -> Result<Self, String> {
        let usage = || messages.text("usage").to_string();
        let (method, record, input) = match args {
            ["openapi"] => (Method::GET, None, None),
            ["list", name, ..] => (Method::GET, Some((*name, None)), None),
            ["show", name, id] => (Method::GET, Some((*name, Some(*id))), None),
            ["create", name, "--input", input] => (Method::POST, Some((*name, None)), Some(*input)),
            ["update", name, id, "--input", input] => {
                (Method::PATCH, Some((*name, Some(*id))), Some(*input))
            }
            ["delete", name, id] => (Method::DELETE, Some((*name, Some(*id))), None),
            _ => return Err(usage()),
        };
        if let Some((name, id)) = record {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            {
                return Err(messages.text("resource").into());
            }
            if matches!(id, Some("" | "." | "..")) {
                return Err(messages.text("id").into());
            }
        }
        let mut command = Self {
            method,
            record,
            input,
            page: None,
            per_page: None,
        };
        if let ["list", _, options @ ..] = args {
            for option in options.chunks(2) {
                let [flag, value] = option else {
                    return Err(usage());
                };
                let slot = match *flag {
                    "--page" => &mut command.page,
                    "--per-page" => &mut command.per_page,
                    _ => return Err(usage()),
                };
                if slot.is_some() {
                    return Err(usage());
                }
                *slot = Some(value.parse().map_err(|_| messages.text("pagination"))?);
            }
        }
        Ok(command)
    }

    fn url(&self, base: &str, messages: &Catalog) -> Result<Url, String> {
        let invalid = || messages.text("url").to_string();
        let mut url = Url::parse(base).map_err(|_| invalid())?;
        if !matches!(url.scheme(), "https" | "http")
            || url.host().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(invalid());
        }
        {
            let mut path = url.path_segments_mut().map_err(|_| invalid())?;
            path.pop_if_empty();
            match self.record {
                None => {
                    path.push("openapi.json");
                }
                Some((name, id)) => {
                    path.push("resources").push(name);
                    if let Some(id) = id {
                        path.push(id);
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
        Ok(url)
    }
}

fn json(bytes: &[u8]) -> Option<&RawValue> {
    serde_json::from_slice(bytes).ok()
}

fn input(path: &str, messages: &Catalog) -> Result<Vec<u8>, String> {
    let bytes = if path == "-" {
        let mut bytes = Vec::new();
        io::stdin().lock().read_to_end(&mut bytes).map(|_| bytes)
    } else {
        fs::read(path)
    }
    .map_err(|_| messages.text("input_read"))?;
    if !json(&bytes).is_some_and(|json| json.get().starts_with('{')) {
        return Err(messages.text("input_json").into());
    }
    Ok(bytes)
}

pub(crate) fn run(args: &[&str]) -> Result<(), String> {
    let locale = env::var("STATION_LOCALE").unwrap_or_else(|_| "en".into());
    let messages = Catalog::for_locale(&locale);
    if matches!(args, [] | ["-h" | "--help" | "help"]) {
        println!("{}", messages.text("usage"));
        return Ok(());
    }
    let command = Command::parse(args, &messages)?;
    let base = env::var("STATION_URL").map_err(|_| messages.text("url"))?;
    let url = command.url(&base, &messages)?;
    let token = env::var("STATION_API_TOKEN").map_err(|_| messages.text("token"))?;
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(messages.text("token").into());
    }
    let locale = HeaderValue::from_str(&locale).map_err(|_| messages.text("locale"))?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .redirect(Policy::none())
        .build()
        .map_err(|_| messages.text("connection"))?;
    let mut request = client
        .request(command.method, url)
        .header(header::ACCEPT, "application/json")
        .header("X-Locale", locale)
        .bearer_auth(token);
    if let Some(proof) = env::var_os("STATION_MFA_TOKEN") {
        let mut proof = proof
            .to_str()
            .and_then(|proof| HeaderValue::from_str(proof).ok())
            .ok_or_else(|| messages.text("mfa"))?;
        proof.set_sensitive(true);
        request = request.header("X-MFA-Token", proof);
    }
    if let Some(path) = command.input {
        request = request
            .header(header::CONTENT_TYPE, "application/json")
            .body(input(path, &messages)?);
    }
    let response = request.send().map_err(|_| messages.text("connection"))?;
    let status = response.status();
    if status == StatusCode::NO_CONTENT {
        return print_json("null", &messages);
    }
    let bytes = response.bytes().map_err(|_| messages.text("connection"))?;
    let body = json(&bytes);
    if !status.is_success() {
        let mut error = format!("{} (HTTP {})", messages.text("status"), status.as_u16());
        if let Some(body) = body {
            error.push('\n');
            error.push_str(body.get());
        }
        return Err(error);
    }
    let body = body.ok_or_else(|| messages.text("response_json"))?;
    print_json(body.get(), &messages)
}

fn print_json(body: &str, messages: &Catalog) -> Result<(), String> {
    writeln!(io::stdout().lock(), "{body}").map_err(|_| messages.text("output").into())
}
