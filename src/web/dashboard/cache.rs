use std::{
    future::Future,
    hash::{BuildHasher, RandomState},
    time::Duration,
};

use loco_rs::{cache::Cache, config::InMemCacheConfig};
use serde::{de::DeserializeOwned, Serialize};
use tokio::sync::Mutex;

const GATES: usize = 64;

/// Local to a mounted panel. The gate prevents a cold load from overwriting a
/// newer manual refresh, without retaining a lock for every viewer.
pub(in crate::web) struct CardCache {
    values: Cache,
    hash: RandomState,
    gates: [Mutex<()>; GATES],
}

impl Default for CardCache {
    fn default() -> Self {
        Self {
            values: loco_rs::cache::drivers::inmem::new(&InMemCacheConfig { max_capacity: 1024 }),
            hash: RandomState::new(),
            gates: std::array::from_fn(|_| Mutex::new(())),
        }
    }
}

pub(super) struct LoadPolicy<'a> {
    pub cache: &'a CardCache,
    pub key: String,
    pub ttl: Option<Duration>,
    pub force: bool,
}

impl LoadPolicy<'_> {
    pub async fn read<T>(&self, load: impl Future<Output = Result<T, String>>) -> Result<T, String>
    where
        T: Serialize + DeserializeOwned + Sync,
    {
        let Some(ttl) = self.ttl else {
            return load.await;
        };
        let index = (self.cache.hash.hash_one(&self.key) % GATES as u64) as usize;
        let _guard = self.cache.gates[index].lock().await;
        if self.force {
            let _ = self.cache.values.remove(&self.key).await;
        } else if let Ok(Some(value)) = self.cache.values.get(&self.key).await {
            return Ok(value);
        }
        let value = load.await?;
        if let Err(error) = self
            .cache
            .values
            .insert_with_expiry(&self.key, &value, ttl)
            .await
        {
            tracing::warn!(%error, "could not cache a dashboard card");
        }
        Ok(value)
    }
}
