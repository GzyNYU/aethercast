use super::ensemble::sorted_quantile;
use super::forecast::{extract_f64_series, extract_i64_series};
use super::OpenMeteoResponse;
use crate::types::{LeadTimeCurvePoint, LeadTimeModelCurve};
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct HistoricalModelSeries {
    pub model_id: String,
    pub display_name: String,
    pub temp_c: Vec<Option<f64>>,
    pub precip_mm: Vec<Option<f64>>,
    pub wind_ms: Vec<Option<f64>>,
}

#[derive(Debug, Clone)]
pub struct HistoricalDataset {
    pub timestamps: Vec<i64>,
    pub truth_temp: Vec<Option<f64>>,
    pub truth_precip: Vec<Option<f64>>,
    pub truth_wind: Vec<Option<f64>>,
    pub model_series: Vec<HistoricalModelSeries>,
}

pub async fn fetch_historical_dataset(
    client: &Client,
    lat: f64,
    lon: f64,
    start_date: &str,
    end_date: &str,
) -> Result<HistoricalDataset> {
    let models = [
        ("open_meteo_ecmwf", "ECMWF IFS", "ecmwf_ifs025"),
        ("open_meteo_aifs", "ECMWF AIFS (AI)", "ecmwf_aifs025_single"),
        ("open_meteo_gfs", "NOAA GFS", "gfs_seamless"),
        ("open_meteo_icon", "DWD ICON", "icon_seamless"),
        ("open_meteo_jma", "JMA GSM/MSM", "jma_seamless"),
        ("open_meteo_gem", "CMC GEM", "gem_seamless"),
    ];
    let model_list = models.iter().map(|m| m.2).collect::<Vec<_>>().join(",");

    let fc_url = format!(
        "https://historical-forecast-api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&start_date={}&end_date={}&hourly=temperature_2m,precipitation,wind_speed_10m&models={}&wind_speed_unit=ms&timeformat=unixtime",
        lat, lon, start_date, end_date, model_list
    );
    let truth_url = format!(
        "https://archive-api.open-meteo.com/v1/archive?latitude={:.5}&longitude={:.5}&start_date={}&end_date={}&hourly=temperature_2m,precipitation,wind_speed_10m&wind_speed_unit=ms&timeformat=unixtime",
        lat, lon, start_date, end_date
    );

    let (fc_res, tr_res) = tokio::try_join!(
        async {
            let r = client.get(&fc_url).send().await?;
            if !r.status().is_success() {
                return Err(anyhow!("Historical Forecast API HTTP {}", r.status()));
            }
            Ok(r.json::<OpenMeteoResponse>().await?)
        },
        async {
            let r = client.get(&truth_url).send().await?;
            if !r.status().is_success() {
                return Err(anyhow!("Archive Truth API HTTP {}", r.status()));
            }
            Ok(r.json::<OpenMeteoResponse>().await?)
        }
    )?;

    let fc_map = fc_res
        .hourly
        .ok_or_else(|| anyhow!("Historical forecast missing hourly"))?;
    let tr_map = tr_res
        .hourly
        .ok_or_else(|| anyhow!("Archive truth missing hourly"))?;

    let timestamps = extract_i64_series(&tr_map, "time");
    let truth_temp = extract_f64_series(&tr_map, "temperature_2m", "");
    let truth_precip = extract_f64_series(&tr_map, "precipitation", "");
    let truth_wind = extract_f64_series(&tr_map, "wind_speed_10m", "");

    let mut model_series = Vec::new();
    for (id, name, param) in models {
        let t = extract_f64_series(&fc_map, "temperature_2m", param);
        let p = extract_f64_series(&fc_map, "precipitation", param);
        let w = extract_f64_series(&fc_map, "wind_speed_10m", param);
        if t.iter().any(|x| x.is_some()) {
            model_series.push(HistoricalModelSeries {
                model_id: id.to_string(),
                display_name: name.to_string(),
                temp_c: t,
                precip_mm: p,
                wind_ms: w,
            });
        }
    }

    Ok(HistoricalDataset {
        timestamps,
        truth_temp,
        truth_precip,
        truth_wind,
        model_series,
    })
}

/// Fetch ERA5 ground-truth hourly temperatures for reconciling collected forecast_snapshots.
pub async fn fetch_archive_truth_temps(
    client: &Client,
    lat: f64,
    lon: f64,
    start_date: &str,
    end_date: &str,
) -> Result<HashMap<i64, f64>> {
    let url = format!(
        "https://archive-api.open-meteo.com/v1/archive?latitude={:.5}&longitude={:.5}&start_date={}&end_date={}&hourly=temperature_2m&timeformat=unixtime",
        lat, lon, start_date, end_date
    );
    let r = client.get(&url).send().await?;
    if !r.status().is_success() {
        return Err(anyhow!("Archive API HTTP {}", r.status()));
    }
    let parsed: OpenMeteoResponse = r.json().await?;
    let map = parsed.hourly.ok_or_else(|| anyhow!("Archive missing hourly"))?;
    let times = extract_i64_series(&map, "time");
    let temps = extract_f64_series(&map, "temperature_2m", "");
    let mut out = HashMap::new();
    for (i, &ts) in times.iter().enumerate() {
        if let Some(t) = temps.get(i).copied().flatten() {
            out.insert(ts, t);
        }
    }
    Ok(out)
}

/// Pure parser computing Day 1 / 2 / 3 / 5 lead-time skill decay curves from Open-Meteo Previous Runs API.
pub fn compute_lead_time_curves(hourly: &HashMap<String, Value>) -> Vec<LeadTimeModelCurve> {
    let times = extract_i64_series(hourly, "time");
    if times.is_empty() {
        return vec![];
    }

    let models: [(&str, &str, &str, bool); 4] = [
        ("open_meteo_ecmwf", "ECMWF IFS", "ecmwf_ifs025", false),
        ("open_meteo_aifs", "ECMWF AIFS (AI)", "ecmwf_aifs025_single", true),
        ("open_meteo_gfs", "NOAA GFS", "gfs_seamless", false),
        ("open_meteo_icon", "DWD ICON", "icon_seamless", false),
    ];
    let leads: [u8; 4] = [1, 2, 3, 5];

    // Reference Day-0 analysis truth: prefer median across available models at each hour
    let day0_series: Vec<Vec<Option<f64>>> = models
        .iter()
        .map(|(_, _, param, _)| extract_f64_series(hourly, "temperature_2m", param))
        .collect();
    let truth: Vec<Option<f64>> = (0..times.len())
        .map(|i| {
            let mut vals: Vec<f64> = day0_series
                .iter()
                .filter_map(|s| s.get(i).copied().flatten())
                .filter(|v| v.is_finite())
                .collect();
            if vals.is_empty() {
                None
            } else {
                vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                Some(sorted_quantile(&vals, 0.5))
            }
        })
        .collect();

    let mut curves: Vec<LeadTimeModelCurve> = Vec::new();
    let mut prev_by_model_lead: Vec<Vec<Vec<Option<f64>>>> = Vec::with_capacity(models.len());

    for (id, name, param, is_ai) in models {
        let mut points = Vec::new();
        let mut per_lead = Vec::with_capacity(leads.len());
        for &d in &leads {
            let key = format!("temperature_2m_previous_day{d}");
            let series = extract_f64_series(hourly, &key, param);
            let mut n = 0usize;
            let mut abs_sum = 0.0;
            let mut sq_sum = 0.0;
            let mut bias_sum = 0.0;
            for (i, tr) in truth.iter().enumerate() {
                if let (Some(truth_t), Some(fc_t)) = (*tr, series.get(i).copied().flatten()) {
                    let err = fc_t - truth_t;
                    n += 1;
                    abs_sum += err.abs();
                    sq_sum += err * err;
                    bias_sum += err;
                }
            }
            per_lead.push(series);
            if n > 0 {
                points.push(LeadTimeCurvePoint {
                    lead_days: d,
                    mae_c: (abs_sum / n as f64 * 1000.0).round() / 1000.0,
                    rmse_c: ((sq_sum / n as f64).sqrt() * 1000.0).round() / 1000.0,
                    bias_c: (bias_sum / n as f64 * 1000.0).round() / 1000.0,
                    sample_count: n,
                });
            }
        }
        prev_by_model_lead.push(per_lead);
        if !points.is_empty() {
            curves.push(LeadTimeModelCurve {
                model_id: id.to_string(),
                display_name: name.to_string(),
                is_ai,
                is_fusion: false,
                points,
            });
        }
    }

    // Multi-model median fusion curve across the 4 models at each lead day
    let mut fusion_pts = Vec::new();
    for (li, &d) in leads.iter().enumerate() {
        let mut n = 0usize;
        let mut abs_sum = 0.0;
        let mut sq_sum = 0.0;
        let mut bias_sum = 0.0;
        for (i, tr) in truth.iter().enumerate() {
            let Some(truth_t) = *tr else { continue };
            let mut vals: Vec<f64> = prev_by_model_lead
                .iter()
                .filter_map(|m_leads| m_leads[li].get(i).copied().flatten())
                .filter(|v| v.is_finite())
                .collect();
            if vals.len() >= 2 {
                vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let fc_t = sorted_quantile(&vals, 0.5);
                let err = fc_t - truth_t;
                n += 1;
                abs_sum += err.abs();
                sq_sum += err * err;
                bias_sum += err;
            }
        }
        if n > 0 {
            fusion_pts.push(LeadTimeCurvePoint {
                lead_days: d,
                mae_c: (abs_sum / n as f64 * 1000.0).round() / 1000.0,
                rmse_c: ((sq_sum / n as f64).sqrt() * 1000.0).round() / 1000.0,
                bias_c: (bias_sum / n as f64 * 1000.0).round() / 1000.0,
                sample_count: n,
            });
        }
    }
    if !fusion_pts.is_empty() {
        curves.insert(
            0,
            LeadTimeModelCurve {
                model_id: "fusion_multi_median".to_string(),
                display_name: "Multi-Model Fusion".to_string(),
                is_ai: false,
                is_fusion: true,
                points: fusion_pts,
            },
        );
    }

    curves
}

/// Fetch Day 1/2/3/5 forecast skill decay curves from Open-Meteo Previous Runs API (zero-key).
pub async fn fetch_lead_time_decay(
    client: &Client,
    lat: f64,
    lon: f64,
    past_days: u8,
) -> Result<Vec<LeadTimeModelCurve>> {
    let pd = past_days.clamp(5, 14);
    let url = format!(
        "https://previous-runs-api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&past_days={}&forecast_days=1&hourly=temperature_2m,temperature_2m_previous_day1,temperature_2m_previous_day2,temperature_2m_previous_day3,temperature_2m_previous_day5&models=ecmwf_ifs025,ecmwf_aifs025_single,gfs_seamless,icon_seamless&timeformat=unixtime",
        lat, lon, pd
    );
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Previous Runs API HTTP {}", resp.status()));
    }
    let parsed: OpenMeteoResponse = resp.json().await?;
    let hourly = parsed
        .hourly
        .ok_or_else(|| anyhow!("Previous Runs API missing hourly object"))?;
    Ok(compute_lead_time_curves(&hourly))
}

#[derive(Debug, serde::Deserialize)]
struct ArchiveDailyResp {
    daily: Option<ArchiveDailyBody>,
}

#[derive(Debug, serde::Deserialize)]
struct ArchiveDailyBody {
    time: Option<Vec<String>>,
    temperature_2m_mean: Option<Vec<Option<f64>>>,
}

/// Compute 30-year ERA5 climate anomaly for today's seasonal window (±3 days across 1996–2025).
/// Returns `None` gracefully on network timeout or insufficient samples.
pub async fn fetch_climate_anomaly(
    client: &Client,
    lat: f64,
    lon: f64,
    current_mean_c: f64,
) -> Option<crate::types::ClimateAnomaly> {
    use chrono::Datelike;
    let url = format!(
        "https://archive-api.open-meteo.com/v1/archive?latitude={:.4}&longitude={:.4}&start_date=1996-01-01&end_date=2025-12-31&daily=temperature_2m_mean&timezone=UTC",
        lat, lon
    );
    let resp = tokio::time::timeout(std::time::Duration::from_secs(6), client.get(&url).send())
        .await
        .ok()?
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let parsed: ArchiveDailyResp = resp.json().await.ok()?;
    let daily = parsed.daily?;
    let times = daily.time?;
    let temps = daily.temperature_2m_mean?;

    let today_doy = chrono::Utc::now().ordinal() as i32;
    let mut samples = Vec::with_capacity(210);
    for (i, d_str) in times.iter().enumerate() {
        let Some(Some(t)) = temps.get(i).copied() else { continue };
        if !t.is_finite() {
            continue;
        }
        let Ok(dt) = chrono::NaiveDate::parse_from_str(d_str, "%Y-%m-%d") else {
            continue;
        };
        let doy = dt.ordinal() as i32;
        let diff = (doy - today_doy).abs();
        let circular_diff = diff.min(365 - diff);
        if circular_diff <= 3 {
            samples.push(t);
        }
    }
    if samples.len() < 30 {
        return None;
    }
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let below = samples.iter().filter(|&&v| v <= current_mean_c).count();
    let percentile = ((below as f64 / samples.len() as f64) * 100.0).clamp(0.0, 100.0);
    let delta = current_mean_c - mean;
    let (label_en, label_zh) = if delta >= 4.0 {
        ("Much Warmer vs 30y".to_string(), "较30年显著偏暖".to_string())
    } else if delta >= 1.5 {
        ("Warmer vs 30y".to_string(), "较30年偏暖".to_string())
    } else if delta <= -4.0 {
        ("Much Cooler vs 30y".to_string(), "较30年显著偏冷".to_string())
    } else if delta <= -1.5 {
        ("Cooler vs 30y".to_string(), "较30年偏冷".to_string())
    } else {
        ("Near 30y Normal".to_string(), "接近30年常年".to_string())
    };

    Some(crate::types::ClimateAnomaly {
        normal_mean_c: (mean * 10.0).round() / 10.0,
        delta_c: (delta * 10.0).round() / 10.0,
        percentile: percentile.round(),
        baseline_years: 30,
        label_en,
        label_zh,
    })
}

