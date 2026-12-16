//! The app's own say in how a value is read in, and how it's shown.

use std::{fmt, sync::Arc};

use serde_json::{Map, Value};

use crate::resource::{Field, Kind, Resource};

/// Where a record's values are read, as [`Field::format_on`] takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The list, and the `has_many` lists.
    Index,
    /// A record's own page.
    Show,
    /// The CSV download.
    Export,
}

const VIEWS: usize = 3;

type Parse = dyn Fn(&Value) -> Option<Value> + Send + Sync;
type Format = dyn Fn(&Value, &Value) -> String + Send + Sync;

/// Cleans up what was sent for a field.
#[derive(Clone)]
pub(crate) struct Parser(Arc<Parse>);

impl fmt::Debug for Parser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Parser")
    }
}

/// How a field reads on each [`View`].
#[derive(Clone, Default)]
pub(crate) struct Formats([Option<Arc<Format>>; VIEWS]);

impl fmt::Debug for Formats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Formats")
    }
}

impl Field {
    /// Tidy what's sent for this field before it's checked and saved. Return
    /// `None` to take the value as it came.
    ///
    /// A form sends back what's stored, so `parse` sees its own results again:
    /// it must leave them as they are. Trimming does; multiplying doesn't.
    ///
    /// ```ignore
    /// Field::email("email").parse(|v| v.as_str().map(|s| s.trim().to_lowercase().into()))
    /// ```
    #[must_use]
    pub fn parse(
        mut self,
        parse: impl Fn(&Value) -> Option<Value> + Send + Sync + 'static,
    ) -> Self {
        self.parser = Some(Parser(Arc::new(parse)));
        self
    }

    /// Show the value in your own words in lists, on a record's page and in
    /// the CSV. The function gets the value and the record as stored. Forms
    /// keep the value itself, and it isn't called for a blank one.
    ///
    /// ```ignore
    /// Field::number("price").format(|price, _| format!("{price} ₫"))
    /// ```
    #[must_use]
    pub fn format(
        mut self,
        format: impl Fn(&Value, &Value) -> String + Send + Sync + 'static,
    ) -> Self {
        let format: Arc<Format> = Arc::new(format);
        self.formats = Formats(std::array::from_fn(|_| Some(format.clone())));
        self
    }

    /// [`format`](Field::format), in one place only.
    #[must_use]
    pub fn format_on(
        mut self,
        view: View,
        format: impl Fn(&Value, &Value) -> String + Send + Sync + 'static,
    ) -> Self {
        self.formats.0[view as usize] = Some(Arc::new(format));
        self
    }

    /// What `sent` is taken to say.
    pub(crate) fn parsed(&self, sent: &Value) -> Option<Value> {
        (self.parser.as_ref()?.0)(sent)
    }

    /// What's wrong with where `parse` or `format` were put, if anything.
    pub(crate) fn bad_format(&self) -> Option<&'static str> {
        let formats = self.formats.0.iter().any(Option::is_some);
        if self.parser.is_some() {
            if !self.writable() {
                return Some("it can't be edited, so there's nothing to parse");
            }
            if matches!(self.kind, Kind::File | Kind::Files | Kind::ManyToMany) {
                return Some("`parse` can't change a file or a set of links");
            }
        }
        if formats {
            if matches!(
                self.kind,
                Kind::Password
                    | Kind::Preview
                    | Kind::File
                    | Kind::Files
                    | Kind::RichText
                    | Kind::BelongsTo
                    | Kind::ManyToMany
            ) {
                return Some("`format` can't stand in for this kind of field");
            }
            if self.component.is_some() {
                return Some("its component shows it, so `format` would never be seen");
            }
        }
        None
    }

    pub(crate) fn has_format(&self) -> bool {
        self.parser.is_some() || self.formats.0.iter().any(Option::is_some)
    }
}

impl Resource {
    /// Add to `shown`, what's sent of `record`, how its values read on `view`.
    pub(crate) fn add_formatted(&self, view: View, record: &Value, shown: &mut Map<String, Value>) {
        let formatted: Map<String, Value> = self
            .fields
            .iter()
            .filter_map(|field| {
                let format = field.formats.0[view as usize].as_ref()?;
                let value = shown.get(&field.key)?;
                let blank = value.is_null() || value == "";
                (!blank).then(|| {
                    let text = format(value, record);
                    let text = if field.as_html {
                        match view {
                            View::Export => {
                                super::rich_text::plain_text(&super::rich_text::clean(&text))
                            }
                            _ => super::rich_text::clean(&text),
                        }
                    } else {
                        text
                    };
                    (field.key.clone(), text.into())
                })
            })
            .collect();
        if !formatted.is_empty() {
            shown.insert("_formatted".to_string(), formatted.into());
        }
    }
}
