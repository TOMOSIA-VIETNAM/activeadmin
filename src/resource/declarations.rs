//! What a resource refuses at `mount`: its columns, list, actions, keys,
//! layout and filters. Field rules are in `field/declarations.rs`.

use std::collections::HashSet;

use super::{Field, Kind, Pagination, Resource, View, Width, MAX_PER_PAGE, MAX_SORT};
use crate::repo::keyable;

impl Resource {
    /// Why this resource can't be mounted, if it can't.
    pub(crate) fn check(&self) -> Result<(), String> {
        if let Some(method) = self.repeated {
            return Err(format!(
                "`{method}` is set twice, and only one can write or delete the record"
            ));
        }
        self.check_custom_source()?;
        self.check_columns()?;
        self.check_discriminator()?;
        self.check_reorder()?;
        self.check_tree()?;
        self.check_list()?;
        self.check_fields()?;
        self.check_preview()?;
        self.check_actions()?;
        self.check_keys()?;
        self.check_layout()?;
        self.check_discreet()?;
        self.check_masks()?;
        self.check_list_layout()?;
        if self.singleton && self.row_tone.is_some() {
            return Err("row_tone requires a resource list".into());
        }
        self.check_grid()?;
        self.check_map()?;
        self.check_callouts()?;
        self.check_public_page()?;
        self.check_record_images()?;
        self.check_empty_state()?;
        self.check_save_destinations()?;
        self.check_deferred_filters()?;
        self.check_search()?;
        if self
            .refresh_every
            .is_some_and(|interval| !(1..=i32::MAX as u128).contains(&interval.as_millis()))
        {
            return Err("`refresh_every` must be between 1 and 2147483647 milliseconds".into());
        }
        self.check_filters()
    }

    fn check_custom_source(&self) -> Result<(), String> {
        if !self.repo.custom() {
            return Ok(());
        }
        self.repo.check_source()?;
        if self.has_row_rule()
            || self.list_where.is_some()
            || self.search.declared()
            || !self.scopes.is_empty()
            || !self.filters.is_empty()
        {
            return Err(
                "custom sources cannot use SQL row rules, scopes, filters or search".into(),
            );
        }
        if self.position.is_some()
            || self.lock.is_some()
            || self.lockable.is_some()
            || self.trash.is_some()
            || self.undo_seconds.is_some()
            || self.drafts.is_some()
            || self.versions.is_some()
        {
            return Err("custom sources cannot use database transactions for ordering, locks, trash, drafts or versions".into());
        }
        if !self.has_many.is_empty()
            || !self.has_one.is_empty()
            || self.fields.iter().any(|field| {
                field.target.is_some()
                    || field.reference.is_some()
                    || field.through.is_some()
                    || field.tally.is_some()
            })
        {
            return Err("custom sources cannot use database associations".into());
        }
        if let Some(field) = self.fields.iter().find(|field| {
            field.field_order.is_some()
                || field.summarizable
                || !field.summaries.is_empty()
                || field.constraints.unique.is_some()
                || field.facets
        }) {
            return Err(format!(
                "custom source field `{}` cannot use SQL ordering, summaries, uniqueness or facets",
                field.key
            ));
        }
        Ok(())
    }

    fn check_deferred_filters(&self) -> Result<(), String> {
        let filtered = self.fields.iter().any(|f| f.filterable) || !self.filters.is_empty();
        if self.defer_filters && !filtered {
            return Err("`defer_filters` has no filters to defer".to_string());
        }
        Ok(())
    }

    fn check_empty_state(&self) -> Result<(), String> {
        match &self.empty {
            Some((title, _)) if title.trim().is_empty() => {
                Err("`empty_state` has no title".to_string())
            }
            _ => Ok(()),
        }
    }

    fn check_callouts(&self) -> Result<(), String> {
        match self.callouts.iter().find_map(|c| c.wrong(false)) {
            Some(wrong) => Err(wrong),
            None => Ok(()),
        }
    }

    /// Each column a field names is there, and the table has what a record needs.
    fn check_columns(&self) -> Result<(), String> {
        let wrong = self
            .bad_lock()
            .or_else(|| self.bad_trash())
            .or_else(|| self.bad_undo())
            .or_else(|| self.bad_export())
            .or_else(|| self.bad_singleton().map(String::from))
            .or_else(|| self.bad_user_columns())
            .or_else(|| self.bad_drafts())
            .or_else(|| self.bad_impersonate())
            .or_else(|| self.bad_autosave())
            .or_else(|| self.bad_translatable())
            .or_else(|| self.bad_hierarchy());
        if let Some(wrong) = wrong
            .or_else(|| self.bad_bulk())
            .or_else(|| self.bad_inline())
            .or_else(|| self.bad_duplicate())
            .or_else(|| self.bad_prefill())
            .or_else(|| self.bad_choices())
        {
            return Err(wrong.to_string());
        }
        let stored = self.fields.iter().filter(|f| f.stored());
        let columns = std::iter::once("id").chain(stored.map(|f| &*f.key));
        for column in columns {
            if self.repo.nullable(column).is_none() {
                let own = self.repo.primary_key();
                if column == "id" && own.len() > 1 {
                    return Err(format!(
                        "no column `id`; this table's primary key is ({}): name it with \
                         `primary_key`",
                        own.join(", ")
                    ));
                }
                return Err(format!("no column `{column}`"));
            }
        }
        if self.repo.id_kind("id").is_none() {
            return Err("`id` must be an integer, a UUID or a string".to_string());
        }
        if let Some(field) = self
            .fields
            .iter()
            .find(|f| f.file_rule.is_some() && !f.holds_files())
        {
            return Err(format!(
                "field `{}`: `authorize_files` is for `Field::file` and `Field::files`",
                field.key
            ));
        }
        if let Some(wrong) = self.bad_fields() {
            return Err(wrong.to_string());
        }
        for field in &self.fields {
            let wrong = field.bad_virtual().or_else(|| {
                let column = self.repo.nullable(&field.key).is_some();
                (field.virtual_input && column)
                    .then_some("the table has this column, which would never be saved")
            });
            let in_bulk = field.virtual_input && self.bulk_fields().any(|k| k == field.key);
            if let Some(wrong) = wrong.or(in_bulk.then_some("it can't be edited in bulk")) {
                return Err(format!(
                    "field `{}` can't be a `virtual_input`: {wrong}",
                    field.key
                ));
            }
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|a| &a.fields)
            .find(|f| f.virtual_input)
        {
            return Err(format!(
                "field `{}` of an action is never saved, so it needs no \
                 `virtual_input`",
                field.key
            ));
        }
        if self.hidden_from_menu && self.group.is_some() {
            return Err("it's in a menu group and hidden from the menu".to_string());
        }
        Ok(())
    }

    /// How the list sorts and pages.
    fn check_list(&self) -> Result<(), String> {
        let sort = self.starting_sort();
        for (at, (column, _)) in sort.iter().enumerate() {
            let figure = self.fields.iter().any(|f| {
                &f.key == column
                    && (f.tally.is_some() || f.through.is_some() || f.field_order.is_some())
                    && f.sortable
            });
            if !figure && self.repo.nullable(column).is_none() {
                return Err(format!("can't sort by `{column}`, there's no such column"));
            }
            if sort[..at].iter().any(|(other, _)| other == column) {
                return Err(format!("sorts by `{column}` twice"));
            }
        }
        if sort.len() > MAX_SORT {
            return Err(format!("a list sorts by {MAX_SORT} columns at most"));
        }
        if self.pagination == Pagination::Countless && self.count_scopes {
            return Err("`countless` lists don't `count_scopes`".to_string());
        }
        self.check_cursor_pagination()?;
        for (index, key) in self.group_by.iter().enumerate() {
            if !self.fields.iter().any(|f| {
                &f.key == key
                    && f.sortable
                    && !f.only_on_preview()
                    && !self.expansion_only(f)
                    && f.kind != Kind::Hidden
            }) {
                return Err(format!(
                    "can't group by `{key}`, it isn't a sortable field of the resource"
                ));
            }
            if self.group_by[..index].contains(key) {
                return Err(format!("can't group by `{key}` twice"));
            }
        }
        if let Some(key) = &self.default_group {
            if !self.group_by.contains(key) {
                return Err(format!("`default_group` `{key}` isn't one of `group_by`"));
            }
        }
        if !self.group_by.is_empty() && self.position.is_some() {
            return Err("`group_by` lists can't be reordered, \
                 rows of a group aren't next to each other in the order"
                .to_string());
        }
        if self.infinite_scroll && self.position.is_some() {
            return Err("`infinite_scroll` lists can't be reordered, \
                 a row's place is only known within its page"
                .to_string());
        }
        if !(1..=MAX_PER_PAGE).contains(&self.page_size()) {
            return Err(format!("a page holds from 1 to {MAX_PER_PAGE} rows"));
        }
        if let Some(field) = self.fields.iter().find(|f| {
            f.kind == Kind::Computed && (f.searchable || (f.sortable && f.field_order.is_none()))
        }) {
            return Err(format!(
                "computed field `{}` can't be sortable or searchable, \
                 the database doesn't have it",
                field.key
            ));
        }
        Ok(())
    }

    /// What [`Pagination::Cursor`] can't go with: it compares rows by columns
    /// of this table only.
    fn check_cursor_pagination(&self) -> Result<(), String> {
        if self.pagination != Pagination::Cursor {
            return Ok(());
        }
        if self.repo.custom() {
            return Err("custom sources don't take `Pagination::Cursor`".into());
        }
        if self.count_scopes {
            return Err("`Pagination::Cursor` lists don't `count_scopes`".into());
        }
        if self.position.is_some() {
            return Err("`Pagination::Cursor` lists can't be reordered".into());
        }
        let sortable = self.fields.iter().filter(|f| f.sortable);
        if let Some(field) = sortable
            .clone()
            .find(|f| f.tally.is_some() || f.through.is_some() || f.field_order.is_some())
        {
            return Err(format!(
                "`{}` can't be sortable with `Pagination::Cursor`, which orders by \
                 the table's own columns",
                field.key
            ));
        }
        let columns = sortable
            .map(|f| f.column_name().to_string())
            .chain(self.starting_sort().into_iter().map(|(key, _)| {
                let field = self.fields.iter().find(|f| f.key == key);
                field.map_or(key, |f| f.column_name().to_string())
            }))
            .chain(["id".to_string()]);
        for column in columns {
            if !self.repo.column_type(&column).is_some_and(|k| keyable(&k)) {
                return Err(format!(
                    "`Pagination::Cursor` can't order by `{column}`, a column of its type"
                ));
            }
        }
        Ok(())
    }

    /// The actions, and the fields they ask for.
    fn check_actions(&self) -> Result<(), String> {
        if self.action_dividers.first() == Some(&0)
            || self.action_dividers.last() == Some(&self.actions.len())
            || self
                .action_dividers
                .windows(2)
                .any(|pair| pair[0] == pair[1])
        {
            return Err("`action_divider` must separate two groups of actions".into());
        }
        if let Some(action) = self.actions.iter().find(|a| a.view == Some(View::Export)) {
            return Err(format!(
                "action `{}` has no place in an export; give \
                 `visible_on` `Index` or `Show`",
                action.key
            ));
        }
        if let Some(action) = self.actions.iter().find(|a| {
            a.confirm_text
                .as_deref()
                .is_some_and(|t| t.is_empty() || t.trim() != t)
        }) {
            return Err(format!(
                "action `{}` needs a `confirm_text` someone can type: \
                 not empty, with no spaces around it",
                action.key
            ));
        }
        for action in &self.actions {
            if action.background
                && (action.follow_up
                    || !action.next_actions.is_empty()
                    || action.fields.iter().any(Field::holds_files))
            {
                return Err(format!(
                    "action `{}`: steps and file inputs require a foreground action",
                    action.key
                ));
            }
            if action.follow_up
                && !self
                    .actions
                    .iter()
                    .any(|other| other.next_actions.contains(&action.key))
            {
                return Err(format!(
                    "action `{}`: follow_up needs an incoming then_action",
                    action.key
                ));
            }
            let mut next = HashSet::new();
            for key in &action.next_actions {
                if key == &action.key
                    || !next.insert(key)
                    || !self.actions.iter().any(|other| {
                        &other.key == key
                            && other.follow_up
                            && other.standalone == action.standalone
                    })
                {
                    return Err(format!("action `{}`: then_action needs a distinct follow_up action of the same selection type, got `{key}`", action.key));
                }
            }
            if action
                .icon
                .as_ref()
                .is_some_and(|icon| icon.trim().is_empty() || icon.chars().any(char::is_control))
            {
                return Err(format!("action `{}` needs a nonblank `icon`", action.key));
            }
            if let Some(wrong) = action
                .wrong_dialog()
                .map(str::to_string)
                .or_else(|| action.wrong_standalone().map(str::to_string))
                .or_else(|| action.wrong_background())
            {
                return Err(format!("action `{}` {wrong}", action.key));
            }
            if let Some((field, wrong)) = action
                .fields
                .iter()
                .find_map(|f| Some((f, f.bad_money(&action.fields)?)))
            {
                return Err(format!(
                    "action `{}`: field `{}`: {wrong}",
                    action.key, field.key
                ));
            }
            if let Some(field) = action.fields.iter().find(|f| {
                (f.target.is_some() && f.kind != Kind::BelongsTo)
                    || f.kind == Kind::Files
                    || (f.kind == Kind::File && (f.default.is_some() || f.readonly))
                    || matches!(f.kind, Kind::Computed | Kind::Aggregate)
            }) {
                return Err(format!(
                    "action `{}` can't ask for field `{}`, \
                     its kind has no input there",
                    action.key, field.key
                ));
            }
        }
        Ok(())
    }

    /// The title, many-to-many fields and what can be searched.
    fn check_keys(&self) -> Result<(), String> {
        if let Some(title) = &self.title {
            let secret = self
                .fields
                .iter()
                .any(|f| &f.key == title && f.kind == Kind::Password);
            if secret || self.repo.nullable(title).is_none() {
                return Err(format!("`{title}` can't be the title"));
            }
        }
        if let Some(field) = self.fields.iter().find(|f| {
            f.link.as_ref().is_some_and(|l| !l.0.has_columns())
                || (f.kind == Kind::ManyToMany && (f.sortable || f.searchable))
        }) {
            return Err(format!(
                "many-to-many `{}` names a column its join table \
                 doesn't have, or is sortable or searchable",
                field.key
            ));
        }
        for field in self.fields.iter().filter(|field| field.association_table) {
            self.check_association_table(field)?;
        }
        // Searching or sorting a password would give away its hash.
        if let Some(field) = self.fields.iter().find(|f| {
            (f.kind == Kind::Password && (f.sortable || f.searchable))
                || (!f.kind.can_be_searched() && f.searchable)
        }) {
            return Err(format!(
                "field `{}` can't be searched or sorted that way",
                field.key
            ));
        }
        Ok(())
    }

    fn check_association_table(&self, field: &Field) -> Result<(), String> {
        let wrong = |detail: &str| format!("association table `{}`: {detail}", field.key);
        let link = field
            .link
            .as_ref()
            .ok_or_else(|| wrong("requires a many-to-many field"))?;
        if !field.on_show || field.on_form {
            return Err(wrong(
                "must be shown on the record page and hidden on forms",
            ));
        }
        let (owner_key, other_key) = link.0.keys();
        if owner_key == other_key {
            return Err(wrong("the two join keys must differ"));
        }
        let pivot = field
            .pivot_resource(self)
            .ok_or_else(|| wrong("requires a join table"))?;
        if [owner_key, other_key]
            .into_iter()
            .any(|key| pivot.repo.nullable(key) != Some(false))
        {
            return Err(wrong("the two join keys must be non-nullable"));
        }
        let mut declared = HashSet::new();
        for attribute in &pivot.fields {
            let key = attribute.key.as_str();
            if !declared.insert(key) || matches!(key, "id") || key == owner_key || key == other_key
            {
                return Err(wrong(&format!(
                    "pivot field `{key}` is reserved or declared twice"
                )));
            }
            if pivot.repo.nullable(key).is_none() {
                return Err(wrong(&format!("no pivot column `{key}`")));
            }
            if !attribute.stored()
                || !attribute.writable()
                || !matches!(
                    attribute.kind,
                    Kind::Text
                        | Kind::Textarea
                        | Kind::Email
                        | Kind::Number
                        | Kind::Boolean
                        | Kind::Select
                        | Kind::Date
                        | Kind::Datetime
                        | Kind::Time
                )
                || attribute.source.is_some()
                || attribute.constraints.unique.is_some()
                || attribute.has_condition()
                || attribute.see.is_some()
                || attribute.edit.is_some()
                || attribute.derivation.is_some()
                || attribute.can_create
            {
                return Err(wrong(&format!(
                    "pivot field `{key}` needs a plain editable input"
                )));
            }
        }
        if let Some(detail) = pivot.bad_fields().or_else(|| pivot.bad_choices()) {
            return Err(wrong(&detail));
        }
        pivot.check_fields().map_err(|detail| wrong(&detail))
    }

    /// Panels, tabs and the sidebar.
    fn check_layout(&self) -> Result<(), String> {
        if self.sections.iter().filter(|s| s.side).count() > 1 {
            return Err("has more than one `sidebar`".to_string());
        }
        let side = |f: &&crate::Field| {
            f.section
                .and_then(|at| self.sections.get(at))
                .is_some_and(|s| s.side)
        };
        if let Some(field) = self
            .fields
            .iter()
            .filter(side)
            .find(|f| f.look.width.is_some())
        {
            return Err(format!(
                "field `{}` is in the sidebar, which takes the whole \
                 column, so it can't have a `width`",
                field.key
            ));
        }
        if let Some(field) = self.fields.iter().find(|f| {
            f.look.stacked == Some(false)
                && (side(f) || f.look.width.is_some_and(|width| width != Width::Full))
        }) {
            return Err(format!(
                "field `{}` has no room for `label_beside`: it needs a whole \
                 row, outside the sidebar",
                field.key
            ));
        }
        if let Some(index) = (0..self.field_cards.len())
            .find(|index| !self.fields.iter().any(|f| f.card == Some(*index)))
        {
            return Err(format!(
                "field card `{}` needs at least one field",
                self.field_cards[index].label
            ));
        }
        if self.headers.len() > 1 {
            return Err("has more than one `page_header`".to_string());
        }
        if self
            .headers
            .iter()
            .any(|&at| at == 0 || self.sections[..at].iter().any(|s| s.tab || s.side))
        {
            return Err(
                "`page_header` goes after at least one panel or field card, and before \
                 the tabs and the sidebar"
                    .to_string(),
            );
        }
        if self.section_nav
            && self
                .sections
                .iter()
                .any(|s| !s.side && !s.card && s.label.trim().is_empty())
        {
            return Err("section navigation needs a label on each panel and tab".to_string());
        }
        if let Some(wrong) = self.bad_steps() {
            return Err(wrong);
        }
        let mut sections = HashSet::new();
        if let Some(section) = self
            .sections
            .iter()
            .filter(|s| !s.side && !s.card)
            .find(|s| !sections.insert(&s.label))
        {
            return Err(format!(
                "panel, tab or step `{}` is added twice",
                section.label
            ));
        }
        let mut keys = HashSet::new();
        for (index, section) in self
            .sections
            .iter()
            .enumerate()
            .filter(|(_, section)| section.configured)
        {
            if section.label.trim().is_empty()
                || !self.fields.iter().any(|field| field.section == Some(index))
            {
                return Err(format!(
                    "panel or tab `{}` needs a label and at least one field",
                    section.label
                ));
            }
            if let Some(key) = &section.key {
                if !key.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                    || !key.bytes().all(|byte| {
                        byte.is_ascii_lowercase()
                            || byte.is_ascii_digit()
                            || matches!(byte, b'-' | b'_')
                    })
                {
                    return Err(format!("invalid tab key `{key}`"));
                }
                if !keys.insert(key) {
                    return Err(format!("tab key `{key}` is used twice"));
                }
            }
        }
        Ok(())
    }

    /// Filters, scopes and the fields that can be filtered.
    fn check_filters(&self) -> Result<(), String> {
        // A filter's key is its query parameter, so it can't be taken by a
        // column, nor hold the `.` that marks the ends of a range.
        let mut filters = HashSet::new();
        if let Some(filter) = self.filters.iter().find(|filter| {
            !filters.insert(&filter.key)
                || filter.key.contains('.')
                || self.fields.iter().any(|f| f.key == filter.key)
        }) {
            return Err(format!(
                "filter `{}` needs a key of its own, without `.`",
                filter.key
            ));
        }
        let mut scopes = HashSet::new();
        if let Some(scope) = self.scopes.iter().find(|s| !scopes.insert(&s.key)) {
            return Err(format!("scope `{}` is added twice", scope.key));
        }
        if let Some(wrong) = self.wrong_scopes() {
            return Err(wrong.to_string());
        }
        // One field may be declared once for the list and once for the form.
        for shown in [
            |f: &Field| f.on_index,
            |f: &Field| f.on_show,
            |f: &Field| f.on_form,
        ] {
            let mut keys = HashSet::new();
            let mut fields = self.fields.iter().filter(|f| shown(f));
            if let Some(field) = fields.find(|f| !keys.insert(&f.key)) {
                return Err(format!("field `{}` is added twice", field.key));
            }
        }
        let mut actions = HashSet::new();
        if let Some(action) = self.actions.iter().find(|a| !actions.insert(&a.key)) {
            return Err(format!("action `{}` is added twice", action.key));
        }
        if let Some(field) = self.fields.iter().find(|f| f.filterable && !f.can_filter()) {
            return Err(format!(
                "field `{}` can't be filterable, only `text`, \
                 `textarea`, `email`, `select`, `boolean`, `belongs_to`, `number`, \
                 `date` and `datetime` fields can",
                field.key
            ));
        }
        if let Some(wrong) = self.wrong_filters() {
            return Err(wrong.to_string());
        }
        if self.dynamic_filters && self.singleton {
            return Err("`dynamic_filters` is for a list".into());
        }
        if self.dynamic_filters && !self.fields.iter().any(|f| f.filterable && f.can_filter()) {
            return Err("`dynamic_filters` needs a filterable field".into());
        }
        Ok(())
    }
}
