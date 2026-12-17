//! What a resource refuses at `mount` about its fields.

use crate::resource::{Kind, Resource};

impl Resource {
    /// Each field suits its column and its own settings.
    pub(crate) fn check_fields(&self) -> Result<(), String> {
        self.check_summaries()?;
        self.check_distributions()?;
        self.check_facets()?;
        self.check_copyable()?;
        self.check_affix_actions()?;
        self.check_field_hints()?;
        self.check_null_values()?;
        self.check_derivations()?;
        self.check_headings()?;
        self.check_record_links()?;
        self.check_locations()?;
        self.check_areas()?;
        self.check_arrays()?;
        self.check_reference_fields()?;
        for field in self
            .fields
            .iter()
            .filter(|field| field.link_hooks.configured())
        {
            if field.link.is_none()
                || field.readonly
                || (!field.on_form && !field.association_table)
            {
                return Err(format!(
                    "field `{}`: link callbacks need an editable many-to-many field",
                    field.key
                ));
            }
            if field.on_form && self.saves_itself() {
                return Err(format!(
                    "field `{}`: link callbacks require the standard transactional save",
                    field.key
                ));
            }
        }
        if self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .chain(self.fields.iter().flat_map(|field| &field.look.list.fields))
            .any(|field| field.link_hooks.configured())
        {
            return Err("link callbacks belong on a resource many-to-many field".into());
        }
        if self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .chain(self.fields.iter().flat_map(|field| &field.look.list.fields))
            .any(|field| field.can_create)
        {
            return Err("can_create belongs on a resource record form".into());
        }
        if self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .chain(self.fields.iter().flat_map(|field| &field.look.list.fields))
            .any(|field| field.association_table)
        {
            return Err("an association table belongs on a resource Show page".into());
        }
        if let Some(field) = self
            .fields
            .iter()
            .chain(self.actions.iter().flat_map(|action| &action.fields))
            .find(|field| {
                field.dual_list && (field.kind != Kind::ManyToMany || field.association_table)
            })
        {
            return Err(format!(
                "field `{}`: `dual_list` needs a many_to_many field that is on the form",
                field.key
            ));
        }
        self.check_extended_options()?;
        self.check_field_orders()?;
        self.check_hidden_inputs()?;
        self.check_column_looks()?;
        if let Some(field) = self
            .fields
            .iter()
            .find(|field| field.searchable_individually && field.kind == Kind::BelongsTo)
        {
            return Err(format!(
                "field `{}`: a belongs_to is searched by its display column in the search box, not `searchable_individually`",
                field.key
            ));
        }
        if let Some(field) = self.fields.iter().find(|field| {
            field.searchable_individually
                && (!field.on_index
                    || !(field.stored() || field.through.is_some())
                    || !field.kind.can_be_searched())
        }) {
            return Err(format!(
                "field `{}`: `searchable_individually` needs a searchable database column shown in the list",
                field.key
            ));
        }
        if let Some(field) = self
            .actions
            .iter()
            .flat_map(|action| &action.fields)
            .find(|field| field.searchable_individually)
        {
            return Err(format!(
                "action field `{}` cannot use `searchable_individually`",
                field.key
            ));
        }
        let asked = self.actions.iter().flat_map(|a| &a.fields);
        if let Some(field) = self.fields.iter().find(|field| {
            field.link_to_record
                && (!field.on_index || field.inline_editable || field.component.is_some())
        }) {
            return Err(format!(
                "field `{}`: `link_to_record` needs a list column without inline editing or a custom component",
                field.key
            ));
        }
        if let Some(field) = asked.clone().find(|field| field.link_to_record) {
            return Err(format!(
                "action field `{}` is not a list column for `link_to_record`",
                field.key
            ));
        }
        if let Some((field, wrong)) = self
            .fields
            .iter()
            .chain(asked.clone())
            .find_map(|f| Some((f, f.bad_constraint()?)))
        {
            return Err(format!("field `{}`: {wrong}", field.key));
        }
        if let Some((field, wrong)) = self
            .fields
            .iter()
            .chain(asked.clone())
            .find_map(|f| Some((f, f.bad_upload_rule()?)))
        {
            return Err(format!("field `{}`: {wrong}", field.key));
        }
        if let Some((field, wrong)) = self
            .fields
            .iter()
            .find_map(|f| Some((f, f.bad_condition()?)))
        {
            return Err(format!("field `{}`: {wrong}", field.key));
        }
        if let Some(key) = self
            .bulk_fields()
            .find(|key| self.fields.iter().any(|f| f.key == *key && f.lock_on_edit))
        {
            return Err(format!(
                "field `{key}` is `readonly_on_edit`, so it can't be \
                 edited in bulk"
            ));
        }
        if let Some(field) = self
            .fields
            .iter()
            .chain(asked.clone())
            .find(|f| f.choices.is_some() && f.target.is_none())
        {
            return Err(format!(
                "field `{}` points to no records, so it can't use \
                 `choices_where`",
                field.key
            ));
        }
        if let Some((field, wrong)) = self.fields.iter().find_map(|f| Some((f, f.bad_format()?))) {
            return Err(format!("field `{}`: {wrong}", field.key));
        }
        if let Some(field) = asked.clone().find(|f| f.has_format()) {
            return Err(format!(
                "field `{}` of an action can't use `parse` or `format`",
                field.key
            ));
        }
        if let Some(field) = asked.clone().find(|f| f.has_condition()) {
            return Err(format!(
                "field `{}` of an action has no record to depend on",
                field.key
            ));
        }
        for field in &self.fields {
            let within = field.constraints.unique.as_ref();
            if let Some(column) = within.and_then(|u| u.within.as_ref()) {
                if self.repo.nullable(column).is_none() {
                    return Err(format!(
                        "field `{}` is unique within `{column}`, \
                         which isn't a column",
                        field.key
                    ));
                }
            }
        }
        if let Some(field) = asked.clone().find(|f| f.constraints.unique.is_some()) {
            return Err(format!(
                "field `{}` of an action can't be unique, there's \
                 no column behind it",
                field.key
            ));
        }
        if let Some(field) = self
            .fields
            .iter()
            .find(|f| f.pictures && f.kind != Kind::RichText)
            .or_else(|| asked.clone().find(|f| f.pictures))
        {
            return Err(format!(
                "field `{}` can't take pictures, only a `rich_text` \
                 field of a resource can",
                field.key
            ));
        }
        Ok(())
    }
}
