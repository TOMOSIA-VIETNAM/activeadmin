//! Values passed between JSON and the database.

use std::str::FromStr;

use sea_orm::{
    ActiveModelTrait, ActiveValue, ColumnTrait, ColumnType, DbErr, EntityTrait, IntoActiveModel,
    Iterable, TryIntoModel,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};

pub(super) fn to_json<M: Serialize>(model: &M) -> Result<Value, DbErr> {
    serde_json::to_value(model).map_err(|e| DbErr::Json(e.to_string()))
}

pub(super) fn column<E: EntityTrait>(name: &str) -> Result<E::Column, DbErr>
where
    E::Column: FromStr,
{
    E::Column::from_str(name).map_err(|_| DbErr::Custom(format!("unknown column `{name}`")))
}

/// Convert submitted JSON into column values, for the submitted columns only.
pub(super) fn values<E, A>(
    mut input: Map<String, Value>,
    before: Option<Value>,
) -> Result<Vec<(E::Column, sea_orm::Value)>, DbErr>
where
    E: EntityTrait,
    E::Model: Serialize + DeserializeOwned + IntoActiveModel<A>,
    A: ActiveModelTrait<Entity = E> + TryIntoModel<E::Model>,
{
    let submitted: Vec<E::Column> = E::Column::iter()
        .filter(|c| input.contains_key(c.json_key()))
        .collect();
    // A partial update uses the current model's JSON for untouched columns.
    // The active model's fallback values do not always deserialize as model enums.
    if let Some(Value::Object(mut stored)) = before {
        stored.append(&mut input);
        input = stored;
    }
    // `from_json` fills absent columns with defaults, but its default for a
    // date or time doesn't parse back. Give those a valid placeholder, which
    // is discarded below.
    for column in E::Column::iter() {
        let placeholder = match column.def().get_column_type() {
            ColumnType::TimestampWithTimeZone => "1970-01-01T00:00:00Z",
            ColumnType::DateTime | ColumnType::Timestamp => "1970-01-01T00:00:00",
            ColumnType::Date => "1970-01-01",
            ColumnType::Time => "00:00:00",
            ColumnType::Uuid => "00000000-0000-0000-0000-000000000000",
            _ => continue,
        };
        input
            .entry(column.json_key().to_string())
            .or_insert_with(|| placeholder.into());
    }
    let parsed = A::from_json(Value::Object(input))?;
    Ok(submitted
        .into_iter()
        .filter_map(|column| match parsed.get(column) {
            ActiveValue::Set(value) | ActiveValue::Unchanged(value) => Some((column, value)),
            ActiveValue::NotSet => None,
        })
        .collect())
}
