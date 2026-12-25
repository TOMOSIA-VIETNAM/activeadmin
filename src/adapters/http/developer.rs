//! The developer tools: a record's columns, the columns no field declares and a
//! reference of the resources. Each request asks who may see them, and then
//! goes through the same permissions as any other read.

use std::{borrow::Cow, collections::HashSet};

use axum::{
    extract::Path,
    http::header::{self, HeaderName},
    routing, Json, Router,
};
use serde_json::{json, Value};

use super::{auth::Admin, error::Error, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::id::Segment;
use activeadmin_core::{
    developer_tools::{self, Masks},
    resource::{
        developer::{suggested, type_name, Suggestion},
        relations,
    },
    Action, Kind, Resource, Rows,
};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/developer/reference", routing::get(reference))
        .route("/developer/columns", routing::get(columns))
        .route("/resources/{name}/{id}/raw", routing::get(raw))
}

/// What these pages answer with is never kept by a browser or a proxy.
type Private = ([(HeaderName, &'static str); 1], Json<Value>);

fn private(body: Value) -> Private {
    ([(header::CACHE_CONTROL, "private, no-store")], Json(body))
}

/// Whether the developer tools are this user's. Someone acting as another user
/// needs them both as themselves and as that user.
pub(super) async fn allowed(admin: &Admin, state: &AppState) -> bool {
    if !state
        .active_admin
        .has_developer_tools(&state.ctx, &admin.pid)
        .await
    {
        return false;
    }
    match &admin.impersonator {
        Some(pid) => {
            state
                .active_admin
                .has_developer_tools(&state.ctx, pid)
                .await
        }
        None => true,
    }
}

/// To anyone else there's no such page.
async fn open(admin: &Admin, state: &AppState) -> Result<(), Error> {
    if allowed(admin, state).await {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

fn columns_read(resource: &Resource) -> HashSet<&str> {
    resource
        .fields
        .iter()
        .flat_map(|field| field.columns_read())
        .collect()
}

/// Whether two resources are pages over the same records.
fn same_table(one: &Resource, other: &Resource) -> bool {
    one.name == other.name || one.shares_table(other)
}

/// What is masked of `declared`'s records, `theirs` being the resource as this
/// user has it. What any resource on the table keeps secret is secret.
async fn masks(admin: &Admin, state: &AppState, declared: &Resource, theirs: &Resource) -> Masks {
    let mut always = HashSet::new();
    // Read by a field this user doesn't get.
    let mut unseen = HashSet::new();
    for other in state
        .active_admin
        .resources
        .iter()
        .filter(|other| same_table(declared, other))
    {
        always.extend(other.masked_columns.iter().cloned());
        always.extend(
            other
                .fields
                .iter()
                .filter(|field| field.is_secret())
                .map(|field| field.column_name().to_string()),
        );
        let visible = if admin.may(state, other, Action::Read).await {
            Some(other.for_user(&state.ctx, &admin.pid).await)
        } else {
            None
        };
        // A worked-out field reads no column that is declared, but one named
        // after a column says that column is as private as the field.
        let keys: HashSet<&str> = visible
            .iter()
            .flat_map(|theirs| &theirs.fields)
            .map(|field| field.key.as_str())
            .collect();
        unseen.extend(
            other
                .fields
                .iter()
                .filter(|field| !keys.contains(field.key.as_str()))
                .map(|field| field.key.clone()),
        );
        let visible = visible.as_deref().map(columns_read).unwrap_or_default();
        unseen.extend(
            columns_read(other)
                .into_iter()
                .filter(|column| !visible.contains(column))
                .map(str::to_string),
        );
    }
    let seen = columns_read(theirs);
    always.extend(
        unseen
            .into_iter()
            .filter(|column| !seen.contains(column.as_str())),
    );
    Masks {
        always,
        shown: declared.unmasked_columns.iter().cloned().collect(),
    }
}

pub(super) async fn raw(
    admin: Admin,
    RequestState(state): RequestState,
    Path((name, id)): Path<(String, Segment)>,
) -> Result<Private, Error> {
    open(&admin, &state).await?;
    let resource = admin.resource(&state, &name, Action::Read).await?;
    let (_, row) = admin.record(&state, &resource, &id).await?;
    let declared =
        relations::find(&state.active_admin.resources, &resource.name).ok_or(Error::NotFound)?;
    let masks = masks(&admin, &state, declared, &resource).await;
    let (json, masked) = developer_tools::raw(&resource.repo.columns(), &row, &masks);
    Ok(private(json!({ "json": json, "masked": masked })))
}

/// A resource this user may read, as declared and as they have it.
struct Listed<'a> {
    declared: &'a Resource,
    theirs: Cow<'a, Resource>,
}

async fn listed<'a>(admin: &'a Admin, state: &'a AppState) -> Vec<Listed<'a>> {
    let mut all = Vec::new();
    for declared in &state.active_admin.resources {
        let Ok(theirs) = admin.resource(state, &declared.name, Action::Read).await else {
            continue;
        };
        if matches!(admin.rows(state, &theirs).await, Rows::None) {
            continue;
        }
        all.push(Listed { declared, theirs });
    }
    all
}

fn label_of(admin: &Admin, all: &[Listed], name: &str) -> Option<String> {
    all.iter()
        .find(|listed| listed.declared.name == name)
        .map(|listed| admin.lang.messages.resource_label(listed.declared))
}

pub(super) async fn columns(
    admin: Admin,
    RequestState(state): RequestState,
) -> Result<Private, Error> {
    open(&admin, &state).await?;
    let all = listed(&admin, &state).await;
    let mut tables: Vec<Vec<&Listed>> = Vec::new();
    for entry in &all {
        match tables
            .iter_mut()
            .find(|table| same_table(table[0].declared, entry.declared))
        {
            Some(table) => table.push(entry),
            None => tables.push(vec![entry]),
        }
    }
    let mut answer = Vec::new();
    for table in &tables {
        let owner = table[0];
        let masks = masks(&admin, &state, owner.declared, &owner.theirs).await;
        answer.push(describe_table(&admin, &state, &all, table, &masks));
    }
    Ok(private(json!({ "tables": answer })))
}

/// The columns of one table, whose resources are `table`.
fn describe_table(
    admin: &Admin,
    state: &AppState,
    all: &[Listed],
    table: &[&Listed],
    masks: &Masks,
) -> Value {
    let messages = &admin.lang.messages;
    let owner = table[0].declared;
    // Coverage counts every resource of the table, seen or not.
    let declared: Vec<&Resource> = state
        .active_admin
        .resources
        .iter()
        .filter(|other| same_table(owner, other))
        .collect();
    let mut columns: Vec<(String, _)> = Vec::new();
    for listed in table {
        for column in listed.declared.repo.columns() {
            if !columns.iter().any(|(name, _)| *name == column.0) {
                columns.push(column);
            }
        }
    }
    let mut searchable = owner.fields.iter().any(|field| field.searchable);
    let columns: Vec<Value> = columns
        .iter()
        .map(|(name, kind)| {
            let covered = declared
                .iter()
                .any(|resource| columns_read(resource).contains(name.as_str()));
            let fields: Vec<Value> = table
                .iter()
                .flat_map(|listed| {
                    listed
                        .theirs
                        .fields
                        .iter()
                        .filter(|field| field.columns_read().contains(&name.as_str()))
                        .map(move |field| {
                            json!({
                                "resource": listed.declared.name,
                                "key": field.key,
                                "label": messages.field_label(&listed.theirs, field),
                            })
                        })
                })
                .collect();
            let managed = managed(&declared, name);
            let mut column = json!({
                "name": name,
                "type": type_name(kind),
                "nullable": owner.repo.nullable(name) == Some(true),
                "covered": covered,
                "fields": fields,
                "managed": managed,
                "masked": masks.hides(name, name),
            });
            if !covered && managed.is_none() {
                let target = target_of(all, name);
                let target = target
                    .as_ref()
                    .map(|(resource, display)| (resource.as_str(), *display));
                let suggestion = if masks.always.contains(name) {
                    Suggestion::Secret
                } else {
                    suggested(name, kind, &mut searchable, target)
                };
                match suggestion {
                    Suggestion::Line(line) => column["line"] = line.into(),
                    Suggestion::Secret => column["note"] = "secret".into(),
                    Suggestion::Unsupported => column["note"] = "unsupported".into(),
                }
            }
            column
        })
        .collect();
    let resources: Vec<Value> = table
        .iter()
        .map(|listed| {
            json!({
                "key": listed.declared.name,
                "label": messages.resource_label(listed.declared),
            })
        })
        .collect();
    json!({
        "key": owner.name,
        "table": (!owner.repo.custom()).then(|| owner.repo.table()),
        "resources": resources,
        "columns": columns,
    })
}

/// Why a column needs no field: the panel or a setting of the resource uses it.
fn managed(resources: &[&Resource], column: &str) -> Option<&'static str> {
    let used = |resource: &&Resource| {
        [&resource.lock, &resource.trash, &resource.position]
            .into_iter()
            .any(|setting| setting.as_deref() == Some(column))
            || resource
                .drafts
                .as_ref()
                .is_some_and(|(status, published)| status == column || published == column)
            || resource
                .discriminator
                .as_ref()
                .is_some_and(|kind| kind.column == column)
    };
    if column == "id" {
        Some("id")
    } else if resources.iter().any(used) {
        Some("resource")
    } else if column == "updated_at" {
        Some("timestamp")
    } else {
        None
    }
}

/// The resource a `_id` column points to, and the column naming its records, as
/// the generator finds them.
fn target_of(all: &[Listed], column: &str) -> Option<(String, &'static str)> {
    let stem = column.strip_suffix("_id")?;
    let mut tables = vec![stem.to_string()];
    if let Some(stem) = stem.strip_suffix('y') {
        tables.push(format!("{stem}ies"));
    }
    tables.push(format!("{stem}s"));
    tables.push(format!("{stem}es"));
    tables.iter().find_map(|table| {
        let found = all.iter().map(|listed| listed.declared).find(|resource| {
            // Nothing can point at a composite key with one column.
            !resource.repo.custom()
                && resource.repo.key_columns().is_empty()
                && resource.name == *table
                && resource.repo.table() == *table
        })?;
        let display = ["name", "title", "email"]
            .into_iter()
            .find(|column| found.repo.column_type(column).is_some())?;
        Some((table.clone(), display))
    })
}

pub(super) async fn reference(
    admin: Admin,
    RequestState(state): RequestState,
) -> Result<Private, Error> {
    open(&admin, &state).await?;
    let all = listed(&admin, &state).await;
    let mut resources = Vec::new();
    for listed in &all {
        let resource = &*listed.theirs;
        let mut actions = Vec::new();
        for action in &resource.actions {
            if !action.follow_up
                && admin.may(&state, listed.declared, action.requires).await
                && action.allows(&state.ctx, &admin.pid).await
            {
                let requires = match action.requires {
                    Action::Read => "read",
                    Action::Create => "create",
                    Action::Update => "update",
                    Action::Delete => "delete",
                };
                actions.push(json!({
                    "key": action.key,
                    "label": admin.lang.messages.action_label(resource, &action.key, &action.label),
                    "requires": requires,
                    "destructive": action.destructive,
                    "standalone": action.standalone,
                }));
            }
        }
        let mut described = describe(&admin, &state, &all, listed);
        described["actions"] = actions.into();
        resources.push(described);
    }
    Ok(private(json!({ "resources": resources })))
}

/// One resource of the reference, but for its actions.
fn describe(admin: &Admin, state: &AppState, all: &[Listed], listed: &Listed) -> Value {
    let messages = &admin.lang.messages;
    let resource = &*listed.theirs;
    let link = |name: &str| {
        label_of(admin, all, name).map(|label| json!({ "resource": name, "label": label }))
    };
    let fields: Vec<Value> = resource
        .fields
        .iter()
        .filter(|field| !matches!(field.kind, Kind::Heading | Kind::Preview))
        .map(|field| {
            let columns: Vec<&str> = field
                .columns_read()
                .into_iter()
                .filter(|column| resource.repo.column_type(column).is_some())
                .collect();
            let targets: Vec<Value> = field
                .target
                .iter()
                .chain(field.reference.iter().flat_map(|r| &r.targets))
                .filter_map(|target| link(&target.resource))
                .collect();
            let views: Vec<&str> = [
                (field.on_index, "index"),
                (field.on_show, "show"),
                (field.on_form, "form"),
            ]
            .into_iter()
            .filter_map(|(on, view)| on.then_some(view))
            .collect();
            json!({
                "key": field.key,
                "label": messages.field_label(resource, field),
                "kind": field.kind,
                "columns": columns,
                "targets": targets,
                "views": views,
                "required": field.required,
                "readonly": field.readonly,
                "sortable": field.sortable,
                "searchable": field.searchable,
                "filterable": field.filterable,
            })
        })
        .collect();
    let filters: Vec<Value> = resource
        .fields
        .iter()
        .filter(|field| field.filterable)
        .map(|field| json!({ "key": field.key, "label": messages.field_label(resource, field) }))
        .chain(resource.filters.iter().map(|filter| {
            let label = messages.filter_label(resource, &filter.key, &filter.label);
            json!({ "key": filter.key, "label": label })
        }))
        .collect();
    let scopes: Vec<Value> = resource
        .scopes
        .iter()
        .map(|scope| {
            let label = messages.scope_label(resource, &scope.key, &scope.label);
            json!({ "key": scope.key, "label": label })
        })
        .collect();
    let related: Vec<Value> = [
        ("has_many", &resource.has_many),
        ("has_one", &resource.has_one),
    ]
    .into_iter()
    .flat_map(|(kind, associations)| {
        associations.iter().filter_map(move |association| {
            label_of(admin, all, &association.resource).map(|label| {
                json!({
                    "kind": kind,
                    "resource": association.resource,
                    "label": label,
                    "key": association.key,
                })
            })
        })
    })
    .collect();
    let cluster = state
        .active_admin
        .clusters
        .iter()
        .find(|cluster| cluster.resources.contains(&resource.name))
        .map(|cluster| messages.menu_label(&cluster.label));
    json!({
        "key": resource.name,
        "label": messages.resource_label(resource),
        "description": messages.resource_description(resource),
        "group": resource.group.as_deref().map(|group| messages.group_label(group)),
        "cluster": cluster,
        "table": (!resource.repo.custom()).then(|| resource.repo.table()),
        "singleton": resource.singleton,
        "discriminator": resource
            .discriminator
            .as_ref()
            .map(|kind| json!({ "column": kind.column, "value": kind.value })),
        "fields": fields,
        "filters": filters,
        "scopes": scopes,
        "related": related,
    })
}
