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
