use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use jsonwebtoken::jwk::{Jwk, JwkSet};
use tokio::sync::{Mutex, RwLock};

use crate::auth::AuthError;

const NEGATIVE_CACHE_TTL: Duration = Duration::from_secs(10 * 60);
const NEGATIVE_CACHE_MAX_ENTRIES: usize = 1024;
const MIN_REFRESH_INTERVAL: Duration = Duration::from_secs(10);
const INITIAL_BACKOFF: Duration = Duration::from_secs(5);
const MAX_BACKOFF: Duration = Duration::from_secs(60);
const MAX_STALE_AGE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone)]
pub struct JwksCache {
    http: reqwest::Client,
    url: String,
    ttl: Duration,
    cache: Arc<RwLock<Option<CachedJwks>>>,
    refresh: Arc<Mutex<RefreshState>>,
    negative_cache: Arc<RwLock<HashMap<String, Instant>>>,
}

struct CachedJwks {
    keys: JwkSet,
    fetched_at: Instant,
}

#[derive(Default)]
struct RefreshState {
    last_attempt: Option<Instant>,
    failures: u32,
    next_attempt_at: Option<Instant>,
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
            refresh: Arc::new(Mutex::new(RefreshState::default())),
            negative_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn get_key(&self, kid: &str) -> Result<Jwk, AuthError> {
        if let Some(jwk) = self.cached_key(kid).await {
            return Ok(jwk);
        }
        if self.is_negatively_cached(kid).await {
            return Err(AuthError::UnknownKeyId(kid.to_string()));
        }

        let mut refresh = self.refresh.lock().await;

        // Another request may have refreshed the cache while we waited.
        if let Some(jwk) = self.cached_key(kid).await {
            return Ok(jwk);
        }
        if self.is_negatively_cached(kid).await {
            return Err(AuthError::UnknownKeyId(kid.to_string()));
        }

        let now = Instant::now();
        if refresh.next_attempt_at.is_some_and(|next| now < next) {
            // A recent refresh failed. Keep serving known stale keys, but do not
            // let every request start another fetch while the endpoint is down.
            if let Some(jwk) = self.stale_key(kid).await {
                tracing::warn!(
                    kid,
                    "JWKS refresh is backing off; using a stale signing key"
                );
                return Ok(jwk);
            }
            return Err(AuthError::JwksUnavailable);
        }

        // A fresh cache without this key normally means the token is unknown.
        // Rate-limit refreshes so random key IDs cannot force a fetch per request.
        if self.cache_is_fresh().await
            && refresh
                .last_attempt
                .is_some_and(|last| now.duration_since(last) < MIN_REFRESH_INTERVAL)
        {
            self.remember_unknown(kid).await;
            return Err(AuthError::UnknownKeyId(kid.to_string()));
        }

        refresh.last_attempt = Some(now);

        match self.fetch().await {
            Ok(keys) => {
                refresh.failures = 0;
                refresh.next_attempt_at = None;

                let jwk = keys.find(kid).cloned();
                *self.cache.write().await = Some(CachedJwks {
                    keys,
                    fetched_at: Instant::now(),
                });
                self.negative_cache.write().await.clear();

                if jwk.is_none() {
                    self.remember_unknown(kid).await;
                }

                jwk.ok_or_else(|| AuthError::UnknownKeyId(kid.to_string()))
            }
            Err(error) => {
                refresh.failures = refresh.failures.saturating_add(1);
                let exponent = refresh.failures.saturating_sub(1).min(4);
                let backoff = INITIAL_BACKOFF
                    .saturating_mul(1u32 << exponent)
                    .min(MAX_BACKOFF);
                refresh.next_attempt_at = Some(Instant::now() + backoff);

                if let Some(jwk) = self.stale_key(kid).await {
                    tracing::warn!(
                        %error,
                        backoff_seconds = backoff.as_secs(),
                        "JWKS refresh failed; using a stale signing key"
                    );
                    return Ok(jwk);
                }

                tracing::warn!(
                    %error,
                    backoff_seconds = backoff.as_secs(),
                    "JWKS refresh failed"
                );
                Err(AuthError::JwksUnavailable)
            }
        }
    }

    async fn cached_key(&self, kid: &str) -> Option<Jwk> {
        let cache = self.cache.read().await;
        let cached = cache.as_ref()?;
        if cached.fetched_at.elapsed() >= self.ttl {
            return None;
        }
        cached.keys.find(kid).cloned()
    }

    async fn cache_is_fresh(&self) -> bool {
        self.cache
            .read()
            .await
            .as_ref()
            .is_some_and(|cached| cached.fetched_at.elapsed() < self.ttl)
    }

    async fn stale_key(&self, kid: &str) -> Option<Jwk> {
        self.cache
            .read()
            .await
            .as_ref()
            .filter(|cached| cached.fetched_at.elapsed() < MAX_STALE_AGE)
            .and_then(|cached| cached.keys.find(kid).cloned())
    }

    async fn is_negatively_cached(&self, kid: &str) -> bool {
        let mut negative = self.negative_cache.write().await;
        match negative.get(kid).copied() {
            Some(at) if at.elapsed() < NEGATIVE_CACHE_TTL => true,
            Some(_) => {
                negative.remove(kid);
                false
            }
            None => false,
        }
    }

    async fn remember_unknown(&self, kid: &str) {
        let mut negative = self.negative_cache.write().await;
        if negative.len() >= NEGATIVE_CACHE_MAX_ENTRIES
            && let Some(oldest) = negative
                .iter()
                .min_by_key(|(_, at)| **at)
                .map(|(kid, _)| kid.clone())
        {
            negative.remove(&oldest);
        }
        negative.insert(kid.to_string(), Instant::now());
    }

    async fn fetch(&self) -> Result<JwkSet, AuthError> {
        let response = self.http.get(&self.url).send().await?.error_for_status()?;
        let keys = response.json::<JwkSet>().await?;
        tracing::info!(url = %self.url, key_count = keys.keys.len(), "refreshed JWKS");
        Ok(keys)
    }
}
