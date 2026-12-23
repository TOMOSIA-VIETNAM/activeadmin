//! A resource's rows as an export.

use serde_json::Value;

use crate::display::Display;
use crate::i18n::Messages;
use crate::resource::{area, array, key_value, rich_text, Field, Kind, Resource};

/// A file format a list can be downloaded in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    /// Text a spreadsheet opens, with what the list shows in words.
    Csv,
    /// A list of objects with the stored values, for other programs.
    Json,
    /// A workbook of one sheet, with numbers as numbers.
    Xlsx,
}

impl ExportFormat {
    /// What it is called in an address: `?format=xlsx`.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
            Self::Xlsx => "xlsx",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        [Self::Csv, Self::Json, Self::Xlsx]
            .into_iter()
            .find(|format| format.key() == key)
    }

    pub(crate) fn extension(self) -> &'static str {
        self.key()
    }

    pub(crate) fn content_type(self) -> &'static str {
        match self {
            Self::Csv => "text/csv; charset=utf-8",
            Self::Json => "application/json",
            Self::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        }
    }
}

/// One cell of an export.
pub(crate) struct Cell {
    pub(crate) text: String,
    /// Whether it's words, not a number.
    pub(crate) is_text: bool,
}

/// What an export holds, as it is written in the formats made of rows of cells.
pub(crate) struct Table {
    pub(crate) head: Vec<String>,
    pub(crate) rows: Vec<Vec<Cell>>,
}

impl Resource {
    /// Let those who may read the list download it as CSV.
    #[must_use]
    pub fn exportable(mut self) -> Self {
        self.exportable = true;
        self
    }

    /// Let those who may read the list download it in these `formats`, the
    /// first being what a plain download is. Implies
    /// [`exportable`](Resource::exportable).
    ///
    /// ```ignore
    /// products::resource().export_formats(&[ExportFormat::Csv, ExportFormat::Xlsx])
    /// ```
    ///
    /// The person downloading chooses the columns, and can download only the
    /// rows they ticked. `Json` has the stored values (a `belongs_to` is its
    /// id), keyed by the field's key; `Csv` and `Xlsx` have the words the list
    /// shows. A list of more than 10,000 rows is refused.
    #[must_use]
    pub fn export_formats(mut self, formats: &[ExportFormat]) -> Self {
        self.exportable = true;
        self.export_formats = formats.to_vec();
        self
    }

    /// Let an export of more than 10,000 rows, which is otherwise refused, be
    /// made in the background, up to 200,000 rows. The user is told it is queued
    /// and sees its progress where the jobs of
    /// [`in_background`](crate::CustomAction::in_background) are; when it is
    /// ready, a **Download** button fetches the file, for an hour. The file
    /// is kept in the server's temporary folder, so it is not for a setup with
    /// several servers. Rows are limited by [`rows`](Resource::rows) as for any
    /// export. Implies [`exportable`](Resource::exportable).
    #[must_use]
    pub fn export_in_background(mut self) -> Self {
        self.exportable = true;
        self.export_background = true;
        self
    }

    /// What's wrong with the export's formats, if anything.
    pub(crate) fn bad_export(&self) -> Option<String> {
        let formats = &self.export_formats;
        if formats.is_empty() {
            return Some("`export_formats` needs at least one format".to_string());
        }
        let twice = formats
            .iter()
            .enumerate()
            .find(|(at, format)| formats[..*at].contains(format));
        twice.map(|(_, format)| format!("`export_formats` names `{}` twice", format.key()))
    }

    /// The fields an export holds, in order: those shown in the list or on a
    /// record's page, but never a password or a preview.
    pub(crate) fn exported(&self) -> impl Iterator<Item = &Field> {
        self.fields.iter().filter(|f| {
            (f.on_index || f.on_show)
                && !matches!(f.kind, Kind::Password | Kind::Preview | Kind::Heading)
        })
    }

    /// `rows` as a table in the order specified by the export's columns.
    pub(crate) fn table(
        &self,
        rows: &[Value],
        messages: &Messages,
        display: &Display,
        columns: &[String],
    ) -> Table {
        // A column for each language of a translatable field.
        let fields: Vec<(Option<Field>, Option<&str>)> = columns
            .iter()
            .flat_map(|key| {
                if key == "id" {
                    return vec![(None, None)];
                }
                let Some(found) = self.exported().find(|f| &f.key == key) else {
                    return Vec::new();
                };
                let field = messages.field(self, found);
                if found.translations.is_empty() {
                    return vec![(Some(field), None)];
                }
                found
                    .translations
                    .iter()
                    .map(|language| (Some(field.clone()), Some(language.as_str())))
                    .collect()
            })
            .collect();
        let head = fields
            .iter()
            .map(|(field, language)| match (field, language) {
                (None, _) => "ID".to_string(),
                (Some(f), None) => f.label.clone(),
                (Some(f), Some(language)) => format!("{} ({language})", f.label),
            })
            .collect();
        let rows = rows
            .iter()
            .map(|row| {
                fields
                    .iter()
                    .map(|(f, language)| {
                        let Some(f) = f else {
                            return Cell {
                                text: row["id"].to_string().trim_matches('"').to_string(),
                                is_text: !row["id"].is_number(),
                            };
                        };
                        // What the language holds.
                        if let Some(language) = language {
                            let text = row[&f.key][language].as_str().unwrap_or_default();
                            return Cell {
                                text: text.to_string(),
                                is_text: true,
                            };
                        }
                        let value = &row[&f.key];
                        // Who a hidden field points to isn't written.
                        let hidden = row["_hidden"]
                            .as_array()
                            .is_some_and(|keys| keys.iter().any(|key| key == &f.key));
                        if hidden && points(f.kind) {
                            return Cell {
                                text: String::new(),
                                is_text: true,
                            };
                        }
                        // The app's own words are text, whatever the value was.
                        if let Some(text) = row["_formatted"][&f.key].as_str() {
                            return Cell {
                                text: text.to_string(),
                                is_text: true,
                            };
                        }
                        let text = match value {
                            Value::Array(items) if f.is_list() => {
                                let written = Written {
                                    resource: self,
                                    row,
                                    hidden,
                                    messages,
                                    display,
                                };
                                written.items(f, &f.key, items)
                            }
                            _ => f.written_amount(value, row).unwrap_or_else(|| {
                                words(f, value, &row["_labels"][&f.key], messages, display)
                            }),
                        };
                        Cell {
                            text,
                            is_text: matches!(f.kind, Kind::Stars | Kind::RecordLink)
                                || !value.is_number(),
                        }
                    })
                    .collect()
            })
            .collect();
        Table { head, rows }
    }

    /// `rows` as CSV.
    pub(crate) fn csv(
        &self,
        rows: &[Value],
        messages: &Messages,
        display: &Display,
        columns: &[String],
        head: bool,
    ) -> String {
        let table = self.table(rows, messages, display, columns);
        let mut csv = String::new();
        if head {
            // The mark tells Excel the file is UTF-8.
            csv.push('\u{feff}');
            push_line(&mut csv, table.head.iter().map(|label| cell(label, true)));
        }
        for row in &table.rows {
            push_line(&mut csv, row.iter().map(|c| cell(&c.text, c.is_text)));
        }
        csv
    }

    /// `rows` as JSON objects, with the chosen columns' stored values.
    pub(crate) fn json(&self, rows: &[Value], columns: &[String]) -> String {
        let rows: Vec<Value> = rows
            .iter()
            .map(|row| {
                Value::Object(
                    columns
                        .iter()
                        .map(|key| (key.clone(), row[key].clone()))
                        .collect(),
                )
            })
            .collect();
        Value::Array(rows).to_string()
    }

    /// `rows` as a workbook of one sheet: a heading row, then a row for each.
    pub(crate) fn xlsx(
        &self,
        rows: &[Value],
        messages: &Messages,
        display: &Display,
        columns: &[String],
    ) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
        use rust_xlsxwriter::{Format, Workbook};
        let table = self.table(rows, messages, display, columns);
        let mut book = Workbook::new();
        let sheet = book.add_worksheet();
        let bold = Format::new().set_bold();
        for (column, label) in (0u16..).zip(&table.head) {
            sheet.write_string_with_format(0, column, label, &bold)?;
        }
        for (row, cells) in (1u32..).zip(&table.rows) {
            for (column, cell) in (0u16..).zip(cells) {
                // Written as text, so that text which looks like a formula isn't one.
                match cell.text.parse::<f64>() {
                    Ok(number) if !cell.is_text && number.is_finite() => {
                        sheet.write_number(row, column, number)?
                    }
                    _ => sheet.write_string(row, column, &cell.text)?,
                };
            }
        }
        book.save_to_buffer()
    }
}

/// A value as a person would read it.
fn words(
    field: &Field,
    value: &Value,
    label: &Value,
    messages: &Messages,
    display: &Display,
) -> String {
    let plain = |v: &Value| match v {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    match (field.kind, value) {
        (_, Value::Null) => String::new(),
        (Kind::BelongsTo | Kind::RecordLink | Kind::BelongsToAny, _) if !label.is_null() => {
            plain(label)
        }
        // Without labels, the ids themselves.
        (Kind::ManyToMany, Value::Array(ids)) => label
            .as_array()
            .unwrap_or(ids)
            .iter()
            .map(plain)
            .collect::<Vec<_>>()
            .join("; "),
        (Kind::Area, value) => area::words(value),
        (Kind::Array, value) => array::words(field, value),
        (Kind::Stars, _) => field.stars_text(value, messages),
        (Kind::Range, Value::Array(ends)) => ends.iter().map(plain).collect::<Vec<_>>().join(" – "),
        (Kind::Tags, Value::Array(tags)) => tags.iter().map(plain).collect::<Vec<_>>().join(", "),
        (Kind::BooleanGroup, Value::Object(keys)) => field
            .options
            .iter()
            .filter(|option| keys.get(&option.value) == Some(&Value::Bool(true)))
            .map(|option| option.label.as_str())
            .collect::<Vec<_>>()
            .join("; "),
        (Kind::MultiSelect | Kind::CheckboxList, Value::Array(chosen)) => chosen
            .iter()
            .map(|value| {
                let choice = field.options.iter().find(|o| value == o.value.as_str());
                choice.map_or_else(|| plain(value), |o| o.label.clone())
            })
            .collect::<Vec<_>>()
            .join("; "),
        (Kind::Select, _) if field.select_display_value => plain(value),
        (Kind::Text, Value::String(html)) if field.as_html => rich_text::plain_text(html),
        (Kind::Select | Kind::Status | Kind::Country, Value::String(key)) => field
            .options
            .iter()
            .find(|o| &o.value == key)
            .map_or_else(|| key.clone(), |o| o.label.clone()),
        (Kind::Boolean, Value::Bool(yes)) => messages.t(
            if *yes {
                "values.true_label"
            } else {
                "values.false_label"
            },
            &[],
        ),
        (Kind::Datetime, Value::String(at)) => display.moment(at).unwrap_or_else(|| at.clone()),
        (Kind::Date, Value::String(day)) => field
            .date_format
            .as_deref()
            .and_then(|format| Display::formatted_day(day, format))
            .or_else(|| display.day(day))
            .unwrap_or_else(|| day.clone()),
        (Kind::File | Kind::Files, _) => field
            .files_in(value)
            .iter()
            .map(|path| path.rsplit('/').next().unwrap_or_default())
            .collect::<Vec<_>>()
            .join("; "),
        (Kind::RichText, Value::String(html)) => rich_text::plain_text(html),
        (Kind::KeyValue, Value::Object(pairs)) => key_value::as_text(pairs),
        _ => plain(value),
    }
}

/// What writing the items of a record's lists takes. `row` is the record, for
/// the names of what items point to.
struct Written<'a> {
    resource: &'a Resource,
    row: &'a Value,
    hidden: bool,
    messages: &'a Messages,
    display: &'a Display,
}

impl Written<'_> {
    /// Items for a spreadsheet: `label: Docs, url: /docs; label: Blog`, each
    /// value as it would read on its own, a list inside in brackets. A block is
    /// headed by the name of its type: `Heading (text: Hi)`.
    fn items(&self, list: &Field, address: &str, items: &[Value]) -> String {
        let written = |item: &Value| {
            if list.kind != Kind::Blocks {
                return self.parts(list, address, item);
            }
            let Some(block) = list.block_of(item) else {
                let kind = item["type"].as_str().unwrap_or_default();
                return self
                    .messages
                    .t("values.unavailable_block", &[("type", kind)]);
            };
            let address = format!("{address}.{}", block.key);
            let label = self.messages.address_label(self.resource, &address, block);
            match self.parts(block, &address, &item["data"]) {
                parts if parts.is_empty() => label,
                parts => format!("{label} ({parts})"),
            }
        };
        items.iter().map(written).collect::<Vec<_>>().join("; ")
    }

    /// The fields of one item.
    fn parts(&self, of: &Field, address: &str, item: &Value) -> String {
        let fields = of.look.list.fields.iter();
        let parts = fields
            .filter(|part| !(self.hidden && points(part.kind)))
            .filter_map(|part| {
                let value = &item[&part.key];
                let address = format!("{address}.{}", part.key);
                let text = match value {
                    Value::Array(items) if part.is_list() => {
                        match self.items(part, &address, items) {
                            inner if inner.is_empty() => inner,
                            inner => format!("[{inner}]"),
                        }
                    }
                    _ => part.written_amount(value, item).unwrap_or_else(|| {
                        let label = value
                            .as_i64()
                            .map(|id| id.to_string())
                            .or_else(|| value.as_str().map(str::to_string))
                            .filter(|_| part.kind == Kind::BelongsTo)
                            .map_or(&Value::Null, |id| &self.row["_labels"][&address][id]);
                        words(part, value, label, self.messages, self.display)
                    }),
                };
                (!text.is_empty()).then(|| format!("{}: {text}", part.key))
            });
        parts.collect::<Vec<_>>().join(", ")
    }
}

/// Whether a value is the id of another record.
fn points(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::BelongsTo | Kind::BelongsToAny | Kind::RecordLink | Kind::ManyToMany
    )
}

/// Quote as CSV needs. A spreadsheet runs text starting like a formula, so
/// such text gets an apostrophe in front.
fn cell(text: &str, is_text: bool) -> String {
    let formula = is_text && text.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let text = if formula {
        format!("'{text}")
    } else {
        text.to_string()
    };
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

fn push_line(csv: &mut String, cells: impl Iterator<Item = String>) {
    csv.push_str(&cells.collect::<Vec<_>>().join(","));
    csv.push_str("\r\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_defuses_cells() {
        assert_eq!(cell("plain", true), "plain");
        assert_eq!(cell("a,b", true), "\"a,b\"");
        assert_eq!(cell("say \"hi\"", true), "\"say \"\"hi\"\"\"");
        assert_eq!(cell("two\nlines", true), "\"two\nlines\"");
        assert_eq!(cell("=1+1", true), "'=1+1");
        assert_eq!(cell("@SUM(A1)", true), "'@SUM(A1)");
        // A negative number is just a number.
        assert_eq!(cell("-5", false), "-5");
    }
}
