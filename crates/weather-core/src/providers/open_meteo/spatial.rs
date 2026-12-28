use super::OpenMeteoResponse;
use crate::types::{SpatialGridPoint, SpatialWeatherGrid};
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde_json::Value;

/// Fetch a 5x5 spatial weather field (surface OR 850hPa / 500hPa upper-air level)
/// across a map viewport in ONE Open-Meteo multi-point HTTP request.
pub async fn fetch_spatial_field_grid(
    client: &Client,
    south: f64,
    west: f64,
    north: f64,
    east: f64,
    hour_offset: u8,
    level: &str,
) -> Result<SpatialWeatherGrid> {
    let rows = 5usize;
    let cols = 5usize;
    let s = south.clamp(-80.0, 80.0);
    let n = north.clamp(s + 0.5, 85.0);
    let w = west.clamp(-180.0, 179.0);
    let e = east.clamp(w + 0.5, 180.0);

    let norm_level = match level.trim().to_ascii_lowercase().as_str() {
        "850hpa" | "850" => "850hpa",
        "500hpa" | "500" => "500hpa",
        _ => "surface",
    };

    let hourly_vars = match norm_level {
        "850hpa" => "temperature_850hPa,wind_speed_850hPa,wind_direction_850hPa,geopotential_height_850hPa",
        "500hpa" => "temperature_500hPa,wind_speed_500hPa,wind_direction_500hPa,geopotential_height_500hPa",
        _ => "temperature_2m,wind_speed_10m,wind_direction_10m,surface_pressure,precipitation,cloud_cover",
    };

    let mut coords: Vec<(f64, f64)> = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        let lat = s + (n - s) * (r as f64 / (rows - 1) as f64);
        for c in 0..cols {
            let lon = w + (e - w) * (c as f64 / (cols - 1) as f64);
            coords.push((lat, lon));
        }
    }

    let lats_csv = coords
        .iter()
        .map(|(la, _)| format!("{la:.3}"))
        .collect::<Vec<_>>()
        .join(",");
    let lons_csv = coords
        .iter()
        .map(|(_, lo)| format!("{lo:.3}"))
        .collect::<Vec<_>>()
        .join(",");

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lats_csv}&longitude={lons_csv}&hourly={hourly_vars}&wind_speed_unit=ms&forecast_days=3&timeformat=unixtime"
    );

    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Open-Meteo spatial grid HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await?;
    let items: Vec<OpenMeteoResponse> = if val.is_array() {
        serde_json::from_value(val)?
    } else {
        vec![serde_json::from_value(val)?]
    };

    let target_idx = (hour_offset.min(47)) as usize;
    let mut points = Vec::with_capacity(coords.len());
    for (i, (lat, lon)) in coords.into_iter().enumerate() {
        let hourly = items.get(i).and_then(|it| it.hourly.as_ref());
        let pick = |key: &str, fallback: f64| -> f64 {
            hourly
                .and_then(|h| h.get(key))
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.get(target_idx).or_else(|| arr.first()))
                .and_then(|v| v.as_f64())
                .filter(|v| v.is_finite())
                .unwrap_or(fallback)
        };
        let (temp_c, wind_speed_ms, wind_dir_deg, pressure_hpa, precip_mm, cloud_cover_pct, gh_m) =
            match norm_level {
                "850hpa" => (
                    pick("temperature_850hPa", 0.0),
                    pick("wind_speed_850hPa", 8.0),
                    pick("wind_direction_850hPa", 270.0),
                    850.0,
                    0.0,
                    0.0,
                    Some((pick("geopotential_height_850hPa", 1457.0) * 10.0).round() / 10.0),
                ),
                "500hpa" => (
                    pick("temperature_500hPa", -22.0),
                    pick("wind_speed_500hPa", 20.0),
                    pick("wind_direction_500hPa", 275.0),
                    500.0,
                    0.0,
                    0.0,
                    Some((pick("geopotential_height_500hPa", 5560.0) * 10.0).round() / 10.0),
                ),
                _ => (
                    pick("temperature_2m", 10.0),
                    pick("wind_speed_10m", 3.0),
                    pick("wind_direction_10m", 270.0),
                    pick("surface_pressure", 1013.2),
                    pick("precipitation", 0.0),
                    pick("cloud_cover", 0.0),
                    None,
                ),
            };
        points.push(SpatialGridPoint {
            lat: (lat * 1000.0).round() / 1000.0,
            lon: (lon * 1000.0).round() / 1000.0,
            temp_c: (temp_c * 10.0).round() / 10.0,
            wind_speed_ms: (wind_speed_ms * 10.0).round() / 10.0,
            wind_dir_deg: wind_dir_deg.rem_euclid(360.0),
            pressure_hpa: (pressure_hpa * 10.0).round() / 10.0,
            precip_mm: (precip_mm * 100.0).round() / 100.0,
            cloud_cover_pct: cloud_cover_pct.clamp(0.0, 100.0),
            geopotential_height_m: gh_m,
        });
    }

    Ok(SpatialWeatherGrid {
        rows,
        cols,
        south: s,
        west: w,
        north: n,
        east: e,
        forecast_hour_offset: hour_offset.min(47),
        level: norm_level.to_string(),
        points,
    })
}

/// Batch-fetch hourly forecast arrays for multiple coordinates (used by Route Corridor Weather).
pub async fn fetch_batch_coords_hourly(
    client: &Client,
    coords: &[(f64, f64)],
) -> Result<Vec<OpenMeteoResponse>> {
    if coords.is_empty() {
        return Ok(vec![]);
    }
    let lats_csv = coords
        .iter()
        .map(|(la, _)| format!("{la:.4}"))
        .collect::<Vec<_>>()
        .join(",");
    let lons_csv = coords
        .iter()
        .map(|(_, lo)| format!("{lo:.4}"))
        .collect::<Vec<_>>()
        .join(",");
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lats_csv}&longitude={lons_csv}&hourly=temperature_2m,precipitation,precipitation_probability,wind_speed_10m,wind_direction_10m,weather_code&wind_speed_unit=ms&forecast_days=4&timeformat=unixtime"
    );
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Open-Meteo batch coords HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await?;
    if val.is_array() {
        Ok(serde_json::from_value(val)?)
    } else {
        Ok(vec![serde_json::from_value(val)?])
    }
}

