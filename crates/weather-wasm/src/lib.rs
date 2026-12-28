use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn wasm_wbgt_c(temp_c: f64, rh_pct: f64, wind_ms: f64, uv_index: f64) -> f64 {
    weather_math::wbgt_c(temp_c, rh_pct, wind_ms, uv_index)
}

#[wasm_bindgen]
pub fn wasm_wet_bulb_c(temp_c: f64, rh_pct: f64) -> f64 {
    weather_math::wet_bulb_c(temp_c, rh_pct)
}

#[wasm_bindgen]
pub fn wasm_dew_point_c(temp_c: f64, rh_pct: f64) -> f64 {
    weather_math::dew_point_c(temp_c, rh_pct)
}

#[wasm_bindgen]
pub fn wasm_feels_like_c(temp_c: f64, rh_pct: f64, wind_ms: f64) -> f64 {
    weather_math::feels_like_c(temp_c, rh_pct, wind_ms)
}

#[wasm_bindgen]
pub fn wasm_median(vals: &[f64]) -> f64 {
    weather_math::median(vals)
}

#[wasm_bindgen]
pub fn wasm_quantile(vals: &[f64], p: f64) -> f64 {
    weather_math::quantile(vals, p)
}

#[wasm_bindgen]
pub fn wasm_weighted_huber(vals: &[f64], weights: &[f64], delta: f64) -> f64 {
    weather_math::weighted_huber(vals, weights, delta).0
}

#[wasm_bindgen]
pub fn wasm_mad_z_scores(vals: &[f64], mad_floor: f64) -> Vec<f64> {
    weather_math::mad_z_scores(vals, mad_floor)
}

#[wasm_bindgen]
pub fn wasm_empirical_crps(members: &[f64], y: f64) -> f64 {
    weather_math::empirical_crps(members, y)
}

#[wasm_bindgen]
pub fn wasm_lead_time_factor(provider_id: &str, lead_hours: f64) -> f64 {
    weather_math::lead_time_weight_factor(provider_id, lead_hours)
}

#[wasm_bindgen]
pub fn wasm_cqr_interval_p10(
    center: f64,
    raw_p10: f64,
    raw_p90: f64,
    conformal_scale: f64,
    cqr_pad_c: f64,
) -> f64 {
    weather_math::cqr_interval(center, raw_p10, raw_p90, conformal_scale, cqr_pad_c).0
}

#[wasm_bindgen]
pub fn wasm_cqr_interval_p90(
    center: f64,
    raw_p10: f64,
    raw_p90: f64,
    conformal_scale: f64,
    cqr_pad_c: f64,
) -> f64 {
    weather_math::cqr_interval(center, raw_p10, raw_p90, conformal_scale, cqr_pad_c).1
}

#[wasm_bindgen]
pub fn wasm_isotonic_calibrate(probs: &[f64], labels: &[f64]) -> Vec<f64> {
    weather_math::isotonic_calibrate_probs(probs, labels)
}

#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn wasm_nowcast_nudge_delta(
    obs_temp_c: f64,
    fused_t0_c: f64,
    obs_age_min: f64,
    station_dist_km: f64,
    station_elev_m: f64,
    city_elev_m: f64,
    lead_hours: f64,
    tau_hours: f64,
) -> f64 {
    let elev_opt = if station_elev_m.is_finite() {
        Some(station_elev_m)
    } else {
        None
    };
    let Some((_, applied_t0, _)) = weather_math::nowcast_nudge_params(
        obs_temp_c,
        fused_t0_c,
        obs_age_min,
        station_dist_km,
        elev_opt,
        city_elev_m,
    ) else {
        return 0.0;
    };
    weather_math::nowcast_nudge_at_lead(applied_t0, lead_hours, tau_hours)
}

#[wasm_bindgen]
pub fn wasm_lcl_cloud_base_m(temp_c: f64, dew_point_c: f64) -> f64 {
    weather_math::lcl_cloud_base_m(temp_c, dew_point_c)
}

#[wasm_bindgen]
pub fn wasm_stargazing_score(
    low_cloud_pct: f64,
    mid_cloud_pct: f64,
    high_cloud_pct: f64,
    humidity_pct: f64,
    wind_ms: f64,
    precip_prob_pct: f64,
) -> f64 {
    weather_math::stargazing_score(
        low_cloud_pct,
        mid_cloud_pct,
        high_cloud_pct,
        humidity_pct,
        wind_ms,
        precip_prob_pct,
    )
}

#[wasm_bindgen]
pub fn wasm_moon_illumination_pct(unix_ts: f64) -> f64 {
    weather_math::moon_illumination_pct(unix_ts as i64)
}

#[wasm_bindgen]
pub fn wasm_aurora_visibility_pct(lat_deg: f64, kp_index: f64) -> Vec<f64> {
    let (prob, min_lat) = weather_math::aurora_visibility_pct(lat_deg, kp_index);
    vec![prob, min_lat]
}

#[wasm_bindgen]
pub fn wasm_minutely15_peak_mm_h(precip_mm: &[f64]) -> f64 {
    precip_mm
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .fold(0.0_f64, f64::max)
        * 4.0
}
