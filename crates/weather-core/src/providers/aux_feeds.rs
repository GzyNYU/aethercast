use crate::types::{MetarObservation, RadarFrame, RadarFrames, WeatherAlert};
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
        .header(reqwest::header::USER_AGENT, "AetherCast/2.0")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let items: Vec<MetarItem> = resp.json().await.ok()?;
    let nearest = items.into_iter().min_by(|a, b| {
        let da = (a.lat.unwrap_or(999.0) - lat).powi(2) + (a.lon.unwrap_or(999.0) - lon).powi(2);
        let db = (b.lat.unwrap_or(999.0) - lat).powi(2) + (b.lon.unwrap_or(999.0) - lon).powi(2);
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    })?;

    let wdir_deg = nearest.wdir.and_then(|v| v.as_f64());
    // METAR wspd is in knots -> convert to m/s
    let wspd_ms = nearest.wspd.map(|kt| kt * 0.514444);

    Some(MetarObservation {
        icao_id: nearest.icao_id.unwrap_or_else(|| "METAR".to_string()),
        station_name: nearest.name,
        observed_at_utc: nearest.obs_time.unwrap_or_else(|| chrono::Utc::now().timestamp()),
        temp_c: nearest.temp,
        dew_point_c: nearest.dewp,
        wind_speed_ms: wspd_ms,
        wind_dir_deg: wdir_deg,
        altimeter_hpa: nearest.altim,
        raw_ob: nearest.raw_ob,
    })
}
