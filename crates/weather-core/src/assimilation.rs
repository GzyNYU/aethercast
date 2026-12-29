use crate::physics::{dew_point_c, feels_like_c, wbgt_c, wet_bulb_c, vpd_kpa};
use crate::types::{City, FusedDailySummary, FusedHourlyPoint, MetarObservation, NowcastAssimilationMeta};
use chrono::{TimeZone, Utc};
use chrono_tz::Tz;

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Apply distance- and staleness-gated multi-variable METAR or PWS nowcast assimilation:
/// - Haversine distance & staleness gating (`<= 45 km`, `-15..95 min`)
/// - Lapse-rate elevation alignment (temperature + dew point)
/// - Outlier clamps & exponential decay (`tau = 3.5h`, tapers to 0 at `h = 8`)
/// - Multi-variable assimilation: temp, dew point (+ Magnus RH), wind, and pressure
/// - Preserves strict quantile ordering `p10 <= p25 <= temp <= p75 <= p90`
pub fn apply_metar_nowcast_assimilation(
    city: &City,
    metar: &MetarObservation,
    hourly: &mut [FusedHourlyPoint],
    daily: &mut [FusedDailySummary],
) -> Option<NowcastAssimilationMeta> {
    let obs_temp = metar.temp_c?;
    let first = hourly.first()?;
    let t0_ts = first.timestamp;
    let pre_temp = first.temp_c;
    let pre_td = first.dew_point_c;
    let pre_wind = first.wind_speed_ms;
    let pre_pressure = first.pressure_hpa;
    let dist_km = metar.distance_km.or_else(|| match (metar.lat, metar.lon) {
        (Some(mlat), Some(mlon)) => Some(weather_math::haversine_km(city.lat, city.lon, mlat, mlon)),
        _ => None,
    })?;
    let now_utc = Utc::now().timestamp();
    let obs_age_min = (now_utc - metar.observed_at_utc) as f64 / 60.0;
    let tau = weather_math::NOWCAST_DECAY_TAU_HOURS;

    let (raw_delta, applied_t0, confidence, applied_td_t0, applied_wind_t0, applied_pressure_t0) =
        weather_math::multi_var_nowcast_deltas(
            obs_temp,
            pre_temp,
            metar.dew_point_c,
            pre_td,
            metar.wind_speed_ms,
            pre_wind,
            metar.altimeter_hpa,
            pre_pressure,
            obs_age_min,
            dist_km,
            metar.elevation_m,
            city.elevation_m,
        )?;

    let has_temp_nudge = applied_t0.abs() >= 0.05;
    let has_td_nudge = applied_td_t0.map(|d| d.abs() >= 0.1).unwrap_or(false);
    let has_wind_nudge = applied_wind_t0.map(|d| d.abs() >= 0.1).unwrap_or(false);
    let has_p_nudge = applied_pressure_t0.map(|d| d.abs() >= 0.1).unwrap_or(false);

    if !has_temp_nudge && !has_td_nudge && !has_wind_nudge && !has_p_nudge {
        return None;
    }

    for pt in hourly.iter_mut() {
        let lead_h = (pt.timestamp - t0_ts) as f64 / 3600.0;
        let delta_t = weather_math::nowcast_nudge_at_lead(applied_t0, lead_h, tau);
        let delta_td = applied_td_t0
            .map(|d| weather_math::nowcast_nudge_at_lead(d, lead_h, tau))
            .unwrap_or(0.0);
        let delta_w = applied_wind_t0
            .map(|d| weather_math::nowcast_nudge_at_lead(d, lead_h, tau))
            .unwrap_or(0.0);
        let delta_p = applied_pressure_t0
            .map(|d| weather_math::nowcast_nudge_at_lead(d, lead_h, tau))
            .unwrap_or(0.0);

        if delta_t.abs() < 1e-6
            && delta_td.abs() < 1e-6
            && delta_w.abs() < 1e-6
            && delta_p.abs() < 1e-6
        {
            continue;
        }

        if delta_t.abs() >= 1e-6 {
            let tighten = (1.0 - 0.22 * confidence * (-lead_h / tau).exp()).clamp(0.7, 1.0);
            let old_t = pt.temp_c;
            let new_t = old_t + delta_t;

            let lo_10 = (old_t - pt.temp_p10).max(0.0) * tighten;
            let lo_25 = (old_t - pt.temp_p25).max(0.0) * tighten;
            let hi_75 = (pt.temp_p75 - old_t).max(0.0) * tighten;
            let hi_90 = (pt.temp_p90 - old_t).max(0.0) * tighten;

            pt.temp_c = round1(new_t);
            pt.temp_p25 = round1(new_t - lo_25).min(pt.temp_c);
            pt.temp_p10 = round1(new_t - lo_10).min(pt.temp_p25);
            pt.temp_p75 = round1(new_t + hi_75).max(pt.temp_c);
            pt.temp_p90 = round1(new_t + hi_90).max(pt.temp_p75);
            pt.temp_min = round1(pt.temp_min + delta_t);
            pt.temp_max = round1(pt.temp_max + delta_t);
        }

        if delta_td.abs() >= 1e-6 {
            let new_td = (pt.dew_point_c + delta_td).min(pt.temp_c);
            let rh = weather_math::rh_from_temp_dewpoint(pt.temp_c, new_td);
            pt.dew_point_c = round1(new_td);
            pt.humidity_pct = round1(rh);
        } else {
            pt.dew_point_c = round1(dew_point_c(pt.temp_c, pt.humidity_pct).min(pt.temp_c));
        }

        if delta_w.abs() >= 1e-6 {
            let new_w = round1((pt.wind_speed_ms + delta_w).max(0.0));
            pt.wind_speed_ms = new_w;
            pt.wind_p10_ms = round1((pt.wind_p10_ms + delta_w).max(0.0)).min(new_w);
            pt.wind_p90_ms = round1((pt.wind_p90_ms + delta_w).max(new_w));
        }

        if delta_p.abs() >= 1e-6 {
            pt.pressure_hpa = round1((pt.pressure_hpa + delta_p).clamp(870.0, 1085.0));
        }

        pt.feels_like_c = round1(feels_like_c(pt.temp_c, pt.humidity_pct, pt.wind_speed_ms));
        pt.wet_bulb_c = round1(wet_bulb_c(pt.temp_c, pt.humidity_pct));
        pt.wbgt_c = round1(wbgt_c(pt.temp_c, pt.humidity_pct, pt.wind_speed_ms, pt.uv_index));
        pt.vpd_kpa = round2(vpd_kpa(pt.temp_c, pt.humidity_pct));
    }

    // Keep Day-0 daily min/max consistent with assimilated near-term hours
    if let Some(d0) = daily.first_mut() {
        let tz: Tz = city.timezone.parse().unwrap_or(chrono_tz::UTC);
        let d0_temps: Vec<f64> = hourly
            .iter()
            .filter(|pt| {
                Utc.timestamp_opt(pt.timestamp, 0)
                    .single()
                    .map(|dt| dt.with_timezone(&tz).format("%Y-%m-%d").to_string() == d0.date)
                    .unwrap_or(false)
            })
            .map(|pt| pt.temp_c)
            .collect();
        if let (Some(min_t), Some(max_t)) = (
            d0_temps.iter().copied().reduce(f64::min),
            d0_temps.iter().copied().reduce(f64::max),
        ) {
            d0.temp_min = round1(min_t);
            d0.temp_max = round1(max_t);
        }
    }

    Some(NowcastAssimilationMeta {
        applied: true,
        station_icao: metar.icao_id.clone(),
        distance_km: round1(dist_km),
        obs_age_min: round1(obs_age_min.max(0.0)),
        raw_delta_c: round2(raw_delta),
        applied_t0_delta_c: round2(applied_t0),
        confidence: round2(confidence),
        decay_tau_hours: tau,
        pre_assimilation_temp_c: round1(pre_temp),
        applied_dew_point_delta_c: applied_td_t0.map(round2),
        applied_wind_delta_ms: applied_wind_t0.map(round2),
        applied_pressure_delta_hpa: applied_pressure_t0.map(round2),
    })
}
