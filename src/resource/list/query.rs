//! What a list asks the database for.

use std::collections::HashMap;

use sea_orm::{
    sea_query::{Expr, ExprTrait},
    Condition,
};

use super::{paging::MAX_SORT, search::RELEVANCE};
use crate::{
    repo::Query,
    resource::{FieldOrder, Resource},
    Kind, Rows,
};

/// Keeps the row offset within what the database can take.
const MAX_PAGE: u64 = 1_000_000_000;

impl Resource {
    /// Turn the list page's `page`, `per_page`, `q`, `sort` and `dir`
    /// parameters into a query, using only the columns declared searchable or
    /// sortable.
    pub(crate) fn query(&self, params: &HashMap<String, String>) -> Query {
        let page = params
            .get("page")
            .and_then(|p| p.parse().ok())
            .unwrap_or(1)
            .clamp(1, MAX_PAGE);

        // A belongs_to is not its id: the display column is searched later,
        // with the rows the user may reach. A through field is the same.
        let searchable: Vec<String> = self
            .fields
            .iter()
            .filter(|f| f.searchable && f.through.is_none() && f.kind != Kind::BelongsTo)
            .map(|f| f.column_name().to_string())
            .collect();
        let searching = self.searches();
        let text = params
            .get("q")
            .map(|q| q.trim())
            .filter(|q| !q.is_empty() && searching);
        // With a search engine, nothing matches until it has been asked: see
        // `apply_search_ids`.
        let ranked = text.is_some() && self.ranks();
        let search_also = if ranked {
            vec![Condition::all().add(Expr::val(1).eq(0))]
        } else {
            text.and_then(|q| self.search_with.as_ref().map(|build| build(q)))
                .into_iter()
                .collect()
        };
        let search = text.map(|q| (q.to_string(), searchable));

        let sort = if params.get("view").is_some_and(|view| view == "timeline")
            && !params.get("trashed").is_some_and(|value| value == "1")
        {
            self.timeline_field()
                .map(|field| vec![(field.key.clone(), true)])
        } else {
            None
        }
        .unwrap_or_else(|| {
            let asked = self.asked_sort(params);
            match asked.is_empty() {
                false => asked,
                true if ranked => vec![(RELEVANCE.to_owned(), false)],
                true => self.starting_sort(),
            }
        });
        let per_page = params
            .get("per_page")
            .and_then(|n| n.parse().ok())
            .filter(|n| self.page_sizes().contains(n))
            .unwrap_or_else(|| self.page_size());

        let order_values = sort
            .iter()
            .filter_map(|(name, _)| {
                let field = self.fields.iter().find(|field| &field.key == name)?;
                match &field.field_order {
                    Some(FieldOrder::Computed(expression)) => {
                        Some((name.clone(), expression.clone()))
                    }
                    _ => None,
                }
            })
            .collect();

        Query {
            page,
            per_page,
            search,
            search_also,
            sort,
            order_values,
            columns: self
                .fields
                .iter()
                .filter_map(|f| Some((f.key.clone(), f.column.clone()?)))
                .collect(),
            filters: Vec::new(),
            scope: None,
            // Whoever runs the query says what the user may reach.
            rows: Rows::None,
        }
    }

    /// `sort` lists columns, `-` before one that descends, as in
    /// `status,-price`. Those that can't be sorted by are left out; none left
    /// means the user chose no order.
    fn asked_sort(&self, params: &HashMap<String, String>) -> Vec<(String, bool)> {
        // Links from before a list sorted by several say the direction apart.
        let apart = params.get("dir").is_some_and(|d| d == "desc");
        let asked = params.get("sort").map_or("", String::as_str);
        let mut sort: Vec<(String, bool)> = Vec::new();
        for (at, part) in asked.split(',').enumerate() {
            let (key, descending) = match part.strip_prefix('-') {
                Some(key) => (key, true),
                None => (part, at == 0 && apart),
            };
            let sortable = self.fields.iter().any(|f| f.sortable && f.key == key);
            if sortable && sort.len() < MAX_SORT && !sort.iter().any(|(k, _)| k == key) {
                sort.push((key.to_string(), descending));
            }
        }
        sort
    }
}
