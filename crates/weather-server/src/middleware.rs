use axum::{
    extract::Request,
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct AdminToken(pub Option<String>);

/// Optional Bearer token guard driven by `AdminToken` extension (`AETHERCAST_ADMIN_TOKEN`).
pub async fn admin_auth_middleware(req: Request, next: Next) -> Response {
    let expected = req
        .extensions()
        .get::<AdminToken>()
        .and_then(|t| t.0.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(expected_tok) = expected {
        let auth_ok = req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .map(|h| h == format!("Bearer {expected_tok}"))
            .unwrap_or(false);
        if !auth_ok {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "Unauthorized: set Authorization: Bearer <AETHERCAST_ADMIN_TOKEN>" })),
            )
                .into_response();
        }
    }
    next.run(req).await
}

#[derive(Clone)]
pub struct RateLimiter {
    limit_per_min: u32,
    buckets: Arc<Mutex<HashMap<String, (Instant, u32)>>>,
}

impl RateLimiter {
    pub fn new(limit_per_min: u32) -> Self {
        Self {
            limit_per_min,
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn allow(&self, client_key: &str) -> bool {
        if self.limit_per_min == 0 {
            return true;
        }
        let now = Instant::now();
        let mut map = self.buckets.lock().unwrap();
        if map.len() > 4096 {
            map.retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(120));
        }
        let entry = map.entry(client_key.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= Duration::from_secs(60) {
            *entry = (now, 1);
            return true;
        }
        if entry.1 >= self.limit_per_min {
            return false;
        }
        entry.1 += 1;
        true
    }
}

/// Sliding 60s per-IP rate limiting middleware (`AETHERCAST_RATE_LIMIT_RPM`, default 120; 0 disables).
pub async fn rate_limit_middleware(req: Request, next: Next) -> Response {
    let path = req.uri().path();
    if path == "/healthz" || path == "/readyz" || path == "/api/health" {
        return next.run(req).await;
    }
    let limiter = req.extensions().get::<RateLimiter>().cloned();
    if let Some(lim) = limiter {
        let client_ip = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("local");
        if !lim.allow(client_ip) {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, "60")],
                Json(json!({ "error": "Rate limit exceeded; retry after 60s" })),
            )
                .into_response();
        }
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limiter_enforces_quota() {
        let rl = RateLimiter::new(2);
        assert!(rl.allow("1.2.3.4"));
        assert!(rl.allow("1.2.3.4"));
        assert!(!rl.allow("1.2.3.4"));
        assert!(rl.allow("5.6.7.8"));
        let disabled = RateLimiter::new(0);
        for _ in 0..50 {
            assert!(disabled.allow("1.2.3.4"));
        }
    }
}
