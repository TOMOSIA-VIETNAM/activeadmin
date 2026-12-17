use serde_json::{json, Value};

use crate::{Field, Kind, Resource};

/// Location fields or coordinate columns used by an index map.
pub enum MapLocation<'a> {
    /// The key of a declared location field.
    Field(&'a str),
    /// Latitude and longitude columns, in that order.
    Columns(&'a str, &'a str),
}

impl<'a> From<&'a str> for MapLocation<'a> {
    fn from(field: &'a str) -> Self {
        Self::Field(field)
    }
}

impl<'a> From<(&'a str, &'a str)> for MapLocation<'a> {
    fn from((latitude, longitude): (&'a str, &'a str)) -> Self {
        Self::Columns(latitude, longitude)
    }
}

#[derive(Clone)]
pub(crate) enum MapSource {
    Field(String),
    Columns(String, String),
}

impl Resource {
    /// Show the current page of records on a map. Use a location field key or
    /// a pair of latitude and longitude columns.
    #[must_use]
    pub fn map<'a>(mut self, location: impl Into<MapLocation<'a>>) -> Self {
        self.map = Some(match location.into() {
            MapLocation::Field(field) => MapSource::Field(field.into()),
            MapLocation::Columns(latitude, longitude) => {
                MapSource::Columns(latitude.into(), longitude.into())
            }
        });
        self
    }

    /// Open the list in Map view by default.
    #[must_use]
    pub fn default_map(mut self) -> Self {
        self.default_map = true;
        self
    }

    pub(crate) fn check_map(&self) -> Result<(), String> {
        if self.default_map && self.map.is_none() {
            return Err("default_map requires a map declaration".into());
        }
        if self.default_map && self.default_grid {
            return Err("a list can have only one default layout".into());
        }
        if self.map.is_some() && self.singleton {
            return Err("a singleton has no map list".into());
        }
        if let Some(source) = &self.map {
            let valid = match source {
                MapSource::Field(key) => self
                    .fields
                    .iter()
                    .any(|field| field.key == *key && field.kind == Kind::Location),
                MapSource::Columns(latitude, longitude) => {
                    latitude != longitude
                        && [latitude, longitude]
                            .into_iter()
                            .all(|key| self.repo.is_numeric(key))
                        && (self.split_location(latitude, longitude).is_some()
                            || [latitude, longitude]
                                .into_iter()
                                .all(|key| self.coordinate_field(key).is_some()))
                }
            };
            if !valid {
                return Err("map needs a declared location field or two distinct numeric coordinate columns".into());
            }
        }
        Ok(())
    }

    /// Use the fields visible to the active reader, including conditional visibility.
    pub(crate) fn map_marker(&self, row: &Value) -> Option<Value> {
        let visible = |field: &Field| field.show_when.as_ref().is_none_or(|rule| rule.holds(row));
        let value = match self.map.as_ref()? {
            MapSource::Field(key) => self
                .fields
                .iter()
                .find(|field| field.key == *key && field.kind == Kind::Location && visible(field))?
                .location_at(row),
            MapSource::Columns(latitude, longitude) => {
                if let Some(field) = self
                    .split_location(latitude, longitude)
                    .filter(|field| visible(field))
                {
                    field.location_at(row)
                } else {
                    if ![latitude, longitude]
                        .into_iter()
                        .all(|key| self.coordinate_field(key).is_some_and(visible))
                    {
                        return None;
                    }
                    json!([row[latitude], row[longitude]])
                }
            }
        };
        let point = Field::map_coordinates(&value)?;
        let label = self
            .title
            .as_deref()
            .and_then(|key| {
                self.fields.iter().find(|field| {
                    field.key == key
                        && visible(field)
                        && !matches!(field.kind, Kind::Password | Kind::Hidden)
                })
            })
            .and_then(|field| row[&field.key].as_str());
        Some(json!({ "point": point, "label": label }))
    }

    fn split_location(&self, latitude: &str, longitude: &str) -> Option<&Field> {
        self.fields.iter().find(|field| {
            field
                .coordinates_in
                .as_ref()
                .is_some_and(|(lat, lng)| lat == latitude && lng == longitude)
        })
    }

    fn coordinate_field(&self, key: &str) -> Option<&Field> {
        self.fields
            .iter()
            .find(|field| field.key == key && field.stored() && field.kind == Kind::Number)
    }
}
