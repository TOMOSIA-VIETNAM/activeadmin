//! Delivering webhooks: through a Loco worker when the app runs a queue, and
//! in a task of this process when it doesn't.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use loco_rs::{
    app::AppContext,
    bgworker::{BackgroundWorker, Queue, RetryPolicy},
    config::{QueueConfig, WorkerMode},
};
use sea_orm::DatabaseConnection;
use tokio::sync::Semaphore;

use crate::{
    repo::Repo,
    webhooks::{self, Attempt, Delivery, Retries, Sender},
    ActiveAdmin,
};

/// How long a receiver has to answer.
const TIMEOUT: Duration = Duration::from_secs(15);
/// The most characters of an answer that are kept.
const KEPT: usize = 1000;
/// The most requests on their way to one URL from a process at a time, so that
/// a bulk change doesn't crowd out the app.
const AT_ONCE: usize = 4;

struct Endpoint {
    url: String,
    shown: String,
    secret: String,
    /// Held while asking, not while waiting to ask again.
    turns: Semaphore,
}

/// Everything a delivery needs that its job doesn't carry.
struct Deliveries {
    app: AppContext,
    /// By [`webhooks::Webhook::key`].
    endpoints: HashMap<String, Endpoint>,
    log: Arc<dyn Repo>,
    /// Each tenant's database, where its log is.
    tenants: HashMap<String, DatabaseConnection>,
    retries: Retries,
    client: reqwest::Client,
}

impl Deliveries {
    fn of(active_admin: &ActiveAdmin, app: &AppContext) -> loco_rs::Result<Option<Arc<Self>>> {
        // A missing log table is refused when the panel is checked.
        let Some(log) = &active_admin.webhook_deliveries else {
            return Ok(None);
        };
        if active_admin.webhooks.is_empty() {
            return Ok(None);
        }
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            // A redirect could take the record somewhere else.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| loco_rs::Error::Message(format!("admin webhooks: {error}")))?;
        let endpoints = active_admin
            .webhooks
            .iter()
            .map(|webhook| {
                let endpoint = Endpoint {
                    url: webhook.url.clone(),
                    shown: webhook.shown_url(),
                    secret: webhook.secret.clone(),
                    turns: Semaphore::new(AT_ONCE),
                };
                (webhook.key(), endpoint)
            })
            .collect();
        let tenants = active_admin
            .tenancy
            .iter()
            .flat_map(|tenancy| &tenancy.tenants)
            .map(|tenant| (tenant.key.clone(), tenant.app.db.clone()))
            .collect();
        Ok(Some(Arc::new(Self {
            app: app.clone(),
            endpoints,
            log: log.clone(),
            tenants,
            retries: active_admin.webhook_retries,
            client,
        })))
    }

    /// Whether the app's queue provider runs a failed job again by itself.
    /// Redis doesn't, so there the retries are made by the worker process.
    fn queue_retries(&self) -> bool {
        self.app.config.workers.mode == WorkerMode::BackgroundQueue
            && !matches!(self.app.config.queue, Some(QueueConfig::Redis(_)))
    }

    fn db(&self, delivery: &Delivery) -> Option<&DatabaseConnection> {
        match &delivery.tenant {
            Some(tenant) => self.tenants.get(tenant),
            None => Some(&self.app.db),
        }
    }

    /// Send it once and write down how it went. `false` if it should be tried
    /// again: not after `410 Gone`, which says there is nothing to try.
    async fn attempt(&self, delivery: &Delivery, number: u32) -> bool {
        let (Some(endpoint), Some(db)) = (self.endpoints.get(&delivery.webhook), self.db(delivery))
        else {
            tracing::warn!(target: "loco_rs::station", delivery = %delivery.id, "dropped a delivery for a webhook or tenant that is no longer declared");
            return true;
        };
        // Never closed, so there is always a turn to wait for.
        let _turn = endpoint.turns.acquire().await.ok();
        let (status, delivered, response) = self.post(endpoint, delivery).await;
        let attempt = Attempt {
            delivery,
            url: endpoint.shown.clone(),
            number,
            status,
            delivered,
            response,
        };
        if let Err(error) = webhooks::record(&*self.log, db, attempt).await {
            tracing::error!(target: "loco_rs::station", %error, "couldn't write to the webhook delivery log");
        }
        delivered || status == Some(410)
    }

    async fn post(&self, endpoint: &Endpoint, delivery: &Delivery) -> (Option<u16>, bool, String) {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let signature =
            webhooks::signature(&endpoint.secret, &delivery.id, timestamp, &delivery.body);
        let sent = self
            .client
            .post(&endpoint.url)
            .header("content-type", "application/json")
            .header("webhook-id", &delivery.id)
            .header("webhook-timestamp", timestamp)
            .header("webhook-signature", signature)
            .body(delivery.body.clone())
            .send()
            .await;
        match sent {
            Ok(mut answer) => {
                let status = answer.status();
                // Read only as much as is kept, however long the answer is.
                let mut said = Vec::new();
                while said.len() < KEPT * 4 {
                    match answer.chunk().await {
                        Ok(Some(chunk)) => said.extend_from_slice(&chunk),
                        _ => break,
                    }
                }
                // Postgres keeps no NUL in text.
                let said = String::from_utf8_lossy(&said)
                    .chars()
                    .filter(|c| *c != '\0')
                    .take(KEPT)
                    .collect();
                (Some(status.as_u16()), status.is_success(), said)
            }
            Err(error) => {
                // The URL may carry a token.
                let error = error.without_url();
                let mut said = error.to_string();
                let mut cause = std::error::Error::source(&error);
                while let Some(source) = cause {
                    said = format!("{said}: {source}");
                    cause = source.source();
                }
                (None, false, said.chars().take(KEPT).collect())
            }
        }
    }

    /// The attempts from number `first` on, waiting before each but the
    /// first of all, longer every time.
    async fn until_delivered(&self, delivery: &Delivery, first: u32) {
        for number in first..=self.retries.times + 1 {
            if number > 1 {
                let doubled = 2u32.saturating_pow(number - 2);
                let wait = self.retries.backoff.saturating_mul(doubled);
                tokio::time::sleep(wait.min(RetryPolicy::MAX_DELAY)).await;
            }
            if self.attempt(delivery, number).await {
                return;
            }
        }
    }
}

/// The Loco worker that delivers webhooks. It is registered with what it
/// sends, by [`ActiveAdmin::connect_webhooks`].
struct WebhookWorker(Option<Arc<Deliveries>>);

#[async_trait]
impl BackgroundWorker<Delivery> for WebhookWorker {
    fn class_name() -> String {
        "ActiveAdminWebhookWorker".to_string()
    }

    /// Loco asks for this; only a registered instance has anything to send.
    fn build(_ctx: &AppContext) -> Self {
        Self(None)
    }

    async fn perform(&self, delivery: Delivery) -> loco_rs::Result<()> {
        let deliveries = self.0.as_ref().ok_or_else(|| {
            loco_rs::Error::string("register webhooks with `ActiveAdmin::connect_webhooks`")
        })?;
        if !deliveries.queue_retries() {
            // The retries wait outside the job: a receiver that is down must
            // not hold the workers the app's other jobs need.
            if !deliveries.attempt(&delivery, 1).await {
                let deliveries = deliveries.clone();
                tokio::spawn(async move { deliveries.until_delivered(&delivery, 2).await });
            }
            return Ok(());
        }
        // Loco doesn't say which attempt this is; the log does.
        let made = match deliveries.db(&delivery) {
            Some(db) => webhooks::attempts(&*deliveries.log, db, &delivery)
                .await
                .map_err(|error| loco_rs::Error::string(&error.to_string()))?,
            None => 0,
        };
        let number = u32::try_from(made).unwrap_or(u32::MAX).saturating_add(1);
        if deliveries.attempt(&delivery, number).await {
            Ok(())
        } else {
            Err(loco_rs::Error::string("the webhook was not delivered"))
        }
    }
}

struct LocoSender(Arc<Deliveries>);

impl Sender for LocoSender {
    fn send(&self, mut delivery: Delivery) {
        let deliveries = self.0.clone();
        // Apart from the request: the write is done and must not wait.
        tokio::spawn(async move {
            if deliveries.app.config.workers.mode == WorkerMode::BackgroundQueue {
                let id = delivery.id.clone();
                if let Some(db) = deliveries
                    .db(&delivery)
                    .filter(|_| deliveries.queue_retries())
                {
                    // Without it, counting the attempts only reads further.
                    delivery.since = webhooks::newest(&*deliveries.log, db).await.ok().flatten();
                }
                if let Err(error) = WebhookWorker::perform_later(&deliveries.app, delivery).await {
                    tracing::error!(target: "loco_rs::station", %error, delivery = %id, "couldn't queue a webhook");
                }
            } else {
                // Loco's other modes run a job once, or in the caller's way.
                deliveries.until_delivered(&delivery, 1).await;
            }
        });
    }
}

/// What a mounted panel sends with, if it declares webhooks.
pub(super) fn sender(
    active_admin: &ActiveAdmin,
    app: &AppContext,
) -> loco_rs::Result<Option<Arc<dyn Sender>>> {
    Ok(Deliveries::of(active_admin, app)?
        .map(|deliveries| Arc::new(LocoSender(deliveries)) as Arc<dyn Sender>))
}

impl ActiveAdmin {
    /// Register the worker that delivers [`webhooks`](ActiveAdmin::webhook), with
    /// the retries of [`webhook_retries`](ActiveAdmin::webhook_retries). Needed
    /// when the app's workers run in `BackgroundQueue` mode; does nothing
    /// without webhooks.
    ///
    /// ```ignore
    /// async fn connect_workers(ctx: &AppContext, queue: &Queue) -> Result<()> {
    ///     crate::admin::active_admin().connect_webhooks(ctx, queue).await
    /// }
    /// ```
    pub async fn connect_webhooks(&self, ctx: &AppContext, queue: &Queue) -> loco_rs::Result<()> {
        self.check_webhooks()?;
        let Some(deliveries) = Deliveries::of(self, ctx)? else {
            return Ok(());
        };
        let policy = RetryPolicy {
            max_retries: deliveries.retries.times,
            backoff: deliveries.retries.backoff,
        };
        queue
            .register_with_retry_policy(WebhookWorker(Some(deliveries)), policy)
            .await
    }
}
