use sea_orm::{ColumnTrait, Condition};
use stationmaster::{Action, CustomAction, CustomFilter, Field, Resource};

use crate::models::_entities::products::{ActiveModel, Column, Entity};

pub fn resource() -> Resource {
    Resource::new::<Entity, ActiveModel>("products", "Products")
        .title("name")
        .field(Field::text("name").required().searchable().sortable())
        .field(Field::number("price").sortable())
        .field(Field::select(
            "status",
            &[("draft", "Draft"), ("published", "Published")],
        ))
        .filter(CustomFilter::text("exact_name", "Exact name", |value| {
            Condition::all().add(Column::Name.eq(value))
        }))
        .action(
            CustomAction::new("count_selected", "Count selected", |_, ids| async move {
                Ok(ids.len().to_string())
            })
            .requires(Action::Read),
        )
        .authorize(|_, pid, action| async move { pid == "admin" || action == Action::Read })
}
