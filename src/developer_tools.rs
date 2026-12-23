//! A record as the developer tools show it: every column as JSON, with what may
//! be secret masked and what is long cut short.
//!
//! The text is built here, not in the browser, which would round large numbers.

use std::collections::{BTreeSet, HashSet};

use sea_orm::ColumnType;
use serde_json::{Map, Value};

use crate::resource::developer::secret_name;

/// Stands for a value that isn't shown. It says nothing of its length.
const MASKED: &str = "[masked]";
/// The model leaves the column out of what it serializes.
const WITHHELD: &str = "[not sent by the model]";
/// Stands for JSON nested past what is looked into.
const TOO_DEEP: &str = "[nested too deeply]";
/// Bytes of a string shown before it is cut.
const LONGEST: usize = 2000;
/// Items of a list, or keys of an object, shown.
const MOST: usize = 100;
const DEEPEST: usize = 32;

/// What is masked of one table's records for one user. Paths are a column, or a
/// column and the keys leading into its JSON, joined by dots.
#[derive(Default)]
pub(crate) struct Masks {
    /// Masked whatever it is named.
    pub(crate) always: HashSet<String>,
    /// Shown although its name looks secret.
    pub(crate) shown: HashSet<String>,
}

impl Masks {
    /// Whether the value at `path`, named `name`, is masked.
    pub(crate) fn hides(&self, path: &str, name: &str) -> bool {
        self.always.contains(path) || (secret_name(name) && !self.shown.contains(path))
    }
}

/// `row` as indented JSON, its columns in the table's order, and the paths that
/// were masked. A null stays null: there is nothing to hide.
pub(crate) fn raw(
    columns: &[(String, ColumnType)],
    row: &Value,
    masks: &Masks,
) -> (String, Vec<String>) {
    let mut cleaner = Cleaner {
        masks,
        masked: BTreeSet::new(),
    };
    // A settings table keeps the name of a secret beside its value.
    let pair = row.as_object().is_some_and(names_a_secret);
    let id = columns.iter().filter(|(name, _)| name == "id");
    let others = columns.iter().filter(|(name, _)| name != "id");
    let lines: Vec<String> = id
        .chain(others)
        .map(|(name, kind)| {
            let value: Value = match row.get(name) {
                None => WITHHELD.into(),
                Some(Value::Null) => Value::Null,
                Some(_) if masks.hides(name, name) || (pair && name == "value") => {
                    cleaner.mask(name)
                }
                Some(value) if holds_bytes(kind) => bytes(value),
                Some(value) => cleaner.clean(value, name, 0),
            };
            let value = serde_json::to_string_pretty(&value).unwrap_or_default();
            format!(
                "  {}: {}",
                Value::from(name.as_str()),
                value.replace('\n', "\n  ")
            )
        })
        .collect();
    (
        format!("{{\n{}\n}}", lines.join(",\n")),
        cleaner.masked.into_iter().collect(),
    )
}

fn holds_bytes(kind: &ColumnType) -> bool {
    matches!(
        kind,
        ColumnType::Blob
            | ColumnType::Binary(_)
            | ColumnType::VarBinary(_)
            | ColumnType::Bit(_)
            | ColumnType::VarBit(_)
    )
}

fn bytes(value: &Value) -> Value {
    let length = match value {
        Value::Array(bytes) => bytes.len(),
        Value::String(text) => text.len(),
        _ => return "[binary data]".into(),
    };
    format!("[binary data, {length} bytes]").into()
}

fn names_a_secret(object: &Map<String, Value>) -> bool {
    ["key", "name"].iter().any(|at| {
        object
            .get(*at)
            .and_then(Value::as_str)
            .is_some_and(secret_name)
    })
}

struct Cleaner<'a> {
    masks: &'a Masks,
    masked: BTreeSet<String>,
}

impl Cleaner<'_> {
    fn mask(&mut self, path: &str) -> Value {
        self.masked.insert(path.to_string());
        MASKED.into()
    }

    fn clean(&mut self, value: &Value, path: &str, depth: usize) -> Value {
        match value {
            Value::String(text) => self.text(text, path, depth),
            Value::Array(_) | Value::Object(_) if depth >= DEEPEST => TOO_DEEP.into(),
            Value::Array(items) => {
                let mut shown: Vec<Value> = items
                    .iter()
                    .take(MOST)
                    .map(|item| self.clean(item, path, depth + 1))
                    .collect();
                if items.len() > MOST {
                    shown.push(format!("… [{} items in total]", items.len()).into());
                }
                shown.into()
            }
            Value::Object(object) => {
                let pair = names_a_secret(object);
                let mut shown = Map::new();
                for (key, member) in object.iter().take(MOST) {
                    let below = format!("{path}.{key}");
                    let hidden = !member.is_null()
                        && (self.masks.hides(&below, key) || (pair && key == "value"));
                    let member = if hidden {
                        self.mask(&below)
                    } else {
                        self.clean(member, &below, depth + 1)
                    };
                    shown.insert(key.clone(), member);
                }
                if object.len() > MOST {
                    let total = format!("[{} keys in total]", object.len());
                    shown.insert("…".to_string(), total.into());
                }
                shown.into()
            }
            other => other.clone(),
        }
    }

    /// A string: masked if it is shaped like a secret, looked into if it is
    /// JSON kept as text, and cut if long.
    fn text(&mut self, text: &str, path: &str, depth: usize) -> Value {
        if secret_value(text) {
            return self.mask(path);
        }
        if text.trim_start().starts_with(['{', '[']) {
            match serde_json::from_str::<Value>(text) {
                // What can't be looked into isn't shown.
                Ok(Value::Object(_) | Value::Array(_)) if depth >= DEEPEST => {
                    return TOO_DEEP.into();
                }
                Ok(inner @ (Value::Object(_) | Value::Array(_))) => {
                    // Anything masked or left out, and the original must not go.
                    let cleaned = self.clean(&inner, path, depth + 1);
                    if cleaned != inner {
                        return cut(&cleaned.to_string());
                    }
                }
                Err(error) if error.to_string().starts_with("recursion limit") => {
                    return TOO_DEEP.into();
                }
                _ => {}
            }
        }
        cut(text)
    }
}

fn cut(text: &str) -> Value {
    if text.len() <= LONGEST {
        return text.into();
    }
    let mut end = LONGEST;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}… [{} bytes in total]", &text[..end], text.len()).into()
}

/// Whether a value is shaped like a password hash, a private key, a signed
/// token or an address with a password in it, whatever its column is called.
fn secret_value(text: &str) -> bool {
    const HASHES: [&str; 14] = [
        "$argon2", "$2a$", "$2b$", "$2x$", "$2y$", "$pbkdf2", "$scrypt$", "$1$", "$5$", "$6$",
        "$7$", "$y$", "pbkdf2_", "{SSHA}",
    ];
    let start = text.trim_start();
    HASHES.iter().any(|prefix| start.starts_with(prefix))
        || start.starts_with("Bearer ")
        || (text.contains("-----BEGIN") && text.contains("PRIVATE KEY"))
        || signed_token(start.trim_end())
        || text.split_whitespace().any(address_with_password)
}

/// A JSON web token.
fn signed_token(text: &str) -> bool {
    let mut parts = 0;
    text.starts_with("eyJ")
        && text.split('.').all(|part| {
            parts += 1;
            part.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
        && parts == 3
}

fn address_with_password(word: &str) -> bool {
    word.split_once("://").is_some_and(|(_, rest)| {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        authority
            .rsplit_once('@')
            .is_some_and(|(user, _)| user.contains(':'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::sea_query::StringLen;
    use serde_json::json;

    fn text(name: &str) -> (String, ColumnType) {
        (name.to_string(), ColumnType::String(StringLen::None))
    }

    fn shown(columns: &[(String, ColumnType)], row: Value, masks: &Masks) -> Value {
        serde_json::from_str(&raw(columns, &row, masks).0).unwrap()
    }

    #[test]
    fn secrets_are_masked_by_name_shape_and_declaration() {
        let columns = [
            text("note"),
            text("password"),
            text("empty"),
            text("token"),
            text("plain"),
            ("id".to_string(), ColumnType::BigInteger),
        ];
        let masks = Masks {
            always: ["plain".to_string()].into(),
            shown: HashSet::new(),
        };
        let row = json!({
            "id": 1,
            "note": "$2b$12$abcdefghijklmnopqrstuv",
            "password": "hunter2",
            "empty": "",
            "token": null,
            "plain": "x",
        });
        let (json, masked) = raw(&columns, &row, &masks);
        assert!(json.starts_with("{\n  \"id\": 1,\n  \"note\""), "{json}");
        assert!(
            !json.contains("hunter2") && !json.contains("$2b$"),
            "{json}"
        );
        assert_eq!(masked, ["note", "password", "plain"]);
        let value: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["password"], MASKED);
        assert_eq!(value["token"], Value::Null);
        assert_eq!(value["empty"], "");
    }

    #[test]
    fn json_is_looked_into_also_when_kept_as_text() {
        let columns = [
            ("settings".to_string(), ColumnType::Json),
            text("options"),
            text("key"),
            text("value"),
        ];
        let masks = Masks {
            always: ["settings.account".to_string()].into(),
            shown: ["settings.token_count".to_string()].into(),
        };
        let row = json!({
            "settings": {
                "account": "A-1",
                "token_count": 3,
                "nested": [{ "apiKey": "K-1" }, { "name": "secret", "value": "V-1" }],
            },
            "options": "{\"client_secret\":\"S-1\"}",
            "key": "smtp_password",
            "value": "P-1",
        });
        let (json, masked) = raw(&columns, &row, &masks);
        for secret in ["A-1", "K-1", "V-1", "S-1", "P-1"] {
            assert!(!json.contains(secret), "{secret}: {json}");
        }
        assert_eq!(
            masked,
            [
                "options.client_secret",
                "settings.account",
                "settings.nested.apiKey",
                "settings.nested.value",
                "value",
            ]
        );
        assert_eq!(shown(&columns, row, &masks)["settings"]["token_count"], 3);
    }

    /// A text holding JSON goes out as it was only when all of it was looked at.
    #[test]
    fn json_text_past_what_is_looked_into_is_not_sent() {
        let columns = [text("items"), text("keys"), text("deep"), text("deeper")];
        let mut items = vec![json!(0); MOST];
        items.push(json!({ "password": "ITEM-SECRET" }));
        let mut keys: Map<String, Value> =
            (0..MOST).map(|i| (format!("a{i:03}"), 0.into())).collect();
        keys.insert("z_token".to_string(), "KEY-SECRET".into());
        let deep = |levels: usize| {
            format!(
                "{}{{\"password\":\"DEEP-SECRET\"}}{}",
                "[".repeat(levels),
                "]".repeat(levels)
            )
        };
        let row = json!({
            "items": Value::from(items).to_string(),
            "keys": Value::from(keys).to_string(),
            "deep": deep(DEEPEST + 5),
            "deeper": deep(200),
        });
        let (json, _) = raw(&columns, &row, &Masks::default());
        for secret in ["ITEM-SECRET", "KEY-SECRET", "DEEP-SECRET"] {
            assert!(!json.contains(secret), "{secret}: {json}");
        }
        assert_eq!(shown(&columns, row, &Masks::default())["deeper"], TOO_DEEP);
    }

    #[test]
    fn long_binary_missing_and_large_values() {
        let columns = [
            text("body"),
            ("file".to_string(), ColumnType::Blob),
            ("big".to_string(), ColumnType::BigUnsigned),
            text("gone"),
            ("list".to_string(), ColumnType::Json),
        ];
        let row = json!({
            "body": "é".repeat(1500),
            "file": [1, 2, 3],
            "big": u64::MAX,
            "list": (0..150).collect::<Vec<_>>(),
        });
        let (json, _) = raw(&columns, &row, &Masks::default());
        assert!(json.contains("18446744073709551615"), "{json}");
        let value: Value = serde_json::from_str(&json).unwrap();
        assert!(value["body"]
            .as_str()
            .unwrap()
            .ends_with("… [3000 bytes in total]"));
        assert_eq!(value["file"], "[binary data, 3 bytes]");
        assert_eq!(value["gone"], WITHHELD);
        assert_eq!(value["list"].as_array().unwrap().len(), MOST + 1);
        assert_eq!(value["list"][MOST], "… [150 items in total]");
    }

    #[test]
    fn shapes_that_are_secret() {
        for secret in [
            "$argon2id$v=19$m=1$a$b",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln",
            "-----BEGIN RSA PRIVATE KEY-----\nAAAA",
            "postgres://app:pw@db/shop",
            "Bearer abc",
        ] {
            assert!(secret_value(secret), "{secret}");
        }
        for plain in [
            "hello",
            "$5",
            "https://example.test/a@b",
            "eyJ.not a token",
            "a:b@c",
        ] {
            assert!(!secret_value(plain), "{plain}");
        }
    }
}
