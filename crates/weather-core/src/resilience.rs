use crate::types::{EnsembleSnapshot, ProviderForecast, SpatialWeatherGrid};
use chrono::Utc;
use dashmap::DashMap;
use moka::future::Cache;
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    Closed,
    Open,
    HalfOpen,
}

impl CircuitState {
    pub fn as_str(self) -> &'static str {
        match self {
            CircuitState::Closed => "CLOSED",
            CircuitState::Open => "OPEN",
            CircuitState::HalfOpen => "HALF_OPEN",
        }
    }
}

#[derive(Debug, Clone)]
pub struct HttpCacheMeta {
    pub last_modified: Option<String>,
    pub expires_at_utc: Option<i64>,
}

#[derive(Debug)]
pub struct ProviderHealth {
    pub state: CircuitState,
    pub consecutive_failures: u32,
    pub opened_at: Option<Instant>,
    pub cooldown: Duration,
    pub success_count: u64,
    pub failure_count: u64,
    pub cache_hits: u64,
    pub not_modified_304_hits: u64,
    pub batch_coalesced_hits: u64,
    pub daily_requests: u64,
    pub day_bucket: i64,
    /// Token-bucket burst rate limiter (tokens available + last refill timestamp)
    pub bucket_tokens: f64,
    pub bucket_capacity: f64,
    pub bucket_refill_per_sec: f64,
    pub bucket_last_refill: Instant,
    pub latencies_ms: VecDeque<u64>,
    pub last_error: Option<String>,
    pub last_success_utc: Option<i64>,
    pub last_raw_sample: Option<Value>,
}

impl Default for ProviderHealth {
    fn default() -> Self {
        Self {
            state: CircuitState::Closed,
            consecutive_failures: 0,
            opened_at: None,
            cooldown: Duration::from_secs(60),
            success_count: 0,
            failure_count: 0,
            cache_hits: 0,
            not_modified_304_hits: 0,
            batch_coalesced_hits: 0,
            daily_requests: 0,
            day_bucket: Utc::now().timestamp() / 86400,
            bucket_tokens: 12.0,
            bucket_capacity: 12.0,
            bucket_refill_per_sec: 1.5,
            bucket_last_refill: Instant::now(),
            latencies_ms: VecDeque::with_capacity(64),
            last_error: None,
            last_success_utc: None,
            last_raw_sample: None,
        }
    }
}

impl ProviderHealth {
    pub fn allow_request(&mut self) -> bool {
        self.allow_request_with_quota(u64::MAX)
    }

    /// Checks Circuit Breaker state, daily hard quota ceiling, AND Token-Bucket rate limiter.
    pub fn allow_request_with_quota(&mut self, daily_quota_limit: u64) -> bool {
        let today = Utc::now().timestamp() / 86400;
        if today != self.day_bucket {
            self.day_bucket = today;
            self.daily_requests = 0;
        }
        if self.daily_requests >= daily_quota_limit {
            self.last_error = Some(format!("Daily quota limit reached ({})", daily_quota_limit));
            return false;
        }

        // Token-bucket refill
        let elapsed = self.bucket_last_refill.elapsed().as_secs_f64();
        self.bucket_tokens =
            (self.bucket_tokens + elapsed * self.bucket_refill_per_sec).min(self.bucket_capacity);
        self.bucket_last_refill = Instant::now();

        match self.state {
            CircuitState::Closed => {
                if self.bucket_tokens < 1.0 {
                    self.last_error = Some("Rate-limited by local token bucket".to_string());
                    return false;
                }
                self.bucket_tokens -= 1.0;
                true
            }
            CircuitState::HalfOpen => true,
            CircuitState::Open => {
                if let Some(opened) = self.opened_at {
                    if opened.elapsed() >= self.cooldown {
                        self.state = CircuitState::HalfOpen;
                        return true;
                    }
                }
                false
            }
        }
    }

    pub fn record_success(&mut self, latency_ms: u64, raw_sample: Option<Value>) {
        self.state = CircuitState::Closed;
        self.consecutive_failures = 0;
        self.opened_at = None;
        self.success_count += 1;
        self.daily_requests += 1;
        self.last_success_utc = Some(Utc::now().timestamp());
        self.last_error = None;
        if raw_sample.is_some() {
            self.last_raw_sample = raw_sample;
        }
        if self.latencies_ms.len() >= 64 {
            self.latencies_ms.pop_front();
        }
        self.latencies_ms.push_back(latency_ms);
    }

    pub fn record_304_hit(&mut self, latency_ms: u64) {
        self.state = CircuitState::Closed;
        self.consecutive_failures = 0;
        self.not_modified_304_hits += 1;
        self.cache_hits += 1;
        self.last_success_utc = Some(Utc::now().timestamp());
        if self.latencies_ms.len() >= 64 {
            self.latencies_ms.pop_front();
        }
        self.latencies_ms.push_back(latency_ms);
    }

    pub fn record_batch_coalesced(&mut self) {
        self.batch_coalesced_hits += 1;
    }

    pub fn record_failure(&mut self, err: String) {
        self.failure_count += 1;
        self.daily_requests += 1;
        self.consecutive_failures += 1;
        self.last_error = Some(err);
        if self.consecutive_failures >= 3 || self.state == CircuitState::HalfOpen {
            self.state = CircuitState::Open;
            self.opened_at = Some(Instant::now());
        }
    }

    pub fn record_cache_hit(&mut self) {
        self.cache_hits += 1;
    }

    pub fn avg_latency_ms(&self) -> f64 {
        if self.latencies_ms.is_empty() {
            return 0.0;
        }
        let sum: u64 = self.latencies_ms.iter().sum();
        ((sum as f64 / self.latencies_ms.len() as f64) * 10.0).round() / 10.0
    }

    pub fn p95_latency_ms(&self) -> u64 {
        if self.latencies_ms.is_empty() {
            return 0;
        }
        let mut sorted: Vec<u64> = self.latencies_ms.iter().copied().collect();
        sorted.sort_unstable();
        let idx = ((sorted.len() as f64 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(sorted.len() - 1);
        sorted[idx]
    }
}

#[derive(Debug, Clone)]
pub struct CachedForecast {
    pub forecast: ProviderForecast,
    pub inserted_at_utc: i64,
    pub fresh_ttl_secs: i64,
    pub http_meta: Option<HttpCacheMeta>,
}

impl CachedForecast {
    pub fn is_fresh(&self) -> bool {
        let now = Utc::now().timestamp();
        if let Some(ref hm) = self.http_meta {
            if let Some(exp) = hm.expires_at_utc {
                if now < exp {
                    return true;
                }
            }
        }
        now - self.inserted_at_utc <= self.fresh_ttl_secs
    }
}

/// Manages per-provider Circuit Breakers, Token-Bucket Rate Limiters, bounded Moka L1 Cache (512 entries max),
/// HTTP conditional headers (MET Norway If-Modified-Since / Expires), and Singleflight request coalescing.
pub struct ResilienceHub {
    pub health: DashMap<String, Arc<Mutex<ProviderHealth>>>,
    pub l1_cache: Cache<String, CachedForecast>,
    pub ensemble_cache: Cache<String, EnsembleSnapshot>,
    pub grid_cache: Cache<String, SpatialWeatherGrid>,
    pub inflight_locks: Cache<String, Arc<tokio::sync::Mutex<()>>>,
}

impl Default for ResilienceHub {
    fn default() -> Self {
        Self::new()
    }
}

impl ResilienceHub {
    pub fn new() -> Self {
        Self {
            health: DashMap::new(),
            l1_cache: Cache::builder()
                .max_capacity(512)
                .time_to_live(Duration::from_secs(3600))
                .build(),
            ensemble_cache: Cache::builder()
                .max_capacity(128)
                .time_to_live(Duration::from_secs(1800))
                .build(),
            grid_cache: Cache::builder()
                .max_capacity(64)
                .time_to_live(Duration::from_secs(900))
                .build(),
            inflight_locks: Cache::builder()
                .max_capacity(256)
                .time_to_idle(Duration::from_secs(120))
                .build(),
        }
    }

    pub fn health_of(&self, provider_id: &str) -> Arc<Mutex<ProviderHealth>> {
        self.health
            .entry(provider_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(ProviderHealth::default())))
            .clone()
    }

    pub async fn singleflight_lock(&self, key: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.inflight_locks
            .get_with(key.to_string(), async { Arc::new(tokio::sync::Mutex::new(())) })
            .await
    }

    pub fn cache_key(provider_id: &str, lat: f64, lon: f64, days: u8) -> String {
        format!("{}:{:.2}:{:.2}:{}", provider_id, lat, lon, days)
    }

    pub async fn get_l1(&self, key: &str) -> Option<CachedForecast> {
        self.l1_cache.get(key).await
    }

    pub async fn put_l1(
        &self,
        key: String,
        forecast: ProviderForecast,
        fresh_ttl_secs: i64,
        http_meta: Option<HttpCacheMeta>,
    ) {
        self.l1_cache
            .insert(
                key,
                CachedForecast {
                    forecast,
                    inserted_at_utc: Utc::now().timestamp(),
                    fresh_ttl_secs,
                    http_meta,
                },
            )
            .await;
    }

    pub fn clear_cache(&self) {
        self.l1_cache.invalidate_all();
        self.ensemble_cache.invalidate_all();
        self.grid_cache.invalidate_all();
    }
}
