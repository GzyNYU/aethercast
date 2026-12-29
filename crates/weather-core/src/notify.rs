use crate::types::FusedWeatherReport;
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentinelConfig {
    pub webhook_url: Option<String>,
    pub webhook_secret: Option<String>,
    pub ntfy_topic: Option<String>,
    pub rain_prob_threshold: f64,
    pub divergence_threshold_c: f64,
    pub temp_below_c: Option<f64>,
    pub temp_above_c: Option<f64>,
}

impl Default for SentinelConfig {
    fn default() -> Self {
        Self {
            webhook_url: None,
            webhook_secret: None,
            ntfy_topic: None,
            rain_prob_threshold: 60.0,
            divergence_threshold_c: 4.0,
            temp_below_c: None,
            temp_above_c: None,
        }
    }
}

/// Pure-Rust SHA-256 (FIPS 180-4) for zero-dependency RFC 2104 HMAC-SHA256 webhook signatures.
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e); h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g); h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[i * 4..(i + 1) * 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

/// Compute lowercase hex RFC 2104 HMAC-SHA256 digest for `X-AetherCast-Signature-256`.
pub fn compute_hmac_sha256_hex(secret: &[u8], payload: &[u8]) -> String {
    let mut key = [0u8; 64];
    if secret.len() > 64 {
        let hashed = sha256(secret);
        key[..32].copy_from_slice(&hashed);
    } else {
        key[..secret.len()].copy_from_slice(secret);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key[i];
        opad[i] ^= key[i];
    }
    let mut inner = Vec::with_capacity(64 + payload.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(payload);
    let inner_hash = sha256(&inner);
    let mut outer = Vec::with_capacity(96);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha256(&outer).iter().map(|b| format!("{b:02x}")).collect()
}

/// Deterministic sentinel alert evaluation over the next 24h of a fused report.
pub fn evaluate_sentinel_alerts(report: &FusedWeatherReport, cfg: &SentinelConfig) -> Vec<String> {
    let mut alerts = Vec::new();
    let window = &report.hourly[..report.hourly.len().min(24)];

    if let Some(max_pop) = window
        .iter()
        .map(|h| h.precip_prob_pct)
        .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    {
        if max_pop >= cfg.rain_prob_threshold {
            let max_mm = window.iter().map(|h| h.precip_mm).fold(0.0_f64, f64::max);
            alerts.push(format!(
                "Precipitation risk: {:.0}% peak probability (up to {:.1} mm/h) in the next 24h.",
                max_pop, max_mm
            ));
        }
    }

    if let Some(max_spread) = window
        .iter()
        .map(|h| h.temp_max - h.temp_min)
        .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    {
        if max_spread >= cfg.divergence_threshold_c {
            alerts.push(format!(
                "High model divergence: {:.1}°C spread across active NWP/AI models in the next 24h.",
                max_spread
            ));
        }
    }

    if let Some(thr) = cfg.temp_below_c {
        let min_t = window.iter().map(|h| h.temp_c).fold(f64::INFINITY, f64::min);
        if min_t.is_finite() && min_t <= thr {
            alerts.push(format!(
                "Low temperature alert: forecast drops to {:.1}°C (threshold {:.1}°C).",
                min_t, thr
            ));
        }
    }

    if let Some(thr) = cfg.temp_above_c {
        let max_t = window.iter().map(|h| h.temp_c).fold(f64::NEG_INFINITY, f64::max);
        if max_t.is_finite() && max_t >= thr {
            alerts.push(format!(
                "Heat alert: forecast reaches {:.1}°C (threshold {:.1}°C).",
                max_t, thr
            ));
        }
    }

    for official in report.alerts.iter().take(2) {
        alerts.push(format!(
            "Official {} alert ({}): {}",
            official.source, official.severity, official.headline
        ));
    }

    alerts
}

/// Format JSON payload for Discord, Telegram Bot API, or generic JSON webhook receivers.
pub fn format_webhook_payload(webhook_url: &str, title: &str, body: &str) -> Value {
    if webhook_url.contains("discord.com/api/webhooks/")
        || webhook_url.contains("discordapp.com/api/webhooks/")
    {
        json!({ "content": format!("**{}**\n{}", title, body) })
    } else if webhook_url.contains("api.telegram.org/bot") {
        // Extract chat_id query param if provided as ?chat_id=...
        let chat_id = webhook_url
            .split("chat_id=")
            .nth(1)
            .map(|s| s.split('&').next().unwrap_or(s))
            .unwrap_or("");
        json!({
            "chat_id": chat_id,
            "text": format!("{}\n\n{}", title, body),
            "disable_web_page_preview": true
        })
    } else {
        json!({
            "source": "aethercast",
            "title": title,
            "message": body,
            "timestamp_utc": chrono::Utc::now().timestamp()
        })
    }
}

/// Dispatch notification to configured Webhook (Generic/Discord/Telegram) and/or ntfy.sh topic.
pub async fn dispatch_notification(
    client: &Client,
    cfg: &SentinelConfig,
    title: &str,
    body: &str,
) -> Result<Vec<String>> {
    let mut delivered = Vec::new();
    let mut errors = Vec::new();

    if let Some(url) = cfg.webhook_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let payload = format_webhook_payload(url, title, body);
        let payload_bytes = serde_json::to_vec(&payload).unwrap_or_default();
        let target_url = if url.contains("api.telegram.org/bot") {
            url.split('?').next().unwrap_or(url).to_string()
        } else {
            url.to_string()
        };
        let secret = cfg
            .webhook_secret
            .clone()
            .or_else(|| std::env::var("AETHERCAST_WEBHOOK_SECRET").ok())
            .filter(|s| !s.trim().is_empty());
        let mut last_err = None;
        for delay_ms in [Some(250u64), Some(750u64), None] {
            let mut req = client
                .post(&target_url)
                .header("Content-Type", "application/json")
                .body(payload_bytes.clone());
            if let Some(ref sec) = secret {
                let sig = compute_hmac_sha256_hex(sec.as_bytes(), &payload_bytes);
                req = req.header("X-AetherCast-Signature-256", format!("sha256={sig}"));
            }
            match req.send().await {
                Ok(resp) if resp.status().is_success() => {
                    delivered.push(format!("webhook ({})", resp.status().as_u16()));
                    last_err = None;
                    break;
                }
                Ok(resp) if resp.status().is_server_error() => {
                    last_err = Some(format!("webhook HTTP {}", resp.status().as_u16()));
                    if let Some(ms) = delay_ms {
                        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
                    }
                }
                Ok(resp) => {
                    last_err = Some(format!("webhook HTTP {}", resp.status().as_u16()));
                    break;
                }
                Err(e) => {
                    last_err = Some(format!("webhook error: {e}"));
                    if let Some(ms) = delay_ms {
                        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
                    }
                }
            }
        }
        if let Some(err) = last_err {
            errors.push(err);
        }
    }

    if let Some(topic) = cfg.ntfy_topic.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let url = format!("https://ntfy.sh/{}", topic.trim_start_matches('/'));
        match client
            .post(&url)
            .header("Title", title)
            .header("Tags", "partly_sunny,warning")
            .body(body.to_string())
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                delivered.push(format!("ntfy:{topic} ({})", resp.status().as_u16()));
            }
            Ok(resp) => errors.push(format!("ntfy HTTP {}", resp.status().as_u16())),
            Err(e) => errors.push(format!("ntfy error: {e}")),
        }
    }

    if delivered.is_empty() && !errors.is_empty() {
        return Err(anyhow!("Notification failed: {}", errors.join("; ")));
    }
    if delivered.is_empty() {
        return Err(anyhow!("No webhook_url or ntfy_topic configured"));
    }
    Ok(delivered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{CanonicalCondition, City, ConsensusTier, FusedHourlyPoint, WeatherCategory};

    fn dummy_report(pop: f64, spread: f64, temp_c: f64) -> FusedWeatherReport {
        let pt = FusedHourlyPoint {
            timestamp: 1_760_000_000,
            temp_c,
            temp_p10: temp_c - 1.0,
            temp_p25: temp_c - 0.5,
            temp_p75: temp_c + 0.5,
            temp_p90: temp_c + 1.0,
            temp_min: temp_c - spread / 2.0,
            temp_max: temp_c + spread / 2.0,
            temp_spread_std: spread / 3.0,
            temp_baseline_median: temp_c,
            temp_simple_mean: temp_c,
            conformal_scale_applied: 1.0,
            feels_like_c: temp_c,
            dew_point_c: temp_c - 4.0,
            wet_bulb_c: temp_c - 2.0,
            wbgt_c: temp_c - 1.0,
            vpd_kpa: 0.5,
            humidity_pct: 65.0,
            pressure_hpa: 1013.0,
            wind_speed_ms: 3.0,
            wind_p10_ms: 2.0,
            wind_p90_ms: 4.5,
            wind_dir_deg: 180.0,
            wind_dir_consensus: 0.9,
            precip_mm: 1.8,
            precip_p10: 0.0,
            precip_p90: 3.0,
            precip_prob_pct: pop,
            uv_index: 2.0,
            cloud_cover_pct: 80.0,
            condition: CanonicalCondition::new(WeatherCategory::Rain, 2, true),
            hazard_preserved: false,
            consensus_score: 70.0,
            consensus_tier: ConsensusTier::Moderate,
            outlier_count: 0,
            active_sources: 5,
            effective_independent_sources: 4.5,
            contributions: vec![],
        };
        FusedWeatherReport {
            city: City {
                id: "test".into(),
                name: "London".into(),
                local_name: None,
                country: "GB".into(),
                country_code: "GB".into(),
                admin1: None,
                lat: 51.5,
                lon: -0.1,
                elevation_m: 11.0,
                timezone: "UTC".into(),
                group_tag: "Default".into(),
                sort_order: 0,
            },
            fetched_at_utc: 1_760_000_000,
            is_partial: false,
            active_source_count: 5,
            total_enabled_sources: 5,
            used_offline_fallback: false,
            has_learned_priors: false,
            current: pt.clone(),
            hourly: vec![pt],
            daily: vec![],
            aqi: None,
            alerts: vec![],
            custom_alerts: vec![],
            divergence_alerts: vec![],
            provider_statuses: vec![],
            metar_observation: None,
            nowcast_assimilation: None,
            ensemble: None,
            precip_nowcast: None,
            climate_anomaly: None,
        }
    }

    #[test]
    fn test_evaluate_sentinel_alerts() {
        let rep = dummy_report(75.0, 5.2, 2.0);
        let cfg = SentinelConfig {
            rain_prob_threshold: 60.0,
            divergence_threshold_c: 4.0,
            temp_below_c: Some(5.0),
            temp_above_c: Some(30.0),
            ..Default::default()
        };
        let alerts = evaluate_sentinel_alerts(&rep, &cfg);
        assert_eq!(alerts.len(), 3);
        assert!(alerts[0].contains("Precipitation risk"));
        assert!(alerts[1].contains("divergence"));
        assert!(alerts[2].contains("Low temperature"));
    }

    #[test]
    fn test_format_webhook_payloads() {
        let discord = format_webhook_payload("https://discord.com/api/webhooks/123/abc", "Alert", "Rain");
        assert!(discord["content"].as_str().unwrap().contains("**Alert**"));

        let tg = format_webhook_payload(
            "https://api.telegram.org/botTOKEN/sendMessage?chat_id=987654",
            "Alert",
            "Rain",
        );
        assert_eq!(tg["chat_id"], "987654");
        assert!(tg["text"].as_str().unwrap().contains("Alert"));

        let generic = format_webhook_payload("https://example.com/hook", "Alert", "Rain");
        assert_eq!(generic["source"], "aethercast");
        assert_eq!(generic["title"], "Alert");
    }

    #[test]
    fn test_hmac_sha256_rfc4231_vector() {
        // RFC 4231 Test Case 2: key="Jefe", data="what do ya want for nothing?"
        let mac = compute_hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            mac,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }
}
