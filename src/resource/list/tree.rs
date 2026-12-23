//! A list shown as a tree, by a column that points at the record above.

use std::collections::{HashMap, HashSet};

use sea_orm::{
    sea_query::{Alias, Expr},
    Condition, DatabaseConnection, DbErr, ExprTrait,
};
use serde_json::Value;

use crate::{repo::Filter, Id, Kind, Resource};

/// The most descendants looked up to keep a record from being offered as its
/// own parent. The save refuses every one, however deep.
const MAX_DESCENDANTS: u64 = 10_000;

#[derive(Clone, Default)]
pub(crate) struct Tree {
    /// The `belongs_to` field pointing at the record above.
    pub parent: String,
    /// The integer column ordering the records under one parent.
    pub order: Option<String>,
}

impl Resource {
    /// Offer the list as a tree, by a nullable [`Field::belongs_to`] that
    /// points at this same resource. Records without a parent are at the top
    /// level, and each level loads when it's opened.
    ///
    /// People who may edit can drag a record under another, or pick the new
    /// parent with "Move to…". The panel refuses a move that would put a
    /// record under itself, also from the edit form and the API.
    ///
    /// ```ignore
    /// categories::resource()
    ///     .field(Field::belongs_to("parent_id", "categories", "name"))
    ///     .tree("parent_id")
    /// ```
    ///
    /// [`Field::belongs_to`]: crate::Field::belongs_to
    #[must_use]
    pub fn tree(mut self, parent: &str) -> Self {
        self.tree.get_or_insert_with(Tree::default).parent = parent.to_owned();
        self
    }

    /// Keep the records under one parent in the order of an integer column,
    /// which dragging then changes. The field must be a writable
    /// [`Field::number`](crate::Field::number). Without it, a tree follows the
    /// list's default sort.
    #[must_use]
    pub fn tree_order(mut self, position: &str) -> Self {
        self.tree.get_or_insert_with(Tree::default).order = Some(position.to_owned());
        self
    }

    pub(crate) fn check_tree(&self) -> Result<(), String> {
        let Some(tree) = &self.tree else {
            return Ok(());
        };
        if tree.parent.is_empty() {
            return Err("`tree_order` needs `tree`".into());
        }
        if self.singleton || self.hooks.save_with.is_some() || self.repo.custom() {
            return Err("`tree` requires a list of database records saved by the panel".into());
        }
        if self.position.is_some() {
            return Err("`tree` can't be combined with `reorderable`; use `tree_order`".into());
        }
        if self.view_types.iter().any(|key| key == "tree") {
            return Err("`tree` can't be combined with a custom view named tree".into());
        }
        let key = &tree.parent;
        if !self.tree_parent().is_some_and(|field| {
            field.kind == Kind::BelongsTo
                && field.column_name() == key
                && field.writable()
                && !field.lock_on_edit
                && field
                    .target
                    .as_ref()
                    .is_some_and(|target| target.resource == self.name)
                && self.repo.nullable(key) == Some(true)
        }) {
            return Err(format!(
                "`tree` needs an editable `belongs_to` field on a nullable column \
                 that points at `{}`, got `{key}`",
                self.name
            ));
        }
        if let Some(order) = &tree.order {
            if !self.position_column(order) {
                return Err(format!(
                    "`tree_order` needs a writable number field on an integer column \
                     with no uniqueness rule or custom order, got `{order}`"
                ));
            }
        }
        Ok(())
    }

    /// The parent field, if this is a tree and whoever is asking may see it.
    pub(crate) fn tree_parent(&self) -> Option<&crate::Field> {
        let key = &self.tree.as_ref()?.parent;
        self.fields.iter().find(|field| &field.key == key)
    }

    /// How the records under one parent are ordered.
    pub(crate) fn tree_sort(&self) -> Vec<(String, bool)> {
        match self.tree.as_ref().and_then(|tree| tree.order.clone()) {
            Some(order) => vec![(order, false)],
            None => self
                .starting_sort()
                .into_iter()
                // A figure from other records takes more than a column to sort by.
                .filter(|(column, _)| self.repo.nullable(column).is_some())
                .collect(),
        }
    }

    /// Every record but `id` and those below it, whoever may see them.
    pub(crate) async fn not_under(
        &self,
        db: &DatabaseConnection,
        id: Id,
    ) -> Result<Condition, DbErr> {
        let mut under = HashSet::from([id]);
        let Some(tree) = &self.tree else {
            return Ok(Condition::all());
        };
        let mut level = vec![id];
        while !level.is_empty() && (under.len() as u64) < MAX_DESCENDANTS {
            let mut query = self.everything();
            let ids = level.iter().map(|id| (*id).into()).collect();
            query.filters.push((tree.parent.clone(), Filter::In(ids)));
            let rows = self.repo.rows(db, &query, 0, MAX_DESCENDANTS).await?;
            level = rows
                .iter()
                .filter_map(|row| self.row_id(row))
                .filter(|id| under.insert(*id))
                .collect();
        }
        Ok(Condition::all().add(
            Expr::col(Alias::new("id")).is_not_in(under.into_iter().map(sea_orm::Value::from)),
        ))
    }
}

/// `rows` in tree order, each with how deep it is. A record whose parent isn't
/// among them starts at the top; records that only lead to each other are left
/// at the end.
pub(crate) fn preorder(rows: &[Value], parent: &str) -> Vec<(usize, usize)> {
    // Ids of one table are written one way, so their JSON tells them apart.
    let ids: HashMap<String, usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row["id"] != Value::Null)
        .map(|(at, row)| (row["id"].to_string(), at))
        .collect();
    let mut below: HashMap<Option<usize>, Vec<usize>> = HashMap::new();
    for (at, row) in rows.iter().enumerate() {
        let above = ids.get(&row[parent].to_string()).copied();
        below.entry(above).or_default().push(at);
    }
    let mut order = Vec::with_capacity(rows.len());
    let mut seen = vec![false; rows.len()];
    let mut next: Vec<(usize, usize)> = Vec::new();
    let top = below.get(&None).map_or(&[][..], Vec::as_slice);
    for start in top.iter().copied().chain(0..rows.len()) {
        next.push((start, 0));
        while let Some((at, depth)) = next.pop() {
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            order.push((at, depth));
            let children = below.get(&Some(at)).map_or(&[][..], Vec::as_slice);
            next.extend(children.iter().rev().map(|child| (*child, depth + 1)));
        }
    }
    order
}
