//! What the interface needs to draw itself.

use std::borrow::Cow;

use axum::{
    extract::State,
    http::{header, HeaderMap},
    routing, Json, Router,
};
use serde_json::{json, Value};

use super::{auth::Admin, locale::Lang, totals, AppState};
use crate::adapters::http::request_context::RequestState;
use activeadmin_core::callout;
use activeadmin_core::menu::{Face, Item, Link, Menu, MenuEntry, Section};
use activeadmin_core::resource::{relations, relations::AssocAction, Resource, Tally};
use activeadmin_core::Action;
use activeadmin_core::{SaveDestination, View};

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/meta", routing::get(meta))
}

/// The panel's text. Public: the sign-in page needs it.
pub(super) async fn locale(State(state): State<AppState>, headers: HeaderMap) -> Json<Value> {
    let lang = Lang::of(&state, &headers);
    let offered: Vec<_> = state
        .active_admin
        .locales
        .iter()
        .map(|code| {
            let name = state.active_admin.translations[code].t("language.name", &[]);
            json!({ "code": code, "name": name })
        })
        .collect();
    let auth = state.active_admin.auth_paths.as_ref().map(|paths| {
        json!({
            "login": paths.login,
            "logout": paths.logout,
        })
    });
    Json(json!({
        "auth": auth,
        "appearance": state.active_admin.appearance.data(),
        "title": state.active_admin.title,
        "locale": lang.code,
        "direction": activeadmin_core::i18n::direction(&lang.code),
        "locales": offered,
        "tenancy": state.active_admin.tenancy.is_some(),
        "messages": lang.messages.0,
    }))
}

pub(super) fn action_data(
    messages: &activeadmin_core::i18n::Messages,
    r: &Resource,
    action: &activeadmin_core::CustomAction,
) -> Value {
    let fields: Vec<_> = action.fields.iter().map(|f| messages.field(r, f)).collect();
    let mut shown = json!({
        "key": action.key,
        "label": messages.action_label(r, &action.key, &action.label),
        "confirm": action.confirm,
        "fields": fields,
    });
    if let Some(icon) = &action.icon {
        shown["icon"] = icon.as_str().into();
    }
    if action.standalone {
        shown["standalone"] = true.into();
    }
    if action.destructive {
        shown["destructive"] = true.into();
    }
    if action.background {
        shown["background"] = true.into();
    }
    if let Some(text) = &action.confirm_text {
        shown["confirm_text"] = text.as_str().into();
    }
    let text =
        |section: &str, written: &str| messages.action_text(r, section, &action.key, written);
    if let Some(written) = &action.description {
        shown["description"] = text("action_descriptions", written).into();
    }
    if let Some(written) = &action.confirm_label {
        shown["confirm_label"] = text("action_confirm_labels", written).into();
    }
    if action.wide {
        shown["wide"] = true.into();
    }
    if action.closes_on_backdrop {
        shown["closes_on_backdrop"] = true.into();
    }
    if let Some(view) = action.view {
        shown["view"] = if view == View::Show { "show" } else { "index" }.into();
    }
    if let Some((parent, key)) = &action.association {
        shown["association"] = json!({ "resource": parent, "key": key });
    }
    shown
}

fn save_destination(destination: &SaveDestination) -> Value {
    match destination {
        SaveDestination::View(View::Index) => json!("index"),
        SaveDestination::View(View::Show) => json!("show"),
        SaveDestination::Edit => json!("edit"),
        SaveDestination::Path(path) => json!({ "path": path }),
        SaveDestination::View(View::Export) => unreachable!("rejected at mount"),
    }
}

/// The resources this user may read, their fields, and what the user may do.
pub(super) async fn meta(
    admin: Admin,
    RequestState(state): RequestState,
) -> ([(header::HeaderName, &'static str); 1], Json<Value>) {
    let messages = &admin.lang.messages;
    let mut readable = Vec::new();
    for resource in &state.active_admin.resources {
        if admin.may(&state, resource, Action::Read).await {
            let theirs = resource.for_user(&state.ctx, &admin.pid).await;
            let theirs = admin.actor(&state).with_through(theirs).await;
            readable.push(totals::visible(&admin, &state, theirs).await);
        }
    }

    let mut creatable = std::collections::HashSet::new();
    for resource in &readable {
        if admin.may(&state, resource, Action::Create).await {
            creatable.insert(resource.name.as_str());
        }
    }
    let developer = super::developer::allowed(&admin, &state).await;
    let mut resources = Vec::new();
    for r in &readable {
        let hidden = admin.hidden_targets(&state, r).await;
        let fields: Vec<_> = r
            .fields
            .iter()
            .map(|f| {
                let mut field = messages.field(r, f);
                // Nothing to link to or filter by.
                if f.target
                    .as_ref()
                    .is_some_and(|t| hidden.contains(t.resource.as_str()))
                {
                    field.target = None;
                    field.filterable = false;
                }
                field.hide_item_targets(&hidden);
                field.can_create = field.can_create
                    && field.writable()
                    && field
                        .target
                        .as_ref()
                        .is_some_and(|target| creatable.contains(target.resource.as_str()));
                if let Some(reference) = field.reference.as_mut() {
                    reference.targets.retain(|target| {
                        readable.iter().any(|candidate| {
                            candidate.name == target.resource
                                && relations::find(&state.active_admin.resources, &target.resource)
                                    .is_some_and(|original| {
                                        !original.fields.iter().any(|f| f.key == target.display)
                                            || candidate
                                                .fields
                                                .iter()
                                                .any(|f| f.key == target.display)
                                    })
                        })
                    });
                }
                let mut shown = json!(field);
                if let Some(reference) = &field.reference {
                    for (target, metadata) in reference.targets.iter().zip(
                        shown["reference"]["targets"]
                            .as_array_mut()
                            .into_iter()
                            .flatten(),
                    ) {
                        if let Some(resource) = readable
                            .iter()
                            .find(|resource| resource.name == target.resource)
                        {
                            metadata["label"] = messages.resource_label(resource).into();
                        }
                    }
                }
                if let Some(tally) = &f.tally {
                    shown["tally"] = linked(&state, r, tally);
                }
                shown
            })
            .collect();
        let has_many = shown_associations(&admin, &state, &r.has_many, &readable).await;
        let has_one = shown_associations(&admin, &state, &r.has_one, &readable).await;
        let mut actions = Vec::new();
        let mut row_actions = Vec::new();
        for (at, action) in r.actions.iter().enumerate() {
            if !action.follow_up
                && admin.may(&state, r, action.requires).await
                && action.allows(&state.ctx, &admin.pid).await
            {
                let mut shown = action_data(messages, r, action);
                let group = r.action_dividers.partition_point(|start| *start <= at);
                if group > 0 {
                    shown["group"] = group.into();
                }
                if r.row_actions.contains(&action.key) {
                    row_actions.push(&action.key);
                }
                actions.push(shown);
            }
        }
        let scopes: Vec<_> = r
            .scopes
            .iter()
            .map(|s| {
                let mut scope =
                    json!({ "key": s.key, "label": messages.scope_label(r, &s.key, &s.label) });
                if let Some(columns) = r.columns_of_scope(&s.key) {
                    scope["columns"] = json!(columns);
                }
                scope
            })
            .collect();
        let filters: Vec<_> = r
            .filters
            .iter()
            .map(|f| {
                let choices: Option<Vec<_>> = f.choices.as_ref().map(|all| {
                    all.iter()
                        .map(|c| {
                            let label = messages.option_label(r, &f.key, &c.value, &c.label);
                            json!({ "value": c.value, "label": label })
                        })
                        .collect()
                });
                let label = messages.filter_label(r, &f.key, &f.label);
                let mut filter = json!({
                    "key": f.key,
                    "label": label,
                    "choices": choices,
                    "many": f.many,
                    "default": f.default,
                    "when": f.when,
                });
                if let Some(icon) = &f.icon {
                    filter["icon"] = json!(icon);
                }
                filter
            })
            .collect();
        let sections: Vec<_> = r
            .sections
            .iter()
            .map(|s| {
                if !s.visible {
                    return Value::Null;
                }
                let mut section = json!({
                    "label": messages.section_label(r, &s.label),
                    "tab": s.tab,
                    "side": s.side,
                });
                if let Some(key) = &s.key {
                    section["key"] = key.as_str().into();
                }
                if let Some(description) = &s.description {
                    section["description"] = messages
                        .action_text(
                            r,
                            "section_descriptions",
                            s.key.as_deref().unwrap_or(&s.label),
                            description,
                        )
                        .into();
                }
                if s.deferred() {
                    section["loading"] = json!(s.loading);
                }
                if s.step {
                    section["step"] = true.into();
                }
                if s.start {
                    section["start"] = true.into();
                }
                section
            })
            .collect();
        let field_cards: Vec<_> = r
            .field_cards
            .iter()
            .enumerate()
            .map(|(index, card)| {
                // Its title says something about the fields this user can't see.
                if !r.fields.iter().any(|f| f.card == Some(index)) {
                    return Value::Null;
                }
                json!({
                    "label": messages.section_label(r, &card.label),
                    "description": card.description.as_deref().map(|written| {
                        messages.action_text(r, "section_descriptions", &card.label, written)
                    }),
                })
            })
            .collect();
        let update = admin.may(&state, r, Action::Update).await;
        let create = creatable.contains(r.name.as_str());
        // A new record can't be given a link they may not choose.
        let choosable = |key: &str| {
            !r.fields.iter().any(|f| {
                f.key == key
                    && f.target
                        .as_ref()
                        .is_some_and(|t| hidden.contains(t.resource.as_str()))
            })
        };
        let duplicate = r.copied_fields().filter(|_| create).map(|mut keys| {
            keys.retain(|key| choosable(key));
            keys
        });
        let prefill: Vec<_> = r
            .prefilled_fields()
            .filter(|key| create && choosable(key))
            .collect();
        let bulk: Vec<_> = r.bulk_fields().filter(|_| update).collect();
        let export = r.exportable.then(|| {
            let columns: Vec<_> = std::iter::once(json!({ "key": "id", "label": "ID" }))
                .chain(
                    r.exported()
                        // A declared `id` field is already there.
                        .filter(|f| f.key != "id")
                        .map(|f| json!({ "key": f.key, "label": messages.field_label(r, f) })),
                )
                .collect();
            json!({ "formats": r.export_formats, "columns": columns })
        });
        let mut metadata = json!({
            "bulk": bulk,
            "duplicate": duplicate,
            "prefill": prefill,
            "confirm_on_save": r.confirm_on_save,
            "name": r.name,
            "click_row_to_view": state.active_admin.click_row_to_view,
            "label": messages.resource_label(r),
            "editor_url": state.editor_links.get(&r.name),
            "group": r.group.as_deref().map(|g| messages.group_label(g)),
            "icon": r.icon,
            "in_menu": !r.hidden_from_menu && !state.active_admin.clusters.iter().any(|cluster| cluster.resources.contains(&r.name)),
            "fields": fields,
            "mobile_card": r.mobile_card_fields(),
            "row_controls": r.row_controls.unwrap_or(state.active_admin.row_controls),
            "row_actions": row_actions,
            "sections": sections,
            "section_nav": r.section_nav,
            "has_many": has_many,
            "actions": actions,
            "scopes": scopes,
            "default_scope": r.default_scope,
            "without_all": r.without_all,
            "filters": filters,
            "defer_filters": r.defer_filters,
            "refresh_every_ms": r.refresh_every.map(|interval| interval.as_millis() as u64),
            "exportable": r.exportable,
            "sort": r
                .starting_sort()
                .into_iter()
                .map(|(key, descending)| json!({ "key": key, "descending": descending }))
                .collect::<Vec<_>>(),
            "per_page": r.page_size(),
            "density": state.density,
            "page_sizes": r.page_sizes(),
            "after_create": r.after_create.as_ref().map(save_destination),
            "after_update": r.after_update.as_ref().map(save_destination),
            "empty_state": messages
                .empty_state(r)
                .map(|(title, text)| json!({ "title": title, "text": text })),
            "callouts": callout::visible(&r.callouts, &state.ctx, &admin.pid).await,
            "history": state.active_admin.history.is_some(),
            "trash": r.trash.is_some(),
            "undo_seconds": r.undo_seconds,
            "can": {
                "create": create,
                "update": update,
                "delete": admin.may(&state, r, Action::Delete).await,
            },
        });
        if let Some(parent) = r.nested_in.as_ref().filter(|parent| {
            !hidden.contains(parent.resource.as_str())
                && r.fields.iter().any(|f| f.key == parent.key)
        }) {
            metadata["nested_in"] = json!(parent);
        }
        // Set apart: `json!` can't take many more keys.
        metadata["searches"] = r.searches().into();
        metadata["ranked"] = r.ranks().into();
        if let Some(color) = &r.color {
            metadata["color"] = color.as_str().into();
        }
        if let Some(hotkey) = &r.hotkey {
            metadata["hotkey"] = hotkey.as_str().into();
        }
        for (key, controls) in [
            ("show_controls", &r.show_controls),
            ("index_controls", &r.index_controls),
            ("edit_controls", &r.edit_controls),
        ] {
            if let Some(controls) = controls {
                metadata[key] =
                    json!(super::page_controls::present(&admin, &state, controls, &actions).await);
            }
        }
        metadata["dynamic_filters"] = json!(r.dynamic_filters);
        metadata["infinite_scroll"] = json!(r.infinite_scroll);
        let groups: Vec<_> = r
            .group_by
            .iter()
            .filter(|key| r.fields.iter().any(|field| field.key == **key))
            .collect();
        metadata["default_group"] =
            json!(r.default_group.as_ref().filter(|key| groups.contains(key)));
        metadata["group_by"] = json!(groups);
        if r.has_expanded_fields() {
            metadata["expand_row"] = true.into();
        }
        if !r.slots.is_empty() {
            metadata["slots"] = json!(r
                .slots
                .iter()
                .map(|(place, key)| json!({ "place": place.place(), "key": key }))
                .collect::<Vec<_>>());
        }
        if r.grid.is_some() {
            metadata["grid"] = json!({ "default": r.default_grid });
        }
        if create && r.csv_import_fields().next().is_some() {
            metadata["importable"] = true.into();
        }
        if r.comments.is_some() {
            metadata["comments"] = true.into();
        }
        if r.impersonate.is_some() {
            metadata["impersonate"] = true.into();
        }
        if developer {
            metadata["raw"] = true.into();
        }
        if !field_cards.is_empty() {
            metadata["field_cards"] = field_cards.into();
        }
        if let Some(at) = r.headers.first() {
            metadata["header_after"] = (*at).into();
        }
        if r.calendar_fields().is_some() {
            metadata["calendar"] = true.into();
        }
        if let Some(field) = r.timeline_field() {
            metadata["timeline"] = json!({ "field": field.key, "kind": field.kind });
        }
        if let Some(field) = r.kanban_field() {
            metadata["kanban"] = json!({
                "field": field.key,
                "movable": field.writable() && !field.lock_on_edit,
            });
        }
        if let Some(field) = r.tree_parent() {
            let ordered = r.tree.as_ref().and_then(|tree| tree.order.as_ref());
            metadata["tree"] = json!({
                "parent": field.key,
                "movable": update && field.writable() && !field.lock_on_edit,
                "ordered": ordered.is_some_and(|key| {
                    r.fields.iter().any(|f| &f.key == key && f.writable() && !f.lock_on_edit)
                }),
                "default": r.default_view_type.as_deref() == Some("tree"),
            });
        }
        if r.map.is_some() {
            metadata["map"] = json!({ "default": r.default_map });
        }
        if !r.view_types.is_empty() {
            let items = r.view_types.iter().filter_map(|key| {
                let (_, label) = state.active_admin.view_types.iter().find(|(name, _)| name == key)?;
                let message = format!("view_types.{key}");
                let local = messages.t(&message, &[]);
                Some(json!({ "key": key, "label": if local == message { label } else { &local } }))
            }).collect::<Vec<_>>();
            let split = r.view_types.iter().any(|key| key == "split")
                && !items.iter().any(|item| item["key"] == "split");
            if split {
                metadata["split_view"] =
                    json!({ "default": r.default_view_type.as_deref() == Some("split") });
            }
            if !items.is_empty() {
                let default = r
                    .default_view_type
                    .as_deref()
                    .filter(|key| !(split && *key == "split"));
                metadata["custom_views"] = json!({ "items": items, "default": default });
            }
        }
        metadata["has_one"] = json!(has_one);
        metadata["export"] = json!(export);
        metadata["singleton"] = r.singleton.into();
        if let Some(key) = &r.date_hierarchy {
            metadata["date_hierarchy"] = key.clone().into();
        }
        if r.versions.is_some() && state.active_admin.versions.is_some() {
            metadata["versions"] = true.into();
        }
        if let Some((status, _)) = &r.drafts {
            let may = match &r.publisher {
                Some(gate) => gate.passes(&state.ctx, &admin.pid).await,
                None => true,
            };
            metadata["drafts"] = json!({ "status": status, "can_publish": may });
        }
        if let Some(time) = r
            .lockable
            .filter(|_| state.active_admin.edit_locks.is_some() && update)
        {
            metadata["lock_seconds"] = time.as_secs().into();
        }
        if let Some(after) = r.autosave.filter(|_| update) {
            let fields: Vec<&str> = r
                .fields
                .iter()
                .filter(|field| Resource::autosaves(field))
                .map(|field| field.key.as_str())
                .collect();
            metadata["autosave"] = json!({ "after": after.as_millis() as u64, "fields": fields });
        }
        if state.active_admin.saved_views.is_some() {
            metadata["views"] = json!({ "share": update });
        }
        metadata["reorderable_columns"] = r.reorderable_columns.into();
        if let Some(field) = r.position_field().filter(|_| update) {
            metadata["position"] = field.key.clone().into();
        }
        if let Some(description) = messages.resource_description(r) {
            metadata["description"] = description.into();
        }
        resources.push(metadata);
    }
    let mut dashboard = false;
    for card in &state.active_admin.cards {
        if card
            .resource()
            .is_none_or(|name| readable.iter().any(|r| r.name == name))
            && card.visible_to(&state.ctx, &admin.pid).await
        {
            dashboard = true;
            break;
        }
    }
    let mut pages = Vec::new();
    for page in &state.active_admin.pages {
        if page
            .visible_in(&state.active_admin.pages, &state.ctx, &admin.pid)
            .await
        {
            let mut entry = json!({
                "key": page.key,
                "label": messages.page_label(&page.key, &page.label),
                "group": page.group.as_deref().map(|g| messages.group_label(g)),
                "icon": page.icon,
            });
            if !page.breadcrumbs.is_empty() {
                entry["breadcrumbs"] = json!(activeadmin_core::breadcrumb::json(
                    &page.breadcrumbs,
                    messages
                ));
            }
            if let Some(parent) = &page.parent {
                entry["parent"] = parent.as_str().into();
            }
            if page.form.is_some() {
                entry["form"] = true.into();
            }
            if page.has_subpages(&state.active_admin.pages) {
                entry["navigation"] = true.into();
            }
            pages.push(entry);
        }
    }
    let mut dashboards = Vec::new();
    for board in &state.active_admin.dashboards {
        if board.visible_to(&state.ctx, &admin.pid).await {
            dashboards.push(json!({
                "key": board.key,
                "label": messages.dashboard_label(&board.key, &board.label),
                "description": board.description.as_deref().map(|text| messages.dashboard_description(&board.key, text)),
                "group": board.group.as_deref().map(|g| messages.group_label(g)),
                "icon": board.icon,
            }));
        }
    }
    let search = readable.iter().any(|r| r.global_search && r.searches());
    let profile = match &state.active_admin.user_profile {
        Some(lookup) => lookup(state.identity.clone(), admin.pid.clone()).await,
        None => None,
    };
    let name = profile
        .as_ref()
        .map(|profile| profile.name.trim())
        .filter(|name| !name.is_empty());
    let user = match (name, &state.active_admin.user_name) {
        (Some(name), _) => Some(name.to_string()),
        (None, Some(lookup)) => lookup(state.ctx.clone(), admin.pid.clone()).await,
        (None, None) => None,
    };
    let impersonating = match &admin.impersonation {
        Some(token) => {
            let name = match &state.active_admin.user_name {
                Some(lookup) => lookup(state.ctx.clone(), token.target.clone()).await,
                None => None,
            };
            json!({
                "pid": token.target,
                "name": name.unwrap_or_else(|| token.target.clone()),
            })
        }
        None => Value::Null,
    };
    let staff_role = state
        .active_admin
        .staff_role_of(&state.identity, &admin.pid)
        .await;
    let two_step = match state.active_admin.mfa {
        Some(_) => Some(json!({
            "enabled": super::mfa::enabled(&state, &admin.pid).await,
            "required": state.active_admin.mfa_required,
        })),
        None => None,
    };
    let mut body = json!({
        "mfa": two_step,
        "hotkeys": state.active_admin.hotkeys,
        "roles": super::roles::manages(&state, &admin.pid).await,
        "status_page": state.active_admin.shows_status(&state.ctx, &admin.pid, staff_role).await,
        "staff_role": staff_role,
        "user_avatar": profile.as_ref().and_then(activeadmin_core::Profile::avatar_url),
        "audit_log": state.active_admin.shows_audit_log(&state.ctx, &admin.pid).await,
        "webhook_log": state.active_admin.shows_webhook_log(&state.ctx, &admin.pid).await,
        "title": state.active_admin.title,
        "layout": state.active_admin.layout,
        "breadcrumbs": state.active_admin.breadcrumbs.as_deref().map(|crumbs| activeadmin_core::breadcrumb::json(crumbs, messages)),
        "callouts": callout::visible(&state.active_admin.callouts, &state.ctx, &admin.pid).await,
        "display": state.active_admin.display().json(),
        "home": state.active_admin.home,
        "notice_timeout": state.active_admin.notice_timeout.map(|t| t.as_millis() as u64),
        "user": user,
        "impersonating": impersonating,
        "search": search,
        "pages": pages,
        "dashboards": dashboards,
        "resources": resources,
        "dashboard": dashboard,
    });
    if let Some(route) = &state.active_admin.embed_route {
        body["embed"] = route.as_str().into();
    }
    let clusters: Vec<_> = state
        .active_admin
        .clusters
        .iter()
        .filter_map(|cluster| {
            let members: Vec<_> = cluster
                .resources
                .iter()
                .filter(|name| readable.iter().any(|resource| &resource.name == *name))
                .collect();
            (!members.is_empty()).then(|| {
                json!({
                    "key": cluster.key,
                    "label": messages.menu_label(&cluster.label),
                    "resources": members,
                })
            })
        })
        .collect();
    if !clusters.is_empty() {
        body["clusters"] = json!(clusters);
    }
    if state.active_admin.notifications.is_some() {
        body["notifications"] = true.into();
    }
    if state.active_admin.realtime.is_some() {
        body["realtime"] = true.into();
    }
    if developer {
        body["developer_tools"] = true.into();
    }
    if let Some(assistant) = &state.active_admin.assistant {
        let resources: Vec<_> = readable
            .iter()
            .filter(|resource| assistant.fields(&resource.name).is_some())
            .map(|resource| &resource.name)
            .collect();
        body["assistant"] = json!({ "resources": resources });
    }
    if let Some(menu) = &state.active_admin.menu {
        body["menu"] = sidebar(menu, &admin, &state, &readable, &body).await;
    } else if let Some(menu) = &state.active_admin.menu_extension {
        body["menu_extension"] = sidebar(menu, &admin, &state, &readable, &body).await;
    }
    if state.active_admin.profile_menu.is_some() || state.active_admin.header_menu.is_some() {
        let messages = &admin.lang.messages;
        if let Some(menu) = &state.active_admin.profile_menu {
            body["profile"] = bar(&admin, &state, messages, menu.links()).await;
        }
        if let Some(menu) = &state.active_admin.header_menu {
            body["header"] = bar(&admin, &state, messages, menu.links()).await;
        }
    }
    ([(header::CACHE_CONTROL, "private, no-store")], Json(body))
}

/// The declared sidebar, with anything this user may not see left out.
async fn sidebar(
    menu: &Menu,
    admin: &Admin,
    state: &AppState,
    readable: &[Cow<'_, Resource>],
    body: &Value,
) -> Value {
    let messages = &admin.lang.messages;
    let mut shown = Vec::new();
    for entry in menu.entries() {
        match entry {
            MenuEntry::Link(link) => {
                if let Some(row) = link_row(admin, state, readable, body, messages, link).await {
                    shown.push(row);
                }
            }
            MenuEntry::Section(section) => {
                if let Some(heading) =
                    heading(admin, state, readable, body, messages, section).await
                {
                    shown.push(heading);
                }
            }
        }
    }
    json!(shown)
}

async fn heading(
    admin: &Admin,
    state: &AppState,
    readable: &[Cow<'_, Resource>],
    body: &Value,
    messages: &activeadmin_core::i18n::Messages,
    section: &Section,
) -> Option<Value> {
    if !section.shown(&state.ctx, &admin.pid).await {
        return None;
    }
    let mut items = Vec::new();
    for item in &section.items {
        if let Some(row) = item_row(admin, state, readable, body, messages, item).await {
            items.push(row);
        }
    }
    if items.is_empty() {
        return None;
    }
    let mut heading = json!({
        "key": section.label,
        "label": messages.group_label(&section.label),
        "items": items,
    });
    if section.nested {
        heading["group"] = true.into();
    }
    if let Some(icon) = &section.icon {
        heading["icon"] = icon.as_str().into();
    }
    if section.collapsed {
        heading["collapsed"] = true.into();
    }
    Some(heading)
}

fn item_row<'a>(
    admin: &'a Admin,
    state: &'a AppState,
    readable: &'a [Cow<'a, Resource>],
    body: &'a Value,
    messages: &'a activeadmin_core::i18n::Messages,
    item: &'a Item,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<Value>> + Send + 'a>> {
    Box::pin(async move { item_row_inner(admin, state, readable, body, messages, item).await })
}

async fn item_row_inner(
    admin: &Admin,
    state: &AppState,
    readable: &[Cow<'_, Resource>],
    body: &Value,
    messages: &activeadmin_core::i18n::Messages,
    item: &Item,
) -> Option<Value> {
    if !item.shown(&state.ctx, &admin.pid).await {
        return None;
    }
    if let Some(group) = item.group() {
        return heading(admin, state, readable, body, messages, group).await;
    }
    if let Some(key) = item.slot() {
        return Some(json!({ "slot": key }));
    }
    if let Some(link) = item.link() {
        return link_row(admin, state, readable, body, messages, link).await;
    }
    let present = item
        .resource()
        .is_some_and(|name| readable.iter().any(|resource| resource.name == name))
        || item.page().is_some_and(|key| listed(body, "pages", key))
        || item
            .dashboard()
            .is_some_and(|key| listed(body, "dashboards", key))
        || item
            .action()
            .is_some_and(|(resource, key)| listed_action(body, resource, key));
    if !present {
        return None;
    }
    let mut row = json!({});
    if let Some(name) = item.resource() {
        row["resource"] = name.into();
    } else if let Some(key) = item.page() {
        row["page"] = key.into();
    } else if let Some(key) = item.dashboard() {
        row["dashboard"] = key.into();
    } else if let Some((resource, key)) = item.action() {
        row["resource"] = resource.into();
        row["action"] = key.into();
    }
    adorn(
        admin,
        state,
        readable,
        body,
        messages,
        &mut row,
        item.face(),
    )
    .await;
    Some(row)
}

async fn link_row(
    admin: &Admin,
    state: &AppState,
    readable: &[Cow<'_, Resource>],
    body: &Value,
    messages: &activeadmin_core::i18n::Messages,
    link: &Link,
) -> Option<Value> {
    if !link.shown(&state.ctx, &admin.pid).await {
        return None;
    }
    let mut row = link_item(messages, link);
    adorn(
        admin,
        state,
        readable,
        body,
        messages,
        &mut row,
        Some(&link.face),
    )
    .await;
    Some(row)
}

async fn adorn(
    admin: &Admin,
    state: &AppState,
    readable: &[Cow<'_, Resource>],
    body: &Value,
    messages: &activeadmin_core::i18n::Messages,
    row: &mut Value,
    face: Option<&Face>,
) {
    let Some(face) = face else { return };
    if let Some(icon) = &face.icon {
        row["icon"] = icon.as_str().into();
    }
    if let Some(color) = &face.color {
        row["color"] = color.as_str().into();
    }
    if let Some(hotkey) = &face.hotkey {
        row["hotkey"] = hotkey.as_str().into();
    }
    if face.children.is_empty() {
        return;
    }
    let mut children = Vec::new();
    for child in &face.children {
        if let Some(row) = item_row(admin, state, readable, body, messages, child).await {
            children.push(row);
        }
    }
    if !children.is_empty() {
        row["items"] = json!(children);
    }
}

async fn bar(
    admin: &Admin,
    state: &AppState,
    messages: &activeadmin_core::i18n::Messages,
    links: &[Link],
) -> Value {
    let mut shown = Vec::new();
    for link in links {
        if link.shown(&state.ctx, &admin.pid).await {
            let mut row = link_item(messages, link);
            if let Some(icon) = &link.face.icon {
                row["icon"] = icon.as_str().into();
            }
            if let Some(color) = &link.face.color {
                row["color"] = color.as_str().into();
            }
            if let Some(hotkey) = &link.face.hotkey {
                row["hotkey"] = hotkey.as_str().into();
            }
            shown.push(row);
        }
    }
    json!(shown)
}

fn listed_action(body: &Value, resource: &str, key: &str) -> bool {
    body["resources"].as_array().is_some_and(|rows| {
        rows.iter().any(|row| {
            row["name"] == resource
                && row["actions"].as_array().is_some_and(|actions| {
                    actions
                        .iter()
                        .any(|action| action["key"] == key && action["standalone"] == true)
                })
        })
    })
}

fn listed(body: &Value, key: &str, name: &str) -> bool {
    body[key]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|row| row["key"] == name))
}

fn link_item(
    messages: &activeadmin_core::i18n::Messages,
    link: &activeadmin_core::menu::Link,
) -> Value {
    json!({
        "label": messages.menu_label(&link.label),
        "href": link.href,
        "external": link.external,
    })
}

/// Associations this user may see, with the actions a rule still allows.
async fn shown_associations(
    admin: &Admin,
    state: &AppState,
    relations: &[relations::HasMany],
    readable: &[Cow<'_, Resource>],
) -> Vec<Value> {
    let mut shown = Vec::new();
    for relation in relations {
        let listed = readable.iter().any(|other| {
            other.name == relation.resource
                && other.fields.iter().any(|field| field.key == relation.key)
        });
        if !listed
            || !relation
                .permits(&state.ctx, &admin.pid, AssocAction::View)
                .await
        {
            continue;
        }
        let mut entry = json!({
            "resource": relation.resource,
            "key": relation.key,
        });
        if relation.lazy {
            entry["lazy"] = true.into();
        }
        if relation.attachable {
            entry["attachable"] = true.into();
        }
        if relation.expandable_on_index {
            entry["expandable_on_index"] = true.into();
        }
        if let Some(nested) = relation.nested {
            entry["nested"] = json!({ "limit": nested.limit });
        }
        if relation.rule.is_some() {
            entry["can"] = json!({
                "create": relation.permits(&state.ctx, &admin.pid, AssocAction::Create).await,
                "attach": relation.permits(&state.ctx, &admin.pid, AssocAction::Attach).await,
                "detach": relation.permits(&state.ctx, &admin.pid, AssocAction::Detach).await,
                "destroy": relation.permits(&state.ctx, &admin.pid, AssocAction::Destroy).await,
            });
        }
        shown.push(entry);
    }
    shown
}

/// Where a figure leads: the list of what's counted if it can be filtered down
/// to it, else the record's own page if that lists them.
fn linked(state: &AppState, owner: &Resource, tally: &Tally) -> Value {
    let filterable =
        relations::find(&state.active_admin.resources, &tally.resource).is_some_and(|child| {
            child
                .fields
                .iter()
                .any(|f| f.key == tally.key && f.filterable)
        });
    let listed = owner
        .has_many
        .iter()
        .any(|m| m.resource == tally.resource && m.key == tally.key);
    let to = if filterable {
        Some("list")
    } else {
        listed.then_some("record")
    };
    json!({ "resource": tally.resource, "key": tally.key, "to": to })
}
