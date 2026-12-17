//! What `Station::mount` refuses before serving anything: a wrong declaration
//! stops the app at boot rather than failing on some later request.
//!
//! Each check says what is wrong, in words that name the field or action; the
//! one place that knows which resource it was found in adds that.

use std::collections::HashSet;

use loco_rs::{Error, Result};

use super::{Station, RESERVED};
use crate::history;
use crate::resource::{relations, Kind, Resource};

impl Station {
    /// Catch typos at boot rather than on first use.
    pub(super) fn check_declarations(&self) -> Result<()> {
        self.check_notice_timeout()?;
        self.check_display()?;
        self.check_callouts()?;
        self.check_home()?;
        self.check_cards()?;
        self.check_pages()?;
        crate::breadcrumb::check(self.breadcrumbs.as_deref().unwrap_or_default())
            .map_err(|error| Error::Message(format!("admin station: {error}")))?;
        self.check_history()?;
        self.check_saved_views()?;
        self.check_edit_locks()?;
        self.check_versions()?;
        self.check_mfa()?;
        self.check_roles()?;
        let mut names = HashSet::new();
        for resource in &self.resources {
            if self.status_page.is_some() && resource.name == "status" {
                return Err(Error::Message(
                    "admin resource `status` conflicts with `Station::status_page`".into(),
                ));
            }
            if RESERVED.contains(&resource.name.as_str()) {
                return Err(Error::Message(format!(
                    "admin resource `{}` has a name the panel serves itself",
                    resource.name
                )));
            }
            if !names.insert(&resource.name) {
                return Err(Error::Message(format!(
                    "admin resource `{}` is registered twice",
                    resource.name
                )));
            }
            let found_in = |wrong: String| {
                Error::Message(format!("admin resource `{}`: {wrong}", resource.name))
            };
            resource.check().map_err(found_in)?;
            Self::check_card_set(&resource.cards, &self.resources, true).map_err(found_in)?;
            self.check_components(resource).map_err(found_in)?;
            self.check_relations(resource).map_err(found_in)?;
        }
        Ok(())
    }

    fn check_callouts(&self) -> Result<()> {
        for callout in &self.callouts {
            if let Some(wrong) = callout.wrong(true) {
                return Err(Error::Message(format!("admin station: {wrong}")));
            }
        }
        Ok(())
    }

    fn check_display(&self) -> Result<()> {
        if let Some(name) = &self.timezone {
            if name.parse::<chrono_tz::Tz>().is_err() {
                return Err(Error::Message(format!(
                    "admin station: `timezone` `{name}` isn't a time zone name such as `Asia/Ho_Chi_Minh`"
                )));
            }
        }
        for (what, format) in [
            ("date_format", &self.date_format),
            ("date_time_format", &self.date_time_format),
        ] {
            if let Some(wrong) = format.as_deref().and_then(crate::display::bad_format) {
                return Err(Error::Message(format!("admin station: `{what}`: {wrong}")));
            }
        }
        Ok(())
    }

    fn check_home(&self) -> Result<()> {
        match &self.home {
            Some(name) if !self.resources.iter().any(|r| &r.name == name) => Err(Error::Message(
                format!("admin station: `home` names `{name}`, which is not a resource"),
            )),
            _ => Ok(()),
        }
    }

    fn check_notice_timeout(&self) -> Result<()> {
        match self.notice_timeout {
            Some(timeout) if timeout.is_zero() => Err(Error::Message(
                "admin station: `notice_timeout` must be more than zero".to_string(),
            )),
            _ => Ok(()),
        }
    }

    fn check_cards(&self) -> Result<()> {
        let mut previous = None;
        for (at, label) in &self.card_dividers {
            let wrong = if label.trim().is_empty() {
                "needs a label"
            } else if previous == Some(*at) || *at == self.cards.len() {
                "needs at least one card after it"
            } else {
                previous = Some(*at);
                continue;
            };
            return Err(Error::Message(format!(
                "admin `card_divider` {label:?} {wrong}"
            )));
        }
        Self::check_card_set(&self.cards, &self.resources, false)
            .map_err(|reason| Error::Message(format!("admin {reason}")))
    }

    fn check_card_set(
        cards: &[crate::Card],
        resources: &[Resource],
        on_resource: bool,
    ) -> std::result::Result<(), String> {
        let mut keys = HashSet::new();
        for card in cards {
            if !keys.insert(&card.key) {
                return Err(format!("card `{}` is added twice", card.key));
            }
            card.check(resources, on_resource)
                .map_err(|reason| format!("card `{}`: {reason}", card.key))?;
        }
        Ok(())
    }

    fn check_pages(&self) -> Result<()> {
        let mut pages = HashSet::new();
        for page in &self.pages {
            crate::breadcrumb::check(&page.breadcrumbs)
                .map_err(|error| Error::Message(format!("admin page `{}`: {error}", page.key)))?;
            let plain = !page.key.is_empty()
                && page
                    .key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            let wrong = if !plain {
                "needs a key of letters, digits, `-` and `_`"
            } else if !pages.insert(&page.key) {
                "is added twice"
            } else if self.scripts.is_empty() {
                "has nothing to draw it: add a script with `Station::script`"
            } else {
                continue;
            };
            return Err(Error::Message(format!("admin page `{}` {wrong}", page.key)));
        }
        Ok(())
    }

    fn check_roles(&self) -> Result<()> {
        let Some(roles) = &self.roles else {
            return Ok(());
        };
        let repo = &roles.repo;
        if let Some(column) = std::iter::once("id")
            .chain(crate::resource::ROLE_COLUMNS)
            .find(|c| repo.nullable(c).is_none())
        {
            return Err(Error::Message(format!("admin roles: no column `{column}`")));
        }
        for (column, wrong) in [
            ("name", !repo.is_text("name")),
            ("permissions", !repo.is_json("permissions")),
            ("members", !repo.is_json("members")),
        ] {
            if wrong {
                return Err(Error::Message(format!(
                    "admin roles: `{column}` is not the kind of column it needs"
                )));
            }
        }
        Ok(())
    }

    fn check_mfa(&self) -> Result<()> {
        let Some(mfa) = &self.mfa else {
            if self.mfa_required {
                return Err(Error::Message(
                    "admin station: `require_mfa` needs `mfa`, the table to keep the secrets in"
                        .to_string(),
                ));
            }
            return Ok(());
        };
        if let Some(column) = std::iter::once("id")
            .chain(crate::mfa::COLUMNS)
            .find(|c| mfa.nullable(c).is_none())
        {
            return Err(Error::Message(format!("admin mfa: no column `{column}`")));
        }
        for (column, wrong) in [
            ("pid", !mfa.is_text("pid")),
            ("secret", !mfa.is_text("secret")),
            ("recovery_codes", !mfa.is_json("recovery_codes")),
        ] {
            if wrong {
                return Err(Error::Message(format!(
                    "admin mfa: `{column}` is not the kind of column it needs"
                )));
            }
        }
        Ok(())
    }

    fn check_edit_locks(&self) -> Result<()> {
        use crate::edit_locks::{COLUMNS, LONGEST, SHORTEST};
        for resource in &self.resources {
            let Some(time) = resource.lockable else {
                continue;
            };
            if self.edit_locks.is_none() {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `lockable` needs `Station::locks`",
                    resource.name
                )));
            }
            if !(SHORTEST..=LONGEST).contains(&time) {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `lockable` takes from 10 seconds to a day",
                    resource.name
                )));
            }
        }
        let Some(locks) = &self.edit_locks else {
            return Ok(());
        };
        if let Some(column) = std::iter::once("id")
            .chain(COLUMNS)
            .find(|c| locks.nullable(c).is_none())
        {
            return Err(Error::Message(format!("admin locks: no column `{column}`")));
        }
        let wrong = ["resource", "record_id", "owner_pid"]
            .into_iter()
            .find(|c| !locks.is_text(c))
            .map(|c| (c, "a text"))
            .or_else(|| {
                locks
                    .time_zoned("expires_at")
                    .is_none_or(|zoned| !zoned)
                    .then_some(("expires_at", "a timestamp with a time zone"))
            });
        if let Some((column, needs)) = wrong {
            return Err(Error::Message(format!(
                "admin locks: `{column}` needs {needs} column"
            )));
        }
        Ok(())
    }

    fn check_versions(&self) -> Result<()> {
        for resource in &self.resources {
            let Some(most) = resource.versions else {
                continue;
            };
            if self.versions.is_none() {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `versions` needs `Station::versions`",
                    resource.name
                )));
            }
            if !(1..=crate::versions::MOST).contains(&most) {
                return Err(Error::Message(format!(
                    "admin resource `{}`: `versions` keeps from 1 to {} per record",
                    resource.name,
                    crate::versions::MOST
                )));
            }
        }
        let Some(versions) = &self.versions else {
            return Ok(());
        };
        if let Some(column) = std::iter::once("id")
            .chain(crate::versions::COLUMNS)
            .find(|c| versions.nullable(c).is_none())
        {
            return Err(Error::Message(format!(
                "admin versions: no column `{column}`"
            )));
        }
        let wrong = ["resource", "record_id", "user_pid"]
            .into_iter()
            .find(|c| !versions.is_text(c))
            .map(|c| (c, "a text"))
            .or_else(|| (!versions.is_json("snapshot")).then_some(("snapshot", "a JSON")));
        if let Some((column, needs)) = wrong {
            return Err(Error::Message(format!(
                "admin versions: `{column}` needs {needs} column"
            )));
        }
        Ok(())
    }

    fn check_saved_views(&self) -> Result<()> {
        let Some(views) = &self.saved_views else {
            return Ok(());
        };
        if let Some(column) = std::iter::once("id")
            .chain(crate::views::COLUMNS)
            .find(|c| views.nullable(c).is_none())
        {
            return Err(Error::Message(format!(
                "admin saved views: no column `{column}`"
            )));
        }
        let wrong = [
            ("resource", "a text"),
            ("name", "a text"),
            ("owner_pid", "a text"),
            ("query", "a text"),
        ]
        .into_iter()
        .find(|(column, _)| !views.is_text(column))
        .or_else(|| (!views.is_json("columns")).then_some(("columns", "a JSON")));
        if let Some((column, needs)) = wrong {
            return Err(Error::Message(format!(
                "admin saved views: `{column}` needs {needs} column"
            )));
        }
        Ok(())
    }

    fn check_history(&self) -> Result<()> {
        let Some(history) = &self.history else {
            if self
                .cards
                .iter()
                .any(|card| matches!(card.source, crate::card::Source::RecentActions))
            {
                return Err(Error::Message(
                    "admin card `recent_actions` needs `Station::history`".into(),
                ));
            }
            return Ok(());
        };
        if let Some(column) = std::iter::once("id")
            .chain(history::COLUMNS)
            .find(|c| history.nullable(c).is_none())
        {
            return Err(Error::Message(format!(
                "admin history: no column `{column}`"
            )));
        }
        let uuid = self.resources.iter().find(|r| r.repo.is_uuid("id"));
        if let Some(resource) = uuid.filter(|_| !history.is_text("subject_id")) {
            return Err(Error::Message(format!(
                "admin history: `subject_id` must be a string column to hold the UUIDs of \
                 `{}`",
                resource.name
            )));
        }
        Ok(())
    }

    /// A field that names a component has a script to draw it.
    fn check_components(&self, resource: &Resource) -> Result<(), String> {
        let actions = resource.actions.iter().flat_map(|a| &a.fields);
        if let Some(field) = resource
            .fields
            .iter()
            .chain(actions)
            .find(|f| f.component.is_some() && self.scripts.is_empty())
        {
            return Err(format!(
                "field `{}` names a component, but no script is \
                 added with `Station::script`",
                field.key
            ));
        }
        Ok(())
    }

    /// What a field or a `has_many` points at is there, and points back.
    fn check_relations(&self, resource: &Resource) -> Result<(), String> {
        resource.check_reference_targets(&self.resources)?;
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
        for target in resource.fields.iter().filter_map(|f| f.target.as_ref()) {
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
        for field in &resource.fields {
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
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Every `bad_*` check is called from somewhere: a check nobody calls
    /// refuses nothing, and the declaration it was written for boots anyway.
    #[test]
    fn every_bad_check_is_called() {
        fn sources(dir: &Path, into: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    sources(&path, into);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    into.push(std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let mut files = Vec::new();
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let code = files.join("\n");
        let mut names: Vec<&str> = code
            .match_indices("fn bad_")
            .map(|(at, _)| {
                let rest = &code[at + 3..];
                let end = rest
                    .find(|c: char| !(c.is_ascii_lowercase() || c == '_'))
                    .unwrap();
                &rest[..end]
            })
            .filter(|name| name.len() > "bad_".len())
            .collect();
        names.sort_unstable();
        names.dedup();
        assert!(names.len() > 15, "found only {names:?}");
        for name in names {
            let calls = code.matches(&format!("{name}(")).count();
            assert!(calls > 1, "`{name}` is declared but never called");
        }
    }
}
