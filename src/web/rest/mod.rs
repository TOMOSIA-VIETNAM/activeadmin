//! Versioned JSON endpoints over the panel's resource and write policies.

mod openapi;

use std::{borrow::Cow, collections::HashMap};

use axum::{
    extract::{
        rejection::{JsonRejection, QueryRejection},
        FromRequestParts, Path, Query, State,
    },
    http::{header, request::Parts, StatusCode},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{auth::Admin, error::Error, locale::Lang, records, totals, StationState};
use crate::{resource::relations, Action, Field, Kind, Resource, RestToken, View};

pub(super) const PREFIX: &str = "/api/v1";

pub(super) fn router(state: &StationState) -> Router<StationState> {
    let routes = Router::new()
        .route("/openapi.json", get(openapi::document))
        .route("/resources/{name}", get(list).post(create))
        .route(
            "/resources/{name}/{id}",
            get(show).patch(update).delete(delete),
        );
    match &state.station.tenancy {
        None => routes,
        Some(tenancy) => tenancy
            .tenants
            .iter()
            .fold(Router::new(), |router, tenant| {
                router.nest(
                    &format!("/tenants/{}", tenant.key),
                    routes.clone().with_state(state.in_tenant(tenant)),
                )
            }),
    }
}

struct Client {
    admin: Admin,
    token: RestToken,
}

impl FromRequestParts<StationState> for Client {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &StationState) -> Result<Self, Error> {
        let api = state.station.rest_api.as_ref().ok_or(Error::NotFound)?;
        let mut headers = parts.headers.get_all(header::AUTHORIZATION).iter();
        let (scheme, value) = headers
            .next()
            .and_then(|header| header.to_str().ok())
            .and_then(|header| header.split_once(' '))
            .ok_or(Error::Unauthorized)?;
        if headers.next().is_some()
            || !scheme.eq_ignore_ascii_case("bearer")
            || value.is_empty()
            || !value.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(Error::Unauthorized);
        }
        let token = (api.verify)((&state.identity).into(), value.to_string())
            .await
            .filter(|token| !token.pid.trim().is_empty())
            .ok_or(Error::Unauthorized)?;
        if !(state.station.authorize)(state.identity.clone(), token.pid.clone()).await {
            return Err(Error::Forbidden);
        }
        if token.tenant != state.tenant {
            return Err(Error::NotFound);
        }

        let session = match token.session.as_deref().filter(|id| !id.trim().is_empty()) {
            Some(id) => crate::mfa::fingerprint(id),
            None if state.station.mfa.is_some() => return Err(Error::Unauthorized),
            None => String::new(),
        };
        let lang = Lang::of(state, &parts.headers);
        let admin = Admin::verified(parts, state, token.pid.clone(), lang, &session).await?;
        Ok(Self { admin, token })
    }
}

impl Client {
    fn allows(&self, state: &StationState, resource: &str, action: Action) -> bool {
        state
            .station
            .rest_api
            .as_ref()
            .is_some_and(|api| api.allows(resource, action))
            && self.token.allows(resource, action)
    }

    fn check_scope(&self, state: &StationState, name: &str, action: Action) -> Result<(), Error> {
        let api = state.station.rest_api.as_ref().ok_or(Error::NotFound)?;
        if !api.allows(name, Action::Read) {
            return Err(Error::NotFound);
        }
        if !self.allows(state, name, action) {
            return Err(Error::RestRequest(StatusCode::FORBIDDEN, "rest_api.scope"));
        }
        Ok(())
    }

    async fn resource<'a>(
        &'a self,
        state: &'a StationState,
        name: &str,
        action: Action,
    ) -> Result<Cow<'a, Resource>, Error> {
        self.check_scope(state, name, action)?;
        self.admin.resource(state, name, action).await
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageQuery {
    page: Option<u64>,
    per_page: Option<u64>,
}

async fn list(
    client: Client,
    State(state): State<StationState>,
    Path(name): Path<String>,
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Value>, Error> {
    let resource = client.resource(&state, &name, Action::Read).await?;
    let invalid = || Error::RestRequest(StatusCode::BAD_REQUEST, "rest_api.invalid_query");
    let Query(query) = query.map_err(|_| invalid())?;
    let mut params = HashMap::new();
    if let Some(page) = query.page {
        if page == 0 {
            return Err(invalid());
        }
        params.insert("page".to_string(), page.to_string());
    }
    if let Some(size) = query.per_page {
        if !resource.page_sizes().contains(&size) {
            return Err(invalid());
        }
        params.insert("per_page".to_string(), size.to_string());
    }
    let admin = &client.admin;
    let rows = admin.rows(&state, &resource).await;
    let mut query = records::list_query(&admin.lang, &resource, &params, rows)?;
    records::prepare_query(admin, &state, &resource, &mut query).await?;
    let (mut rows, total, more) = records::fetch_page(&state, &resource, &query).await?;
    relations::load_links(&state.ctx.db, &resource, &mut rows).await?;
    hydrate(admin, &state, &resource, &mut rows).await?;
    Ok(Json(json!({
        "rows": rows.into_iter().map(|row| project(&resource, row, View::Index)).collect::<Vec<_>>(),
        "page": query.page,
        "per_page": query.per_page,
        "total": total,
        "total_pages": total.map(|count| count.div_ceil(query.per_page).max(1)),
        "more": more,
    })))
}

async fn show(
    client: Client,
    State(state): State<StationState>,
    Path((name, id)): Path<(String, String)>,
) -> Result<Json<Value>, Error> {
    let resource = client.resource(&state, &name, Action::Read).await?;
    let id = resource.id(&id).ok_or(Error::NotFound)?;
    let reach = client.admin.rows(&state, &resource).await;
    let mut row = resource
        .repo
        .find(&state.ctx.db, id, &reach)
        .await?
        .filter(|row| !resource.trashed(row))
        .ok_or(Error::NotFound)?;
    relations::load_links_for(
        &state.ctx.db,
        &resource,
        std::slice::from_mut(&mut row),
        false,
    )
    .await?;
    show_row(&client.admin, &state, &resource, row).await
}

type Body = Result<Json<Map<String, Value>>, JsonRejection>;

async fn create(
    client: Client,
    State(state): State<StationState>,
    Path(name): Path<String>,
    input: Body,
) -> Result<(StatusCode, Json<Value>), Error> {
    let resource = client.resource(&state, &name, Action::Create).await?;
    let input = checked(&client.admin.lang, &resource, input, Action::Create)?;
    let row = client.admin.actor(&state).create(&name, &input).await?;
    let reply = show_row(&client.admin, &state, &resource, row).await?;
    Ok((StatusCode::CREATED, reply))
}

async fn update(
    client: Client,
    State(state): State<StationState>,
    Path((name, id)): Path<(String, String)>,
    input: Body,
) -> Result<Json<Value>, Error> {
    let resource = client.resource(&state, &name, Action::Update).await?;
    let input = checked(&client.admin.lang, &resource, input, Action::Update)?;
    let row = client
        .admin
        .actor(&state)
        .update(&name, &id, &input, crate::resource::Write::Patch)
        .await?;
    show_row(&client.admin, &state, &resource, row).await
}

async fn delete(
    client: Client,
    State(state): State<StationState>,
    Path((name, id)): Path<(String, String)>,
) -> Result<StatusCode, Error> {
    client.check_scope(&state, &name, Action::Delete)?;
    client
        .admin
        .actor(&state)
        .delete(&name, &id, false)
        .await
        .map_err(|failure| match failure {
            crate::write::Failure::InUse { ref by, .. }
                if !client.allows(&state, &by.name, Action::Read) =>
            {
                Error::InUseHidden
            }
            other => Error::from(other),
        })?;
    Ok(StatusCode::NO_CONTENT)
}

fn writable(field: &Field, action: Action) -> bool {
    field.writable() && field.through.is_none() && (action != Action::Update || !field.lock_on_edit)
}

fn checked(
    lang: &Lang,
    resource: &Resource,
    input: Body,
    action: Action,
) -> Result<Map<String, Value>, Error> {
    let Json(input) =
        input.map_err(|error| Error::RestRequest(error.status(), "rest_api.invalid_body"))?;
    let versioned = action == Action::Update && resource.lock.is_some();
    let errors: Map<String, Value> = input
        .keys()
        .filter(|key| {
            if key.as_str() == "_version" {
                return !versioned;
            }
            !resource
                .fields
                .iter()
                .any(|field| field.key == **key && writable(field, action))
        })
        .map(|key| {
            (
                key.clone(),
                lang.messages.t("rest_api.unwritable", &[]).into(),
            )
        })
        .collect();
    if !errors.is_empty() {
        return Err(Error::Invalid(errors));
    }
    if versioned && input.get("_version").is_none_or(Value::is_null) {
        return Err(Error::Stale);
    }
    Ok(input)
}

async fn hydrate(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    rows: &mut [Value],
) -> Result<(), Error> {
    records::add_labels(admin, state, resource, rows).await?;
    totals::add(admin, state, resource, rows).await?;
    admin.actor(state).load_through(resource, rows).await?;
    Ok(())
}

async fn show_row(
    admin: &Admin,
    state: &StationState,
    resource: &Resource,
    mut row: Value,
) -> Result<Json<Value>, Error> {
    hydrate(admin, state, resource, std::slice::from_mut(&mut row)).await?;
    Ok(Json(project(resource, row, View::Show)))
}

fn readable(field: &Field, view: View) -> bool {
    (if view == View::Index {
        field.on_index
    } else {
        field.on_show
    }) && !matches!(
        field.kind,
        Kind::Hidden | Kind::Password | Kind::Heading | Kind::Preview
    ) && !field.virtual_input
}

fn project(resource: &Resource, row: Value, view: View) -> Value {
    let mut row = resource.present(row);
    let fields = row.as_object_mut().expect("present returns an object");
    let hidden = fields.remove("_hidden");
    let blank = fields.remove("_blank");
    let named = |mark: &Option<Value>, key: &str| {
        mark.as_ref()
            .and_then(Value::as_array)
            .is_some_and(|keys| keys.iter().any(|name| name == key))
    };
    fields.retain(|key, _| {
        matches!(key.as_str(), "id" | "_version")
            || (!named(&hidden, key)
                && !named(&blank, key)
                && resource
                    .fields
                    .iter()
                    .any(|field| field.key == *key && readable(field, view)))
    });
    row
}
