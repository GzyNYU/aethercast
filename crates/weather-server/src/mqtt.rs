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
    pub pws_topic: Option<String>,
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
    let pws_topic = cfg.pws_topic.clone().filter(|s| !s.trim().is_empty());
    tracing::info!(
        "Home Assistant MQTT Auto-Discovery enabled ({}:{}, prefix={}, every {} min, pws_topic={:?})",
        target.host,
        target.port,
        cfg.discovery_prefix,
        cfg.interval_min.max(5),
        pws_topic
    );

    if let Some(ref topic) = pws_topic {
        let sub_client = client.clone();
        let topic_clone = topic.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let _ = sub_client.subscribe(topic_clone, QoS::AtMostOnce).await;
        });
    }

    let sub_engine = engine.clone();
    tokio::spawn(async move {
        loop {
            match eventloop.poll().await {
                Ok(rumqttc::Event::Incoming(rumqttc::Packet::Publish(pkt))) => {
                    if let Ok(text) = std::str::from_utf8(&pkt.payload) {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(text) {
                            let city_id = val["city_id"]
                                .as_str()
                                .map(str::to_string)
                                .or_else(|| {
                                    pkt.topic
                                        .rsplit('/')
                                        .next()
                                        .filter(|s| !s.is_empty())
                                        .map(str::to_string)
                                });
                            if let (Some(cid), Some(temp_c)) = (city_id, val["temp_c"].as_f64()) {
                                let hum = val["humidity_pct"].as_f64();
                                let obs = weather_core::types::PwsObservation {
                                    city_id: cid,
                                    station_name: val["station_name"]
                                        .as_str()
                                        .unwrap_or("MQTT")
                                        .to_string(),
                                    observed_at_utc: chrono::Utc::now().timestamp(),
                                    temp_c,
                                    dew_point_c: val["dew_point_c"]
                                        .as_f64()
                                        .or_else(|| hum.map(|rh| weather_core::physics::dew_point_c(temp_c, rh))),
                                    humidity_pct: hum,
                                    wind_speed_ms: val["wind_speed_ms"].as_f64(),
                                    pressure_hpa: val["pressure_hpa"].as_f64(),
                                    source: "mqtt".to_string(),
                                };
                                if let Err(e) = sub_engine.upsert_pws_observation(&obs) {
                                    tracing::debug!("MQTT PWS store failed: {e}");
                                }
                            }
                        }
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::debug!("MQTT eventloop error: {e}");
                    tokio::time::sleep(Duration::from_secs(10)).await;
                }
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
