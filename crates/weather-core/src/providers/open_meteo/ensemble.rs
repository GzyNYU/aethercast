use super::forecast::extract_i64_series;
use super::OpenMeteoResponse;
use crate::types::{EnsembleHourlySpread, EnsembleSnapshot};
use anyhow::{anyhow, Result};
use reqwest::Client;

pub(crate) fn sorted_quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

/// Pure parser turning an Open-Meteo Ensemble API response (51 ECMWF IFS members) into percentile bands.
pub fn parse_ecmwf_ensemble(parsed: &OpenMeteoResponse) -> Result<EnsembleSnapshot> {
    let hourly = parsed
        .hourly
        .as_ref()
        .ok_or_else(|| anyhow!("ensemble response missing hourly object"))?;
    let times = extract_i64_series(hourly, "time");
    if times.is_empty() {
        return Err(anyhow!("ensemble response has empty time axis"));
    }

    let mut member_arrays: Vec<Vec<Option<f64>>> = hourly
        .iter()
        .filter(|(k, _)| k.starts_with("temperature_2m"))
        .filter_map(|(_, v)| {
            v.as_array()
                .map(|arr| arr.iter().map(|x| x.as_f64()).collect())
        })
        .collect();

    if member_arrays.is_empty() {
        return Err(anyhow!("ensemble response missing temperature_2m members"));
    }
    // Stable ordering isn't required for quantiles, keep all valid members
    member_arrays.shrink_to_fit();

    let mut out_hourly = Vec::with_capacity(times.len());
    let mut max_members = 0usize;
    for (i, &ts) in times.iter().enumerate() {
        let mut vals: Vec<f64> = member_arrays
            .iter()
            .filter_map(|arr| arr.get(i).copied().flatten())
            .filter(|v| v.is_finite())
            .collect();
        if vals.len() < 3 {
            continue;
        }
        vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = vals.len();
        max_members = max_members.max(n);
        let mean = vals.iter().sum::<f64>() / n as f64;
        let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64;
        out_hourly.push(EnsembleHourlySpread {
            timestamp: ts,
            member_count: n,
            p10_c: (sorted_quantile(&vals, 0.10) * 100.0).round() / 100.0,
            p50_c: (sorted_quantile(&vals, 0.50) * 100.0).round() / 100.0,
            p90_c: (sorted_quantile(&vals, 0.90) * 100.0).round() / 100.0,
            std_c: (var.sqrt() * 100.0).round() / 100.0,
        });
    }

    if out_hourly.is_empty() {
        return Err(anyhow!("ensemble response yielded no valid hourly spreads"));
    }

    Ok(EnsembleSnapshot {
        model: "ECMWF IFS ENS".to_string(),
        member_count: max_members,
        hourly: out_hourly,
    })
}

/// Fetch 51-member ECMWF IFS ensemble temperature spread from Open-Meteo Ensemble API (zero-key).
pub async fn fetch_ecmwf_ensemble(
    client: &Client,
    lat: f64,
    lon: f64,
    forecast_days: u8,
) -> Result<EnsembleSnapshot> {
    let days = forecast_days.clamp(1, 7);
    let url = format!(
        "https://ensemble-api.open-meteo.com/v1/ensemble?latitude={:.5}&longitude={:.5}&hourly=temperature_2m&models=ecmwf_ifs025&forecast_days={}&timeformat=unixtime",
        lat, lon, days
    );
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Ensemble API HTTP {}", resp.status()));
    }
    let parsed: OpenMeteoResponse = resp.json().await?;
    parse_ecmwf_ensemble(&parsed)
}
