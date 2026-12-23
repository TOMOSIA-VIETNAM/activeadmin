//! What the relations between resources must be at `mount`.

use std::collections::HashSet;

use crate::id::IdKind;
use crate::resource::repeater::every_field;
use crate::resource::{relations, Kind, Resource};
use crate::ActiveAdmin;

impl ActiveAdmin {
    /// What a field or a `has_many` points at is there, and points back.
    pub(crate) fn check_relations(&self, resource: &Resource) -> Result<(), String> {
        resource.check_reference_targets(&self.resources)?;
        if let Some(nested) = &resource.nested_in {
            let parent = relations::find(&self.resources, &nested.resource);
            let valid = !resource.singleton
                && !resource.repo.custom()
                && !resource.saves_itself()
                && nested.resource != resource.name
                && parent.is_some_and(|parent| {
                    !parent.singleton
                        && parent
                            .has_many
                            .iter()
                            .any(|link| link.resource == resource.name && link.key == nested.key)
                })
                && resource.fields.iter().any(|field| {
                    field.key == nested.key
                        && field.kind == Kind::BelongsTo
                        && field.show_when.is_none()
                        && field
                            .target
                            .as_ref()
                            .is_some_and(|target| target.resource == nested.resource)
                });
            if !valid {
                return Err(format!(
                    "nested_in needs a stored belongs_to with a matching has_many for `{}.{}` on a different database resource",
                    nested.resource, nested.key
                ));
            }
        }
        for action in &resource.actions {
            if let Some((parent, key)) = &action.association {
                let declared = relations::find(&self.resources, parent).is_some_and(|parent| {
                    parent
                        .has_many
                        .iter()
                        .any(|link| link.resource == resource.name && &link.key == key)
                });
                if !declared || action.view == Some(crate::View::Show) {
                    return Err(format!("action `{}`: in_association needs a declared has_many list `{parent}.{key}`", action.key));
                }
            }
            for field in &action.fields {
                if let Some(target) = &field.target {
                    let usable =
                        relations::find(&self.resources, &target.resource).is_some_and(|other| {
                            other.repo.nullable(&target.display).is_some()
                                && !other.fields.iter().any(|candidate| {
                                    candidate.key == target.display
                                        && (matches!(candidate.kind, Kind::Hidden | Kind::Password)
                                            || candidate.show_when.is_some())
                                })
                                && !(other.repo.custom() && field.choices.is_some())
                        });
                    if !usable {
                        return Err(format!("action `{}`: field `{}` needs a readable target resource and display column", action.key, field.key));
                    }
                }
            }
        }
        if resource.misplaced_nested {
            return Err("nested must follow a has_many that has no nested declaration".into());
        }
        if resource.misplaced_link_hooks {
            return Err("link callbacks must follow a has_many_attachable declaration".into());
        }
        if resource.misplaced_association {
            return Err("authorize_association must follow a has_many or has_one".into());
        }
        for field in resource.fields.iter().filter(|field| field.can_create) {
            let usable = field.kind == Kind::BelongsTo
                && field.writable()
                && field
                    .target
                    .as_ref()
                    .and_then(|target| relations::find(&self.resources, &target.resource))
                    .is_some_and(|target| !target.singleton);
            if !usable {
                return Err(format!("field `{}`: can_create needs an editable belongs_to targeting a resource with a New form", field.key));
            }
        }
        let targets = every_field(&resource.fields)
            .into_iter()
            .filter_map(|(_, f)| f.target.as_ref());
        for target in targets {
            if relations::find(&self.resources, &target.resource).is_some_and(|r| r.repo.custom()) {
                return Err(format!(
                    "custom resource `{}` cannot be a database association target",
                    target.resource
                ));
            }
            let found = self
                .resources
                .iter()
                .any(|r| r.name == target.resource && r.repo.nullable(&target.display).is_some());
            if !found {
                return Err(format!(
                    "no resource `{}` with column `{}`",
                    target.resource, target.display
                ));
            }
        }
        for field in resource
            .fields
            .iter()
            .filter(|field| field.kind == Kind::BelongsTo && field.searchable)
        {
            let Some(target) = &field.target else {
                continue;
            };
            let Some(linked) = relations::find(&self.resources, &target.resource) else {
                continue;
            };
            let private = linked.fields.iter().any(|other| {
                other.key == target.display && matches!(other.kind, Kind::Password | Kind::Hidden)
            });
            if private || !linked.repo.is_text(&target.display) {
                return Err(format!(
                    "field `{}`: searching a belongs_to follows a text display column",
                    field.key
                ));
            }
        }
        for field in &resource.fields {
            if field.association_table {
                let compatible = field
                    .link
                    .as_ref()
                    .zip(field.pivot_resource(resource))
                    .zip(
                        field
                            .target
                            .as_ref()
                            .and_then(|target| relations::find(&self.resources, &target.resource)),
                    )
                    .is_some_and(|((link, pivot), target)| {
                        let (owner_key, other_key) = link.0.keys();
                        [(owner_key, resource), (other_key, target)]
                            .into_iter()
                            .all(|(key, parent)| match parent.id_kind() {
                                IdKind::Int => pivot.repo.integer_range(key).is_some(),
                                kind => pivot.repo.id_kind(key) == Some(kind),
                            })
                    });
                if !compatible {
                    return Err(format!(
                        "association table `{}` needs join keys matching the resource ID types",
                        field.key
                    ));
                }
            }
            if matches!(
                field.field_order,
                Some(crate::resource::FieldOrder::Display)
            ) {
                if let Some(target) = &field.target {
                    let linked = relations::find(&self.resources, &target.resource);
                    if linked.is_some_and(|other| {
                        other.fields.iter().any(|f| {
                            f.key == target.display
                                && matches!(f.kind, Kind::Password | Kind::Hidden)
                        })
                    }) {
                        return Err(format!(
                            "field `{}`: cannot sort by a private display column",
                            field.key
                        ));
                    }
                }
            }
            let Some(through) = &field.through else {
                continue;
            };
            let wrong = |why: String| Err(format!("`{}` {why}", field.key));
            let followed = resource
                .fields
                .iter()
                .find(|f| f.key == through.key && f.kind == Kind::BelongsTo);
            let Some(target) = followed.and_then(|f| f.target.as_ref()) else {
                return wrong(format!(
                    "goes through `{}`, which isn't a `belongs_to` field of this resource",
                    through.key
                ));
            };
            let linked = relations::find(&self.resources, &target.resource);
            if !linked.is_some_and(|l| l.fields.iter().any(|f| f.key == through.column)) {
                return wrong(format!(
                    "needs resource `{}` to declare a field `{}`",
                    target.resource, through.column
                ));
            }
            if resource.repo.nullable(&field.key).is_some() {
                return wrong(
                    "has the name of a column of this table, which it would hide".to_string(),
                );
            }
            if field.target.is_some()
                || field.link.is_some()
                || field.compute.is_some()
                || field.tally.is_some()
                || field.holds_files()
            {
                return wrong(
                    "must be an ordinary kind, not one that links or computes".to_string(),
                );
            }
            if field.inline_editable {
                return wrong(
                    "can't be edited in the list: change it on the record's page".to_string(),
                );
            }
            // Ordering, searching, filtering and saving need a column of the
            // other table, not something the other resource works out.
            let plain = linked.is_some_and(|l| {
                l.fields
                    .iter()
                    .find(|f| f.key == through.column)
                    .is_some_and(|f| f.stored() && f.through.is_none())
            });
            let asks = field.sortable
                || field.searchable
                || field.filterable
                || field.searchable_individually;
            if asks && !plain {
                return wrong(format!(
                    "can't be sorted, searched or filtered: `{}` isn't a column of the table \
                     of `{}`",
                    through.column, target.resource
                ));
            }
            if let Some(linked) = linked.filter(|_| !field.readonly) {
                // An edit changes two records at once, in one transaction.
                if resource.saves_itself() || linked.saves_itself() {
                    return wrong(format!(
                        "can't be edited here: `{}` or `{}` is saved by `save_with`, \
                         which can't share a transaction; make it `readonly`",
                        resource.name, linked.name
                    ));
                }
                if !plain {
                    return wrong(format!(
                        "can't be edited here: `{}` of `{}` isn't a column of its own \
                         table; make it `readonly`",
                        through.column, linked.name
                    ));
                }
            }
        }
        for field in &resource.fields {
            let Some(tally) = &field.tally else {
                continue;
            };
            let wrong = |why: String| Err(format!("`{}` {why}", field.key));
            let child = relations::find(&self.resources, &tally.resource);
            let Some(child) = child.filter(|child| {
                child.fields.iter().any(|f| {
                    f.key == tally.key
                        && f.kind == Kind::BelongsTo
                        && relations::points_at(&self.resources, f, resource)
                })
            }) else {
                return wrong(format!(
                    "needs resource `{}` with a `belongs_to` field `{}` pointing back",
                    tally.resource, tally.key
                ));
            };
            if let Some(column) = &tally.sum {
                if child.repo.integer_range(column).is_none() && !child.repo.is_float(column) {
                    return wrong(format!(
                        "can't add up `{column}`, it needs an integer or float column"
                    ));
                }
            }
            if field.searchable {
                return wrong("can't be searched".to_string());
            }
            // Its subquery couldn't tell its own rows from those outside.
            if field.sortable && child.repo.table() == resource.repo.table() {
                return wrong("counts its own table, which can't be sorted by yet".to_string());
            }
        }
        let mut associations = HashSet::new();
        for (many, singular) in resource
            .has_many
            .iter()
            .map(|many| (many, false))
            .chain(resource.has_one.iter().map(|one| (one, true)))
        {
            if many.hooks.configured() && !many.attachable {
                return Err("link callbacks need a has_many_attachable association".into());
            }
            if !associations.insert((&many.resource, &many.key)) {
                return Err(format!(
                    "association `{}.{}` is registered twice",
                    many.resource, many.key
                ));
            }
            let matched = relations::find(&self.resources, &many.resource).is_some_and(|r| {
                r.fields.iter().any(|f| {
                    f.key == many.key
                        && f.kind == Kind::BelongsTo
                        && relations::points_at(&self.resources, f, resource)
                        && (!singular
                            || (!r.singleton
                                && f.constraints
                                    .unique
                                    .as_ref()
                                    .is_some_and(|unique| unique.within.is_none())))
                })
            });
            if !matched {
                return Err(format!(
                    "`{}` needs resource `{}` with a {}`belongs_to` field `{}` pointing back",
                    if singular { "has_one" } else { "has_many" },
                    many.resource,
                    if singular { "unique " } else { "" },
                    many.key
                ));
            }
            if many.attachable
                && !relations::find(&self.resources, &many.resource).is_some_and(|child| {
                    !child.saves_itself()
                        && child.repo.nullable(&many.key) == Some(true)
                        && child.fields.iter().any(|field| {
                            field.key == many.key
                                && field.writable()
                                && field.stored()
                                && !field.required
                                && !field.lock_on_edit
                        })
                })
            {
                return Err(format!(
                    "attachable has_many needs an editable, optional foreign key `{}.{}` and a child using the standard save",
                    many.resource, many.key
                ));
            }
            if let Some(nested) = many.nested {
                let child = relations::find(&self.resources, &many.resource)
                    .ok_or_else(|| format!("no nested resource `{}`", many.resource))?;
                let local = |resource: &Resource| {
                    !resource.saves_itself()
                        && resource
                            .fields
                            .iter()
                            .all(|field| field.through.is_none() || !field.writable())
                };
                let backlink = child.fields.iter().find(|field| field.key == many.key);
                if !(1..=100).contains(&nested.limit) {
                    return Err("nested limit must be between 1 and 100".into());
                }
                if !local(resource) || !local(child) || child.destroys_itself() || child.singleton {
                    return Err("nested requires a child collection and standard transactional saves and deletes".into());
                }
                if !backlink.is_some_and(|field| {
                    field.stored()
                        && field.writable()
                        && field
                            .target
                            .as_ref()
                            .is_some_and(|target| target.resource == resource.name)
                        && field.choices.is_none()
                        && field.depends_on.is_empty()
                        && !field.has_condition()
                }) || child
                    .fields
                    .iter()
                    .any(|field| field.depends_on.contains(&many.key))
                {
                    return Err(format!("nested needs a plain editable belongs_to `{}.{}` pointing to this resource", many.resource, many.key));
                }
            }
        }
        Ok(())
    }
}
