use std::{
    collections::HashMap,
    future::Future,
    hash::{BuildHasher, RandomState},
    sync::Mutex as Lock,
    time::{Duration, Instant},
};

use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;

const GATES: usize = 64;

/// How many cards are kept. Past it, what expires first goes first.
const CAPACITY: usize = 1024;

/// Values that expire, held in this process. Each is kept as JSON, so a card
/// reads back what was stored whatever it was loaded as.
#[derive(Default)]
struct Values(Lock<HashMap<String, (Instant, Value)>>);

impl Values {
    fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let mut values = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match values.get(key) {
            Some((expires, value)) if *expires > Instant::now() => {
                serde_json::from_value(value.clone()).ok()
            }
            Some(_) => {
                values.remove(key);
                None
            }
            None => None,
        }
    }

    fn remove(&self, key: &str) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(key);
    }

    fn insert<T: Serialize + ?Sized>(
        &self,
        key: &str,
        value: &T,
        ttl: Duration,
    ) -> Result<(), serde_json::Error> {
        let value = serde_json::to_value(value)?;
        let now = Instant::now();
        let mut values = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if values.len() >= CAPACITY && !values.contains_key(key) {
            values.retain(|_, (expires, _)| *expires > now);
        }
        if values.len() >= CAPACITY && !values.contains_key(key) {
            let soonest = values
                .iter()
                .min_by_key(|(_, (expires, _))| *expires)
                .map(|(key, _)| key.clone());
            if let Some(soonest) = soonest {
                values.remove(&soonest);
            }
        }
        values.insert(key.to_string(), (now + ttl, value));
        Ok(())
    }
}

/// Local to a mounted panel. The gate prevents a cold load from overwriting a
/// newer manual refresh, without retaining a lock for every viewer.
pub(in crate::adapters::http) struct CardCache {
    values: Values,
    hash: RandomState,
    gates: [Mutex<()>; GATES],
}

impl Default for CardCache {
    fn default() -> Self {
        Self {
            values: Values::default(),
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
            self.cache.values.remove(&self.key);
        } else if let Some(value) = self.cache.values.get(&self.key) {
            return Ok(value);
        }
        let value = load.await?;
        if let Err(error) = self.cache.values.insert(&self.key, &value, ttl) {
            tracing::warn!(%error, "could not cache a dashboard card");
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn a_value_reads_back_until_it_expires() {
        let values = Values::default();
        values.insert("a", &vec![1, 2, 3], LONG).unwrap();
        values.insert("gone", &"x", Duration::ZERO).unwrap();

        assert_eq!(values.get::<Vec<i32>>("a"), Some(vec![1, 2, 3]));
        assert_eq!(values.get::<String>("gone"), None);
        assert_eq!(values.get::<String>("never"), None);
    }

    #[test]
    fn remove_drops_a_value() {
        let values = Values::default();
        values.insert("a", &1, LONG).unwrap();
        values.remove("a");

        assert_eq!(values.get::<i32>("a"), None);
    }

    #[test]
    fn a_value_of_another_shape_reads_as_missing() {
        let values = Values::default();
        values.insert("a", &"text", LONG).unwrap();

        assert_eq!(values.get::<i32>("a"), None);
    }

    #[test]
    fn a_full_cache_drops_what_expires_first() {
        let values = Values::default();
        values
            .insert("soonest", &0, Duration::from_secs(1))
            .unwrap();
        for n in 1..CAPACITY {
            values.insert(&n.to_string(), &n, LONG).unwrap();
        }
        values.insert("new", &1, LONG).unwrap();

        assert_eq!(values.get::<i32>("soonest"), None);
        assert_eq!(values.get::<i32>("new"), Some(1));
        assert_eq!(values.0.lock().unwrap().len(), CAPACITY);
    }

    #[test]
    fn replacing_a_key_in_a_full_cache_evicts_nothing() {
        let values = Values::default();
        for n in 0..CAPACITY {
            values.insert(&n.to_string(), &n, LONG).unwrap();
        }
        values.insert("0", &"again", LONG).unwrap();

        assert_eq!(values.get::<String>("0"), Some("again".to_string()));
        assert_eq!(values.get::<usize>("1"), Some(1));
        assert_eq!(values.0.lock().unwrap().len(), CAPACITY);
    }
}
