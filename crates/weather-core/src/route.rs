use crate::physics::{from_wmo_code, is_daytime_utc};
use crate::providers::open_meteo::{fetch_batch_coords_hourly, search_cities};
use crate::types::{RouteWaypointWeather, RouteWeatherReport, RouteWeatherRequest};
use anyhow::{anyhow, Result};
use chrono::Utc;
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0_f64;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().atan2((1.0 - a).max(0.0).sqrt())
}

/// Build route corridor weather report between two places using OSRM + batched Open-Meteo sampling.
pub async fn build_route_weather_report(
    client: &Client,
    req: &RouteWeatherRequest,
) -> Result<RouteWeatherReport> {
    let origin_q = req.origin_query.trim();
    let dest_q = req.destination_query.trim();
    if origin_q.is_empty() || dest_q.is_empty() {
        return Err(anyhow!("Origin and destination are required"));
    }

    let (origin_hits, dest_hits) = tokio::join!(
        search_cities(client, origin_q, "en"),
        search_cities(client, dest_q, "en")
    );
    let origin = origin_hits?
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("Origin not found: {origin_q}"))?;
    let dest = dest_hits?
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("Destination not found: {dest_q}"))?;

    let mode = if req.mode.eq_ignore_ascii_case("cycling") {
        "cycling"
    } else {
        "driving"
    };

    // Fetch real road polyline & ETA via OSRM, falling back cleanly to great-circle interpolation
    let osrm_url = format!(
        "https://router.project-osrm.org/route/v1/{mode}/{:.5},{:.5};{:.5},{:.5}?overview=simplified&geometries=geojson",
        origin.lon, origin.lat, dest.lon, dest.lat
    );
    let fallback_dist_km = haversine_km(origin.lat, origin.lon, dest.lat, dest.lon) * 1.2;
    let avg_speed_kmh = if mode == "cycling" { 18.0 } else { 78.0 };

    let (geometry, total_distance_km, total_duration_min): (Vec<[f64; 2]>, f64, f64) =
        match tokio::time::timeout(Duration::from_secs(6), client.get(&osrm_url).send()).await {
            Ok(Ok(resp)) if resp.status().is_success() => {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(route) = val.get("routes").and_then(|r| r.as_array()).and_then(|a| a.first()) {
                        let dist_km = route.get("distance").and_then(|v| v.as_f64()).unwrap_or(fallback_dist_km * 1000.0) / 1000.0;
                        let dur_min = route.get("duration").and_then(|v| v.as_f64()).unwrap_or((fallback_dist_km / avg_speed_kmh) * 3600.0) / 60.0;
                        let pts: Vec<[f64; 2]> = route
                            .get("geometry")
                            .and_then(|g| g.get("coordinates"))
                            .and_then(|c| c.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|p| {
                                        let pa = p.as_array()?;
                                        Some([pa.first()?.as_f64()?, pa.get(1)?.as_f64()?])
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        if pts.len() >= 2 {
                            (pts, dist_km, dur_min)
                        } else {
                            (vec![[origin.lon, origin.lat], [dest.lon, dest.lat]], fallback_dist_km, (fallback_dist_km / avg_speed_kmh) * 60.0)
                        }
                    } else {
                        (vec![[origin.lon, origin.lat], [dest.lon, dest.lat]], fallback_dist_km, (fallback_dist_km / avg_speed_kmh) * 60.0)
                    }
                } else {
                    (vec![[origin.lon, origin.lat], [dest.lon, dest.lat]], fallback_dist_km, (fallback_dist_km / avg_speed_kmh) * 60.0)
                }
            }
            _ => (
                vec![[origin.lon, origin.lat], [dest.lon, dest.lat]],
                fallback_dist_km,
                (fallback_dist_km / avg_speed_kmh) * 60.0,
            ),
        };

    // Sample 6 evenly spaced waypoints (0%, 20%, 40%, 60%, 80%, 100%)
    let sample_count = 6usize;
    let mut coords: Vec<(f64, f64)> = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let frac = i as f64 / (sample_count - 1) as f64;
        let idx_f = frac * (geometry.len() - 1) as f64;
        let lo = idx_f.floor() as usize;
        let hi = idx_f.ceil() as usize;
        let t = idx_f - lo as f64;
        let lon = geometry[lo][0] * (1.0 - t) + geometry[hi][0] * t;
        let lat = geometry[lo][1] * (1.0 - t) + geometry[hi][1] * t;
        coords.push((lat, lon));
    }

    let weather_list = fetch_batch_coords_hourly(client, &coords).await?;
    let depart_utc = Utc::now().timestamp() + (req.depart_in_hours.min(48) as i64) * 3600;
    let total_dur_secs = total_duration_min * 60.0;

    let mut waypoints = Vec::with_capacity(sample_count);
    let mut max_penalty = 0.0_f64;
    let mut sum_penalty = 0.0_f64;

    for (i, &(lat, lon)) in coords.iter().enumerate() {
        let frac = i as f64 / (sample_count - 1) as f64;
        let eta_utc = depart_utc + (frac * total_dur_secs) as i64;
        let dist_km = total_distance_km * frac;

        let hourly = weather_list.get(i).and_then(|w| w.hourly.as_ref());
        let best_idx = hourly
            .and_then(|h| h.get("time"))
            .and_then(|v| v.as_array())
            .map(|times| {
                times
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, tv)| (tv.as_i64().unwrap_or(0) - eta_utc).abs())
                    .map(|(idx, _)| idx)
                    .unwrap_or(0)
            })
            .unwrap_or(0);

        let pick = |key: &str, fallback: f64| -> f64 {
            hourly
                .and_then(|h| h.get(key))
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.get(best_idx))
                .and_then(|v| v.as_f64())
                .filter(|v| v.is_finite())
                .unwrap_or(fallback)
        };

        let temp_c = pick("temperature_2m", 10.0);
        let precip_mm = pick("precipitation", 0.0).max(0.0);
        let precip_prob = pick("precipitation_probability", 0.0).clamp(0.0, 100.0);
        let wind_ms = pick("wind_speed_10m", 3.0).max(0.0);
        let wind_dir = pick("wind_direction_10m", 270.0).rem_euclid(360.0);
        let wcode = pick("weather_code", 0.0).round() as i32;
        let condition = from_wmo_code(wcode, is_daytime_utc(lat, lon, eta_utc));

        let mut pen = 0.0_f64;
        let mut notes_en = Vec::new();
        let mut notes_zh = Vec::new();

        if precip_mm >= 2.0 || precip_prob >= 70.0 {
            pen += if mode == "cycling" { 38.0 } else { 24.0 };
            notes_en.push("Heavy rain / wet road");
            notes_zh.push("较强降水/路面湿滑");
        } else if precip_mm >= 0.2 || precip_prob >= 40.0 {
            pen += if mode == "cycling" { 20.0 } else { 10.0 };
            notes_en.push("Light rain possible");
            notes_zh.push("局地小雨");
        }

        if wind_ms >= 10.0 {
            pen += if mode == "cycling" { 40.0 } else { 22.0 };
            notes_en.push("Strong crosswind");
            notes_zh.push("强横风注意");
        } else if wind_ms >= 6.5 && mode == "cycling" {
            pen += 18.0;
            notes_en.push("Headwind / gusts");
            notes_zh.push("阵风偏大");
        }

        if temp_c <= 0.5 && (precip_mm >= 0.1 || precip_prob >= 30.0) {
            pen += 30.0;
            notes_en.push("Black-ice / snow risk");
            notes_zh.push("结冰/降雪风险");
        } else if temp_c <= -2.0 {
            pen += 8.0;
            notes_en.push("Sub-freezing air");
            notes_zh.push("低温防寒");
        }

        max_penalty = max_penalty.max(pen);
        sum_penalty += pen;

        let risk_level = if pen >= 32.0 {
            "high"
        } else if pen >= 14.0 {
            "moderate"
        } else {
            "low"
        };

        waypoints.push(RouteWaypointWeather {
            index: i,
            progress_pct: (frac * 100.0).round(),
            lat: (lat * 1000.0).round() / 1000.0,
            lon: (lon * 1000.0).round() / 1000.0,
            eta_utc,
            distance_km: (dist_km * 10.0).round() / 10.0,
            temp_c: (temp_c * 10.0).round() / 10.0,
            precip_mm: (precip_mm * 100.0).round() / 100.0,
            precip_prob_pct: precip_prob.round(),
            wind_speed_ms: (wind_ms * 10.0).round() / 10.0,
            wind_dir_deg: wind_dir.round(),
            condition,
            risk_level: risk_level.to_string(),
            risk_note_en: if notes_en.is_empty() {
                "Clear conditions".to_string()
            } else {
                notes_en.join(" · ")
            },
            risk_note_zh: if notes_zh.is_empty() {
                "路况气象平稳".to_string()
            } else {
                notes_zh.join(" · ")
            },
        });
    }

    let avg_pen = sum_penalty / sample_count as f64;
    let safety_score = (100.0 - 0.55 * avg_pen - 0.45 * max_penalty).clamp(15.0, 100.0).round();
    let (verdict_en, verdict_zh) = if safety_score >= 82.0 {
        ("Smooth corridor conditions across the entire trip.", "全程气象条件良好，适合按计划出发。")
    } else if safety_score >= 60.0 {
        ("Moderate weather hazards along parts of the route — allow extra buffer.", "部分路段存在降水或阵风干扰，建议预留缓冲时间。")
    } else {
        ("High weather risk along route — consider delaying departure or adjusting pace.", "沿途存在高风险天气时段，建议推迟出发或注意减速防滑。")
    };

    Ok(RouteWeatherReport {
        origin_name: origin.name,
        destination_name: dest.name,
        mode: mode.to_string(),
        total_distance_km: (total_distance_km * 10.0).round() / 10.0,
        total_duration_min: total_duration_min.round(),
        depart_utc,
        safety_score,
        verdict_en: verdict_en.to_string(),
        verdict_zh: verdict_zh.to_string(),
        geometry,
        waypoints,
    })
}
