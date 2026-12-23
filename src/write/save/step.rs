//! Checking one step of a form before the next, without writing anything.

use std::borrow::Cow;

use serde_json::{Map, Value};

use super::{take_links, take_virtual};
use crate::{
    resource::{relations, Write},
    write::{Actor, Failure},
    Action, Resource,
};

impl Actor<'_> {
    /// Hold what's been typed up to step `step` to the rules a save holds it
    /// to: permissions, rows, fields, references and uniqueness. No hook runs,
    /// as hooks may act, and the save checks everything again.
    ///
    /// Earlier steps are checked too, as this one may depend on them. A
    /// [`validate`](Resource::validate) rule is promised a whole record, so on
    /// a new one it waits until the later steps are filled in.
    pub(crate) async fn check_step(
        &self,
        name: &str,
        step: usize,
        id: Option<&str>,
        sent: &Map<String, Value>,
    ) -> Result<(), Failure> {
        let action = match id {
            Some(_) => Action::Update,
            None => Action::Create,
        };
        let base = self.resource(name, action).await?;
        let whole = self.whole(&base)?;
        if !base
            .sections
            .get(step)
            .is_some_and(|section| section.step && section.visible)
        {
            return Err(Failure::NotFound);
        }
        let before = match id {
            Some(id) => Some(self.editable(&base, whole, id, sent).await?),
            None => {
                if whole.singleton && whole.repo.count(&self.ctx.db, &whole.everything()).await? > 0
                {
                    return Err(Failure::Rejected(
                        self.messages.t("errors.single_exists", &[]),
                    ));
                }
                None
            }
        };
        let (input, resource) = match &before {
            Some(row) => self.unlocked(&base, sent, row)?,
            None => (sent.clone(), Cow::Borrowed(&*base)),
        };
        let write = match before {
            Some(_) => Write::Replace,
            None => Write::Create,
        };
        // Which step each field is in; `None` for what no step holds.
        let step_of = |key: &str| {
            let field = resource.fields.iter().find(|f| f.key == key)?;
            field.section.filter(|&at| resource.sections[at].step)
        };
        let reached = |key: &str| step_of(key).is_some_and(|at| at <= step);
        let later = |key: &str| step_of(key).is_some_and(|at| at > step);

        let mut part = resource.clone().into_owned();
        part.fields.retain(|f| reached(&f.key));
        part.checks.clear();
        for field in &mut part.fields {
            // Half a scope would be compared with nothing.
            let unfinished = field
                .constraints
                .unique
                .as_ref()
                .is_some_and(|unique| unique.within.iter().any(|column| later(column)));
            if unfinished {
                field.constraints.unique = None;
            }
        }
        let mut clean = self.checked(&part, &input, write, before.as_ref()).await?;
        self.check_files(&part, &clean, before.as_ref()).await?;
        take_links(&self.active_admin.resources, whole, &mut clean);
        take_virtual(&part, &mut clean);
        if let Some(kind) = &whole.discriminator {
            clean.insert(kind.column.clone(), kind.value.as_str().into());
        }
        let current = id.and_then(|id| base.id(id)).zip(before.as_ref());
        self.check_unique(&part, &clean, current).await?;

        let complete = before.is_some()
            || resource
                .fields
                .iter()
                .filter(|f| f.writable() && later(&f.key))
                .all(|f| input.get(&f.key).is_some_and(|v| !v.is_null() && v != ""));
        if resource.checks.is_empty() || !complete {
            return Ok(());
        }
        match self
            .checked(&resource, &input, write, before.as_ref())
            .await
        {
            Err(Failure::Invalid(mut errors)) => {
                errors.retain(|key, _| reached(key.split('.').next().unwrap_or(key)));
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(Failure::Invalid(errors))
                }
            }
            other => other.map(drop),
        }
    }

    /// Record `id` as stored, if this user may edit it now.
    async fn editable(
        &self,
        base: &Resource,
        whole: &Resource,
        id: &str,
        sent: &Map<String, Value>,
    ) -> Result<Value, Failure> {
        let id = base.id(id).ok_or(Failure::NotFound)?;
        let reach = self.rows(base).await;
        let mut row = base
            .repo
            .find(&self.ctx.db, id, &reach)
            .await?
            .ok_or(Failure::NotFound)?;
        if whole.trashed(&row) {
            return Err(Failure::RecordNotAllowed);
        }
        self.check_record(base, Action::Update, &row).await?;
        self.check_not_held(base, id).await?;
        relations::load_links(&self.ctx.db, whole, std::slice::from_mut(&mut row)).await?;
        self.load_through(base, std::slice::from_mut(&mut row))
            .await?;
        if let Some(column) = &whole.lock {
            let seen = sent.get("_version").filter(|v| !v.is_null());
            if seen.is_some_and(|seen| row[column] != *seen) {
                return Err(Failure::Stale);
            }
        }
        Ok(row)
    }
}
