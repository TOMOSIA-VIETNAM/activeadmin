//! What a resource says to the developer tools: which columns its fields read,
//! which are secret, and the line of code for a column none declares.

use std::collections::HashSet;

use sea_orm::{sea_query::StringLen, ColumnType};

use super::{Field, Kind, Resource};

impl Resource {
    /// Mask these columns on the developer tools' Raw tab, besides those the
    /// panel already takes for secret. A dot reaches inside a JSON column:
    /// `"settings.account_number"`.
    ///
    /// A column masked here is masked for every resource on the same table.
    ///
    /// ```ignore
    /// .mask_columns(&["national_id", "settings.account_number"])
    /// ```
    #[must_use]
    pub fn mask_columns(mut self, columns: &[&str]) -> Self {
        self.masked_columns
            .extend(columns.iter().map(ToString::to_string));
        self
    }

    /// Show these on the developer tools' Raw tab although their names look
    /// secret, such as `token_count`. It lifts the rule about names only:
    /// password and hidden fields, fields the user can't see, masked columns
    /// and values shaped like a password hash or a key stay masked. A dot
    /// reaches inside a JSON column.
    ///
    /// ```ignore
    /// .unmask_columns(&["token_count", "settings.password_min_length"])
    /// ```
    #[must_use]
    pub fn unmask_columns(mut self, columns: &[&str]) -> Self {
        self.unmasked_columns
            .extend(columns.iter().map(ToString::to_string));
        self
    }

    pub fn check_masks(&self) -> Result<(), String> {
        for (option, paths) in [
            ("mask_columns", &self.masked_columns),
            ("unmask_columns", &self.unmasked_columns),
        ] {
            let mut seen = HashSet::new();
            for path in paths {
                if !seen.insert(path) {
                    return Err(format!("`{option}` names `{path}` twice"));
                }
                let (column, inside) = match path.split_once('.') {
                    Some((column, inside)) => (column, Some(inside)),
                    None => (path.as_str(), None),
                };
                if column == "id" {
                    return Err(format!("`{option}`: `id` names the record and is shown"));
                }
                let Some(kind) = self.repo.column_type(column) else {
                    return Err(format!(
                        "`{option}` names `{column}`, which isn't a column of the table"
                    ));
                };
                if let Some(inside) = inside {
                    let holds_json = matches!(
                        kind,
                        ColumnType::Json
                            | ColumnType::JsonBinary
                            | ColumnType::Text
                            | ColumnType::Char(_)
                            | ColumnType::String(_)
                    );
                    if !holds_json || inside.split('.').any(str::is_empty) {
                        return Err(format!(
                            "`{option}`: `{path}` needs a JSON or text column and a key inside it"
                        ));
                    }
                }
            }
        }
        for path in &self.unmasked_columns {
            if self.masked_columns.contains(path) {
                return Err(format!("`{path}` is both masked and unmasked"));
            }
            if self
                .fields
                .iter()
                .any(|field| field.is_secret() && field.column_name() == path)
            {
                return Err(format!(
                    "`unmask_columns`: `{path}` is a password or hidden field, which stays masked"
                ));
            }
            let name = path.rsplit('.').next().unwrap_or_default();
            if !secret_name(name) {
                return Err(format!(
                    "`unmask_columns`: `{path}` isn't masked for its name, so there is nothing to show"
                ));
            }
        }
        Ok(())
    }
}

impl Field {
    /// Whether the column it writes is never to be shown.
    pub fn is_secret(&self) -> bool {
        matches!(self.kind, Kind::Password | Kind::Hidden)
    }

    /// The columns of the table this field shows. A field worked out from the
    /// record, or kept in another table, shows none.
    pub fn columns_read(&self) -> Vec<&str> {
        if self.compute.is_some()
            || self.virtual_input
            || self.link.is_some()
            || self.tally.is_some()
            || self.through.is_some()
            || matches!(self.kind, Kind::Heading | Kind::Preview | Kind::RecordLink)
        {
            return Vec::new();
        }
        if let Some((latitude, longitude)) = &self.coordinates_in {
            return vec![latitude, longitude];
        }
        let mut columns = vec![self.column_name()];
        if let Some(reference) = &self.reference {
            columns.push(reference.type_key());
        }
        if let Some(point) = &self.focal_point {
            columns.push(point);
        }
        columns
    }
}

/// Words that make a name secret wherever they appear in it.
const SECRET_PARTS: [&str; 24] = [
    "password",
    "passwd",
    "passphrase",
    "passcode",
    "secret",
    "token",
    "credential",
    "apikey",
    "privatekey",
    "accesskey",
    "signingkey",
    "encryptionkey",
    "masterkey",
    "authkey",
    "digest",
    "crypt",
    "ciphertext",
    "recoverycode",
    "backupcode",
    "verificationcode",
    "resetcode",
    "authorization",
    "cookie",
    "signature",
];

/// Short words that make a name secret when they are a word of it.
const SECRET_WORDS: [&str; 16] = [
    "pass", "pw", "pwd", "otp", "totp", "salt", "pin", "hash", "hashed", "jwt", "bearer",
    "session", "sessions", "cvv", "cvc", "ssn",
];

/// Whether a column or a JSON key of this name may hold a secret. It errs
/// towards yes: [`Resource::unmask_columns`] shows what it gets wrong.
pub fn secret_name(name: &str) -> bool {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            words.push(std::mem::take(&mut word));
            lower = false;
            continue;
        }
        // `apiKey` is two words, as `api_key` is.
        if c.is_uppercase() && lower {
            words.push(std::mem::take(&mut word));
        }
        lower = !c.is_uppercase();
        word.extend(c.to_lowercase());
    }
    words.push(word);
    let joined = words.concat();
    SECRET_PARTS.iter().any(|part| joined.contains(part))
        || words
            .iter()
            .any(|word| SECRET_WORDS.contains(&word.trim_end_matches(|c: char| c.is_ascii_digit())))
}

/// What to do about a column no field declares.
#[derive(Debug, PartialEq, Eq)]
pub enum Suggestion {
    Line(String),
    Secret,
    Unsupported,
}

/// The names `cargo activeadmin resource` leaves out.
const LEFT_OUT: [&str; 4] = ["password", "token", "secret", "api_key"];

/// The line `cargo activeadmin resource` would write for this column. It mirrors
/// `generate` in `activeadmin-cli/src/resource.rs`: keep the two in step.
///
/// `searchable` says whether a field is searchable already, and is set when the
/// line adds one. `target` is the resource an `_id` column points to and the
/// column that names its records.
pub fn suggested(
    name: &str,
    kind: &ColumnType,
    searchable: &mut bool,
    target: Option<(&str, &str)>,
) -> Suggestion {
    let to_record = target.is_some() && name.ends_with("_id");
    if !to_record && LEFT_OUT.iter().any(|secret| name.contains(secret)) {
        return Suggestion::Secret;
    }
    let integer = matches!(
        kind,
        ColumnType::TinyInteger
            | ColumnType::SmallInteger
            | ColumnType::Integer
            | ColumnType::BigInteger
            | ColumnType::TinyUnsigned
            | ColumnType::SmallUnsigned
            | ColumnType::Unsigned
            | ColumnType::BigUnsigned
    );
    let target = target.filter(|_| integer || matches!(kind, ColumnType::Uuid));
    let field = match kind {
        ColumnType::DateTime | ColumnType::Timestamp | ColumnType::TimestampWithTimeZone => {
            // Read-only unless made editable; when a row was made isn't typed.
            let editable = if name == "created_at" {
                ""
            } else {
                ".editable()"
            };
            format!("Field::datetime({name:?}).sortable(){editable}")
        }
        ColumnType::Text => format!("Field::textarea({name:?})"),
        ColumnType::Date => format!("Field::date({name:?}).sortable()"),
        ColumnType::Time => format!("Field::time({name:?}).sortable()"),
        ColumnType::Json | ColumnType::JsonBinary => format!("Field::json({name:?})"),
        ColumnType::Char(_) | ColumnType::String(_) if name == "email" => {
            *searchable = true;
            format!("Field::email({name:?}).searchable().sortable()")
        }
        ColumnType::Char(_) | ColumnType::String(_) => {
            let extra = if *searchable {
                ""
            } else {
                ".searchable().sortable()"
            };
            *searchable = true;
            format!("Field::text({name:?}){extra}")
        }
        ColumnType::Boolean => format!("Field::boolean({name:?}).filterable()"),
        _ => match target {
            Some((resource, display)) => {
                format!("Field::belongs_to({name:?}, {resource:?}, {display:?}).filterable()")
            }
            None if integer || matches!(kind, ColumnType::Float | ColumnType::Double) => {
                format!("Field::number({name:?}).sortable()")
            }
            None => return Suggestion::Unsupported,
        },
    };
    Suggestion::Line(format!(".field({field})"))
}

/// The type of a column, as a developer knows it.
pub fn type_name(kind: &ColumnType) -> String {
    let name = match kind {
        ColumnType::Char(_) => "char",
        ColumnType::String(StringLen::N(length)) => return format!("string({length})"),
        ColumnType::String(_) => "string",
        ColumnType::Text => "text",
        ColumnType::Blob => "blob",
        ColumnType::TinyInteger => "tiny integer",
        ColumnType::SmallInteger => "small integer",
        ColumnType::Integer => "integer",
        ColumnType::BigInteger => "big integer",
        ColumnType::TinyUnsigned => "tiny unsigned",
        ColumnType::SmallUnsigned => "small unsigned",
        ColumnType::Unsigned => "unsigned",
        ColumnType::BigUnsigned => "big unsigned",
        ColumnType::Float => "float",
        ColumnType::Double => "double",
        ColumnType::Decimal(_) => "decimal",
        ColumnType::DateTime => "datetime",
        ColumnType::Timestamp => "timestamp",
        ColumnType::TimestampWithTimeZone => "timestamp with time zone",
        ColumnType::Time => "time",
        ColumnType::Date => "date",
        ColumnType::Binary(_) | ColumnType::VarBinary(_) => "binary",
        ColumnType::Boolean => "boolean",
        ColumnType::Money(_) => "money",
        ColumnType::Json => "json",
        ColumnType::JsonBinary => "jsonb",
        ColumnType::Uuid => "uuid",
        ColumnType::Enum { .. } => "enum",
        ColumnType::Array(_) => "array",
        _ => "custom",
    };
    name.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_look_secret_are_told_from_those_that_do_not() {
        for name in [
            "password",
            "password_digest",
            "encrypted_password",
            "reset_token",
            "apiKey",
            "API-KEY",
            "client_secret",
            "otp",
            "otp_2",
            "pin",
            "password_salt",
            "content_hash",
            "recovery_codes",
            "privateKey",
            "session_id",
            "pwd",
            "user_pw",
            "crypted_value",
        ] {
            assert!(secret_name(name), "{name}");
        }
        for name in [
            "name",
            "email",
            "key",
            "sort_key",
            "hotplate",
            "spinner",
            "passenger",
            "salted",
            "author",
            "settings",
            "pid",
            "shipping",
        ] {
            assert!(!secret_name(name), "{name}");
        }
    }

    /// `activeadmin-cli/src/resource.rs` has the same list against what it writes.
    #[test]
    fn suggested_lines_are_those_the_generator_writes() {
        let text = ColumnType::String(StringLen::None);
        let mut searchable = false;
        for (name, kind, target, line) in [
            (
                "name",
                &text,
                None,
                "Field::text(\"name\").searchable().sortable()",
            ),
            ("sku", &text, None, "Field::text(\"sku\")"),
            (
                "email",
                &text,
                None,
                "Field::email(\"email\").searchable().sortable()",
            ),
            (
                "notes",
                &ColumnType::Text,
                None,
                "Field::textarea(\"notes\")",
            ),
            (
                "born_on",
                &ColumnType::Date,
                None,
                "Field::date(\"born_on\").sortable()",
            ),
            (
                "at",
                &ColumnType::Time,
                None,
                "Field::time(\"at\").sortable()",
            ),
            (
                "seen_at",
                &ColumnType::TimestampWithTimeZone,
                None,
                "Field::datetime(\"seen_at\").sortable().editable()",
            ),
            ("meta", &ColumnType::Json, None, "Field::json(\"meta\")"),
            (
                "active",
                &ColumnType::Boolean,
                None,
                "Field::boolean(\"active\").filterable()",
            ),
            (
                "stock",
                &ColumnType::Integer,
                None,
                "Field::number(\"stock\").sortable()",
            ),
            (
                "ratio",
                &ColumnType::Double,
                None,
                "Field::number(\"ratio\").sortable()",
            ),
            (
                "category_id",
                &ColumnType::BigInteger,
                Some(("categories", "name")),
                "Field::belongs_to(\"category_id\", \"categories\", \"name\").filterable()",
            ),
        ] {
            assert_eq!(
                suggested(name, kind, &mut searchable, target),
                Suggestion::Line(format!(".field({line})"))
            );
        }
        assert_eq!(
            suggested("api_key", &text, &mut searchable, None),
            Suggestion::Secret
        );
        assert_eq!(
            suggested("price", &ColumnType::Decimal(None), &mut searchable, None),
            Suggestion::Unsupported
        );
    }
}
