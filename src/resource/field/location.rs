use serde_json::{Map, Value};

use crate::{Field, Kind, Resource};

/// Where a location stores its coordinates.
pub enum LocationStorage<'a> {
    /// One text column in latitude, longitude order.
    Text(&'a str),
    /// Two floating-point columns.
    Columns(&'a str, &'a str),
}

impl<'a> From<&'a str> for LocationStorage<'a> {
    fn from(column: &'a str) -> Self {
        Self::Text(column)
    }
}

impl<'a> From<(&'a str, &'a str)> for LocationStorage<'a> {
    fn from((latitude, longitude): (&'a str, &'a str)) -> Self {
        Self::Columns(latitude, longitude)
    }
}

pub(super) struct Point {
    latitude: f64,
    longitude: f64,
}

impl Point {
    pub(super) fn read(value: &Value) -> Option<Self> {
        let [latitude, longitude] = match value {
            Value::String(text) => {
                let (latitude, longitude) = text.split_once(',')?;
                [
                    latitude.trim().parse().ok()?,
                    longitude.trim().parse().ok()?,
                ]
            }
            Value::Array(coordinates) => {
                let [latitude, longitude] = coordinates.as_slice() else {
                    return None;
                };
                let number = |value: &Value| {
                    value
                        .as_f64()
                        .or_else(|| value.as_str()?.trim().parse().ok())
                };
                [number(latitude)?, number(longitude)?]
            }
            _ => return None,
        };
        ((-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude)).then_some(
            Self {
                latitude,
                longitude,
            },
        )
    }

    pub(super) fn text(&self) -> String {
        format!("{}, {}", self.latitude, self.longitude)
    }
}

impl Field {
    pub(crate) fn map_coordinates(value: &Value) -> Option<[f64; 2]> {
        Point::read(value).map(|point| [point.latitude, point.longitude])
    }

    /// Keep a map point in one text column or in two floating-point columns.
    /// Two-column locations use `location` as the form field key by default.
    pub fn location<'a>(storage: impl Into<LocationStorage<'a>>) -> Self {
        match storage.into() {
            LocationStorage::Text(column) => Self::new(column, Kind::Location),
            LocationStorage::Columns(latitude, longitude) => {
                Self::location_columns("location", (latitude, longitude))
            }
        }
    }

    /// Name a location field that stores its coordinates in two columns.
    pub fn location_columns(key: &str, (latitude, longitude): (&str, &str)) -> Self {
        let mut field = Self::new(key, Kind::Location);
        field.coordinates_in = Some((latitude.to_string(), longitude.to_string()));
        field
    }

    /// Use a static map image in detail views. Put `{lat}` and `{lng}` in an
    /// HTTPS URL for the map provider configured by the application.
    #[must_use]
    pub fn static_map(mut self, url: &str) -> Self {
        self.static_map_url = Some(url.to_string());
        self
    }

    pub(crate) fn location_at(&self, row: &Value) -> Value {
        let point = match &self.coordinates_in {
            Some((latitude, longitude)) => Point::read(&Value::Array(vec![
                row[latitude].clone(),
                row[longitude].clone(),
            ])),
            None => Point::read(&row[self.column_name()]),
        };
        point.map_or(Value::Null, |point| point.text().into())
    }

    pub(crate) fn same_location(&self, sent: &Value, before: &Value) -> bool {
        let stored = self.location_at(before);
        if sent.is_null() || sent.as_str().is_some_and(|text| text.trim().is_empty()) {
            return stored.is_null();
        }
        matches!(Point::read(sent), Some(point) if stored == point.text())
    }
}

impl Resource {
    pub(crate) fn field_nullable(&self, field: &Field) -> Option<bool> {
        match &field.coordinates_in {
            Some((latitude, longitude)) => {
                Some(self.repo.nullable(latitude)? && self.repo.nullable(longitude)?)
            }
            None => self.repo.nullable(&field.key),
        }
    }

    /// Expand a validated location into the columns written by the same update.
    pub(crate) fn store_locations(&self, input: &mut Map<String, Value>) {
        for field in &self.fields {
            let Some((latitude, longitude)) = &field.coordinates_in else {
                continue;
            };
            let Some(value) = input.remove(&field.key) else {
                continue;
            };
            let point = Point::read(&value);
            input.insert(
                latitude.clone(),
                point.as_ref().map_or(Value::Null, |p| p.latitude.into()),
            );
            input.insert(
                longitude.clone(),
                point.map_or(Value::Null, |p| p.longitude.into()),
            );
        }
    }

    pub(crate) fn check_locations(&self) -> Result<(), String> {
        let mut columns = std::collections::HashSet::new();
        for field in &self.fields {
            let wrong = |why| Err(format!("field `{}`: {why}", field.key));
            if let Some(url) = &field.static_map_url {
                let expanded = url.replace("{lat}", "0").replace("{lng}", "0");
                if field.kind != Kind::Location
                    || !url.contains("{lat}")
                    || !url.contains("{lng}")
                    || !url::Url::parse(&expanded).is_ok_and(|url| {
                        url.scheme() == "https"
                            && url.host().is_some()
                            && url.username().is_empty()
                            && url.password().is_none()
                    })
                {
                    return wrong(
                        "`static_map` needs a location and an HTTPS URL with {lat} and {lng}",
                    );
                }
            }
            if field.kind != Kind::Location {
                continue;
            }
            if field.key.trim().is_empty()
                || field.key.starts_with('_')
                || field.key == "id"
                || field.virtual_input
                || field.through.is_some()
                || field.column.is_some()
                || field.sortable
                || field.searchable
                || field.filterable
                || field.inline_editable
                || field.derivation.is_some()
            {
                return wrong(
                    "a location needs its own field key and dedicated coordinate columns",
                );
            }
            if let Some((latitude, longitude)) = &field.coordinates_in {
                if self.repo.nullable(&field.key).is_some()
                    || latitude == longitude
                    || self.repo.nullable(latitude) != self.repo.nullable(longitude)
                    || [latitude, longitude].into_iter().any(|column| {
                        !self.repo.is_float(column)
                            || !columns.insert(column)
                            || self
                                .fields
                                .iter()
                                .any(|other| other.column_name() == column)
                            || self.title.as_deref() == Some(column)
                    })
                {
                    return wrong("a split location needs two distinct floating-point columns with the same nullability, used only by that field");
                }
            } else if !self.repo.is_text(&field.key) {
                return wrong("a one-column location needs a text column");
            }
            if let Some(default) = &field.default {
                let nullable = self.field_nullable(field).unwrap_or_default();
                if field.check_value(Some(default), nullable, None).is_err() {
                    return wrong("invalid default location");
                }
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.kind == Kind::Location || field.static_map_url.is_some())
        {
            return Err(format!(
                "action field `{}` cannot use a resource location",
                field.key
            ));
        }
        Ok(())
    }
}
