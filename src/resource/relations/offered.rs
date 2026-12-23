//! Narrowing which records a relation may be pointed at.

use std::{fmt, future::Future, pin::Pin, sync::Arc};

use crate::Context;
use sea_orm::Condition;
use serde_json::Value;

use crate::resource::{Field, Resource};

/// Who is choosing, and for which record, as [`Field::choices_where`] gets it.
#[derive(Clone)]
#[non_exhaustive]
pub struct Choosing {
    pub ctx: Context,
    pub user_pid: String,
    /// Every column as stored now; `None` for a new record, or when choosing
    /// for many at once.
    pub record: Option<Value>,
}

type Narrow = dyn Fn(Choosing) -> Pin<Box<dyn Future<Output = Condition> + Send>> + Send + Sync;

/// The app's condition on the records offered.
#[derive(Clone)]
pub(crate) struct ChoiceRule(Arc<Narrow>);

impl fmt::Debug for ChoiceRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ChoiceRule")
    }
}

impl Field {
    /// Of the records a `belongs_to` or many-to-many field could point to,
    /// offer and accept only those matching `condition`, on their columns.
    ///
    /// ```ignore
    /// Field::belongs_to("category_id", "categories", "name").choices_where(|_| async {
    ///     Condition::all().add(categories::Column::Active.eq(true))
    /// })
    /// ```
    ///
    /// What a record already points to may stay, and filters still offer
    /// everything.
    #[must_use]
    pub fn choices_where<F, Fut>(mut self, condition: F) -> Self
    where
        F: Fn(Choosing) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Condition> + Send + 'static,
    {
        let earlier = self.choices.take();
        self.choices = Some(ChoiceRule(Arc::new(move |choosing: Choosing| {
            let earlier = earlier.as_ref().map(|e| (e.0)(choosing.clone()));
            let this = condition(choosing);
            Box::pin(async move {
                match earlier {
                    Some(earlier) => Condition::all().add(earlier.await).add(this.await),
                    None => this.await,
                }
            })
        })));
        self
    }
}

impl Resource {
    /// The condition on what `field` may point to, if it has one.
    pub(crate) async fn offered(
        &self,
        field: &Field,
        ctx: &Context,
        user_pid: &str,
        record: Option<&Value>,
    ) -> Option<Condition> {
        let rule = field.choices.as_ref()?;
        let choosing = Choosing {
            ctx: ctx.clone(),
            user_pid: user_pid.to_string(),
            record: record.cloned(),
        };
        Some((rule.0)(choosing).await)
    }
}
