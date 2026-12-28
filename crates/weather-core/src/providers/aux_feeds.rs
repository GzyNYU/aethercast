use crate::types::{MetarObservation, RadarFrame, RadarFrames, SpaceWeatherSnapshot, WeatherAlert};
use anyhow::{anyhow, Result};
use chrono::DateTime;
use reqwest::Client;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct RainViewerResp {
    generated: Option<i64>,
    host: String,
    radar: Option<RainViewerRadar>,
    satellite: Option<RainViewerSatellite>,
}

#[derive(Debug, Deserialize)]
struct RainViewerRadar {
    past: Option<Vec<RainViewerItem>>,
    nowcast: Option<Vec<RainViewerItem>>,
}

#[derive(Debug, Deserialize)]
struct RainViewerSatellite {
    infrared: Option<Vec<RainViewerItem>>,
}

#[derive(Debug, Clone, Deserialize)]
struct RainViewerItem {
    time: i64,
    path: String,
}

/// Fetch global live precipitation radar & IR satellite frames from RainViewer (zero-key).
pub async fn fetch_rainviewer_frames(client: &Client) -> Result<RadarFrames> {
    let resp = client
        .get("https://api.rainviewer.com/public/weather-maps.json")
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("RainViewer HTTP {}", resp.status()));
    }
    let parsed: RainViewerResp = resp.json().await?;
    let host = parsed.host.trim_end_matches('/').to_string();

    let to_frames = |items: Option<Vec<RainViewerItem>>, suffix: &str| -> Vec<RadarFrame> {
        items
            .unwrap_or_default()
            .into_iter()
            .map(|it| RadarFrame {
                time: it.time,
                tile_url_template: format!("{}{}/256/{{z}}/{{x}}/{{y}}/{}", host, it.path, suffix),
                path: it.path,
            })
            .collect()
    };

    Ok(RadarFrames {
        host: host.clone(),
        generated_utc: parsed.generated.unwrap_or_else(|| chrono::Utc::now().timestamp()),
        past: to_frames(parsed.radar.as_ref().and_then(|r| r.past.clone()), "2/1_1.png"),
        nowcast: to_frames(parsed.radar.as_ref().and_then(|r| r.nowcast.clone()), "2/1_1.png"),
        satellite: to_frames(parsed.satellite.and_then(|s| s.infrared), "0/0_0.png"),
    })
}

#[derive(Debug, Deserialize)]
struct NwsResp {
    features: Option<Vec<NwsFeature>>,
}

#[derive(Debug, Deserialize)]
struct NwsFeature {
    properties: NwsAlertProps,
    #[serde(default)]
    geometry: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct NwsAlertProps {
    event: Option<String>,
    severity: Option<String>,
    headline: Option<String>,
    description: Option<String>,
    effective: Option<String>,
    expires: Option<String>,
}

/// Official NOAA/NWS severe weather alerts (auto-triggered for US coordinates, zero-key).
pub async fn fetch_noaa_nws_alerts(client: &Client, lat: f64, lon: f64) -> Vec<WeatherAlert> {
    if !(18.0..=72.0).contains(&lat) || !(-170.0..=-65.0).contains(&lon) {
        return vec![];
    }
    let url = format!(
        "https://api.weather.gov/alerts/active?point={:.4},{:.4}",
        lat, lon
    );
    let Ok(resp) = client
        .get(&url)
        .header(reqwest::header::USER_AGENT, "AetherCast/2.0 (weather-visualizer-v2)")
        .header(reqwest::header::ACCEPT, "application/geo+json")
        .send()
        .await
    else {
        return vec![];
    };
    if !resp.status().is_success() {
        return vec![];
    }
    let Ok(parsed) = resp.json::<NwsResp>().await else {
        return vec![];
    };
    parsed
        .features
        .unwrap_or_default()
        .into_iter()
        .map(|f| {
            let p = f.properties;
            WeatherAlert {
                source: "NOAA / NWS".to_string(),
                event: p.event.unwrap_or_else(|| "Weather Alert".to_string()),
                severity: p.severity.unwrap_or_else(|| "Moderate".to_string()),
                headline: p.headline.unwrap_or_default(),
                description: p.description.unwrap_or_default(),
                effective_utc: p
                    .effective
                    .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                    .map(|d| d.timestamp()),
                expires_utc: p
                    .expires
                    .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                    .map(|d| d.timestamp()),
                geometry_geojson: f.geometry,
            }
        })
        .collect()
}

#[derive(Debug, Deserialize)]
struct MetarItem {
    #[serde(rename = "icaoId")]
    icao_id: Option<String>,
    name: Option<String>,
    #[serde(rename = "obsTime")]
    obs_time: Option<i64>,
    temp: Option<f64>,
    dewp: Option<f64>,
    wdir: Option<serde_json::Value>,
    wspd: Option<f64>,
    altim: Option<f64>,
    #[serde(rename = "rawOb")]
    raw_ob: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
    elev: Option<f64>,
    #[serde(rename = "fltCat")]
    flt_cat: Option<String>,
    visib: Option<serde_json::Value>,
}

fn parse_metar_visibility_m(val: Option<&serde_json::Value>) -> Option<f64> {
    let v = val?;
    let sm = if let Some(n) = v.as_f64() {
        n
    } else {
        let s = v.as_str()?;
        s.trim().trim_end_matches('+').parse::<f64>().ok()?
    };
    if sm.is_finite() && sm >= 0.0 {
        Some((sm * 1609.344).round())
    } else {
        None
    }
}

fn metar_item_to_obs(item: MetarItem, ref_lat_lon: Option<(f64, f64)>) -> MetarObservation {
    let wdir_deg = item.wdir.and_then(|v| v.as_f64());
    // METAR wspd is in knots -> convert to m/s
    let wspd_ms = item.wspd.map(|kt| kt * 0.514444);
    let distance_km = match (ref_lat_lon, item.lat, item.lon) {
        (Some((rlat, rlon)), Some(mlat), Some(mlon)) => {
            Some(weather_math::haversine_km(rlat, rlon, mlat, mlon))
        }
        _ => None,
    };

    let flight_category = item.flt_cat.filter(|s| !s.trim().is_empty());
    let visibility_m = parse_metar_visibility_m(item.visib.as_ref());

    MetarObservation {
        icao_id: item.icao_id.unwrap_or_else(|| "METAR".to_string()),
        station_name: item.name,
        observed_at_utc: item.obs_time.unwrap_or_else(|| chrono::Utc::now().timestamp()),
        temp_c: item.temp,
        dew_point_c: item.dewp,
        wind_speed_ms: wspd_ms,
        wind_dir_deg: wdir_deg,
        altimeter_hpa: item.altim,
        raw_ob: item.raw_ob,
        lat: item.lat,
        lon: item.lon,
        elevation_m: item.elev,
        distance_km,
        flight_category,
        visibility_m,
    }
}

/// Fetch nearest airport METAR real-time ground observation via AviationWeather (zero-key).
pub async fn fetch_nearest_metar(client: &Client, lat: f64, lon: f64) -> Option<MetarObservation> {
    let delta = 0.6;
    let url = format!(
        "https://aviationweather.gov/api/data/metar?bbox={:.3},{:.3},{:.3},{:.3}&format=json",
        lat - delta,
        lon - delta,
        lat + delta,
        lon + delta
    );
    let resp = client
        .get(&url)
        .header(reqwest::header::USER_AGENT, "AetherCast/4.2")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let items: Vec<MetarItem> = resp.json().await.ok()?;
    let nearest = items.into_iter().min_by(|a, b| {
        let da = match (a.lat, a.lon) {
            (Some(mlat), Some(mlon)) => weather_math::haversine_km(lat, lon, mlat, mlon),
            _ => f64::MAX,
        };
        let db = match (b.lat, b.lon) {
            (Some(mlat), Some(mlon)) => weather_math::haversine_km(lat, lon, mlat, mlon),
            _ => f64::MAX,
        };
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    })?;

    Some(metar_item_to_obs(nearest, Some((lat, lon))))
}

/// Fetch historical METAR observations for a batch of ICAO stations via AviationWeather (zero-key).
pub async fn fetch_metar_history_by_icao(
    client: &Client,
    icao_ids: &[&str],
    hours: u16,
) -> Result<Vec<MetarObservation>> {
    if icao_ids.is_empty() {
        return Ok(vec![]);
    }
    let csv = icao_ids.join(",");
    let clamped_hours = hours.clamp(1, 96);
    let url = format!(
        "https://aviationweather.gov/api/data/metar?ids={}&format=json&hours={}",
        csv, clamped_hours
    );
    let resp = client
        .get(&url)
        .header(reqwest::header::USER_AGENT, "AetherCast/4.2")
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("AviationWeather METAR history HTTP {}", resp.status()));
    }
    let items: Vec<MetarItem> = resp.json().await?;
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let obs = metar_item_to_obs(item, None);
        if obs.temp_c.map(|t| t.is_finite()).unwrap_or(false)
            && seen.insert((obs.icao_id.clone(), obs.observed_at_utc))
        {
            out.push(obs);
        }
    }
    Ok(out)
}

fn meteoalarm_slug(country_code: &str) -> Option<&'static str> {
    match country_code.trim().to_ascii_uppercase().as_str() {
        "GB" | "UK" => Some("united-kingdom"),
        "DE" => Some("germany"),
        "FR" => Some("france"),
        "CH" => Some("switzerland"),
        "ES" => Some("spain"),
        "IT" => Some("italy"),
        "NL" => Some("netherlands"),
        "NO" => Some("norway"),
        "SE" => Some("sweden"),
        "PL" => Some("poland"),
        "AT" => Some("austria"),
        "BE" => Some("belgium"),
        "PT" => Some("portugal"),
        "DK" => Some("denmark"),
        "FI" => Some("finland"),
        "IE" => Some("ireland"),
        "IS" => Some("iceland"),
        "CZ" => Some("czechia"),
        "GR" => Some("greece"),
        "HU" => Some("hungary"),
        "RO" => Some("romania"),
        "HR" => Some("croatia"),
        "SI" => Some("slovenia"),
        "SK" => Some("slovakia"),
        _ => None,
    }
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = block.find(&open)?;
    let gt = block[start..].find('>')? + start + 1;
    let close = format!("</{tag}>");
    let end = block[gt..].find(&close)? + gt;
    let raw = block[gt..end].trim();
    if raw.is_empty() {
        return None;
    }
    let unescaped = raw
        .replace("<![CDATA[", "")
        .replace("]]>", "")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    let trimmed = unescaped.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// Parse MeteoAlarm legacy Atom XML feed into `WeatherAlert` records (zero extra XML deps).
pub fn parse_meteoalarm_atom(xml: &str, max_items: usize) -> Vec<WeatherAlert> {
    let mut alerts = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<entry") {
        rest = &rest[start..];
        let Some(end) = rest.find("</entry>") else {
            break;
        };
        let entry = &rest[..end + "</entry>".len()];
        rest = &rest[end + "</entry>".len()..];

        let event = extract_xml_tag(entry, "cap:event")
            .or_else(|| extract_xml_tag(entry, "title"))
            .unwrap_or_else(|| "Weather Warning".to_string());
        let severity = extract_xml_tag(entry, "cap:severity").unwrap_or_else(|| "Moderate".to_string());
        let headline = extract_xml_tag(entry, "title").unwrap_or_else(|| event.clone());
        let description = extract_xml_tag(entry, "summary")
            .or_else(|| extract_xml_tag(entry, "content"))
            .unwrap_or_default();
        let effective_utc = extract_xml_tag(entry, "cap:effective")
            .or_else(|| extract_xml_tag(entry, "updated"))
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|d| d.timestamp());
        let expires_utc = extract_xml_tag(entry, "cap:expires")
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|d| d.timestamp());

        alerts.push(WeatherAlert {
            source: "MeteoAlarm (EU)".to_string(),
            event,
            severity,
            headline,
            description,
            effective_utc,
            expires_utc,
            geometry_geojson: None,
        });
        if alerts.len() >= max_items {
            break;
        }
    }
    alerts
}

/// Official European MeteoAlarm severe weather warnings (zero-key Atom feed).
pub async fn fetch_meteoalarm_alerts(client: &Client, country_code: &str) -> Vec<WeatherAlert> {
    let Some(slug) = meteoalarm_slug(country_code) else {
        return vec![];
    };
    let url = format!("https://feeds.meteoalarm.org/feeds/meteoalarm-legacy-atom-{slug}");
    let Ok(resp) = client
        .get(&url)
        .header(reqwest::header::USER_AGENT, "AetherCast/4.0 (weather-visualizer-v2)")
        .send()
        .await
    else {
        return vec![];
    };
    if !resp.status().is_success() {
        return vec![];
    }
    let Ok(xml) = resp.text().await else {
        return vec![];
    };
    parse_meteoalarm_atom(&xml, 5)
}

#[derive(Debug, Deserialize)]
struct JmaBosaiOverview {
    #[serde(rename = "headlineText")]
    headline_text: Option<String>,
    text: Option<String>,
    #[serde(rename = "reportDatetime")]
    report_datetime: Option<String>,
}

/// Official JMA public weather advisory summary for Japan coordinates (graceful fallback).
pub async fn fetch_jma_japan_alerts(client: &Client, lat: f64, lon: f64) -> Vec<WeatherAlert> {
    if !(24.0..=46.0).contains(&lat) || !(122.0..=146.0).contains(&lon) {
        return vec![];
    }
    // Nearest major JMA office code heuristic (Tokyo/Osaka/Sapporo/Fukuoka/Okinawa)
    let office = if lat >= 41.0 {
        "016000" // Sapporo
    } else if lat >= 34.5 && lon >= 137.0 {
        "130000" // Tokyo
    } else if lat >= 33.5 && lon >= 132.5 {
        "270000" // Osaka
    } else if lat >= 30.0 {
        "400000" // Fukuoka
    } else {
        "471000" // Okinawa
    };
    let url = format!("https://www.jma.go.jp/bosai/forecast/data/overview_forecast/{office}.json");
    let Ok(resp) = client
        .get(&url)
        .header(reqwest::header::USER_AGENT, "AetherCast/4.0 (weather-visualizer-v2)")
        .send()
        .await
    else {
        return vec![];
    };
    if !resp.status().is_success() {
        return vec![];
    }
    let Ok(parsed) = resp.json::<JmaBosaiOverview>().await else {
        return vec![];
    };
    let headline = parsed.headline_text.unwrap_or_default().trim().to_string();
    if headline.is_empty() {
        return vec![];
    }
    let severe_keywords = ["警報", "注意報", "大雨", "暴風", "大雪", "雷", "高潮", "Warning", "Advisory"];
    if !severe_keywords.iter().any(|k| headline.contains(k)) {
        return vec![];
    }
    let severity = if headline.contains("警報") || headline.contains("Warning") {
        "Severe"
    } else {
        "Moderate"
    };
    vec![WeatherAlert {
        source: "JMA (Japan)".to_string(),
        event: "JMA Weather Advisory".to_string(),
        severity: severity.to_string(),
        headline,
        description: parsed.text.unwrap_or_default().trim().to_string(),
        effective_utc: parsed
            .report_datetime
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|d| d.timestamp()),
        expires_utc: None,
        geometry_geojson: None,
    }]
}

/// Parse NOAA SWPC planetary Kp JSON array into `(kp_index, observed_at)`.
fn parse_swpc_kp_json(val: &serde_json::Value) -> Option<(f64, String)> {
    let arr = val.as_array()?;
    for item in arr.iter().rev() {
        let kp_val = item.get("Kp").or_else(|| item.get("kp"));
        let kp_num = kp_val.and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        });
        if let Some(kp) = kp_num {
            if kp.is_finite() {
                let ts = item
                    .get("time_tag")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                return Some((kp.clamp(0.0, 9.0), ts));
            }
        }
    }
    None
}

/// Parse NOAA SWPC 1-minute real-time solar wind JSON array for latest finite `proton_speed` (km/s).
fn parse_swpc_solar_wind_json(val: &serde_json::Value) -> Option<f64> {
    let arr = val.as_array()?;
    for item in arr.iter().rev().take(30) {
        let speed = item.get("proton_speed").and_then(|v| v.as_f64());
        if let Some(s) = speed {
            if s.is_finite() && s > 0.0 {
                return Some((s * 10.0).round() / 10.0);
            }
        }
    }
    None
}

/// Zero-key NOAA SWPC real-time space weather & aurora visibility estimator.
pub async fn fetch_noaa_space_weather(client: &Client, lat: f64) -> Option<SpaceWeatherSnapshot> {
    let kp_fut = tokio::time::timeout(
        std::time::Duration::from_millis(2500),
        client
            .get("https://services.swpc.noaa.gov/products/noaa-planetary-k-index.json")
            .send(),
    );
    let wind_fut = tokio::time::timeout(
        std::time::Duration::from_millis(2500),
        client
            .get("https://services.swpc.noaa.gov/json/rtsw/rtsw_wind_1m.json")
            .send(),
    );
    let (kp_res, wind_res) = tokio::join!(kp_fut, wind_fut);

    let kp_resp = kp_res.ok()?.ok()?;
    if !kp_resp.status().is_success() {
        return None;
    }
    let kp_json: serde_json::Value = kp_resp.json().await.ok()?;
    let (kp_index, observed_at) = parse_swpc_kp_json(&kp_json)?;

    let solar_wind_kms = match wind_res {
        Ok(Ok(resp)) if resp.status().is_success() => resp
            .json::<serde_json::Value>()
            .await
            .ok()
            .and_then(|v| parse_swpc_solar_wind_json(&v)),
        _ => None,
    };

    let geomagnetic_scale = if kp_index >= 9.0 {
        "G5"
    } else if kp_index >= 8.0 {
        "G4"
    } else if kp_index >= 7.0 {
        "G3"
    } else if kp_index >= 6.0 {
        "G2"
    } else if kp_index >= 5.0 {
        "G1"
    } else {
        "G0"
    }
    .to_string();

    let (aurora_probability_pct, min_aurora_lat_deg) =
        weather_math::aurora_visibility_pct(lat, kp_index);

    Some(SpaceWeatherSnapshot {
        kp_index: (kp_index * 100.0).round() / 100.0,
        geomagnetic_scale,
        solar_wind_kms,
        aurora_probability_pct,
        min_aurora_lat_deg,
        observed_at,
    })
}

/// Unified global severe weather alert dispatcher:
/// - US: NOAA / NWS
/// - Europe: MeteoAlarm Atom feeds (24 countries)
/// - Japan: JMA public advisory feed
pub async fn fetch_global_alerts(
    client: &Client,
    lat: f64,
    lon: f64,
    country_code: &str,
) -> Vec<WeatherAlert> {
    if (18.0..=72.0).contains(&lat) && (-170.0..=-65.0).contains(&lon) {
        return fetch_noaa_nws_alerts(client, lat, lon).await;
    }
    if meteoalarm_slug(country_code).is_some() {
        return fetch_meteoalarm_alerts(client, country_code).await;
    }
    if (24.0..=46.0).contains(&lat) && (122.0..=146.0).contains(&lon) {
        return fetch_jma_japan_alerts(client, lat, lon).await;
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_meteoalarm_atom() {
        let sample = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xmlns:cap="urn:oasis:names:tc:emergency:cap:1.2">
  <entry>
    <title>Yellow Wind Warning for Greater London</title>
    <summary><![CDATA[Gusts up to 65 km/h expected overnight.]]></summary>
    <cap:event>Wind</cap:event>
    <cap:severity>Moderate</cap:severity>
    <cap:effective>2026-12-27T12:00:00+00:00</cap:effective>
    <cap:expires>2026-12-28T06:00:00+00:00</cap:expires>
  </entry>
  <entry>
    <title>Orange Rain Warning for South West</title>
    <cap:event>Rain</cap:event>
    <cap:severity>Severe</cap:severity>
    <content>Heavy persistent rain &amp; localized flooding.</content>
  </entry>
</feed>"#;
        let alerts = parse_meteoalarm_atom(sample, 5);
        assert_eq!(alerts.len(), 2);
        assert_eq!(alerts[0].source, "MeteoAlarm (EU)");
        assert_eq!(alerts[0].event, "Wind");
        assert_eq!(alerts[0].severity, "Moderate");
        assert_eq!(alerts[0].description, "Gusts up to 65 km/h expected overnight.");
        assert!(alerts[0].effective_utc.is_some());
        assert_eq!(alerts[1].severity, "Severe");
        assert_eq!(alerts[1].description, "Heavy persistent rain & localized flooding.");
    }

    #[test]
    fn test_meteoalarm_slug_mapping() {
        assert_eq!(meteoalarm_slug("GB"), Some("united-kingdom"));
        assert_eq!(meteoalarm_slug("ch"), Some("switzerland"));
        assert_eq!(meteoalarm_slug("US"), None);
    }

    #[test]
    fn test_parse_swpc_and_nws_polygon_fixtures() {
        let kp_val: serde_json::Value = serde_json::from_str(
            r#"[
              {"time_tag":"2026-12-27T18:00:00","Kp":2.00},
              {"time_tag":"2026-12-27T21:00:00","Kp":5.33}
            ]"#,
        )
        .unwrap();
        let (kp, ts) = parse_swpc_kp_json(&kp_val).unwrap();
        assert!((kp - 5.33).abs() < 1e-6);
        assert_eq!(ts, "2026-12-27T21:00:00");

        let wind_val: serde_json::Value = serde_json::from_str(
            r#"[
              {"proton_speed":410.5},
              {"proton_speed":null},
              {"proton_speed":512.34}
            ]"#,
        )
        .unwrap();
        assert_eq!(parse_swpc_solar_wind_json(&wind_val), Some(512.3));

        let nws: NwsResp = serde_json::from_str(
            r#"{"features":[{
              "properties":{"event":"Flood Advisory","severity":"Moderate","headline":"Flooding"},
              "geometry":{"type":"Polygon","coordinates":[[[-74.0,40.7],[-73.9,40.7],[-73.9,40.8],[-74.0,40.7]]]}
            }]}"#,
        )
        .unwrap();
        let f = nws.features.unwrap().pop().unwrap();
        assert_eq!(f.geometry.unwrap()["type"], "Polygon");
    }
}
