use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use jsonwebtoken::jwk::{Jwk, JwkSet};
use tokio::sync::{Mutex, RwLock};

use crate::auth::AuthError;

#[derive(Clone)]
pub struct JwksCache {
    http: reqwest::Client,
    url: String,
    ttl: Duration,
    cache: Arc<RwLock<Option<CachedJwks>>>,
    refresh_lock: Arc<Mutex<()>>,
}

struct CachedJwks {
    keys: JwkSet,
    fetched_at: Instant,
}

impl JwksCache {
    pub fn new(url: String, ttl: Duration) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .user_agent(concat!(
                "rust-entra-api/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/gjmoyer/rust-entra-api)"
            ))
            .build()
            .expect("failed to build the JWKS HTTP client");

        Self {
            http,
            url,
            ttl,
            cache: Arc::new(RwLock::new(None)),
            refresh_lock: Arc::new(Mutex::new(())),
        }
    }

    pub async fn get_key(&self, kid: &str) -> Result<Jwk, AuthError> {
        if let Some(jwk) = self.cached_key(kid).await {
            return Ok(jwk);
        }

        let _refresh_guard = self.refresh_lock.lock().await;

        // Another request may have refreshed the cache while we waited.
        if let Some(jwk) = self.cached_key(kid).await {
            return Ok(jwk);
        }

        let keys = match self.fetch().await {
            Ok(keys) => keys,
            Err(error) => {
                // Serving a stale key is better than failing every request during a
                // transient Microsoft identity platform outage.
                if let Some(jwk) = self.stale_key(kid).await {
                    tracing::warn!(%error, "JWKS refresh failed; using a stale signing key");
                    return Ok(jwk);
                }
                return Err(error);
            }
        };

        let jwk = keys.find(kid).cloned();
        *self.cache.write().await = Some(CachedJwks {
            keys,
            fetched_at: Instant::now(),
        });

        jwk.ok_or_else(|| AuthError::UnknownKeyId(kid.to_string()))
    }

    async fn cached_key(&self, kid: &str) -> Option<Jwk> {
        let cache = self.cache.read().await;
        let cached = cache.as_ref()?;
        if cached.fetched_at.elapsed() >= self.ttl {
            return None;
        }
        cached.keys.find(kid).cloned()
    }

    async fn stale_key(&self, kid: &str) -> Option<Jwk> {
        self.cache
            .read()
            .await
            .as_ref()
            .and_then(|cached| cached.keys.find(kid).cloned())
    }

    async fn fetch(&self) -> Result<JwkSet, AuthError> {
        let response = self.http.get(&self.url).send().await?.error_for_status()?;
        let keys = response.json::<JwkSet>().await?;
        tracing::info!(url = %self.url, key_count = keys.keys.len(), "refreshed JWKS");
        Ok(keys)
    }
}
