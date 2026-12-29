use crate::physics::{
    dew_point_c, feels_like_c, is_daytime_utc, lapse_rate_adjust, pchip_interpolate,
    sunrise_sunset_utc, vpd_kpa, wbgt_c, wet_bulb_c,
};
use crate::types::{
    AirQualitySnapshot, CanonicalCondition, City, ConsensusTier, CustomAlertRule, DivergenceAlert,
    FusedDailySummary, FusedHourlyPoint, HourlyDataPoint, MetarObservation,
    NowcastAssimilationMeta, ProviderForecast, SourceContribution, SourcePrior,
    TriggeredCustomAlert, WeatherCategory,
};
use chrono::{TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use std::collections::{BTreeMap, HashMap};

fn valid_temp(v: f64) -> bool {
    v.is_finite() && (-90.0..=60.0).contains(&v)
}
fn valid_rh(v: f64) -> bool {
    v.is_finite() && (0.0..=100.0).contains(&v)
}
fn valid_pressure(v: f64) -> bool {
    v.is_finite() && (870.0..=1085.0).contains(&v)
}
fn valid_wind(v: f64) -> bool {
    v.is_finite() && (0.0..=120.0).contains(&v)
}
fn valid_precip(v: f64) -> bool {
    v.is_finite() && (0.0..=300.0).contains(&v)
}

pub use weather_math::{
    cqr_interval, empirical_crps, fuse_wind_vectors, lead_time_weight_factor, mad_z_scores, median,
    quantile, weighted_huber,
};

/// Align an irregular/3h/6h provider series onto a target hourly UTC grid using
/// PCHIP interpolation for continuous scalars AND (u, v) wind vectors (eliminating angle jumps!).
pub fn align_provider_to_grid(pf: &ProviderForecast, grid_ts: &[i64]) -> Vec<HourlyDataPoint> {
    if pf.hourly.is_empty() || grid_ts.is_empty() {
        return vec![];
    }

    let mut exact_map: HashMap<i64, &HourlyDataPoint> = HashMap::with_capacity(pf.hourly.len());
    for pt in &pf.hourly {
        let snapped = ((pt.timestamp + 1800) / 3600) * 3600;
        exact_map.entry(snapped).or_insert(pt);
    }

    let mut sorted_pts: Vec<&HourlyDataPoint> = pf.hourly.iter().collect();
    sorted_pts.sort_by_key(|p| p.timestamp);
    sorted_pts.dedup_by_key(|p| p.timestamp);

    let min_t = sorted_pts.first().map(|p| p.timestamp).unwrap_or(0);
    let max_t = sorted_pts.last().map(|p| p.timestamp).unwrap_or(0);

    let interp_fn = |extract: &dyn Fn(&HourlyDataPoint) -> Option<f64>| -> HashMap<i64, f64> {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for p in &sorted_pts {
            if let Some(v) = extract(p) {
                if v.is_finite() {
                    xs.push(p.timestamp as f64);
                    ys.push(v);
                }
            }
        }
        if xs.len() < 2 {
            return HashMap::new();
        }
        let needed: Vec<i64> = grid_ts
            .iter()
            .copied()
            .filter(|&t| t >= min_t && t <= max_t && !exact_map.contains_key(&t))
            .collect();
        if needed.is_empty() {
            return HashMap::new();
        }
        let target_f: Vec<f64> = needed.iter().map(|&t| t as f64).collect();
        let vals = pchip_interpolate(&xs, &ys, &target_f);
        needed.into_iter().zip(vals).collect()
    };

    let temp_i = interp_fn(&|p| p.temp_c);
    let rh_i = interp_fn(&|p| p.humidity_pct);
    let pres_i = interp_fn(&|p| p.pressure_hpa);
    let cloud_i = interp_fn(&|p| p.cloud_cover_pct);
    // Vector PCHIP interpolation for wind (u, v) instead of nearest-neighbor angle copy!
    let wind_u_i = interp_fn(&|p| match (p.wind_speed_ms, p.wind_dir_deg) {
        (Some(s), Some(d)) => Some(-s * d.to_radians().sin()),
        _ => None,
    });
    let wind_v_i = interp_fn(&|p| match (p.wind_speed_ms, p.wind_dir_deg) {
        (Some(s), Some(d)) => Some(-s * d.to_radians().cos()),
        _ => None,
    });
    let wind_spd_fallback_i = interp_fn(&|p| p.wind_speed_ms);

    let mut out = Vec::with_capacity(grid_ts.len());
    for &t in grid_ts {
        if let Some(pt) = exact_map.get(&t) {
            let mut cloned = (*pt).clone();
            cloned.timestamp = t;
            out.push(cloned);
        } else if t >= min_t && t <= max_t {
            let nearest = sorted_pts
                .iter()
                .min_by_key(|p| (p.timestamp - t).abs())
                .copied();
            if let Some(np) = nearest {
                if (np.timestamp - t).abs() <= 6 * 3600 {
                    let (wind_spd, wind_dir) = match (wind_u_i.get(&t), wind_v_i.get(&t)) {
                        (Some(&u), Some(&v)) => {
                            let spd = (u * u + v * v).sqrt();
                            let dir = if spd < 0.05 {
                                np.wind_dir_deg
                            } else {
                                Some((-u).atan2(-v).to_degrees().rem_euclid(360.0))
                            };
                            (Some(spd), dir)
                        }
                        _ => (
                            wind_spd_fallback_i.get(&t).copied().map(|v| v.max(0.0)).or(np.wind_speed_ms),
                            np.wind_dir_deg,
                        ),
                    };
                    out.push(HourlyDataPoint {
                        timestamp: t,
                        temp_c: temp_i.get(&t).copied().or(np.temp_c),
                        humidity_pct: rh_i.get(&t).copied().map(|v| v.clamp(0.0, 100.0)).or(np.humidity_pct),
                        pressure_hpa: pres_i.get(&t).copied().or(np.pressure_hpa),
                        wind_speed_ms: wind_spd,
                        wind_dir_deg: wind_dir,
                        precip_mm: np.precip_mm,
                        precip_prob_pct: np.precip_prob_pct,
                        uv_index: np.uv_index,
                        cloud_cover_pct: cloud_i.get(&t).copied().map(|v| v.clamp(0.0, 100.0)).or(np.cloud_cover_pct),
                        condition: np.condition.clone(),
                    });
                }
            }
        }
    }
    out
}

fn clean_temporal_spikes(points: &mut [HourlyDataPoint]) {
    if points.len() < 3 {
        return;
    }
    let orig: Vec<Option<f64>> = points.iter().map(|p| p.temp_c).collect();
    for i in 1..(points.len() - 1) {
        if let (Some(prev), Some(curr), Some(next)) = (orig[i - 1], orig[i], orig[i + 1]) {
            if (curr - prev).abs() > 15.0 && (curr - next).abs() > 15.0 && (next - prev).abs() < 8.0 {
                points[i].temp_c = None;
            }
        }
    }
}

/// Inter-model collinearity discount factor.
/// MET Norway outside the Nordic region derives heavily from ECMWF IFS; when both are active,
/// apply a 0.78 collinearity discount to prevent ECMWF double-counting & spread underestimation.
pub fn collinearity_discount(provider_id: &str, active_ids: &[&str], lat: f64, lon: f64) -> f64 {
    let in_nordic = (55.0..=72.0).contains(&lat) && (4.0..=32.0).contains(&lon);
    if provider_id == "met_norway" && !in_nordic && active_ids.contains(&"open_meteo_ecmwf") {
        0.78
    } else if provider_id == "open_meteo_gfs" && active_ids.contains(&"open_meteo_hrrr") {
        0.88
    } else {
        1.0
    }
}

/// Apply 0–6h METAR ground-station bias nudging (nowcast assimilation) with:
/// - Haversine distance & staleness gating (<= 45 km, -15..95 min)
/// - Standard lapse-rate elevation alignment (temperature + dew point)
/// - Outlier clamps & exponential decay (`tau = 3.5h`, tapers to 0 at `h = 8`)
/// - Multi-variable assimilation: temp, dew point (+ consistent RH), wind, and pressure
/// - Mild near-term uncertainty tightening preserving `p10 <= p25 <= temp <= p75 <= p90`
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
    let dist_km = metar.distance_km.or_else(|| {
        match (metar.lat, metar.lon) {
            (Some(mlat), Some(mlon)) => Some(weather_math::haversine_km(city.lat, city.lon, mlat, mlon)),
            _ => None,
        }
    })?;
    let now_utc = Utc::now().timestamp();
    let obs_age_min = (now_utc - metar.observed_at_utc) as f64 / 60.0;
    let tau = weather_math::NOWCAST_DECAY_TAU_HOURS;

    let (raw_delta, applied_t0, confidence) = weather_math::nowcast_nudge_params(
        obs_temp,
        pre_temp,
        obs_age_min,
        dist_km,
        metar.elevation_m,
        city.elevation_m,
    )?;

    let elev_diff_m = metar
        .elevation_m
        .map(|se| city.elevation_m - se)
        .unwrap_or(0.0);

    let applied_td_t0 = metar
        .dew_point_c
        .filter(|v| v.is_finite() && (-90.0..=60.0).contains(v))
        .map(|obs_td| {
            let adj_td = obs_td - 0.002 * elev_diff_m;
            (adj_td - pre_td).clamp(-6.0, 6.0) * confidence
        });

    let applied_wind_t0 = metar
        .wind_speed_ms
        .filter(|v| valid_wind(*v))
        .map(|obs_w| (obs_w - pre_wind).clamp(-8.0, 8.0) * confidence * 0.75);

    let applied_pressure_t0 = metar
        .altimeter_hpa
        .filter(|v| valid_pressure(*v))
        .map(|obs_p| (obs_p - pre_pressure).clamp(-12.0, 12.0) * confidence * 0.85);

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
            let t = pt.temp_c;
            let rh = 100.0 * ((17.625 * new_td) / (243.04 + new_td) - (17.625 * t) / (243.04 + t)).exp();
            pt.dew_point_c = round1(new_td);
            pt.humidity_pct = round1(rh.clamp(5.0, 100.0));
        } else {
            pt.dew_point_c = round1(dew_point_c(pt.temp_c, pt.humidity_pct).min(pt.temp_c));
        }

        if delta_w.abs() >= 1e-6 {
            pt.wind_speed_ms = round1((pt.wind_speed_ms + delta_w).max(0.0));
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

pub struct FusionResult {
    pub hourly: Vec<FusedHourlyPoint>,
    pub daily: Vec<FusedDailySummary>,
    pub divergence_alerts: Vec<DivergenceAlert>,
}

/// Core 4-Stage Multi-Source Meteorological Fusion Engine (v2.2):
/// - True uncalibrated v1 Median Baseline (`raw_temp_vals`)
/// - 24h Fourier Harmonic Diurnal Bias Calibration
/// - Inter-model Collinearity Discount & Effective Independent Sample Size (N_eff)
/// - Online Conformal Interval Scaling for P10–P90 Calibration
pub fn fuse_forecasts(
    city: &City,
    forecasts: &[ProviderForecast],
    priors: &HashMap<String, SourcePrior>,
    forecast_days: u8,
) -> FusionResult {
    let tz: Tz = city.timezone.parse().unwrap_or(chrono_tz::UTC);
    let now_hour = (Utc::now().timestamp() / 3600) * 3600;
    let total_hours = (forecast_days.clamp(1, 10) as i64) * 24;
    let grid_ts: Vec<i64> = (0..total_hours).map(|h| now_hour + h * 3600).collect();

    // City-level learned conformal interval scale & additive CQR floor pad (persisted in SQLite)
    let learned_prior = priors.values().find(|p| p.is_learned);
    let city_conformal_scale = learned_prior
        .map(|p| p.conformal_scale.clamp(0.75, 2.2))
        .unwrap_or(1.0);
    let city_cqr_pad = learned_prior
        .map(|p| {
            if p.cqr_pad_c > 0.0 {
                p.cqr_pad_c.clamp(0.0, 4.0)
            } else {
                (city_conformal_scale - 1.0).max(0.0) * 0.45
            }
        })
        .unwrap_or(0.0);

    let active_ids: Vec<&str> = forecasts.iter().map(|f| f.provider_id.as_str()).collect();

    let mut aligned: Vec<(&ProviderForecast, HashMap<i64, HourlyDataPoint>)> =
        Vec::with_capacity(forecasts.len());
    for pf in forecasts {
        let mut pts = align_provider_to_grid(pf, &grid_ts);
        clean_temporal_spikes(&mut pts);
        let map: HashMap<i64, HourlyDataPoint> = pts.into_iter().map(|p| (p.timestamp, p)).collect();
        aligned.push((pf, map));
    }

    let mut fused_hourly = Vec::with_capacity(grid_ts.len());

    for &ts in &grid_ts {
        let local_hour = Utc
            .timestamp_opt(ts, 0)
            .single()
            .unwrap_or_else(Utc::now)
            .with_timezone(&tz)
            .hour() as f64;

        let mut raw_temp_vals = Vec::new(); // Strictly uncalibrated raw values for honest v1 baseline!
        let mut temp_vals = Vec::new();
        let mut temp_weights = Vec::new();
        let mut temp_indices = Vec::new();

        let mut rh_vals = Vec::new();
        let mut rh_weights = Vec::new();

        let mut pres_vals = Vec::new();
        let mut pres_weights = Vec::new();

        let mut wind_samples = Vec::new();
        let mut precip_all = Vec::new();
        let mut pop_samples = Vec::new();
        let mut uv_vals = Vec::new();
        let mut uv_weights = Vec::new();
        let mut cloud_vals = Vec::new();
        let mut cloud_weights = Vec::new();

        let mut cond_votes: HashMap<WeatherCategory, (f64, u8, usize)> = HashMap::new();
        let mut contributions = Vec::new();

        for (pf, map) in &aligned {
            let Some(pt) = map.get(&ts) else {
                continue;
            };
            let prior = priors.get(&pf.provider_id);
            let raw_base_w = prior.map(|p| p.weight).unwrap_or(1.0).clamp(0.1, 3.0);
            let coll_disc = collinearity_discount(&pf.provider_id, &active_ids, city.lat, city.lon);
            let lead_hours = ((ts - now_hour) as f64 / 3600.0).max(0.0);
            let lt_factor = lead_time_weight_factor(&pf.provider_id, lead_hours);
            let base_w = raw_base_w * coll_disc * lt_factor;
            // 24h Fourier diurnal bias (with 0.85 damping)
            let diurnal_bias = prior
                .map(|p| p.bias_at_hour(local_hour) * 0.85)
                .unwrap_or(0.0);

            let raw_t = pt.temp_c.filter(|&v| valid_temp(v));
            let (elev_t, bias_t) = match raw_t {
                Some(rt) => {
                    // Only apply elevation lapse rate if no learned diurnal/bias prior already absorbed terrain offset
                    let (et, _) = if prior.map(|p| p.is_learned).unwrap_or(false) {
                        (rt, false)
                    } else {
                        lapse_rate_adjust(rt, pf.grid_elevation_m, city.elevation_m)
                    };
                    let bt = et - diurnal_bias;
                    (Some(et), Some(bt))
                }
                None => (None, None),
            };

            let rh = pt.humidity_pct.filter(|&v| valid_rh(v));
            let pres = pt.pressure_hpa.filter(|&v| valid_pressure(v));
            let wind = pt.wind_speed_ms.filter(|&v| valid_wind(v));
            let wdir = pt.wind_dir_deg.filter(|v| v.is_finite()).map(|d| d.rem_euclid(360.0));
            let precip = pt.precip_mm.filter(|&v| valid_precip(v));
            let pop = pt.precip_prob_pct.filter(|&v| valid_rh(v));
            let uv = pt.uv_index.filter(|v| v.is_finite() && *v >= 0.0 && *v <= 20.0);
            let cloud = pt.cloud_cover_pct.filter(|&v| valid_rh(v));

            let contrib_idx = contributions.len();
            if let (Some(rt), Some(bt)) = (raw_t, bias_t) {
                raw_temp_vals.push(rt);
                temp_vals.push(bt);
                temp_weights.push(base_w);
                temp_indices.push(contrib_idx);
            }
            if let Some(v) = rh {
                rh_vals.push(v);
                rh_weights.push(base_w);
            }
            if let Some(v) = pres {
                pres_vals.push(v);
                pres_weights.push(base_w);
            }
            if let (Some(spd), Some(dir)) = (wind, wdir) {
                wind_samples.push((spd, dir, base_w));
            } else if let Some(spd) = wind {
                wind_samples.push((spd, 0.0, base_w * 0.5));
            }
            if let Some(p) = precip {
                precip_all.push((p, base_w));
            }
            if let Some(pp) = pop {
                pop_samples.push((pp, base_w));
            } else if let Some(p) = precip {
                pop_samples.push((if p >= 0.1 { 80.0 } else { 5.0 }, base_w * 0.6));
            }
            if let Some(u) = uv {
                uv_vals.push(u);
                uv_weights.push(base_w);
            }
            if let Some(c) = cloud {
                cloud_vals.push(c);
                cloud_weights.push(base_w);
            }
            if let Some(ref cond) = pt.condition {
                let entry = cond_votes
                    .entry(cond.category)
                    .or_insert((0.0, cond.intensity, 0));
                entry.0 += base_w;
                entry.1 = entry.1.max(cond.intensity);
                entry.2 += 1;
            }

            contributions.push(SourceContribution {
                provider_id: pf.provider_id.clone(),
                provider_name: pf.provider_name.clone(),
                raw_temp_c: raw_t,
                elevation_adjusted_temp_c: elev_t,
                bias_adjusted_temp_c: bias_t,
                diurnal_bias_applied_c: round2(diurnal_bias),
                collinearity_discount: coll_disc,
                lead_time_factor: round2(lt_factor),
                weight: round2(raw_base_w),
                effective_weight: 0.0,
                mad_z_score: None,
                is_outlier: false,
                humidity_pct: rh,
                pressure_hpa: pres,
                wind_speed_ms: wind,
                wind_dir_deg: wdir,
                precip_mm: precip,
                precip_prob_pct: pop,
                condition: pt.condition.clone(),
                latency_ms: pf.latency_ms,
                from_cache: pf.from_cache,
            });
        }

        if temp_vals.is_empty() {
            continue;
        }

        // --- Stage 1: MAD Outlier Detection ---
        let z_scores = mad_z_scores(&temp_vals, 0.35);
        let mut adjusted_weights = temp_weights.clone();
        let mut outlier_count = 0usize;
        for (k, &z) in z_scores.iter().enumerate() {
            let ci = temp_indices[k];
            contributions[ci].mad_z_score = Some(z);
            if z.abs() > 3.5 {
                contributions[ci].is_outlier = true;
                adjusted_weights[k] *= 0.1;
                outlier_count += 1;
            }
        }

        // --- Stage 2: Variable-Specific Mathematical Fusion ---
        // Honest v1 Baseline Median on RAW uncalibrated temperatures!
        let temp_baseline_median = median(&raw_temp_vals);
        let temp_simple_mean = raw_temp_vals.iter().sum::<f64>() / raw_temp_vals.len() as f64;
        let (temp_c, eff_weights) = weighted_huber(&temp_vals, &adjusted_weights, 1.5);
        for (k, &ew) in eff_weights.iter().enumerate() {
            contributions[temp_indices[k]].effective_weight = ew;
        }

        // Effective independent sample size N_eff (Kish's formula)
        let sum_w2: f64 = eff_weights.iter().map(|w| w * w).sum::<f64>().max(1e-9);
        let n_eff = (1.0 / sum_w2).min(temp_vals.len() as f64);

        let raw_p10 = quantile(&temp_vals, 0.10);
        let raw_p25 = quantile(&temp_vals, 0.25);
        let raw_p75 = quantile(&temp_vals, 0.75);
        let raw_p90 = quantile(&temp_vals, 0.90);

        // Apply persisted hybrid CQR interval scaling + additive floor pad around temp_c for calibrated ~80% coverage
        let (temp_p10, temp_p90) =
            cqr_interval(temp_c, raw_p10, raw_p90, city_conformal_scale, city_cqr_pad);
        let temp_p25 = raw_p25;
        let temp_p75 = raw_p75;

        let temp_min = temp_vals.iter().copied().fold(f64::INFINITY, f64::min);
        let temp_max = temp_vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let temp_var: f64 = temp_vals
            .iter()
            .zip(&eff_weights)
            .map(|(v, w)| w * (v - temp_c).powi(2))
            .sum();
        let temp_spread_std = temp_var.sqrt();

        let humidity_pct = if rh_vals.is_empty() {
            50.0
        } else {
            weighted_huber(&rh_vals, &rh_weights, 8.0).0.clamp(0.0, 100.0)
        };
        let pressure_hpa = if pres_vals.is_empty() {
            1013.25
        } else {
            weighted_huber(&pres_vals, &pres_weights, 4.0).0
        };

        let (wind_speed_ms, wind_dir_deg, wind_dir_consensus) = fuse_wind_vectors(&wind_samples);

        let precip_prob_pct = if pop_samples.is_empty() {
            0.0
        } else {
            let num: f64 = pop_samples.iter().map(|(p, w)| p * w).sum();
            let den: f64 = pop_samples.iter().map(|(_, w)| *w).sum::<f64>().max(1e-9);
            (num / den).clamp(0.0, 100.0)
        };

        let all_p_vals: Vec<f64> = precip_all.iter().map(|(p, _)| *p).collect();
        let precip_p10 = quantile(&all_p_vals, 0.10);
        let precip_p90 = quantile(&all_p_vals, 0.90);
        let wet_models: Vec<(f64, f64)> = precip_all.iter().copied().filter(|(p, _)| *p >= 0.05).collect();
        let precip_mm = if wet_models.is_empty() {
            0.0
        } else {
            let wet_weight: f64 = wet_models.iter().map(|(_, w)| *w).sum();
            let total_weight: f64 = precip_all.iter().map(|(_, w)| *w).sum::<f64>().max(1e-9);
            let wet_frac = wet_weight / total_weight;
            if wet_frac < 0.25 && precip_prob_pct < 30.0 {
                0.0
            } else {
                let wvals: Vec<f64> = wet_models.iter().map(|(p, _)| *p).collect();
                let wweights: Vec<f64> = wet_models.iter().map(|(_, w)| *w).collect();
                let cond_intensity = weighted_huber(&wvals, &wweights, 1.5).0.max(0.0);
                if wet_frac >= 0.5 {
                    cond_intensity
                } else {
                    cond_intensity * wet_frac
                }
            }
        };

        let uv_index = if uv_vals.is_empty() {
            0.0
        } else {
            weighted_huber(&uv_vals, &uv_weights, 1.5).0.max(0.0)
        };
        let cloud_cover_pct = if cloud_vals.is_empty() {
            0.0
        } else {
            weighted_huber(&cloud_vals, &cloud_weights, 15.0)
                .0
                .clamp(0.0, 100.0)
        };

        let is_day = is_daytime_utc(city.lat, city.lon, ts);
        let mut hazard_preserved = false;
        let condition = if let Some((haz_cat, (_, haz_int, _))) = cond_votes
            .iter()
            .filter(|(cat, (_, _, cnt))| cat.hazard_level() >= 3 && *cnt >= 2)
            .max_by(|a, b| a.1 .0.partial_cmp(&b.1 .0).unwrap_or(std::cmp::Ordering::Equal))
        {
            hazard_preserved = true;
            CanonicalCondition::new(*haz_cat, *haz_int, is_day)
        } else if let Some((best_cat, (_, best_int, _))) = cond_votes
            .iter()
            .max_by(|a, b| a.1 .0.partial_cmp(&b.1 .0).unwrap_or(std::cmp::Ordering::Equal))
        {
            CanonicalCondition::new(*best_cat, *best_int, is_day)
        } else if precip_mm >= 0.2 {
            CanonicalCondition::new(
                if temp_c <= 0.5 { WeatherCategory::Snow } else { WeatherCategory::Rain },
                if precip_mm >= 5.0 { 3 } else if precip_mm >= 1.5 { 2 } else { 1 },
                is_day,
            )
        } else if cloud_cover_pct >= 80.0 {
            CanonicalCondition::new(WeatherCategory::Cloudy, 2, is_day)
        } else if cloud_cover_pct >= 30.0 {
            CanonicalCondition::new(WeatherCategory::PartlyCloudy, 1, is_day)
        } else {
            CanonicalCondition::new(WeatherCategory::Clear, 1, is_day)
        };

        // --- Stage 3: Derived Physics & Consensus Scoring ---
        let feels_like = feels_like_c(temp_c, humidity_pct, wind_speed_ms);
        let dew_point = dew_point_c(temp_c, humidity_pct);
        let wet_bulb = wet_bulb_c(temp_c, humidity_pct);
        let wbgt = wbgt_c(temp_c, humidity_pct, wind_speed_ms, uv_index);
        let vpd = vpd_kpa(temp_c, humidity_pct);

        let temp_penalty = (temp_spread_std * 11.0).min(55.0);
        let precip_spread = (precip_p90 - precip_p10).max(0.0);
        let precip_penalty = (precip_spread * 3.5).min(20.0);
        let wind_penalty = ((1.0 - wind_dir_consensus) * 15.0).min(15.0);
        let source_penalty = if n_eff < 1.5 {
            24.0
        } else if n_eff < 2.5 {
            10.0
        } else {
            0.0
        };
        let consensus_score =
            (100.0 - temp_penalty - precip_penalty - wind_penalty - source_penalty).clamp(15.0, 100.0);
        let consensus_tier = if consensus_score >= 82.0 {
            ConsensusTier::High
        } else if consensus_score >= 62.0 {
            ConsensusTier::Moderate
        } else {
            ConsensusTier::Divergent
        };

        fused_hourly.push(FusedHourlyPoint {
            timestamp: ts,
            temp_c: round2(temp_c),
            temp_p10: round2(temp_p10),
            temp_p25: round2(temp_p25),
            temp_p75: round2(temp_p75),
            temp_p90: round2(temp_p90),
            temp_min: round2(temp_min),
            temp_max: round2(temp_max),
            temp_spread_std: round2(temp_spread_std),
            temp_baseline_median: round2(temp_baseline_median),
            temp_simple_mean: round2(temp_simple_mean),
            conformal_scale_applied: round2(city_conformal_scale),
            feels_like_c: round2(feels_like),
            dew_point_c: round2(dew_point),
            wet_bulb_c: round2(wet_bulb),
            wbgt_c: round2(wbgt),
            vpd_kpa: round2(vpd),
            humidity_pct: round1(humidity_pct),
            pressure_hpa: round1(pressure_hpa),
            wind_speed_ms: round2(wind_speed_ms),
            wind_dir_deg: round1(wind_dir_deg).rem_euclid(360.0),
            wind_dir_consensus: round2(wind_dir_consensus),
            precip_mm: round2(precip_mm),
            precip_p10: round2(precip_p10),
            precip_p90: round2(precip_p90),
            precip_prob_pct: round1(precip_prob_pct),
            uv_index: round1(uv_index),
            cloud_cover_pct: round1(cloud_cover_pct),
            condition,
            hazard_preserved,
            consensus_score: round1(consensus_score),
            consensus_tier,
            outlier_count,
            active_sources: temp_vals.len(),
            effective_independent_sources: round2(n_eff),
            contributions,
        });
    }

    let daily = aggregate_daily(city, &fused_hourly);
    let divergence_alerts = detect_divergence_alerts(city, &fused_hourly);

    FusionResult {
        hourly: fused_hourly,
        daily,
        divergence_alerts,
    }
}

/// Evaluate user-defined custom weather alert rules against a fused forecast.
pub fn evaluate_custom_rules(
    rules: &[CustomAlertRule],
    hourly: &[FusedHourlyPoint],
    aqi: Option<&AirQualitySnapshot>,
) -> Vec<TriggeredCustomAlert> {
    let mut triggered = Vec::new();
    let next_24: Vec<&FusedHourlyPoint> = hourly.iter().take(24).collect();
    if next_24.is_empty() {
        return triggered;
    }
    let cur = next_24[0];
    let min_24 = next_24.iter().map(|h| h.temp_c).fold(f64::INFINITY, f64::min);
    let max_24 = next_24.iter().map(|h| h.temp_c).fold(f64::NEG_INFINITY, f64::max);
    let max_drop = (cur.temp_c - min_24).max(0.0);
    let max_pop = next_24.iter().map(|h| h.precip_prob_pct).fold(0.0_f64, f64::max);
    let max_spread = hourly
        .iter()
        .take(48)
        .map(|h| h.temp_max - h.temp_min)
        .fold(0.0_f64, f64::max);
    let cur_aqi = aqi.and_then(|a| a.us_aqi).unwrap_or(0.0);

    for r in rules.iter().filter(|r| r.enabled) {
        let hit = match r.metric.as_str() {
            "temp_drop_24h" if max_drop >= r.threshold => Some((
                max_drop,
                format!("未来 24h 最大降温 {:.1}°C（阈值 ≥{:.1}°C）", max_drop, r.threshold),
                format!("24h temp drop reaches {:.1}°C (threshold ≥{:.1}°C)", max_drop, r.threshold),
            )),
            "precip_prob" if max_pop >= r.threshold => Some((
                max_pop,
                format!("未来 24h 降水概率达 {:.0}%（阈值 ≥{:.0}%）", max_pop, r.threshold),
                format!("24h precip probability reaches {:.0}% (threshold ≥{:.0}%)", max_pop, r.threshold),
            )),
            "divergence_spread" if max_spread >= r.threshold => Some((
                max_spread,
                format!("未来 48h 多源温差极差达 {:.1}°C（阈值 ≥{:.1}°C）", max_spread, r.threshold),
                format!("48h model spread reaches {:.1}°C (threshold ≥{:.1}°C)", max_spread, r.threshold),
            )),
            "aqi_high" if cur_aqi >= r.threshold && cur_aqi > 0.0 => Some((
                cur_aqi,
                format!("当前空气质量 US AQI {:.0}（阈值 ≥{:.0}）", cur_aqi, r.threshold),
                format!("US AQI currently {:.0} (threshold ≥{:.0})", cur_aqi, r.threshold),
            )),
            "temp_below" if min_24 <= r.threshold => Some((
                min_24,
                format!("未来 24h 最低温将降至 {:.1}°C（阈值 ≤{:.1}°C）", min_24, r.threshold),
                format!("24h min temp drops to {:.1}°C (threshold ≤{:.1}°C)", min_24, r.threshold),
            )),
            "temp_above" if max_24 >= r.threshold => Some((
                max_24,
                format!("未来 24h 最高温将升至 {:.1}°C（阈值 ≥{:.1}°C）", max_24, r.threshold),
                format!("24h max temp rises to {:.1}°C (threshold ≥{:.1}°C)", max_24, r.threshold),
            )),
            _ => None,
        };
        if let Some((obs, mz, me)) = hit {
            triggered.push(TriggeredCustomAlert {
                rule_id: r.id.clone(),
                metric: r.metric.clone(),
                observed_value: round1(obs),
                threshold: r.threshold,
                message_zh: if r.label.is_empty() { mz } else { format!("{}：{}", r.label, mz) },
                message_en: if r.label.is_empty() { me } else { format!("{}: {}", r.label, me) },
            });
        }
    }
    triggered
}

fn aggregate_daily(city: &City, hourly: &[FusedHourlyPoint]) -> Vec<FusedDailySummary> {
    let tz: Tz = city.timezone.parse().unwrap_or(chrono_tz::UTC);
    let mut by_date: BTreeMap<String, Vec<&FusedHourlyPoint>> = BTreeMap::new();

    for pt in hourly {
        let dt_local = Utc
            .timestamp_opt(pt.timestamp, 0)
            .single()
            .unwrap_or_else(Utc::now)
            .with_timezone(&tz);
        let key = dt_local.format("%Y-%m-%d").to_string();
        by_date.entry(key).or_default().push(pt);
    }

    let mut summaries = Vec::new();
    for (date, pts) in by_date {
        if pts.is_empty() {
            continue;
        }
        let temp_max = pts.iter().map(|p| p.temp_c).fold(f64::NEG_INFINITY, f64::max);
        let temp_min = pts.iter().map(|p| p.temp_c).fold(f64::INFINITY, f64::min);
        let temp_spread_max = pts
            .iter()
            .map(|p| p.temp_max - p.temp_min)
            .fold(0.0_f64, f64::max);
        let precip_sum_mm: f64 = pts.iter().map(|p| p.precip_mm).sum();
        let precip_prob_max = pts.iter().map(|p| p.precip_prob_pct).fold(0.0_f64, f64::max);
        let wind_speed_max = pts.iter().map(|p| p.wind_speed_ms).fold(0.0_f64, f64::max);
        let wind_dir_deg = pts
            .iter()
            .max_by(|a, b| a.wind_speed_ms.partial_cmp(&b.wind_speed_ms).unwrap_or(std::cmp::Ordering::Equal))
            .map(|p| p.wind_dir_deg)
            .unwrap_or(0.0);
        let humidity_avg = pts.iter().map(|p| p.humidity_pct).sum::<f64>() / pts.len() as f64;
        let uv_max = pts.iter().map(|p| p.uv_index).fold(0.0_f64, f64::max);
        let consensus_avg = pts.iter().map(|p| p.consensus_score).sum::<f64>() / pts.len() as f64;

        let mut counts: HashMap<WeatherCategory, (usize, u8)> = HashMap::new();
        for p in &pts {
            let e = counts.entry(p.condition.category).or_insert((0, 1));
            e.0 += if p.condition.category.hazard_level() >= 2 { 3 } else { 1 };
            e.1 = e.1.max(p.condition.intensity);
        }
        let (dom_cat, (_, dom_int)) = counts
            .into_iter()
            .max_by_key(|(cat, (score, _))| (*score, cat.hazard_level()))
            .unwrap_or((WeatherCategory::Clear, (1, 1)));
        let condition = CanonicalCondition::new(dom_cat, dom_int, true);

        let mid_ts = pts[pts.len() / 2].timestamp;
        let (sunrise_utc, sunset_utc) = sunrise_sunset_utc(city.lat, city.lon, mid_ts);

        summaries.push(FusedDailySummary {
            date,
            timestamp_utc: pts[0].timestamp,
            temp_max: round1(temp_max),
            temp_min: round1(temp_min),
            temp_spread_max: round1(temp_spread_max),
            precip_sum_mm: round1(precip_sum_mm),
            precip_prob_max: round1(precip_prob_max),
            wind_speed_max: round1(wind_speed_max),
            wind_dir_deg: round1(wind_dir_deg).rem_euclid(360.0),
            humidity_avg: round1(humidity_avg),
            uv_max: round1(uv_max),
            consensus_avg: round1(consensus_avg),
            condition,
            sunrise_utc,
            sunset_utc,
        });
    }
    summaries
}

fn detect_divergence_alerts(city: &City, hourly: &[FusedHourlyPoint]) -> Vec<DivergenceAlert> {
    let tz: Tz = city.timezone.parse().unwrap_or(chrono_tz::UTC);
    let mut alerts = Vec::new();
    let window = hourly.iter().take(72);

    if let Some(peak_t) = window
        .clone()
        .filter(|p| p.active_sources >= 2 && (p.temp_max - p.temp_min) >= 3.2)
        .max_by(|a, b| {
            (a.temp_max - a.temp_min)
                .partial_cmp(&(b.temp_max - b.temp_min))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    {
        let spread = peak_t.temp_max - peak_t.temp_min;
        let min_c = peak_t
            .contributions
            .iter()
            .filter_map(|c| c.bias_adjusted_temp_c.map(|v| (c.provider_name.clone(), v)))
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let max_c = peak_t
            .contributions
            .iter()
            .filter_map(|c| c.bias_adjusted_temp_c.map(|v| (c.provider_name.clone(), v)))
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

        if let (Some((min_name, min_v)), Some((max_name, max_v))) = (min_c, max_c) {
            let local_str = Utc
                .timestamp_opt(peak_t.timestamp, 0)
                .single()
                .unwrap_or_else(Utc::now)
                .with_timezone(&tz)
                .format("%m-%d %H:00")
                .to_string();
            let sev = if spread >= 5.5 { "high" } else { "moderate" };
            alerts.push(DivergenceAlert {
                timestamp: peak_t.timestamp,
                metric: "temperature".to_string(),
                severity: sev.to_string(),
                spread_value: round1(spread),
                min_provider: min_name.clone(),
                min_value: round1(min_v),
                max_provider: max_name.clone(),
                max_value: round1(max_v),
                summary_zh: format!(
                    "{} 气温预报分歧达 {:.1}°C（{} 预测 {:.1}°C，{} 预测 {:.1}°C），融合建议 {:.1}°C",
                    local_str, spread, min_name, min_v, max_name, max_v, peak_t.temp_c
                ),
                summary_en: format!(
                    "At {}, models diverge by {:.1}°C ({} predicts {:.1}°C vs {} {:.1}°C); fused estimate is {:.1}°C",
                    local_str, spread, min_name, min_v, max_name, max_v, peak_t.temp_c
                ),
            });
        }
    }

    if let Some(peak_p) = window
        .filter(|p| p.active_sources >= 2 && (p.precip_p90 - p.precip_p10) >= 1.5)
        .max_by(|a, b| {
            (a.precip_p90 - a.precip_p10)
                .partial_cmp(&(b.precip_p90 - b.precip_p10))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    {
        let spread = peak_p.precip_p90 - peak_p.precip_p10;
        let min_c = peak_p
            .contributions
            .iter()
            .filter_map(|c| c.precip_mm.map(|v| (c.provider_name.clone(), v)))
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let max_c = peak_p
            .contributions
            .iter()
            .filter_map(|c| c.precip_mm.map(|v| (c.provider_name.clone(), v)))
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        if let (Some((min_name, min_v)), Some((max_name, max_v))) = (min_c, max_c) {
            let local_str = Utc
                .timestamp_opt(peak_p.timestamp, 0)
                .single()
                .unwrap_or_else(Utc::now)
                .with_timezone(&tz)
                .format("%m-%d %H:00")
                .to_string();
            alerts.push(DivergenceAlert {
                timestamp: peak_p.timestamp,
                metric: "precipitation".to_string(),
                severity: if spread >= 4.0 { "high" } else { "moderate" }.to_string(),
                spread_value: round1(spread),
                min_provider: min_name.clone(),
                min_value: round1(min_v),
                max_provider: max_name.clone(),
                max_value: round1(max_v),
                summary_zh: format!(
                    "{} 降水强度存在较大分歧（{} 预测 {:.1}mm/h，{} 预测 {:.1}mm/h），建议备好雨具",
                    local_str, min_name, min_v, max_name, max_v
                ),
                summary_en: format!(
                    "At {}, precipitation diverges sharply ({} {:.1}mm/h vs {} {:.1}mm/h); consider rain gear",
                    local_str, min_name, min_v, max_name, max_v
                ),
            });
        }
    }

    alerts
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
