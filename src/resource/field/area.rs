use geo::{algorithm::Validation, Area as _, LineString, MultiPolygon, Polygon};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Field, Kind, Resource};

const MAX_POSITIONS: usize = 2_000;

type Ring = Vec<[f64; 2]>;
type Rings = Vec<Ring>;

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", content = "coordinates")]
enum Geometry {
    Polygon(Rings),
    MultiPolygon(Vec<Rings>),
}

impl Geometry {
    fn read(value: &Value) -> Option<Self> {
        match value {
            Value::String(text) => serde_json::from_str(text).ok(),
            other => Self::deserialize(other).ok(),
        }
    }

    fn polygons(&self) -> &[Rings] {
        match self {
            Self::Polygon(polygon) => std::slice::from_ref(polygon),
            Self::MultiPolygon(polygons) => polygons,
        }
    }

    fn valid(&self) -> bool {
        let polygons = self.polygons();
        let valid_ring = |ring: &Ring| {
            ring.len() >= 4
                && ring.first() == ring.last()
                && ring.iter().all(|[lng, lat]| {
                    (-180.0..=180.0).contains(lng) && (-90.0..=90.0).contains(lat)
                })
        };
        if polygons.is_empty()
            || polygons
                .iter()
                .any(|rings| rings.is_empty() || !rings.iter().all(valid_ring))
            || polygons.iter().flatten().map(Vec::len).sum::<usize>() > MAX_POSITIONS
        {
            return false;
        }
        let geometry = MultiPolygon::new(
            polygons
                .iter()
                .map(|rings| {
                    let mut rings = rings
                        .iter()
                        .map(|ring| LineString::from_iter(ring.iter().map(|&[x, y]| (x, y))));
                    Polygon::new(rings.next().expect("checked exterior"), rings.collect())
                })
                .collect(),
        );
        geometry
            .0
            .iter()
            .all(|polygon| polygon.unsigned_area() > 0.0)
            && geometry.is_valid()
    }
}

pub(super) fn checked(value: &Value) -> Option<Value> {
    let geometry = Geometry::read(value)?;
    geometry
        .valid()
        .then(|| serde_json::to_value(geometry).ok())
        .flatten()
}

/// Coordinates in longitude-latitude order. Parentheses distinguish polygons
/// and their rings, with vertices in the same order as the stored geometry.
pub(crate) fn words(value: &Value) -> String {
    let Some(geometry) = Geometry::read(value) else {
        return String::new();
    };
    geometry
        .polygons()
        .iter()
        .map(|polygon| {
            let rings = polygon
                .iter()
                .map(|ring| {
                    let positions = ring
                        .iter()
                        .map(|[lng, lat]| format!("{lng} {lat}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("({positions})")
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("({rings})")
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Tiles {
    url: String,
    attribution: String,
}

impl Field {
    /// Draw and show a GeoJSON Polygon or MultiPolygon stored in a JSON column.
    pub fn area(key: &str) -> Self {
        Self::new(key, Kind::Area)
    }

    /// Use another raster tile provider. Supply its HTTPS URL template and
    /// attribution text. The template takes `{z}`, `{x}`, and `{y}`.
    #[must_use]
    pub fn area_tiles(mut self, url: &str, attribution: &str) -> Self {
        self.area_tiles = Some(Tiles {
            url: url.into(),
            attribution: attribution.into(),
        });
        self
    }
}

impl Resource {
    pub(crate) fn check_areas(&self) -> Result<(), String> {
        for field in &self.fields {
            let wrong = |why| Err(format!("field `{}`: {why}", field.key));
            if let Some(tiles) = &field.area_tiles {
                let expanded = tiles
                    .url
                    .replace("{z}", "0")
                    .replace("{x}", "0")
                    .replace("{y}", "0");
                if field.kind != Kind::Area
                    || tiles.attribution.trim().is_empty()
                    || ["{z}", "{x}", "{y}"]
                        .iter()
                        .any(|part| !tiles.url.contains(part))
                    || !url::Url::parse(&expanded).is_ok_and(|url| {
                        url.scheme() == "https"
                            && url.host().is_some()
                            && url.username().is_empty()
                            && url.password().is_none()
                    })
                {
                    return wrong(
                        "`area_tiles` needs an area, an HTTPS tile template and attribution",
                    );
                }
            }
            if field.kind != Kind::Area {
                continue;
            }
            if !field.stored()
                || !self.repo.is_json(&field.key)
                || field.sortable
                || field.searchable
                || field.filterable
                || field.inline_editable
                || field.derivation.is_some()
            {
                return wrong("an area needs a dedicated JSON column");
            }
            if let Some(default) = &field.default {
                if field
                    .check_value(
                        Some(default),
                        self.repo.nullable(&field.key) == Some(true),
                        None,
                    )
                    .is_err()
                {
                    return wrong("invalid default area");
                }
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.kind == Kind::Area || field.area_tiles.is_some())
        {
            return Err(format!(
                "action field `{}` cannot use a resource area",
                field.key
            ));
        }
        Ok(())
    }
}
