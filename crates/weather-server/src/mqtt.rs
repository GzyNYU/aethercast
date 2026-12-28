use anyhow::{anyhow, Result};
use rumqttc::{AsyncClient, MqttOptions, QoS};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use url::Url;
use weather_core::types::FusedWeatherReport;
use weather_core::WeatherEngine;

#[derive(Debug, Clone)]
pub struct MqttConfig {
    pub url: String,
    pub discovery_prefix: String,
    pub interval_min: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MqttTarget {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
}

pub fn parse_mqtt_url(raw: &str) -> Result<MqttTarget> {
    let parsed = Url::parse(raw).map_err(|e| anyhow!("Invalid AETHERCAST_MQTT_URL: {e}"))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| anyhow!("AETHERCAST_MQTT_URL missing host"))?
        .to_string();
    let port = parsed.port().unwrap_or(1883);
    let username = if parsed.username().is_empty() {
        None
    } else {
        Some(parsed.username().to_string())
    };
    let password = parsed.password().map(|p| p.to_string());
    Ok(MqttTarget {
        host,
        port,
        username,
        password,
    })
}

pub fn slugify(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    out.trim_matches('_').to_string()
}

/// Build Home Assistant MQTT Auto-Discovery config topics + shared state topic payload.
pub fn build_ha_discovery_messages(
    prefix: &str,
    report: &FusedWeatherReport,
) -> (Vec<(String, String)>, String, String) {
    let clean_prefix = prefix.trim_end_matches('/');
    let slug = slugify(&report.city.id);
    let state_topic = format!("aethercast/{slug}/state");
    let device = json!({
        "identifiers": [format!("aethercast_{slug}")],
        "name": format!("AetherCast · {}", report.city.name),
        "manufacturer": "AetherCast",
        "model": "Multi-Source Weather Fusion",
        "sw_version": env!("CARGO_PKG_VERSION"),
    });

    let sensors = [
        ("temperature", "Temperature", "°C", "temperature", "measurement", "{{ value_json.temperature }}"),
        ("feels_like", "Feels Like", "°C", "temperature", "measurement", "{{ value_json.feels_like }}"),
        ("temp_spread", "Model Spread", "°C", "temperature", "measurement", "{{ value_json.temp_spread }}"),
        ("consensus", "Model Consensus", "%", "", "measurement", "{{ value_json.consensus }}"),
        ("precip_prob", "Precipitation Probability", "%", "", "measurement", "{{ value_json.precip_prob }}"),
        ("wind_speed", "Wind Speed", "m/s", "wind_speed", "measurement", "{{ value_json.wind_speed }}"),
        ("metar_delta", "METAR Assimilation Delta", "°C", "temperature", "measurement", "{{ value_json.metar_delta }}"),
        ("condition", "Condition", "", "", "", "{{ value_json.condition }}"),
        ("active_alerts", "Active Alerts", "", "", "measurement", "{{ value_json.active_alerts }}"),
    ];

    let mut configs = Vec::with_capacity(sensors.len());
    for (key, name, unit, dev_cls, state_cls, tpl) in sensors {
        let topic = format!("{clean_prefix}/sensor/aethercast_{slug}_{key}/config");
        let mut payload = json!({
            "name": name,
            "unique_id": format!("aethercast_{slug}_{key}"),
            "state_topic": state_topic,
            "value_template": tpl,
            "device": device,
        });
        if !unit.is_empty() {
            payload["unit_of_measurement"] = json!(unit);
        }
        if !dev_cls.is_empty() && dev_cls != "null" {
            payload["device_class"] = json!(dev_cls);
        }
        if !state_cls.is_empty() {
            payload["state_class"] = json!(state_cls);
        }
        configs.push((topic, payload.to_string()));
    }

    let state = json!({
        "temperature": report.current.temp_c,
        "feels_like": report.current.feels_like_c,
        "temp_p10": report.current.temp_p10,
        "temp_p90": report.current.temp_p90,
        "temp_spread": ((report.current.temp_max - report.current.temp_min).max(0.0) * 100.0).round() / 100.0,
        "consensus": report.current.consensus_score.round(),
        "precip_prob": report.current.precip_prob_pct.round(),
        "wind_speed": report.current.wind_speed_ms,
        "condition": report.current.condition.label_en,
        "metar_delta": report.nowcast_assimilation.as_ref().filter(|a| a.applied).map(|a| a.applied_t0_delta_c).unwrap_or(0.0),
        "active_alerts": report.alerts.len() + report.custom_alerts.len(),
    })
    .to_string();

    (configs, state_topic, state)
}

pub fn spawn_mqtt_publisher(engine: Arc<WeatherEngine>, cfg: MqttConfig) {
    let target = match parse_mqtt_url(&cfg.url) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("MQTT publisher disabled: {e}");
            return;
        }
    };
    let interval = Duration::from_secs(cfg.interval_min.max(5) * 60);
    let client_id = format!("aethercast-{}", std::process::id());
    let mut opts = MqttOptions::new(client_id, &target.host, target.port);
    opts.set_keep_alive(Duration::from_secs(30));
    if let (Some(u), Some(p)) = (target.username.as_deref(), target.password.as_deref()) {
        opts.set_credentials(u, p);
    }

    let (client, mut eventloop) = AsyncClient::new(opts, 64);
    tracing::info!(
        "Home Assistant MQTT Auto-Discovery enabled ({}:{}, prefix={}, every {} min)",
        target.host,
        target.port,
        cfg.discovery_prefix,
        cfg.interval_min.max(5)
    );

    tokio::spawn(async move {
        loop {
            if let Err(e) = eventloop.poll().await {
                tracing::debug!("MQTT eventloop error: {e}");
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        }
    });

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            if let Ok(cities) = engine.list_cities() {
                for city in cities.into_iter().take(8) {
                    if let Ok(rep) = engine.fetch_fused_weather(&city, 2, false, None::<fn(_)>).await {
                        let (configs, state_topic, state) =
                            build_ha_discovery_messages(&cfg.discovery_prefix, &rep);
                        for (topic, payload) in configs {
                            let _ = client.publish(topic, QoS::AtLeastOnce, true, payload).await;
                        }
                        let _ = client.publish(state_topic, QoS::AtLeastOnce, true, state).await;
                    }
                }
            }
            tokio::time::sleep(interval).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_mqtt_url() {
        let t = parse_mqtt_url("mqtt://alice:secret@homeassistant.local:1884").unwrap();
        assert_eq!(t.host, "homeassistant.local");
        assert_eq!(t.port, 1884);
        assert_eq!(t.username.as_deref(), Some("alice"));
        assert_eq!(t.password.as_deref(), Some("secret"));

        let t2 = parse_mqtt_url("mqtt://192.168.1.10").unwrap();
        assert_eq!(t2.port, 1883);
        assert_eq!(t2.username, None);
    }

    #[test]
    fn test_slugify() {
        assert_eq!(slugify("city-london"), "city_london");
        assert_eq!(slugify("New York"), "new_york");
    }
}
