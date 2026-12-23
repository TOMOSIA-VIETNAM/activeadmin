//! What `ActiveAdmin::mount` refuses before serving anything: a wrong declaration
//! stops the app at boot rather than failing on some later request.
//!
//! Each check says what is wrong, in words that name the field or action; the
//! one place that knows which resource it was found in adds that.
//!
//! A check of one feature lives with that feature. Here is the order they run
//! in, and the rules that no one feature owns.

use std::collections::HashSet;

use crate::kernel::error::{Error, Result};

use super::{ActiveAdmin, RESERVED};

impl ActiveAdmin {
    /// Catch typos at boot rather than on first use.
    pub(super) fn check_declarations(&self) -> Result<()> {
        self.context_factory
            .as_ref()
            .map_err(|message| Error::Message(format!("activeadmin: {message}")))?;
        if let Some(tenancy) = &self.tenancy {
            tenancy
                .check()
                .map_err(|error| Error::Message(format!("activeadmin: {error}")))?;
        }
        self.check_notice_timeout()?;
        self.check_display()?;
        self.check_callouts()?;
        self.check_home()?;
        self.check_cards()?;
        self.check_dashboards()?;
        self.check_pages()?;
        self.check_menu()?;
        self.check_clusters()?;
        crate::breadcrumb::check(self.breadcrumbs.as_deref().unwrap_or_default())
            .map_err(|error| Error::Message(format!("activeadmin: {error}")))?;
        self.check_history()?;
        self.check_realtime()?;
        // Before the checks that would blame the column pointing at one.
        self.check_composite_keys()?;
        self.check_string_keys()?;
        self.check_webhooks()?;
        if !self.webhooks.is_empty() && self.webhook_sender.is_none() {
            return Err(Error::Message(
                "admin `webhook` needs `ActiveAdmin::mount`, in a Loco app".into(),
            ));
        }
        if let Some(repo) = &self.comments {
            Self::check_table(&crate::comments::TABLE, &**repo)?;
            if !repo
                .integer_range("id")
                .is_some_and(|(_, max)| max <= i64::MAX.into())
            {
                return Err(Error::Message(
                    self.translations[&self.locales[0]].t("comments.invalid_id", &[]),
                ));
            }
        }
        if self.explicit_authorization && self.roles.is_some() {
            return Err(Error::Message(
                "admin `explicit_authorization` isn't for a panel with `roles`: \
                 what no role allows is refused already"
                    .into(),
            ));
        }
        self.check_saved_views()?;
        if let Some(notifications) = &self.notifications {
            notifications.check().map_err(Error::Message)?;
        }
        self.check_edit_locks()?;
        self.check_versions()?;
        self.check_mfa()?;
        self.check_impersonate()?;
        self.check_obfuscate_ids()?;
        self.check_embed()?;
        self.check_roles()?;
        let mut names = HashSet::new();
        let mut types: Vec<&crate::Resource> = Vec::new();
        for resource in &self.resources {
            if resource.name == "status" {
                let declaration = if self.status_page.is_some() {
                    Some("status_page")
                } else {
                    self.staff_role.as_ref().map(|_| "staff_role")
                };
                if let Some(declaration) = declaration {
                    return Err(Error::Message(format!(
                        "admin resource `status` conflicts with `ActiveAdmin::{declaration}`"
                    )));
                }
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
            if self.tenancy.is_some() && resource.repo.custom() {
                return Err(found_in(
                    "custom sources have no tenant data context".into(),
                ));
            }
            if resource.needs_tenant() && self.tenancy.is_none() {
                return Err(found_in(
                    "`tenant_rows` needs `ActiveAdmin::tenants`".into(),
                ));
            }
            resource.check().map_err(found_in)?;
            if let Some(kind) = &resource.discriminator {
                for other in types.iter().filter(|other| resource.shares_table(other)) {
                    let Some(discriminator) = &other.discriminator else {
                        continue;
                    };
                    if kind.column != discriminator.column {
                        return Err(found_in(format!(
                            "resources on the same table need the same discriminator column as `{}`",
                            other.name,
                        )));
                    }
                    if kind.value == discriminator.value {
                        return Err(found_in(format!(
                            "a discriminator value is already used by `{}`",
                            other.name,
                        )));
                    }
                }
                types.push(resource);
            }
            resource
                .check_csv_import(&self.translations[&self.locales[0]])
                .map_err(found_in)?;
            if resource.comments.is_some() && (self.comments.is_none() || resource.singleton) {
                return Err(found_in(
                    self.translations[&self.locales[0]].t("comments.invalid_resource", &[]),
                ));
            }
            resource
                .check_calendar(&self.translations[&self.locales[0]])
                .map_err(found_in)?;
            resource
                .check_timeline(&self.translations[&self.locales[0]])
                .map_err(found_in)?;
            resource
                .check_kanban(&self.translations[&self.locales[0]])
                .map_err(found_in)?;
            resource
                .check_media(self.roles.is_some(), &self.translations[&self.locales[0]])
                .map_err(found_in)?;
            resource.check_page_controls().map_err(found_in)?;
            self.check_slots(resource).map_err(found_in)?;
            self.check_card_set(&resource.cards, true)
                .map_err(found_in)?;
            self.check_components(resource).map_err(found_in)?;
            self.check_relations(resource).map_err(found_in)?;
        }
        Ok(())
    }

    fn check_home(&self) -> Result<()> {
        match &self.home {
            Some(name) if !self.resources.iter().any(|r| &r.name == name) => Err(Error::Message(
                format!("activeadmin: `home` names `{name}`, which is not a resource"),
            )),
            _ => Ok(()),
        }
    }

    fn check_notice_timeout(&self) -> Result<()> {
        match self.notice_timeout {
            Some(timeout) if timeout.is_zero() => Err(Error::Message(
                "activeadmin: `notice_timeout` must be more than zero".to_string(),
            )),
            _ => Ok(()),
        }
    }

    pub(crate) fn check_table(
        spec: &crate::repo::TableSpec,
        table: &dyn crate::repo::Repo,
    ) -> Result<()> {
        spec.check(table).map_err(Error::Message)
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
