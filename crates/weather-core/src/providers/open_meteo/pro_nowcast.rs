use super::OpenMeteoResponse;
use crate::types::{City, MarineSnapshot, MetarObservation, ProAtmosphereReport, SoundingLevel};
use anyhow::{anyhow, Result};
use chrono::Utc;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

fn first_f64(map: &HashMap<String, Value>, key: &str) -> Option<f64> {
    map.get(key)
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.iter().find_map(|x| x.as_f64()))
}

/// Fetch Pro vertical atmospheric sounding (1000–300 hPa), aviation visibility/ceiling,
/// stargazing layered clouds + moon illumination, and optional Open-Meteo Marine swell/wave data.
pub async fn fetch_pro_atmosphere(
    client: &Client,
    city: &City,
    metar: Option<&MetarObservation>,
) -> Result<ProAtmosphereReport> {
    let levels: [u16; 6] = [1000, 925, 850, 700, 500, 300];
    let mut vars = vec![
        "temperature_2m".to_string(),
        "dew_point_2m".to_string(),
        "relative_humidity_2m".to_string(),
        "wind_speed_10m".to_string(),
        "precipitation_probability".to_string(),
        "cloud_cover_low".to_string(),
        "cloud_cover_mid".to_string(),
        "cloud_cover_high".to_string(),
        "cape".to_string(),
        "visibility".to_string(),
        "freezing_level_height".to_string(),
    ];
    for p in levels {
        vars.push(format!("temperature_{p}hPa"));
        vars.push(format!("relative_humidity_{p}hPa"));
        vars.push(format!("geopotential_height_{p}hPa"));
        vars.push(format!("wind_speed_{p}hPa"));
        vars.push(format!("wind_direction_{p}hPa"));
    }

    let fc_url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&hourly={}&wind_speed_unit=ms&forecast_days=1&timeformat=unixtime",
        city.lat,
        city.lon,
        vars.join(",")
    );
    let marine_url = format!(
        "https://marine-api.open-meteo.com/v1/marine?latitude={:.5}&longitude={:.5}&hourly=wave_height,wave_period,wave_direction,swell_wave_height,swell_wave_period,swell_wave_direction,sea_surface_temperature&forecast_days=1&timeformat=unixtime",
        city.lat, city.lon
    );

    let fc_fut = client.get(&fc_url).send();
    let marine_fut = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        client.get(&marine_url).send(),
    );
    let space_fut = crate::providers::aux_feeds::fetch_noaa_space_weather(client, city.lat);
    let (fc_res, marine_res, space_weather) = tokio::join!(fc_fut, marine_fut, space_fut);

    let fc_resp = fc_res?;
    if !fc_resp.status().is_success() {
        return Err(anyhow!("Pro sounding HTTP {}", fc_resp.status()));
    }
    let parsed: OpenMeteoResponse = fc_resp.json().await?;
    let h = parsed
        .hourly
        .ok_or_else(|| anyhow!("Pro sounding missing hourly object"))?;

    let surface_t = first_f64(&h, "temperature_2m").unwrap_or(10.0);
    let surface_td = first_f64(&h, "dew_point_2m").unwrap_or(surface_t - 4.0);
    let rh = first_f64(&h, "relative_humidity_2m").unwrap_or(60.0);
    let wind_10m = first_f64(&h, "wind_speed_10m").unwrap_or(3.0);
    let pop = first_f64(&h, "precipitation_probability").unwrap_or(0.0);
    let cloud_low = first_f64(&h, "cloud_cover_low").unwrap_or(0.0);
    let cloud_mid = first_f64(&h, "cloud_cover_mid").unwrap_or(0.0);
    let cloud_high = first_f64(&h, "cloud_cover_high").unwrap_or(0.0);
    let cape = first_f64(&h, "cape").unwrap_or(0.0);
    let visibility_m = metar
        .and_then(|m| m.visibility_m)
        .or_else(|| first_f64(&h, "visibility"))
        .unwrap_or(10_000.0);

    let lcl_m = weather_math::lcl_cloud_base_m(surface_t, surface_td);
    let freezing_m = first_f64(&h, "freezing_level_height")
        .unwrap_or_else(|| weather_math::freezing_level_msl_m(surface_t, city.elevation_m));
    let est_ceiling = if cloud_low >= 55.0 {
        Some(lcl_m)
    } else if cloud_mid >= 65.0 {
        Some(3000.0)
    } else {
        None
    };
    let flt_cat = metar
        .and_then(|m| m.flight_category.clone())
        .unwrap_or_else(|| weather_math::flight_category(Some(visibility_m), est_ceiling).to_string());

    let mut sounding = Vec::with_capacity(levels.len());
    for p in levels {
        let Some(t) = first_f64(&h, &format!("temperature_{p}hPa")) else {
            continue;
        };
        let p_rh = first_f64(&h, &format!("relative_humidity_{p}hPa")).unwrap_or(50.0);
        let p_td = weather_math::dew_point_c(t, p_rh);
        let p_h = first_f64(&h, &format!("geopotential_height_{p}hPa")).unwrap_or(0.0);
        let p_ws = first_f64(&h, &format!("wind_speed_{p}hPa")).unwrap_or(0.0);
        let p_wd = first_f64(&h, &format!("wind_direction_{p}hPa")).unwrap_or(0.0);
        sounding.push(SoundingLevel {
            pressure_hpa: p,
            height_m: p_h.round(),
            temp_c: (t * 10.0).round() / 10.0,
            dew_point_c: (p_td * 10.0).round() / 10.0,
            humidity_pct: p_rh.round(),
            wind_speed_ms: (p_ws * 10.0).round() / 10.0,
            wind_dir_deg: p_wd.round(),
        });
    }

    let marine = match marine_res {
        Ok(Ok(resp)) if resp.status().is_success() => {
            if let Ok(mp) = resp.json::<OpenMeteoResponse>().await {
                if let Some(mh) = mp.hourly {
                    match first_f64(&mh, "wave_height") {
                        Some(wh) if wh.is_finite() => Some(MarineSnapshot {
                            wave_height_m: (wh * 100.0).round() / 100.0,
                            wave_period_s: (first_f64(&mh, "wave_period").unwrap_or(0.0) * 10.0).round() / 10.0,
                            wave_direction_deg: first_f64(&mh, "wave_direction").unwrap_or(0.0).round(),
                            swell_height_m: (first_f64(&mh, "swell_wave_height").unwrap_or(0.0) * 100.0).round() / 100.0,
                            swell_period_s: (first_f64(&mh, "swell_wave_period").unwrap_or(0.0) * 10.0).round() / 10.0,
                            swell_direction_deg: first_f64(&mh, "swell_wave_direction").unwrap_or(0.0).round(),
                            sea_surface_temp_c: first_f64(&mh, "sea_surface_temperature")
                                .map(|v| (v * 10.0).round() / 10.0),
                        }),
                        _ => None,
                    }
                } else {
                    None
                }
            } else {
                None
            }
        }
        _ => None,
    };

    let now_utc = Utc::now().timestamp();
    let star_score = weather_math::stargazing_score(cloud_low, cloud_mid, cloud_high, rh, wind_10m, pop);
    let moon_pct = weather_math::moon_illumination_pct(now_utc);

    let s_p: Vec<f64> = sounding.iter().map(|l| l.pressure_hpa as f64).collect();
    let s_t: Vec<f64> = sounding.iter().map(|l| l.temp_c).collect();
    let s_td: Vec<f64> = sounding.iter().map(|l| l.dew_point_c).collect();
    let s_h: Vec<f64> = sounding.iter().map(|l| l.height_m).collect();
    let s_w: Vec<f64> = sounding.iter().map(|l| l.wind_speed_ms).collect();
    let s_d: Vec<f64> = sounding.iter().map(|l| l.wind_dir_deg).collect();
    let idx = weather_math::compute_sounding_indices(&s_p, &s_t, &s_td, &s_h, &s_w, &s_d);
    let eff_cape = cape.max(idx.cape_j_kg).round();
    let sounding_indices = Some(crate::types::SoundingIndices {
        cape_j_kg: idx.cape_j_kg,
        cin_j_kg: idx.cin_j_kg,
        lfc_hpa: idx.lfc_hpa,
        el_hpa: idx.el_hpa,
        lifted_index: idx.lifted_index,
        k_index: idx.k_index,
        shear_0_1km_ms: idx.shear_0_1km_ms,
        shear_0_6km_ms: idx.shear_0_6km_ms,
        srh_0_3km_m2s2: idx.srh_0_3km_m2s2,
    });

    Ok(ProAtmosphereReport {
        city_id: city.id.clone(),
        city_name: city.name.clone(),
        lat: city.lat,
        lon: city.lon,
        elevation_m: city.elevation_m,
        generated_at_utc: now_utc,
        surface_temp_c: (surface_t * 10.0).round() / 10.0,
        surface_dew_point_c: (surface_td * 10.0).round() / 10.0,
        lcl_cloud_base_m: lcl_m,
        freezing_level_m: freezing_m.round(),
        cape_j_kg: eff_cape,
        visibility_m: visibility_m.round(),
        flight_category: flt_cat,
        cloud_low_pct: cloud_low.round(),
        cloud_mid_pct: cloud_mid.round(),
        cloud_high_pct: cloud_high.round(),
        stargazing_score: (star_score * 10.0).round() / 10.0,
        moon_illumination_pct: (moon_pct * 10.0).round() / 10.0,
        sounding,
        marine,
        space_weather,
        sounding_indices,
    })
}

#[derive(Debug, Deserialize)]
struct Minutely15Resp {
    minutely_15: Option<Minutely15Body>,
}

#[derive(Debug, Deserialize)]
struct Minutely15Body {
    time: Option<Vec<i64>>,
    precipitation: Option<Vec<Option<f64>>>,
    snowfall: Option<Vec<Option<f64>>>,
    weather_code: Option<Vec<Option<i32>>>,
}

/// Zero-key Open-Meteo 15-minute precipitation & snow nowcast (next 4 hours / 16 slots).
pub async fn fetch_minutely15_nowcast(
    client: &Client,
    lat: f64,
    lon: f64,
) -> Option<crate::types::PrecipNowcastSummary> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&minutely_15=precipitation,snowfall,weather_code&forecast_minutely_15=16&timeformat=unixtime",
        lat, lon
    );
    let resp = tokio::time::timeout(std::time::Duration::from_secs(3), client.get(&url).send())
        .await
        .ok()?
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let parsed: Minutely15Resp = resp.json().await.ok()?;
    let body = parsed.minutely_15?;
    let times = body.time?;
    let precip_opt = body.precipitation.unwrap_or_default();
    let snow_opt = body.snowfall.unwrap_or_default();
    let code_opt = body.weather_code.unwrap_or_default();

    let now_utc = Utc::now().timestamp();
    let mut points = Vec::with_capacity(16);
    let mut ts_vec = Vec::with_capacity(16);
    let mut p_vec = Vec::with_capacity(16);
    let mut s_vec = Vec::with_capacity(16);

    for (i, ts) in times.into_iter().enumerate() {
        if ts < now_utc - 900 {
            continue;
        }
        let p = precip_opt.get(i).and_then(|v| *v).unwrap_or(0.0).max(0.0);
        let s = snow_opt.get(i).and_then(|v| *v).unwrap_or(0.0).max(0.0);
        let code = code_opt.get(i).and_then(|v| *v).unwrap_or(0);
        ts_vec.push(ts);
        p_vec.push(p);
        s_vec.push(s);
        points.push(crate::types::Minutely15Point {
            timestamp: ts,
            precip_mm: (p * 100.0).round() / 100.0,
            snowfall_cm: (s * 100.0).round() / 100.0,
            weather_code: code,
        });
        if points.len() >= 16 {
            break;
        }
    }

    if points.is_empty() {
        return None;
    }

    let (status, starts_in_min, ends_in_min, peak_mm_h, is_snow) =
        weather_math::summarize_minutely15_nowcast(now_utc, &ts_vec, &p_vec, &s_vec);
    let kind_en = if is_snow { "Snow" } else { "Rain" };
    let kind_zh = if is_snow { "降雪" } else { "降雨" };

    let (headline_en, headline_zh) = match status {
        "starting" => {
            let sm = starts_in_min.unwrap_or(15);
            if let Some(em) = ends_in_min {
                (
                    format!("{kind_en} starting in ~{sm} min, easing in ~{em} min (peak {peak_mm_h:.1} mm/h)"),
                    format!("约 {sm} 分钟后开始{kind_zh}，约 {em} 分钟后转停（峰值 {peak_mm_h:.1} mm/h）"),
                )
            } else {
                (
                    format!("{kind_en} starting in ~{sm} min (peak {peak_mm_h:.1} mm/h)"),
                    format!("约 {sm} 分钟后开始{kind_zh}（峰值 {peak_mm_h:.1} mm/h）"),
                )
            }
        }
        "ending" => {
            let em = ends_in_min.unwrap_or(15);
            (
                format!("{kind_en} ongoing, easing in ~{em} min (peak {peak_mm_h:.1} mm/h)"),
                format!("正在{kind_zh}，约 {em} 分钟后转停（峰值 {peak_mm_h:.1} mm/h）"),
            )
        }
        "ongoing" => (
            format!("{kind_en} expected through the next 4 hours (peak {peak_mm_h:.1} mm/h)"),
            format!("未来 4 小时持续{kind_zh}（峰值 {peak_mm_h:.1} mm/h）"),
        ),
        _ => (
            "Dry for the next 4 hours".to_string(),
            "未来 4 小时无明显降水".to_string(),
        ),
    };

    Some(crate::types::PrecipNowcastSummary {
        points,
        status: status.to_string(),
        starts_in_min,
        ends_in_min,
        peak_mm_h,
        is_snow,
        headline_en,
        headline_zh,
    })
}
