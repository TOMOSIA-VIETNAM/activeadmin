use sea_orm::{
    sea_query::{Alias, Expr},
    DbErr, ExprTrait,
};

use super::points_at;
use crate::{Field, Id, Kind, Resource};

/// Only stored foreign keys and join tables hold references that block deletion.
pub(super) fn is_dependency(resources: &[Resource], field: &Field, target: &Resource) -> bool {
    (field.link.is_some() || (field.kind == Kind::BelongsTo && field.stored()))
        && points_at(resources, field, target)
}

/// Predicates over a source resource's table, one per declared reference.
pub(crate) fn incoming<'a>(
    resources: &[Resource],
    source: &'a Resource,
    target: &Resource,
    ids: &[Id],
) -> Result<Vec<(&'a str, Expr)>, DbErr> {
    let table = Alias::new(source.repo.table());
    source
        .fields
        .iter()
        .filter(|field| is_dependency(resources, field, target))
        .map(|field| {
            let column = |key: &str| Expr::col((table.clone(), Alias::new(key)));
            let found = match &field.link {
                Some(link) => column("id").in_subquery(link.0.owners_linked_to(ids)?),
                None => column(&field.key).is_in(ids.iter().copied()),
            };
            Ok((field.key.as_str(), found))
        })
        .collect()
}
