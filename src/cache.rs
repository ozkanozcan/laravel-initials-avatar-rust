//! The cache behind `Avatar::to_base64`.

use std::collections::HashMap;
use std::fmt::Debug;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A string cache for rendered data URIs. [`MemoryCache`] is the default; the Laravel integration reads and writes
/// the framework cache through `AvatarFactory` instead.
pub trait AvatarCache: Debug + Send + Sync {
    /// The cached value, if present and not expired.
    fn get(&self, key: &str) -> Option<String>;
    /// Store a value. `ttl` of `None` keeps it forever.
    fn put(&self, key: &str, value: String, ttl: Option<Duration>);
    /// Remove one key.
    fn forget(&self, key: &str);
}

/// A process-local cache with expiry.
#[derive(Debug, Default)]
pub struct MemoryCache {
    entries: Mutex<HashMap<String, (String, Option<Instant>)>>,
}

impl MemoryCache {
    /// An empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many entries are stored, expired ones included until they are read.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// Whether nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl AvatarCache for MemoryCache {
    fn get(&self, key: &str) -> Option<String> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);

        match entries.get(key) {
            Some((value, None)) => Some(value.clone()),
            Some((value, Some(expires))) if *expires > Instant::now() => Some(value.clone()),
            Some(_) => {
                entries.remove(key);

                None
            }
            None => None,
        }
    }

    fn put(&self, key: &str, value: String, ttl: Option<Duration>) {
        let expires = ttl.and_then(|ttl| Instant::now().checked_add(ttl));

        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), (value, expires));
    }

    fn forget(&self, key: &str) {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner).remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_and_expires() {
        let cache = MemoryCache::new();

        cache.put("a", "1".to_owned(), None);
        cache.put("b", "2".to_owned(), Some(Duration::ZERO));
        cache.put("c", "3".to_owned(), Some(Duration::from_secs(60)));

        assert_eq!(cache.get("a").as_deref(), Some("1"));
        assert_eq!(cache.get("b"), None);
        assert_eq!(cache.get("c").as_deref(), Some("3"));
        assert_eq!(cache.len(), 2);

        cache.forget("a");

        assert_eq!(cache.get("a"), None);
    }
}
