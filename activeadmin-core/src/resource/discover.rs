use std::collections::HashSet;

use sea_orm::ColumnType;

use crate::{Field, Resource};

/// Scope automatic field declarations to the columns this resource may expose.
#[derive(Clone, Debug, Default)]
pub struct Discover {
    only: Option<Vec<String>>,
    except: Vec<String>,
}

impl Discover {
    /// Discover supported columns from the resource's SeaORM entity.
    pub fn all() -> Self {
        Self::default()
    }

    /// Discover only these columns.
    #[must_use]
    pub fn only(mut self, columns: &[&str]) -> Self {
        self.only = Some(columns.iter().map(|column| (*column).into()).collect());
        self
    }

    /// Skip these columns.
    #[must_use]
    pub fn except(mut self, columns: &[&str]) -> Self {
        self.except = columns.iter().map(|column| (*column).into()).collect();
        self
    }
}

impl Resource {
    /// Add eligible fields at mount, after the resource's explicit fields.
    /// Explicit fields always win, independent of declaration order.
    #[must_use]
    pub fn discover(mut self, discovery: Discover) -> Self {
        self.discover = Some(discovery);
        self
    }

    pub fn apply_discovery(&mut self) -> Result<(), String> {
        let Some(discovery) = self.discover.take() else {
            return Ok(());
        };
        for (option, keys) in [
            ("only", discovery.only.as_deref().unwrap_or_default()),
            ("except", &discovery.except),
        ] {
            let mut seen = HashSet::new();
            for key in keys {
                if !seen.insert(key) || self.repo.column_type(key).is_none() {
                    return Err(format!(
                        "discover {option} needs unique entity columns: `{key}`"
                    ));
                }
            }
        }
        for (key, kind) in self.repo.columns() {
            if discovery
                .only
                .as_ref()
                .is_some_and(|only| !only.contains(&key))
                || discovery.except.contains(&key)
                || self.discovery_skips(&key)
            {
                continue;
            }
            let Some(mut field) = inferred(&key, kind) else {
                continue;
            };
            field.required = self.repo.nullable(&key) == Some(false)
                && !field.readonly
                && field.kind != crate::Kind::Boolean;
            field.discovered = true;
            self.fields.push(field);
        }
        Ok(())
    }

    fn discovery_skips(&self, key: &str) -> bool {
        let lower = key.to_ascii_lowercase();
        key.starts_with('_')
            || matches!(lower.as_str(), "id" | "updated_at" | "deleted_at")
            || [
                "password",
                "passwd",
                "token",
                "secret",
                "api_key",
                "apikey",
                "credential",
                "private_key",
                "recovery_codes",
            ]
            .iter()
            .any(|part| lower.contains(part))
            || super::developer::secret_name(key)
            || self
                .discriminator
                .as_ref()
                .is_some_and(|kind| kind.column == key)
            || self.lock.as_deref() == Some(key)
            || self.trash.as_deref() == Some(key)
            || self
                .drafts
                .as_ref()
                .is_some_and(|(state, published)| state == key || published == key)
            || self.fields.iter().any(|field| {
                field.key == key
                    || field.column_name() == key
                    || field
                        .reference
                        .as_ref()
                        .is_some_and(|reference| reference.type_key() == key)
                    || field
                        .coordinates_in
                        .as_ref()
                        .is_some_and(|(lat, lng)| lat == key || lng == key)
            })
    }
}

fn inferred(key: &str, column: ColumnType) -> Option<Field> {
    let field = match column {
        ColumnType::Char(_) | ColumnType::String(_) if key == "email" => Field::email(key),
        ColumnType::Char(_) | ColumnType::String(_) => Field::text(key),
        ColumnType::Text => Field::textarea(key),
        ColumnType::Boolean => Field::boolean(key),
        ColumnType::TinyInteger
        | ColumnType::SmallInteger
        | ColumnType::Integer
        | ColumnType::BigInteger
        | ColumnType::TinyUnsigned
        | ColumnType::SmallUnsigned
        | ColumnType::Unsigned
        | ColumnType::BigUnsigned
        | ColumnType::Float
        | ColumnType::Double => Field::number(key),
        ColumnType::Date => Field::date(key),
        ColumnType::Time => Field::time(key),
        ColumnType::DateTime | ColumnType::Timestamp | ColumnType::TimestampWithTimeZone => {
            let field = Field::datetime(key);
            if key == "created_at" {
                field.readonly()
            } else {
                field
            }
        }
        ColumnType::Json | ColumnType::JsonBinary => Field::json(key),
        _ => return None,
    };
    Some(field)
}
