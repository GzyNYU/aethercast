use super::{OpenMeteoModelProvider, OpenMeteoResponse};
use crate::physics::{from_wmo_code, is_daytime_utc};
use crate::providers::{FetchContext, ProviderMeta, WeatherProvider};
use crate::types::{City, HourlyDataPoint, ProviderForecast};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use chrono::Utc;
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Instant;

pub(crate) fn extract_f64_series(map: &HashMap<String, Value>, base_key: &str, model: &str) -> Vec<Option<f64>> {
    let suffixed = format!("{base_key}_{model}");
    let val = if !model.is_empty() {
        map.get(&suffixed).or_else(|| map.get(base_key))
    } else {
        map.get(base_key)
    };
    match val.and_then(|v| v.as_array()) {
        Some(arr) => arr.iter().map(|x| x.as_f64()).collect(),
        None => vec![],
    }
}

pub(crate) fn extract_i64_series(map: &HashMap<String, Value>, key: &str) -> Vec<i64> {
    match map.get(key).and_then(|v| v.as_array()) {
        Some(arr) => arr.iter().filter_map(|x| x.as_i64()).collect(),
        None => vec![],
    }
}

/// Pure parser turning an Open-Meteo response into a ProviderForecast for a specific model_param.
/// Also directly unit-testable with recorded JSON fixtures!
pub fn parse_model_from_open_meteo(
    parsed: &OpenMeteoResponse,
    city: &City,
    meta: &ProviderMeta,
    model_param: &str,
    latency_ms: u64,
    batched: bool,
) -> Result<ProviderForecast> {
    let hourly_map = parsed
        .hourly
        .as_ref()
        .ok_or_else(|| anyhow!("{} missing hourly object", meta.id))?;

    let times = extract_i64_series(hourly_map, "time");
    let temps = extract_f64_series(hourly_map, "temperature_2m", model_param);
    let rhs = extract_f64_series(hourly_map, "relative_humidity_2m", model_param);
    let precips = extract_f64_series(hourly_map, "precipitation", model_param);
    let pops = extract_f64_series(hourly_map, "precipitation_probability", model_param);
    let wcodes = extract_f64_series(hourly_map, "weather_code", model_param);
    let pressures = extract_f64_series(hourly_map, "surface_pressure", model_param);
    let winds = extract_f64_series(hourly_map, "wind_speed_10m", model_param);
    let wdirs = extract_f64_series(hourly_map, "wind_direction_10m", model_param);
    let uvs = extract_f64_series(hourly_map, "uv_index", model_param);
    let clouds = extract_f64_series(hourly_map, "cloud_cover", model_param);

    let mut points = Vec::with_capacity(times.len());
    for (i, &ts) in times.iter().enumerate() {
        let temp = temps.get(i).copied().flatten();
        let rh = rhs.get(i).copied().flatten();
        let precip = precips.get(i).copied().flatten();
        let pop = pops.get(i).copied().flatten();
        let wcode = wcodes.get(i).copied().flatten().map(|v| v.round() as i32);
        let pressure = pressures.get(i).copied().flatten();
        let wind = winds.get(i).copied().flatten();
        let wdir = wdirs.get(i).copied().flatten();
        let uv = uvs.get(i).copied().flatten();
        let cloud = clouds.get(i).copied().flatten();

        if temp.is_none() && wind.is_none() && precip.is_none() {
            continue;
        }
        let is_day = is_daytime_utc(city.lat, city.lon, ts);
        let condition = wcode.map(|c| from_wmo_code(c, is_day));

        points.push(HourlyDataPoint {
            timestamp: ts,
            temp_c: temp,
            humidity_pct: rh,
            pressure_hpa: pressure,
            wind_speed_ms: wind,
            wind_dir_deg: wdir,
            precip_mm: precip,
            precip_prob_pct: pop,
            uv_index: uv,
            cloud_cover_pct: cloud,
            condition,
        });
    }

    let sample = json!({
        "model": model_param,
        "batched_5in1": batched,
        "elevation_m": parsed.elevation,
        "timezone": parsed.timezone,
        "points_count": points.len(),
        "first_point": points.first(),
    });

    Ok(ProviderForecast {
        provider_id: meta.id.to_string(),
        provider_name: meta.display_name.to_string(),
        tier: meta.tier.to_string(),
        fetched_at_utc: Utc::now().timestamp(),
        latency_ms,
        grid_elevation_m: parsed.elevation,
        timezone: parsed.timezone.clone(),
        hourly: points,
        alerts: vec![],
        from_cache: false,
        stale: false,
        raw_sample: Some(sample),
    })
}

/// 5-in-1 Open-Meteo Batch Coalescing Fetcher: fetches multiple NWP models in a SINGLE HTTP request
/// (cutting Open-Meteo API quota usage by up to 80%) and splits them into independent ProviderForecasts.
pub async fn fetch_open_meteo_batch(
    client: &Client,
    city: &City,
    forecast_days: u8,
    targets: &[(ProviderMeta, &'static str)],
) -> Result<Vec<(ProviderMeta, Result<ProviderForecast>)>> {
    if targets.is_empty() {
        return Ok(vec![]);
    }
    let start = Instant::now();
    let days = forecast_days.clamp(1, 10);
    let models_csv = targets
        .iter()
        .map(|(_, m)| *m)
        .collect::<Vec<_>>()
        .join(",");

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&hourly=temperature_2m,relative_humidity_2m,precipitation,precipitation_probability,weather_code,surface_pressure,wind_speed_10m,wind_direction_10m,uv_index,cloud_cover&models={}&wind_speed_unit=ms&precipitation_unit=mm&temperature_unit=celsius&timezone=auto&forecast_days={}&timeformat=unixtime",
        city.lat, city.lon, models_csv, days
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .context("open_meteo batch HTTP request failed")?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!(
            "open_meteo batch HTTP {}: {}",
            status,
            &body[..body.len().min(200)]
        ));
    }

    let parsed: OpenMeteoResponse = resp
        .json()
        .await
        .context("open_meteo batch JSON parse failed")?;
    let latency = start.elapsed().as_millis() as u64;
    let is_batched = targets.len() > 1;

    let mut out = Vec::with_capacity(targets.len());
    for (meta, model_param) in targets {
        let res = parse_model_from_open_meteo(&parsed, city, meta, model_param, latency, is_batched);
        out.push((meta.clone(), res));
    }
    Ok(out)
}

#[async_trait]
impl WeatherProvider for OpenMeteoModelProvider {
    fn meta(&self) -> ProviderMeta {
        self.meta.clone()
    }

    async fn fetch(&self, client: &Client, ctx: &FetchContext) -> Result<ProviderForecast> {
        let mut results = fetch_open_meteo_batch(
            client,
            &ctx.city,
            ctx.forecast_days,
            &[(self.meta.clone(), self.model_param)],
        )
        .await?;
        results
            .pop()
            .ok_or_else(|| anyhow!("Empty batch result"))?
            .1
    }
}

