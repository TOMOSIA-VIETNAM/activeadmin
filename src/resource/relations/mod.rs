//! Foreign keys: naming what they point to, keeping them valid, and following
//! them backwards.

mod auth;
mod checks;
mod hooks;
mod incoming;
mod many;
mod nested;
mod offered;

pub use auth::AssocAction;
pub(crate) use auth::{AssocRule, RelationEnd};
pub(crate) use hooks::LinkHooks;
pub(crate) use incoming::incoming;
pub(crate) use many::Link;
pub use nested::Nested;
pub(crate) use offered::ChoiceRule;
pub use offered::Choosing;

use std::collections::{HashMap, HashSet};

use sea_orm::{
    sea_query::{Alias, Expr},
    Condition, DatabaseConnection, DatabaseTransaction, DbErr, ExprTrait,
};
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::resource::repeater::{every_field, split_address};
use crate::resource::{preorder, Field, Kind, Resource, Rows, Target};
use crate::{i18n::Messages, id::IdKind, Id};

#[derive(Clone, Serialize)]
pub(crate) struct NestedIn {
    pub(crate) resource: String,
    pub(crate) key: String,
}

pub(crate) fn children_of(key: &str, id: Id) -> Condition {
    Condition::all().add(Expr::col(Alias::new(key)).eq(id))
}

/// Choices offered at once. With more records than this, the interface asks
/// the user to type. `frontend/src/fields/values/choices.ts` knows the number too.
const CHOICES: u64 = 50;
/// The most records of a tree listed whole, indented. A bigger tree is offered
/// like any other list, and searched.
const TREE_CHOICES: u64 = 500;
/// Most choices that can be asked for by id.
pub(crate) const MAX_NAMED: usize = 500;

/// Which choices are asked for.
pub(crate) enum Wanted {
    /// The newest ones whose name holds this text, all of them if it's empty,
    /// among those also matching the condition.
    Matching(String, Option<Condition>),
    /// These ones, to name what's already chosen.
    These(Vec<Id>),
}

/// For each resource a record points to, by name, the rows the user may reach.
pub(crate) type Targets<'a> = HashMap<&'a str, Rows>;

/// What limits the records a save may point at.
pub(crate) struct Limits<'a> {
    /// The rows of each target this user may reach.
    pub rows: &'a Targets<'a>,
    /// A field's own condition on its target, by field.
    pub narrowed: HashMap<&'a str, Condition>,
}

fn reachable<'a>(targets: &'a Targets, name: &str) -> &'a Rows {
    // Everything pointed at is listed; if not, give away nothing.
    targets.get(name).unwrap_or(&Rows::None)
}

/// The rows of another resource that point back at a record.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct HasMany {
    /// Name of the other resource.
    pub resource: String,
    /// Its foreign key.
    pub key: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lazy: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub attachable: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub expandable_on_index: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nested: Option<Nested>,
    #[serde(skip)]
    pub hooks: LinkHooks,
    /// Set by [`Resource::authorize_association`](crate::Resource::authorize_association).
    #[serde(skip)]
    pub(crate) rule: Option<AssocRule>,
}

/// Whether `field` is a foreign key into the table of `resource`.
pub(crate) fn points_at(resources: &[Resource], field: &Field, resource: &Resource) -> bool {
    !resource.repo.custom()
        && field.target.as_ref().is_some_and(|t| {
            find(resources, &t.resource)
                .is_some_and(|r| !r.repo.custom() && r.repo.table() == resource.repo.table())
        })
}

pub(crate) fn find<'a>(resources: &'a [Resource], name: &str) -> Option<&'a Resource> {
    resources.iter().find(|r| r.name == name)
}

/// What a record is called by its id alone.
fn numbered(other: &Resource, id: Id) -> String {
    format!("#{}", other.address(id))
}

/// What a field calls `row`, a record of `other`: what its `display` column
/// holds, or `#id` if the user may not see that column.
pub(crate) fn label_of(other: &Resource, row: &Value, display: &str, named: bool) -> Value {
    match other.row_id(row) {
        Some(id) if !named => numbered(other, id).into(),
        Some(id) if display == "id" => other.shown(id),
        _ if named => row[display].clone(),
        _ => Value::Null,
    }
}

/// The ids of `other` that `text` may write, with or without the `#` they're
/// shown with.
pub(crate) fn typed_ids(other: &Resource, text: &str) -> Vec<Id> {
    [text, text.trim_start_matches('#')]
        .into_iter()
        .filter_map(|text| other.id(text))
        .collect()
}

impl Resource {
    /// Whether `column` is shown on the record `row`, going by its field's
    /// [`visible_when`](Field::visible_when).
    pub(crate) fn shows(&self, column: &str, row: &Value) -> bool {
        self.fields
            .iter()
            .find(|field| field.key == column)
            .and_then(|field| field.show_when.as_ref())
            .is_none_or(|rule| rule.holds(row))
    }
}

/// The `{id, label}` choices a field pointing at `target` can take. Unless
/// `named`, the user may not see the display column: it's neither told,
/// searched nor ordered by.
pub(crate) async fn choices(
    db: &DatabaseConnection,
    resources: &[Resource],
    target: &Target,
    named: bool,
    reach: &Rows,
    wanted: Wanted,
) -> Result<Vec<Value>, DbErr> {
    let Some(other) = find(resources, &target.resource) else {
        return Ok(Vec::new());
    };
    let rows = match wanted {
        Wanted::Matching(text, narrowed) => {
            let column = &target.display;
            let mut offered = other.listed(other.live(reach));
            if let Some(condition) = narrowed {
                offered = offered.and(condition);
            }
            if text.is_empty() {
                if let Some(tree) = tree_choices(db, other, column, named, &offered).await? {
                    return Ok(tree);
                }
            }
            let typed = typed_ids(other, &text);
            if named || text.is_empty() {
                other
                    .repo
                    .matching(db, column, &text, &typed, CHOICES, &offered)
                    .await?
            } else {
                other.repo.pick(db, Some(typed), CHOICES, &offered).await?
            }
        }
        Wanted::These(ids) => other.repo.pick(db, Some(ids), CHOICES, reach).await?,
    };
    Ok(rows
        .iter()
        .map(|row| {
            let label = label_of(other, row, &target.display, named);
            json!({ "id": row["id"], "label": label })
        })
        .collect())
}

/// The `{id, label, depth}` choices of a tree small enough to list whole.
async fn tree_choices(
    db: &DatabaseConnection,
    other: &Resource,
    display: &str,
    named: bool,
    offered: &Rows,
) -> Result<Option<Vec<Value>>, DbErr> {
    let Some(tree) = &other.tree else {
        return Ok(None);
    };
    let mut query = other.everything();
    query.rows = offered.clone();
    query.sort = other.tree_sort();
    // The order would tell what the names are.
    query.sort.retain(|(column, _)| named || column != display);
    let rows = other.repo.rows(db, &query, 0, TREE_CHOICES + 1).await?;
    if rows.len() as u64 > TREE_CHOICES {
        return Ok(None);
    }
    Ok(Some(
        preorder(&rows, &tree.parent)
            .into_iter()
            .map(|(at, depth)| {
                let label = label_of(other, &rows[at], display, named);
                json!({ "id": rows[at]["id"], "label": label, "depth": depth })
            })
            .collect(),
    ))
}

/// Put each row's linked ids under its many-to-many fields.
pub(crate) async fn load_links(
    db: &DatabaseConnection,
    owner: &Resource,
    rows: &mut [Value],
) -> Result<(), DbErr> {
    load_links_for(db, owner, rows, true).await
}

pub(crate) async fn load_links_for(
    db: &DatabaseConnection,
    owner: &Resource,
    rows: &mut [Value],
    include_tables: bool,
) -> Result<(), DbErr> {
    let ids: Vec<Id> = rows.iter().filter_map(|row| owner.row_id(row)).collect();
    if ids.is_empty() {
        return Ok(());
    }
    for field in owner
        .fields
        .iter()
        .filter(|field| include_tables || !field.association_table)
    {
        let Some(link) = &field.link else {
            continue;
        };
        let pairs = link.0.of(db, &ids).await?;
        let mut by_owner: HashMap<Id, Vec<Id>> = HashMap::new();
        for (owner, target) in pairs {
            by_owner.entry(owner).or_default().push(target);
        }
        for row in rows.iter_mut() {
            let others = owner
                .row_id(row)
                .and_then(|id| by_owner.get(&id))
                .map_or(&[][..], Vec::as_slice);
            row[&field.key] = json!(others);
        }
    }
    Ok(())
}

/// The ids a row holds in `field`: one for a foreign key, several for a
/// many-to-many.
fn ids_in(kind: IdKind, value: &Value) -> Vec<Id> {
    match value {
        Value::Array(items) => items.iter().filter_map(|item| kind.read(item)).collect(),
        other => kind.read(other).into_iter().collect(),
    }
}

/// Give each row a `_labels` object naming what its foreign keys point to,
/// leaving out targets in `hidden`. Fields whose address is in `unnamed` call
/// them by their ids. Links to rows the user can't reach are taken off
/// many-to-many fields.
pub(crate) async fn add_labels(
    db: &DatabaseConnection,
    resources: &[Resource],
    owner: &Resource,
    hidden: &HashSet<&str>,
    unnamed: &HashSet<String>,
    targets: &Targets<'_>,
    rows: &mut [Value],
) -> Result<(), DbErr> {
    // Fields pointing to one resource share its authorized rows for this page.
    let mut requested: HashMap<&str, Vec<Id>> = HashMap::new();
    for field in &owner.fields {
        let Some(target) = &field.target else {
            continue;
        };
        let name = target.resource.as_str();
        let Some(kind) = find(resources, name).map(Resource::id_kind) else {
            continue;
        };
        if field.kind != Kind::RecordLink
            && (!hidden.contains(name)
                || (field.link.is_some() && !matches!(reachable(targets, name), Rows::All)))
        {
            requested
                .entry(name)
                .or_default()
                .extend(rows.iter().flat_map(|row| ids_in(kind, &row[&field.key])));
        }
    }
    let mut loaded = HashMap::new();
    for field in &owner.fields {
        let Some(target) = &field.target else {
            continue;
        };
        let reach = reachable(targets, &target.resource);
        let unlimited = matches!(reach, Rows::All);
        let hidden = hidden.contains(target.resource.as_str());
        let named = !unnamed.contains(&field.key);
        if field.kind == Kind::RecordLink {
            if let Some(other) = find(resources, &target.resource).filter(|_| !hidden) {
                label_record_links(db, field, other, named, reach, rows).await?;
            }
            continue;
        }
        if hidden && (unlimited || field.link.is_none()) {
            continue;
        }
        let Some(other) = find(resources, &target.resource) else {
            continue;
        };
        let kind = other.id_kind();
        if !rows
            .iter()
            .any(|row| !ids_in(kind, &row[&field.key]).is_empty())
        {
            continue;
        }
        if let Some(mut ids) = requested.remove(target.resource.as_str()) {
            ids.sort_unstable();
            ids.dedup();
            let mut found = HashMap::new();
            // Keep unusually large sets of many-to-many links below SQL bind limits.
            for batch in ids.chunks(10_000) {
                let picked = other
                    .repo
                    .pick(db, Some(batch.to_vec()), batch.len() as u64, reach)
                    .await?;
                found.extend(
                    picked
                        .into_iter()
                        .filter_map(|row| Some((other.row_id(&row)?, row))),
                );
            }
            loaded.insert(target.resource.as_str(), found);
        }
        let Some(found) = loaded.get(target.resource.as_str()) else {
            continue;
        };
        if field.link.is_some() && !unlimited {
            for row in rows.iter_mut() {
                if let Some(links) = row[&field.key].as_array_mut() {
                    links.retain(|id| kind.read(id).is_some_and(|id| found.contains_key(&id)));
                }
            }
        }
        if hidden {
            continue;
        }
        let label = |id: Id| {
            let hit = found.get(&id)?;
            Some(label_of(other, hit, &target.display, named))
        };
        for row in rows.iter_mut() {
            let value = &row[&field.key];
            let named = if value.is_array() {
                // One label per id, in the same order.
                let labels = ids_in(kind, value)
                    .into_iter()
                    .map(|id| label(id).unwrap_or_else(|| numbered(other, id).into()))
                    .collect();
                Some(Value::Array(labels))
            } else {
                kind.read(value).and_then(label)
            };
            if let Some(named) = named {
                row["_labels"][&field.key] = named;
            }
        }
    }
    label_items(db, resources, owner, hidden, unnamed, targets, rows).await?;
    Ok(())
}

/// Name what the `belongs_to` among the fields of items point to: in each
/// row, `_labels["links.category_id"]` maps the ids its items hold to names.
async fn label_items(
    db: &DatabaseConnection,
    resources: &[Resource],
    owner: &Resource,
    hidden: &HashSet<&str>,
    unnamed: &HashSet<String>,
    targets: &Targets<'_>,
    rows: &mut [Value],
) -> Result<(), DbErr> {
    for (address, field) in every_field(&owner.fields) {
        let (column, rest) = split_address(&address);
        let (false, Some(target)) = (rest.is_empty(), &field.target) else {
            continue;
        };
        let Some(other) = find(resources, &target.resource) else {
            continue;
        };
        if hidden.contains(target.resource.as_str()) {
            continue;
        }
        let Some(list) = owner.field_at(column) else {
            continue;
        };
        let held = |row: &Value| -> Vec<Id> {
            list.values_under(&row[column], rest)
                .into_iter()
                .filter_map(|value| other.id_kind().read(value))
                .collect()
        };
        let ids: HashSet<Id> = rows.iter().flat_map(held).collect();
        let reach = reachable(targets, &target.resource);
        let named = !unnamed.contains(&address);
        let mut names = HashMap::new();
        for batch in ids.into_iter().collect::<Vec<_>>().chunks(10_000) {
            let picked = other
                .repo
                .pick(db, Some(batch.to_vec()), batch.len() as u64, reach)
                .await?;
            names.extend(picked.iter().filter_map(|row| {
                let label = label_of(other, row, &target.display, named);
                Some((other.row_id(row)?, label))
            }));
        }
        for row in rows.iter_mut() {
            let found: Map<String, Value> = held(row)
                .into_iter()
                .filter_map(|id| Some((id.to_string(), names.get(&id)?.clone())))
                .collect();
            if !found.is_empty() {
                row["_labels"][&address] = found.into();
            }
        }
    }
    Ok(())
}

/// Resolve a computed link only when its target is readable and still active.
/// Unless `named`, the user may not see the target's title.
async fn label_record_links(
    db: &DatabaseConnection,
    field: &Field,
    target: &Resource,
    named: bool,
    reach: &Rows,
    rows: &mut [Value],
) -> Result<(), DbErr> {
    let Some(compute) = &field.compute else {
        return Ok(());
    };
    let ids: Vec<_> = rows
        .iter()
        .map(|row| target.id_kind().read(&compute.read(row)))
        .collect();
    let wanted: HashSet<_> = ids.iter().flatten().copied().collect();
    if wanted.is_empty() {
        return Ok(());
    }
    let count = wanted.len() as u64;
    let found = target
        .repo
        .pick(db, Some(wanted.into_iter().collect()), count, reach)
        .await?;
    let named: HashMap<_, _> = found
        .iter()
        .filter(|row| !target.trashed(row))
        .filter_map(|row| {
            let id = target.row_id(row)?;
            let title = target
                .title
                .as_ref()
                .filter(|column| named && target.shows(column, row))
                .and_then(|column| match &row[column] {
                    Value::String(text) if !text.trim().is_empty() => Some(text.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    _ => None,
                });
            Some((id, title.unwrap_or_else(|| numbered(target, id))))
        })
        .collect();
    for (row, id) in rows.iter_mut().zip(ids) {
        if let Some((id, title)) = id.and_then(|id| named.get_key_value(&id)) {
            row[&field.key] = (*id).into();
            row["_labels"][&field.key] = title.clone().into();
        }
    }
    Ok(())
}

/// Add back to `input` the links `before` holds that the user can't reach, so
/// that saving the form doesn't drop what they were never shown.
pub(crate) async fn keep_unseen(
    db: &DatabaseConnection,
    resources: &[Resource],
    owner: &Resource,
    targets: &Targets<'_>,
    before: &Value,
    input: &mut Map<String, Value>,
) -> Result<(), DbErr> {
    for field in owner.fields.iter().filter(|f| f.link.is_some()) {
        let Some(Value::Array(links)) = input.get_mut(&field.key) else {
            continue;
        };
        let Some(kind) = field
            .target
            .as_ref()
            .and_then(|target| find(resources, &target.resource))
            .map(Resource::id_kind)
        else {
            continue;
        };
        for id in unseen(db, resources, field, targets, before).await? {
            if !links.iter().any(|link| kind.read(link) == Some(id)) {
                links.push(id.into());
            }
        }
    }
    Ok(())
}

/// The links `before` holds in the many-to-many `field` that the user can't
/// reach, and so can't have chosen to keep or drop.
pub(crate) async fn unseen(
    db: &DatabaseConnection,
    resources: &[Resource],
    field: &Field,
    targets: &Targets<'_>,
    before: &Value,
) -> Result<Vec<Id>, DbErr> {
    let Some(target) = &field.target else {
        return Ok(Vec::new());
    };
    let reach = reachable(targets, &target.resource);
    let Some(other) = find(resources, &target.resource) else {
        return Ok(Vec::new());
    };
    let held = ids_in(other.id_kind(), &before[&field.key]);
    if matches!(reach, Rows::All) || held.is_empty() {
        return Ok(Vec::new());
    }
    let wanted = held.len() as u64;
    let seen = other
        .repo
        .pick(db, Some(held.clone()), wanted, reach)
        .await?;
    Ok(held
        .into_iter()
        .filter(|id| !seen.iter().any(|row| other.row_id(row) == Some(*id)))
        .collect())
}

/// Messages, by field, for foreign keys in `input` that point at nothing the
/// user can reach, or at what's in the trash. What the record already pointed
/// at `before` may stay.
pub(crate) async fn missing_references(
    db: &DatabaseConnection,
    resources: &[Resource],
    owner: &Resource,
    input: &Map<String, Value>,
    limits: &Limits<'_>,
    before: Option<&Value>,
    messages: &Messages,
) -> Result<Map<String, Value>, DbErr> {
    let mut errors = Map::new();
    for field in &owner.fields {
        let (Some(target), Some(value)) = (&field.target, input.get(&field.key)) else {
            continue;
        };
        let reach = reachable(limits.rows, &target.resource);
        let Some(other) = find(resources, &target.resource) else {
            continue;
        };
        let kind = other.id_kind();
        let mut ids = ids_in(kind, value);
        // What can't be an id there points at nothing.
        let sent = match value {
            Value::Array(items) => items.iter().filter(|item| !item.is_null()).count(),
            Value::Null => 0,
            _ => 1,
        };
        let unreadable = sent - ids.len().min(sent);
        let condition = limits.narrowed.get(field.key.as_str());
        let offered = other.listed(other.live(reach));
        let limited = !matches!(offered, Rows::All) || condition.is_some();
        if let (Some(before), true) = (before, limited) {
            let held = ids_in(kind, &before[&field.key]);
            ids.retain(|id| !held.contains(id));
        }
        if ids.is_empty() && unreadable == 0 {
            continue;
        }
        let wanted = ids.len() + unreadable;
        let found = if !ids.is_empty() && unreadable == 0 {
            let offered = match condition {
                Some(condition) => offered.and(condition.clone()),
                None => offered,
            };
            other
                .repo
                .pick(db, Some(ids), CHOICES, &offered)
                .await?
                .len()
        } else {
            0
        };
        if found < wanted {
            let label = messages.field_label(owner, field);
            let message = messages.t("errors.missing_reference", &[("field", &label)]);
            errors.insert(field.key.clone(), message.into());
        }
    }
    Ok(errors)
}

/// The first resource with rows pointing at row `id` of `target`'s table, and
/// how many. Matching by table covers every resource that shares it.
pub(crate) async fn used_by<'a>(
    db: &DatabaseConnection,
    resources: &'a [Resource],
    target: &Resource,
    id: Id,
) -> Result<Option<(&'a Resource, &'a Field, u64)>, DbErr> {
    for other in resources {
        for field in &other.fields {
            if incoming::is_dependency(resources, field, target) {
                let count = match &field.link {
                    Some(link) => link.0.count_to(db, id).await?,
                    None => other.repo.count_where(db, &field.key, id.into()).await?,
                };
                if count > 0 {
                    return Ok(Some((other, field, count)));
                }
            }
        }
    }
    Ok(None)
}

/// Remove the links a record holds, before it's deleted. Covers every resource
/// that shares its table.
pub(crate) async fn unlink(
    db: &DatabaseTransaction,
    resources: &[Resource],
    owner: &Resource,
    id: Id,
) -> Result<(), DbErr> {
    let table = owner.repo.table();
    let sharing = resources.iter().filter(|r| r.repo.table() == table);
    for field in sharing.flat_map(|r| &r.fields) {
        if let Some(link) = &field.link {
            link.0.clear(db, id).await?;
        }
    }
    Ok(())
}
