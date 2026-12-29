//! Roles kept in a table of the app's: who is in which, and what each may do
//! with each resource and field.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use crate::Context;
use sea_orm::DbErr;
use serde_json::Value;

use super::{Action, Gate, Rule};
use crate::kernel::error::Result;
use crate::ActiveAdmin;
use crate::{
    repo::{Holds, Query, Repo, TableSpec},
    Resource, Rows,
};

/// The table this feature keeps its records in.
pub const TABLE: TableSpec = TableSpec {
    what: "admin roles",
    columns: &[
        ("name", Holds::Text),
        ("superadmin", Holds::Anything),
        ("permissions", Holds::Json),
        ("members", Holds::Json),
    ],
};

/// How long what the table holds is trusted before it is read again, if no
/// change was made through this server.
const KEEP: Duration = Duration::from_secs(30);
/// The most roles read. A table holding more is treated as unreadable, since
/// rights worked out from part of it could be wrong.
const MOST: u64 = 1000;

/// What a role allows with one resource.
#[derive(Clone, Debug, Default)]
pub struct Grant {
    pub actions: HashSet<String>,
    pub hidden: HashSet<String>,
    pub readonly: HashSet<String>,
}

#[derive(Clone, Debug)]
pub struct Role {
    pub id: Value,
    pub name: String,
    pub superadmin: bool,
    pub permissions: HashMap<String, Grant>,
    pub members: Vec<String>,
}

fn strings(value: &Value) -> HashSet<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

impl Role {
    pub fn from_row(row: &Value) -> Self {
        let permissions = row["permissions"]
            .as_object()
            .map(|all| {
                all.iter()
                    .map(|(resource, grant)| {
                        let grant = Grant {
                            actions: strings(&grant["actions"]),
                            hidden: strings(&grant["hidden"]),
                            readonly: strings(&grant["readonly"]),
                        };
                        (resource.clone(), grant)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            id: row["id"].clone(),
            name: row["name"].as_str().unwrap_or_default().to_string(),
            superadmin: row["superadmin"] == true,
            permissions,
            members: row["members"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

fn key(action: Action) -> &'static str {
    match action {
        Action::Read => "read",
        Action::Create => "create",
        Action::Update => "update",
        Action::Delete => "delete",
    }
}

type Read = (Instant, Arc<Vec<Role>>);

/// The roles, read from the table and remembered for a while. Each tenant has
/// a table of its own, so what one holds says nothing of another.
pub struct Roles {
    pub repo: Arc<dyn Repo>,
    cache: Mutex<HashMap<Option<Arc<str>>, Read>>,
    /// The `(resource, field)` the app itself shows to only some users.
    guarded: Mutex<HashSet<(String, String)>>,
}

impl Roles {
    pub fn new(repo: Arc<dyn Repo>) -> Self {
        Self {
            repo,
            cache: Mutex::default(),
            guarded: Mutex::default(),
        }
    }

    fn cached(&self) -> MutexGuard<'_, HashMap<Option<Arc<str>>, Read>> {
        self.cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn guarded(&self) -> MutexGuard<'_, HashSet<(String, String)>> {
        self.guarded
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The fields of `resource` that not everybody who may read it sees: those
    /// the app guards and those any role hides. `None` while the roles can't
    /// be read.
    pub(crate) async fn withheld(&self, ctx: &Context, resource: &str) -> Option<HashSet<String>> {
        let roles = self.all(ctx).await.ok()?;
        let mut withheld: HashSet<String> = roles
            .iter()
            .filter_map(|role| role.permissions.get(resource))
            .flat_map(|grant| grant.hidden.iter().cloned())
            .collect();
        withheld.extend(
            self.guarded()
                .iter()
                .filter(|(name, _)| name == resource)
                .map(|(_, field)| field.clone()),
        );
        Some(withheld)
    }

    /// Read the table again next time.
    pub fn forget(&self, ctx: &Context) {
        self.cached().remove(&ctx.tenant);
    }

    /// Every role. An error when the table can't be read: callers must then
    /// refuse, never fall back to "no roles", which would make everyone a
    /// superadmin. Errors aren't remembered, so the next request reads again.
    pub async fn all(&self, ctx: &Context) -> Result<Arc<Vec<Role>>, DbErr> {
        let held = self.cached().get(&ctx.tenant).cloned();
        if let Some((at, roles)) = held {
            if at.elapsed() < KEEP {
                return Ok(roles);
            }
        }
        let query = Query {
            page: 1,
            per_page: MOST,
            search: None,
            sort: vec![("id".to_string(), false)],
            order_values: Default::default(),
            search_also: Vec::new(),
            columns: Default::default(),
            filters: Vec::new(),
            scope: None,
            rows: Rows::All,
        };
        // One more than kept, to tell a full table from one that was cut short.
        let read = self
            .repo
            .rows(&ctx.db, &query, 0, MOST + 1)
            .await
            .and_then(|rows| {
                if rows.len() as u64 > MOST {
                    Err(DbErr::Custom(format!("more than {MOST} admin roles")))
                } else {
                    Ok(rows)
                }
            });
        let rows = read.inspect_err(|error| {
            tracing::error!(target: "loco_rs::station", %error, "couldn't read the admin roles; refusing what they would allow");
        })?;
        let roles = Arc::new(rows.iter().map(Role::from_row).collect::<Vec<_>>());
        self.cached()
            .insert(ctx.tenant.clone(), (Instant::now(), roles.clone()));
        Ok(roles)
    }

    /// Whether `pid` has every right: they're in a superadmin role, or no one
    /// is yet, so that there's someone to set the roles up. No one is while
    /// the roles can't be read.
    pub async fn is_super(&self, ctx: &Context, pid: &str) -> bool {
        self.all(ctx)
            .await
            .is_ok_and(|roles| Self::super_in(&roles, pid))
    }

    pub fn super_in(roles: &[Role], pid: &str) -> bool {
        let anyone = roles.iter().any(|r| r.superadmin && !r.members.is_empty());
        !anyone
            || roles
                .iter()
                .any(|r| r.superadmin && r.members.iter().any(|m| m == pid))
    }

    /// The grants `pid`'s roles give for `resource`: `None` for every right,
    /// none at all while the roles can't be read.
    async fn grants(&self, ctx: &Context, pid: &str, resource: &str) -> Option<Vec<Grant>> {
        let Ok(roles) = self.all(ctx).await else {
            return Some(Vec::new());
        };
        if Self::super_in(&roles, pid) {
            return None;
        }
        Some(
            roles
                .iter()
                .filter(|r| r.members.iter().any(|m| m == pid))
                .filter_map(|r| r.permissions.get(resource).cloned())
                .collect(),
        )
    }

    pub async fn allows(&self, ctx: &Context, pid: &str, resource: &str, action: Action) -> bool {
        match self.grants(ctx, pid, resource).await {
            None => true,
            Some(grants) => grants.iter().any(|g| g.actions.contains(key(action))),
        }
    }

    pub async fn sees(&self, ctx: &Context, pid: &str, resource: &str, field: &str) -> bool {
        match self.grants(ctx, pid, resource).await {
            None => true,
            Some(grants) => grants
                .iter()
                .any(|g| g.actions.contains("read") && !g.hidden.contains(field)),
        }
    }

    pub async fn edits(&self, ctx: &Context, pid: &str, resource: &str, field: &str) -> bool {
        match self.grants(ctx, pid, resource).await {
            None => true,
            Some(grants) => {
                // Whoever may update is bound by what their update roles say.
                // With no right to update, it's the New form being filled, so
                // the roles that create say which fields take a value.
                let may_update = grants.iter().any(|g| g.actions.contains("update"));
                let through = if may_update { "update" } else { "create" };
                grants
                    .iter()
                    .any(|g| g.actions.contains(through) && !g.readonly.contains(field))
            }
        }
    }
}

impl Resource {
    /// Make what the roles say part of this resource's rule and its fields'
    /// gates, on top of what the app wrote.
    pub fn follow_roles(&mut self, roles: &Arc<Roles>) {
        let name = self.name.clone();
        let before: Option<Rule> = self.access.resource.take();
        let (kept, owner) = (roles.clone(), name.clone());
        self.access.resource = Some(Arc::new(move |ctx: Context, pid: String, action| {
            let (roles, name, before) = (kept.clone(), owner.clone(), before.clone());
            Box::pin(async move {
                if !roles.allows(&ctx, &pid, &name, action).await {
                    return false;
                }
                match before {
                    Some(rule) => rule(ctx, pid, action).await,
                    None => true,
                }
            })
        }));
        for field in &mut self.fields {
            if field.see.is_some() {
                roles.guarded().insert((name.clone(), field.key.clone()));
            }
            let (key, was) = (field.key.clone(), field.see.take());
            let (kept, owner) = (roles.clone(), name.clone());
            field.see = Some(Gate::new(move |ctx: Context, pid: String| {
                let (roles, owner, key, was) =
                    (kept.clone(), owner.clone(), key.clone(), was.clone());
                async move {
                    roles.sees(&ctx, &pid, &owner, &key).await
                        && match was {
                            Some(gate) => gate.passes(&ctx, &pid).await,
                            None => true,
                        }
                }
            }));
            let (key, was) = (field.key.clone(), field.edit.take());
            let (kept, owner) = (roles.clone(), name.clone());
            field.edit = Some(Gate::new(move |ctx: Context, pid: String| {
                let (roles, owner, key, was) =
                    (kept.clone(), owner.clone(), key.clone(), was.clone());
                async move {
                    roles.edits(&ctx, &pid, &owner, &key).await
                        && match was {
                            Some(gate) => gate.passes(&ctx, &pid).await,
                            None => true,
                        }
                }
            }));
        }
    }
}

impl ActiveAdmin {
    pub fn check_roles(&self) -> Result<()> {
        match &self.roles {
            Some(roles) => Self::check_table(&crate::resource::ROLE_TABLE, &*roles.repo),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn role(superadmin: bool, members: &[&str]) -> Role {
        Role::from_row(&json!({
            "id": 1, "name": "r", "superadmin": superadmin, "permissions": {}, "members": members,
        }))
    }

    #[test]
    fn everyone_is_a_superadmin_until_someone_is() {
        assert!(Roles::super_in(&[], "ann"));
        // A superadmin role nobody is in doesn't count.
        assert!(Roles::super_in(&[role(true, &[])], "ann"));
        assert!(Roles::super_in(&[role(false, &["bob"])], "ann"));
        let roles = [role(true, &["bob"]), role(false, &["ann"])];
        assert!(Roles::super_in(&roles, "bob"));
        assert!(!Roles::super_in(&roles, "ann"));
    }
}
