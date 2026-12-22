use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::{Action, Field, Kind, Resource};

const MAX_BYTES: usize = 256 * 1024;
const MAX_COLUMNS: usize = 50;
const MAX_ROWS: usize = 250;

fn supported(field: &Field) -> bool {
    field.writable()
        && matches!(
            field.kind,
            Kind::Text
                | Kind::Textarea
                | Kind::Email
                | Kind::Number
                | Kind::Boolean
                | Kind::Date
                | Kind::Time
                | Kind::Datetime
                | Kind::Select
        )
        && field.show_when.is_none()
        && !field.virtual_input
        && field.column.is_none()
        && field.through.is_none()
        && field.translations.is_empty()
}

impl Resource {
    /// Allow CSV imports of new records from the list, with these writable
    /// scalar field keys available for column mapping.
    #[must_use]
    pub fn importable(mut self, fields: &[&str]) -> Self {
        self.csv_import = Some(fields.iter().map(|&key| key.to_string()).collect());
        self
    }

    pub(crate) fn csv_import_fields(&self) -> impl Iterator<Item = &Field> {
        self.csv_import.iter().flatten().filter_map(|key| {
            self.fields
                .iter()
                .find(|field| &field.key == key && supported(field))
        })
    }

    pub(crate) fn check_csv_import(&self, messages: &crate::i18n::Messages) -> Result<(), String> {
        let Some(keys) = &self.csv_import else {
            return Ok(());
        };
        if keys.is_empty()
            || keys.len() > MAX_COLUMNS
            || self.singleton
            || !self.repo.supports(Action::Create)
        {
            return Err(messages.t("csv_import.invalid_resource", &[]));
        }
        let mut seen = HashSet::new();
        for key in keys {
            if !seen.insert(key)
                || !self
                    .fields
                    .iter()
                    .any(|field| &field.key == key && supported(field))
            {
                return Err(messages.t("csv_import.invalid_field", &[("field", key)]));
            }
        }
        Ok(())
    }
}

pub(crate) struct Sheet {
    pub(crate) headers: Vec<String>,
    pub(crate) rows: Vec<Row>,
}

pub(crate) struct Row {
    pub(crate) line: u64,
    pub(crate) cells: Vec<String>,
}

impl Sheet {
    pub(crate) fn parse(input: &str) -> Result<Self, &'static str> {
        if input.len() > MAX_BYTES {
            return Err("csv_import.too_large");
        }
        let mut reader = csv::Reader::from_reader(input.as_bytes());
        let headers = reader.headers().map_err(|_| "csv_import.invalid_header")?;
        if headers.is_empty()
            || headers.len() > MAX_COLUMNS
            || headers.iter().any(|header| header.trim().is_empty())
        {
            return Err("csv_import.invalid_header");
        }
        let headers = headers
            .iter()
            .map(|header| header.trim().to_string())
            .collect();
        let mut rows = Vec::new();
        let bytes = input.as_bytes();
        let mut scanned = 0;
        let mut line = 1;
        for record in reader.records() {
            if rows.len() == MAX_ROWS {
                return Err("csv_import.too_many_rows");
            }
            let record = record.map_err(|_| "csv_import.invalid_csv")?;
            if record.iter().any(|cell| cell.contains('\0')) {
                return Err("csv_import.invalid_csv");
            }
            // With CRLF the CSV parser can report a position just before
            // the leftover LF. It can also skip empty lines before a row.
            let start = record.position().map_or(scanned, |pos| pos.byte() as usize);
            let start = start
                + bytes[start..]
                    .iter()
                    .take_while(|byte| matches!(byte, b'\r' | b'\n'))
                    .count();
            for at in scanned..start {
                let byte = bytes[at];
                if byte == b'\r' || (byte == b'\n' && (at == 0 || bytes[at - 1] != b'\r')) {
                    line += 1;
                }
            }
            scanned = start;
            rows.push(Row {
                line,
                cells: record.iter().map(str::to_string).collect(),
            });
        }
        if rows.is_empty() {
            return Err("csv_import.empty");
        }
        Ok(Self { headers, rows })
    }

    pub(crate) fn map<'a>(
        &self,
        fields: &'a [&'a Field],
        requested: Option<&[Option<String>]>,
    ) -> Result<Vec<Option<&'a Field>>, &'static str> {
        let mut seen = HashSet::new();
        if let Some(wanted) = requested {
            if wanted.len() != self.headers.len() {
                return Err("csv_import.invalid_mapping");
            }
            return wanted
                .iter()
                .map(|key| {
                    let Some(key) = key else { return Ok(None) };
                    fields
                        .iter()
                        .copied()
                        .find(|field| &field.key == key && seen.insert(field.key.as_str()))
                        .map(Some)
                        .ok_or("csv_import.invalid_mapping")
                })
                .collect();
        }
        Ok(self
            .headers
            .iter()
            .map(|header| {
                fields
                    .iter()
                    .copied()
                    .find(|field| &field.key == header && seen.insert(field.key.as_str()))
            })
            .collect())
    }
}

impl Row {
    pub(crate) fn input(&self, mapping: &[Option<&Field>]) -> Map<String, Value> {
        self.cells
            .iter()
            .zip(mapping)
            .filter_map(|(cell, field)| {
                let field = field.as_ref()?;
                let value = if field.kind == Kind::Boolean {
                    match cell.trim().to_ascii_lowercase().as_str() {
                        "true" | "1" => true.into(),
                        "false" | "0" => false.into(),
                        _ => cell.clone().into(),
                    }
                } else {
                    cell.clone().into()
                };
                Some((field.key.clone(), value))
            })
            .collect()
    }
}
