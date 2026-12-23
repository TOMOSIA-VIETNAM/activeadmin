//! `Field::through`: a column of the record another field points at, read and
//! written on behalf of a user.
//!
//! Reading fetches a whole page at once. Writing changes the other record the
//! way its own resource would, checks, hooks and history included, and saves
//! both together or neither (see [`Actor::update`]).

use std::{borrow::Cow, collections::HashMap};

use sea_orm::{
    sea_query::{Alias, Expr, ExprTrait},
    Condition, DbErr,
};
use serde_json::{Map, Value};

use super::{Actor, Failure};
use crate::{
    repo::{Filter, Query},
    resource::{relations, FieldOrder, Through},
    Action, Field, Id, Kind, Resource, Rows,
};

/// What a save asks to change on the record a `through` field follows.
pub(super) struct Edit {
    /// The other resource.
    pub resource: String,
    pub id: Id,
    /// The new values, by its columns.
    pub values: Map<String, Value>,
    /// The fields asking for them: `(key, column)`.
    pub fields: Vec<(String, String)>,
}

impl Actor<'_> {
    /// The resource a `belongs_to` field of `resource` points at.
    fn followed(&self, resource: &Resource, through: &Through) -> Option<&Resource> {
        let target = resource
            .fields
            .iter()
            .find(|f| f.key == through.key)?
            .target
            .as_ref()?;
        relations::find(&self.active_admin.resources, &target.resource)
    }

    /// `resource` without the `through` fields this user may not have: those of
    /// a resource they may not read, or a column of it they may not see. The
    /// rest can only be edited by one who may edit the other resource.
    pub(crate) async fn with_through<'r>(&self, resource: Cow<'r, Resource>) -> Cow<'r, Resource> {
        let mut denied = Vec::new();
        let mut locked = Vec::new();
        let mut unsortable = Vec::new();
        for field in &resource.fields {
            if matches!(field.field_order, Some(FieldOrder::Display))
                && self.display_target(field).await.is_none()
            {
                unsortable.push(field.key.clone());
            }
            let Some(through) = &field.through else {
                continue;
            };
            let key = field.key.clone();
            let Some(linked) = self.followed(&resource, through) else {
                denied.push(key);
                continue;
            };
            let sees = linked.for_user(self.ctx, self.pid).await;
            if !self.may(linked, Action::Read).await
                || !sees.fields.iter().any(|f| f.key == through.column)
            {
                denied.push(key);
            } else if !field.readonly && !self.may(linked, Action::Update).await {
                locked.push(key);
            }
        }
        if denied.is_empty() && locked.is_empty() && unsortable.is_empty() {
            return resource;
        }
        let mut theirs = resource.into_owned();
        theirs.fields.retain(|f| !denied.contains(&f.key));
        for field in &mut theirs.fields {
            field.readonly |= locked.contains(&field.key);
            if unsortable.contains(&field.key) {
                field.sortable = false;
                field.field_order = None;
            }
        }
        theirs.sort.retain(|(key, _)| !unsortable.contains(key));
        Cow::Owned(theirs)
    }

    async fn display_target(&self, field: &Field) -> Option<&Resource> {
        let target = field.target.as_ref()?;
        let linked = relations::find(&self.active_admin.resources, &target.resource)?;
        if !self.may(linked, Action::Read).await {
            return None;
        }
        let theirs = linked.for_user(self.ctx, self.pid).await;
        let hidden = linked
            .fields
            .iter()
            .any(|field| field.key == target.display)
            && !theirs
                .fields
                .iter()
                .any(|field| field.key == target.display);
        (!hidden).then_some(linked)
    }

    /// Put each row's values of other records in it.
    pub(crate) async fn load_through(
        &self,
        resource: &Resource,
        rows: &mut [Value],
    ) -> Result<(), DbErr> {
        for field in &resource.fields {
            let Some(through) = &field.through else {
                continue;
            };
            let Some(linked) = self.followed(resource, through) else {
                continue;
            };
            let mut ids: Vec<Id> = rows
                .iter()
                .filter_map(|row| resource.repo.read_id(&through.key, row))
                .collect();
            ids.sort_unstable();
            ids.dedup();
            if ids.is_empty() {
                continue;
            }
            // What the user may reach there, without what's in its trash.
            let reach = self.rows(linked).await;
            let among = linked.listed(linked.live(&reach));
            let limit = ids.len() as u64;
            let found: HashMap<Id, Value> = linked
                .repo
                .pick(&self.ctx.db, Some(ids), limit, &among)
                .await?
                .into_iter()
                .filter_map(|row| Some((linked.row_id(&row)?, row[&through.column].clone())))
                .collect();
            for row in rows.iter_mut() {
                let key = resource.repo.read_id(&through.key, row);
                let value = key.and_then(|id| found.get(&id));
                row[&field.key] = value.cloned().unwrap_or(Value::Null);
            }
        }
        Ok(())
    }

    /// The other resource a `through` field follows, and the rows of it that
    /// count for this user: those they may reach, not in the trash.
    async fn reached<'r>(
        &self,
        resource: &'r Resource,
        key: &str,
    ) -> Option<(&'r Through, &Resource, Rows)> {
        let through = resource
            .fields
            .iter()
            .find(|f| f.key == key)?
            .through
            .as_ref()?;
        let linked = self.followed(resource, through)?;
        let reach = self.rows(linked).await;
        let among = linked.listed(linked.live(&reach));
        Some((through, linked, among))
    }

    /// Make `query` ask the database for what other records hold, where it
    /// names a `through` field or a searchable `belongs_to`: to order by, to
    /// filter by and to search in.
    ///
    /// Each is a test on the table of the record followed, with the rows this
    /// user may reach, so a record they can't reach is as good as blank. A
    /// resource without any such field is left as it is.
    ///
    /// `resource` is as [`Actor::with_through`] leaves it, so that nothing is
    /// asked of a column they may not see.
    pub(crate) async fn through_query(
        &self,
        resource: &Resource,
        query: &mut Query,
    ) -> Result<(), DbErr> {
        resource
            .apply_search_ids(query, self.ctx, self.pid, self.tenant, self.searched)
            .await?;
        let table = resource.repo.table();
        for (key, _) in &query.sort {
            let Some(field) = resource.fields.iter().find(|field| {
                &field.key == key && matches!(field.field_order, Some(FieldOrder::Display))
            }) else {
                continue;
            };
            let Some(target) = &field.target else {
                continue;
            };
            let value = match self.display_target(field).await {
                Some(related) => {
                    let reach = self.rows(related).await;
                    let among = related.listed(related.live(&reach));
                    let order = related.repo.column_of(
                        &target.display,
                        field.column_name(),
                        &table,
                        &among,
                    )?;
                    crate::repo::subquery_value(order)
                }
                None => Expr::val(Option::<String>::None),
            };
            query.order_values.insert(key.clone(), value);
        }
        let backend = self.ctx.db.get_database_backend();
        // The rows pointing at one of the records that pass `filter`.
        let pointing = |through: &Through, ids| {
            let key = (Alias::new(&table), Alias::new(&through.key));
            Condition::all().add(Expr::col(key).in_subquery(ids))
        };
        for (name, _) in query.sort.clone() {
            if let Some((through, linked, among)) = self.reached(resource, &name).await {
                let order = linked
                    .repo
                    .column_of(&through.column, &through.key, &table, &among)?;
                query
                    .order_values
                    .insert(name, crate::repo::subquery_value(order));
            }
        }
        for (name, filter) in std::mem::take(&mut query.filters) {
            let Some((through, linked, among)) = self.reached(resource, &name).await else {
                query.filters.push((name, filter));
                continue;
            };
            let ids = linked
                .repo
                .ids_where(backend, &through.column, &filter, &among)?;
            query
                .filters
                .push((name, Filter::Matches(pointing(through, ids))));
        }
        let text = query.search.as_ref().map(|(text, _)| text.clone());
        if let Some(text) = text {
            let searched = resource.fields.iter().filter(|f| f.searchable);
            for field in searched.clone().filter(|f| f.through.is_some()) {
                let Some((through, linked, among)) = self.reached(resource, &field.key).await
                else {
                    continue;
                };
                let contains = Filter::Contains(text.clone());
                let ids = linked
                    .repo
                    .ids_where(backend, &through.column, &contains, &among)?;
                query.search_also.push(pointing(through, ids));
            }
            let in_column = |key: &str, ids| {
                let column = (Alias::new(&table), Alias::new(key));
                Condition::all().add(Expr::col(column).in_subquery(ids))
            };
            for field in searched.filter(|f| f.kind == Kind::BelongsTo) {
                let Some(target) = &field.target else {
                    continue;
                };
                let Some(linked) = self.display_target(field).await else {
                    continue;
                };
                let reach = self.rows(linked).await;
                let among = linked.listed(linked.live(&reach));
                let contains = Filter::Contains(text.clone());
                let ids = linked
                    .repo
                    .ids_where(backend, &target.display, &contains, &among)?;
                query.search_also.push(in_column(field.column_name(), ids));
            }
            // A query with nowhere left to look must not come back as every row.
            let nowhere = query
                .search
                .as_ref()
                .is_some_and(|(_, columns)| columns.is_empty())
                && query.search_also.is_empty();
            if nowhere {
                query
                    .search_also
                    .push(Condition::all().add(Expr::val(1).eq(0)));
            }
        }
        Ok(())
    }

    /// Take the values of other records out of validated `input`, which has
    /// them under fields of `resource` that aren't columns of its table, and
    /// say what to change where. Only what `sent` named and differs from
    /// `before`, as read with [`Actor::load_through`], counts: a form sends
    /// everything back.
    pub(super) fn take_through(
        &self,
        resource: &Resource,
        sent: &Map<String, Value>,
        input: &mut Map<String, Value>,
        before: &Value,
    ) -> Result<Vec<Edit>, Failure> {
        let mut edits: Vec<Edit> = Vec::new();
        let mut errors = Map::new();
        for field in resource.fields.iter().filter(|f| f.through.is_some()) {
            let Some(through) = &field.through else {
                continue;
            };
            let value = input.remove(&field.key);
            let (Some(value), Some(asked)) = (value, sent.get(&field.key)) else {
                continue;
            };
            let parsed = field.parsed(asked);
            if field.unchanged(parsed.as_ref().unwrap_or(asked), &before[&field.key]) {
                continue;
            }
            let label = |field: &Field| self.messages.field_label(resource, field);
            let follows = resource.fields.iter().find(|f| f.key == through.key);
            let link = follows.map(label).unwrap_or_default();
            let name = label(field);
            let words = [("field", name.as_str()), ("link", link.as_str())];
            // Which record it means would depend on the order things happen in.
            let held = resource.repo.read_id(&through.key, before);
            let moves = input
                .get(&through.key)
                .is_some_and(|new| resource.repo.id_as(&through.key, new) != held);
            if moves {
                errors.insert(
                    field.key.clone(),
                    self.messages.t("errors.through_moved", &words).into(),
                );
                continue;
            }
            let Some(id) = held else {
                errors.insert(
                    field.key.clone(),
                    self.messages.t("errors.through_unavailable", &words).into(),
                );
                continue;
            };
            let Some(linked) = self.followed(resource, through) else {
                continue;
            };
            let at = match edits
                .iter()
                .position(|e| e.resource == linked.name && e.id == id)
            {
                Some(at) => at,
                None => {
                    edits.push(Edit {
                        resource: linked.name.clone(),
                        id,
                        values: Map::new(),
                        fields: Vec::new(),
                    });
                    edits.len() - 1
                }
            };
            edits[at].values.insert(through.column.clone(), value);
            edits[at]
                .fields
                .push((field.key.clone(), through.column.clone()));
        }
        if errors.is_empty() {
            Ok(edits)
        } else {
            Err(Failure::Invalid(errors))
        }
    }

    /// What went wrong changing the other record, as it concerns the fields
    /// that asked for it.
    pub(super) fn through_failure(
        &self,
        resource: &Resource,
        edit: &Edit,
        failure: Failure,
    ) -> Failure {
        let first = |why: &str| {
            let key = edit.fields.first().map(|(key, _)| key.clone());
            let field = key.and_then(|k| resource.fields.iter().find(|f| f.key == k));
            let label = field.map_or_else(String::new, |f| self.messages.field_label(resource, f));
            let through = field.and_then(|f| f.through.as_ref());
            let link = through
                .and_then(|t| resource.fields.iter().find(|f| f.key == t.key))
                .map_or_else(String::new, |f| self.messages.field_label(resource, f));
            let words = [("field", label.as_str()), ("link", link.as_str())];
            let message = self.messages.t(why, &words);
            Failure::Invalid(
                edit.fields
                    .iter()
                    .take(1)
                    .map(|(key, _)| (key.clone(), message.clone().into()))
                    .collect(),
            )
        };
        match failure {
            Failure::Invalid(errors) => Failure::Invalid(
                errors
                    .into_iter()
                    .map(|(column, message)| {
                        let key = edit
                            .fields
                            .iter()
                            .find(|(_, c)| *c == column)
                            .map_or(column, |(key, _)| key.clone());
                        (key, message)
                    })
                    .collect(),
            ),
            Failure::NotAllowed
            | Failure::NotFound
            | Failure::RecordNotAllowed
            | Failure::OutsideRows => first("errors.through_unavailable"),
            other => other,
        }
    }
}

/// Forget the values of other records in `input`, where there's no record yet
/// to have followed them.
pub(super) fn drop_through(resource: &Resource, input: &mut Map<String, Value>) {
    for field in resource.fields.iter().filter(|f| f.through.is_some()) {
        input.remove(&field.key);
    }
}
