use crate::types::FusedWeatherReport;
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentinelConfig {
    pub webhook_url: Option<String>,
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
            ntfy_topic: None,
            rain_prob_threshold: 60.0,
            divergence_threshold_c: 4.0,
            temp_below_c: None,
            temp_above_c: None,
        }
    }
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
        let target_url = if url.contains("api.telegram.org/bot") {
            url.split('?').next().unwrap_or(url).to_string()
        } else {
            url.to_string()
        };
        match client.post(&target_url).json(&payload).send().await {
            Ok(resp) if resp.status().is_success() => {
                delivered.push(format!("webhook ({})", resp.status().as_u16()));
            }
            Ok(resp) => errors.push(format!("webhook HTTP {}", resp.status().as_u16())),
            Err(e) => errors.push(format!("webhook error: {e}")),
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
}
