//! Pure, dependency-free meteorological physics and robust fusion mathematics.
//!
//! Shared identically across native Rust (`weather-core`, CLI, MCP, desktop, iOS/Android)
//! and browser WebAssembly (`weather-wasm`).

/// Lifting Condensation Level (LCL) convective cloud base height AGL in meters (Espy approximation).
pub fn lcl_cloud_base_m(temp_c: f64, dew_point_c: f64) -> f64 {
    if !temp_c.is_finite() || !dew_point_c.is_finite() {
        return 0.0;
    }
    (125.0 * (temp_c - dew_point_c).max(0.0)).round()
}

/// Estimated 0°C freezing level altitude MSL in meters via standard lapse rate.
pub fn freezing_level_msl_m(surface_temp_c: f64, surface_elev_m: f64) -> f64 {
    if !surface_temp_c.is_finite() || !surface_elev_m.is_finite() {
        return 0.0;
    }
    if surface_temp_c <= 0.0 {
        return surface_elev_m.max(0.0).round();
    }
    (surface_elev_m + surface_temp_c / STANDARD_LAPSE_RATE_C_PER_M).round()
}

/// FAA/ICAO aviation flight category from surface visibility (m) and ceiling height AGL (m).
pub fn flight_category(visibility_m: Option<f64>, ceiling_m: Option<f64>) -> &'static str {
    let vis_sm = visibility_m.map(|v| v / 1609.344).unwrap_or(10.0);
    let ceil_ft = ceiling_m.map(|c| c * 3.28084).unwrap_or(10_000.0);
    if ceil_ft < 500.0 || vis_sm < 1.0 {
        "LIFR"
    } else if ceil_ft < 1000.0 || vis_sm < 3.0 {
        "IFR"
    } else if ceil_ft <= 3000.0 || vis_sm <= 5.0 {
        "MVFR"
    } else {
        "VFR"
    }
}

/// Composite astronomical stargazing suitability score (0–100) from layered clouds, RH, wind & precip probability.
pub fn stargazing_score(
    low_cloud_pct: f64,
    mid_cloud_pct: f64,
    high_cloud_pct: f64,
    humidity_pct: f64,
    wind_ms: f64,
    precip_prob_pct: f64,
) -> f64 {
    let cloud_penalty =
        0.55 * low_cloud_pct.clamp(0.0, 100.0)
        + 0.30 * mid_cloud_pct.clamp(0.0, 100.0)
        + 0.15 * high_cloud_pct.clamp(0.0, 100.0);
    let rh_penalty = ((humidity_pct.clamp(0.0, 100.0) - 65.0).max(0.0) * 0.45).min(18.0);
    let wind_penalty = ((wind_ms.max(0.0) - 4.0).max(0.0) * 2.2).min(18.0);
    let rain_penalty = (precip_prob_pct.clamp(0.0, 100.0) * 0.35).min(30.0);
    (100.0 - cloud_penalty * 0.85 - rh_penalty - wind_penalty - rain_penalty).clamp(0.0, 100.0)
}

/// Approximate lunar disk illumination percentage (0–100%) using synodic month (29.530588 days).
pub fn moon_illumination_pct(unix_ts: i64) -> f64 {
    const SYNODIC_DAYS: f64 = 29.530_588_67;
    // Reference new moon: 2000-01-06 18:14 UTC (947182440)
    const REF_NEW_MOON: f64 = 947_182_440.0;
    let days_since = (unix_ts as f64 - REF_NEW_MOON) / 86_400.0;
    let phase = (days_since.rem_euclid(SYNODIC_DAYS)) / SYNODIC_DAYS;
    ((1.0 - (2.0 * std::f64::consts::PI * phase).cos()) * 50.0).clamp(0.0, 100.0)
}

/// Standard environmental temperature lapse rate: -6.5 °C per 1000m elevation gain.
pub const STANDARD_LAPSE_RATE_C_PER_M: f64 = 0.0065;

/// Default e-folding decay time constant (hours) for METAR 0–6h nowcast bias assimilation.
pub const NOWCAST_DECAY_TAU_HOURS: f64 = 3.5;

/// Great-circle Haversine distance between two WGS-84 coordinates in kilometers.
pub fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6371.0;
    let d_lat = (lat2 - lat1).to_radians();
    let d_lon = (lon2 - lon1).to_radians();
    let a = (d_lat * 0.5).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lon * 0.5).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * a.sqrt().atan2((1.0 - a).max(0.0).sqrt())
}

/// Compute METAR nowcast assimilation parameters at lead hour `t = 0`:
/// Returns `Some((raw_delta_c, applied_t0_delta_c, confidence))`, or `None` if the station is
/// too far (> 45 km), too stale (> 95 min / < -15 min), or has non-finite inputs.
pub fn nowcast_nudge_params(
    obs_temp_c: f64,
    fused_t0_c: f64,
    obs_age_min: f64,
    station_dist_km: f64,
    station_elev_m: Option<f64>,
    city_elev_m: f64,
) -> Option<(f64, f64, f64)> {
    if !obs_temp_c.is_finite()
        || !fused_t0_c.is_finite()
        || !obs_age_min.is_finite()
        || !station_dist_km.is_finite()
        || !city_elev_m.is_finite()
    {
        return None;
    }
    if let Some(se) = station_elev_m {
        if !se.is_finite() {
            return None;
        }
    }
    if station_dist_km > 45.0 || !(-15.0..=95.0).contains(&obs_age_min) {
        return None;
    }
    let obs_adj = lapse_rate_adjust(obs_temp_c, station_elev_m, city_elev_m).0;
    let raw_delta = obs_adj - fused_t0_c;
    let clamped_delta = raw_delta.clamp(-6.0, 6.0);
    let dist_conf = (1.0 - station_dist_km.max(0.0) / 50.0).clamp(0.15, 1.0);
    let age_conf = (1.0 - obs_age_min.max(0.0) / 110.0).clamp(0.25, 1.0);
    let confidence = (dist_conf * age_conf).clamp(0.15, 0.92);
    Some((raw_delta, clamped_delta * confidence, confidence))
}

/// Exponentially decayed METAR bias nudge at forecast `lead_hours` (`h = 0..8`), tapering cleanly to 0 at `h >= 8`.
pub fn nowcast_nudge_at_lead(applied_t0_delta: f64, lead_hours: f64, tau_hours: f64) -> f64 {
    if !applied_t0_delta.is_finite()
        || !lead_hours.is_finite()
        || !tau_hours.is_finite()
        || !(0.0..8.0).contains(&lead_hours)
        || tau_hours <= 0.0
    {
        return 0.0;
    }
    let taper = ((8.0 - lead_hours) / 2.0).clamp(0.0, 1.0);
    applied_t0_delta * (-lead_hours / tau_hours).exp() * taper
}

/// Adjust temperature from a model grid elevation to the target coordinate's true elevation.
/// Only applies when |target_elev - grid_elev| > 100m to avoid noise on flat terrain.
pub fn lapse_rate_adjust(temp_c: f64, grid_elev_m: Option<f64>, target_elev_m: f64) -> (f64, bool) {
    if let Some(grid_elev) = grid_elev_m {
        let delta_m = target_elev_m - grid_elev;
        if delta_m.abs() > 100.0 && delta_m.abs() < 4000.0 {
            return (temp_c - STANDARD_LAPSE_RATE_C_PER_M * delta_m, true);
        }
    }
    (temp_c, false)
}

/// Dew point in °C via Magnus-Tetens approximation, physically bounded <= temp_c.
pub fn dew_point_c(temp_c: f64, rh_pct: f64) -> f64 {
    let rh = rh_pct.clamp(1.0, 100.0);
    let a = 17.625;
    let b = 243.04;
    let gamma = (rh / 100.0).ln() + (a * temp_c) / (b + temp_c);
    let td = (b * gamma) / (a - gamma);
    td.min(temp_c)
}

/// Saturation vapor pressure in kPa (Tetens formula) & Vapor Pressure Deficit (kPa).
pub fn vpd_kpa(temp_c: f64, rh_pct: f64) -> f64 {
    let rh = rh_pct.clamp(0.0, 100.0);
    let es = 0.61078 * ((17.27 * temp_c) / (temp_c + 237.3)).exp();
    (es * (1.0 - rh / 100.0)).max(0.0)
}

/// Stull (2011) empirical Wet-Bulb Temperature in °C (accurate within ~0.3°C for -20..50°C).
pub fn wet_bulb_c(temp_c: f64, rh_pct: f64) -> f64 {
    let rh = rh_pct.clamp(1.0, 100.0);
    let tw = temp_c * (0.151977 * (rh + 8.313659_f64).sqrt()).atan()
        + (temp_c + rh).atan()
        - (rh - 1.676331).atan()
        + 0.00391838 * rh.powf(1.5) * (0.023101 * rh).atan()
        - 4.686035;
    tw.min(temp_c)
}

/// Outdoor Wet-Bulb Globe Temperature (WBGT) heat-stress estimate in °C.
/// Approximates globe temperature `Tg` from UV radiation load attenuated by wind speed.
pub fn wbgt_c(temp_c: f64, rh_pct: f64, wind_ms: f64, uv_index: f64) -> f64 {
    let tw = wet_bulb_c(temp_c, rh_pct);
    let tg = temp_c + (uv_index.clamp(0.0, 12.0) * 0.75) / (1.0 + 0.15 * wind_ms.max(0.0));
    (0.7 * tw + 0.2 * tg + 0.1 * temp_c).clamp(-50.0, 55.0)
}

/// Apparent / Feels-Like temperature (°C):
/// - Wind Chill for T <= 10°C and wind > 1.34 m/s (4.8 km/h)
/// - NOAA Rothfusz Heat Index for T >= 27°C and RH >= 40%
/// - Steadman apparent temperature otherwise
pub fn feels_like_c(temp_c: f64, rh_pct: f64, wind_speed_ms: f64) -> f64 {
    let rh = rh_pct.clamp(0.0, 100.0);
    let v_kmh = wind_speed_ms.max(0.0) * 3.6;

    if temp_c <= 10.0 && v_kmh > 4.8 {
        let v_pow = v_kmh.powf(0.16);
        return 13.12 + 0.6215 * temp_c - 11.37 * v_pow + 0.3965 * temp_c * v_pow;
    }

    if temp_c >= 27.0 && rh >= 40.0 {
        let tf = temp_c * 9.0 / 5.0 + 32.0;
        let hi_f = -42.379
            + 2.04901523 * tf
            + 10.14333127 * rh
            - 0.22475541 * tf * rh
            - 0.00683783 * tf * tf
            - 0.05481717 * rh * rh
            + 0.00122874 * tf * tf * rh
            + 0.00085282 * tf * rh * rh
            - 0.00000199 * tf * tf * rh * rh;
        return (hi_f - 32.0) * 5.0 / 9.0;
    }

    let e_hpa = (rh / 100.0) * 6.105 * ((17.27 * temp_c) / (237.7 + temp_c)).exp();
    temp_c + 0.33 * e_hpa - 0.70 * wind_speed_ms.max(0.0) - 4.00
}

/// Fritsch-Carlson Monotone Piecewise Cubic Hermite Interpolation (PCHIP).
/// Preserves monotonicity without spline overshoot when aligning 3h/6h feeds to an hourly grid.
pub fn pchip_interpolate(xs: &[f64], ys: &[f64], target_xs: &[f64]) -> Vec<f64> {
    let n = xs.len().min(ys.len());
    if n == 0 {
        return vec![];
    }
    if n == 1 {
        return vec![ys[0]; target_xs.len()];
    }
    if n == 2 {
        let slope = if (xs[1] - xs[0]).abs() > 1e-12 {
            (ys[1] - ys[0]) / (xs[1] - xs[0])
        } else {
            0.0
        };
        return target_xs
            .iter()
            .map(|&tx| {
                if tx <= xs[0] {
                    ys[0]
                } else if tx >= xs[1] {
                    ys[1]
                } else {
                    ys[0] + slope * (tx - xs[0])
                }
            })
            .collect();
    }

    let mut h = vec![0.0; n - 1];
    let mut delta = vec![0.0; n - 1];
    for i in 0..(n - 1) {
        h[i] = (xs[i + 1] - xs[i]).max(1e-9);
        delta[i] = (ys[i + 1] - ys[i]) / h[i];
    }

    let mut d = vec![0.0; n];
    for i in 1..(n - 1) {
        if delta[i - 1] * delta[i] > 0.0 {
            let w1 = 2.0 * h[i] + h[i - 1];
            let w2 = h[i] + 2.0 * h[i - 1];
            d[i] = (w1 + w2) / (w1 / delta[i - 1] + w2 / delta[i]);
        } else {
            d[i] = 0.0;
        }
    }

    d[0] = endpoint_slope(h[0], h[1], delta[0], delta[1]);
    d[n - 1] = endpoint_slope(h[n - 2], h[n - 3], delta[n - 2], delta[n - 3]);

    target_xs
        .iter()
        .map(|&tx| {
            if tx <= xs[0] {
                return ys[0];
            }
            if tx >= xs[n - 1] {
                return ys[n - 1];
            }
            let idx = match xs
                .binary_search_by(|v| v.partial_cmp(&tx).unwrap_or(std::cmp::Ordering::Equal))
            {
                Ok(exact) => return ys[exact],
                Err(ins) => ins.saturating_sub(1).min(n - 2),
            };
            let hi = h[idx];
            let t = (tx - xs[idx]) / hi;
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            h00 * ys[idx] + h10 * hi * d[idx] + h01 * ys[idx + 1] + h11 * hi * d[idx + 1]
        })
        .collect()
}

fn endpoint_slope(h0: f64, h1: f64, del0: f64, del1: f64) -> f64 {
    let mut d = ((2.0 * h0 + h1) * del0 - h0 * del1) / (h0 + h1);
    if d.signum() != del0.signum() {
        d = 0.0;
    } else if (del0.signum() != del1.signum()) && (d.abs() > 3.0 * del0.abs()) {
        d = 3.0 * del0;
    }
    d
}

pub fn median(vals: &[f64]) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

pub fn quantile(vals: &[f64], p: f64) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if s.len() == 1 {
        return s[0];
    }
    let idx = p.clamp(0.0, 1.0) * (s.len() - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = idx.ceil() as usize;
    let frac = idx - lo as f64;
    s[lo] * (1.0 - frac) + s[hi] * frac
}

pub fn mad_z_scores(vals: &[f64], mad_floor: f64) -> Vec<f64> {
    if vals.len() < 3 {
        return vec![0.0; vals.len()];
    }
    let med = median(vals);
    let abs_devs: Vec<f64> = vals.iter().map(|v| (v - med).abs()).collect();
    let mad = median(&abs_devs).max(mad_floor);
    vals.iter().map(|v| 0.6745 * (v - med) / mad).collect()
}

pub fn weighted_huber(vals: &[f64], weights: &[f64], delta: f64) -> (f64, Vec<f64>) {
    let n = vals.len().min(weights.len());
    if n == 0 {
        return (0.0, vec![]);
    }
    if n == 1 {
        return (vals[0], vec![1.0]);
    }
    let mut mu = median(&vals[..n]);
    let mut eff_w = vec![1.0; n];

    for _ in 0..12 {
        let mut num = 0.0;
        let mut den = 0.0;
        for i in 0..n {
            let r = (vals[i] - mu).abs();
            let psi_ratio = if r <= delta || r < 1e-9 { 1.0 } else { delta / r };
            let wi = weights[i].max(1e-4) * psi_ratio;
            eff_w[i] = wi;
            num += wi * vals[i];
            den += wi;
        }
        if den <= 1e-12 {
            break;
        }
        let next_mu = num / den;
        if (next_mu - mu).abs() < 1e-6 {
            mu = next_mu;
            break;
        }
        mu = next_mu;
    }

    let sum_w: f64 = eff_w.iter().sum::<f64>().max(1e-9);
    for w in &mut eff_w {
        *w /= sum_w;
    }
    (mu, eff_w)
}

/// Empirical Continuous Ranked Probability Score (CRPS) for an ensemble `members` against observation `y`.
pub fn empirical_crps(members: &[f64], y: f64) -> f64 {
    let m = members.len();
    if m == 0 {
        return 0.0;
    }
    let term1 = members.iter().map(|&x| (x - y).abs()).sum::<f64>() / (m as f64);
    if m == 1 {
        return term1;
    }
    let mut pair_sum = 0.0;
    for i in 0..m {
        for j in 0..m {
            pair_sum += (members[i] - members[j]).abs();
        }
    }
    let term2 = pair_sum / (2.0 * (m as f64) * (m as f64));
    (term1 - term2).max(0.0)
}

/// Circularly consistent wind vector fusion in (u, v) space using Huber M-estimation.
pub fn fuse_wind_vectors(samples: &[(f64, f64, f64)]) -> (f64, f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0, 1.0);
    }
    let mut us = Vec::with_capacity(samples.len());
    let mut vs = Vec::with_capacity(samples.len());
    let mut ws = Vec::with_capacity(samples.len());
    let mut unit_sin = 0.0;
    let mut unit_cos = 0.0;
    let mut sum_w = 0.0;

    for &(spd, dir, w) in samples {
        let rad = dir.to_radians();
        let u = -spd * rad.sin();
        let v = -spd * rad.cos();
        us.push(u);
        vs.push(v);
        ws.push(w);
        unit_sin += w * rad.sin();
        unit_cos += w * rad.cos();
        sum_w += w;
    }

    let (u_fused, _) = weighted_huber(&us, &ws, 2.5);
    let (v_fused, _) = weighted_huber(&vs, &ws, 2.5);
    let speed = (u_fused * u_fused + v_fused * v_fused).sqrt();
    let dir_deg = if speed < 0.05 {
        samples[0].1.rem_euclid(360.0)
    } else {
        (-u_fused).atan2(-v_fused).to_degrees().rem_euclid(360.0)
    };
    let r_consensus = if sum_w > 1e-9 {
        ((unit_sin * unit_sin + unit_cos * unit_cos).sqrt() / sum_w).clamp(0.0, 1.0)
    } else {
        1.0
    };
    (speed, dir_deg, r_consensus)
}

/// Fit a 1st-order 24-hour Fourier harmonic diurnal bias model via ridge-regularized normal equations:
/// b(h) = b0 + b1 * cos(2*pi*h/24) + b2 * sin(2*pi*h/24)
pub fn fit_diurnal_harmonic(samples: &[(f64, f64)]) -> (f64, f64, f64) {
    if samples.len() < 12 {
        let mean = if samples.is_empty() {
            0.0
        } else {
            samples.iter().map(|(_, r)| *r).sum::<f64>() / samples.len() as f64
        };
        return (mean.clamp(-3.5, 3.5), 0.0, 0.0);
    }
    let mut a = [[0.0_f64; 3]; 3];
    let mut b = [0.0_f64; 3];
    for &(h, y) in samples {
        let th = 2.0 * std::f64::consts::PI * h / 24.0;
        let x = [1.0, th.cos(), th.sin()];
        for i in 0..3 {
            b[i] += x[i] * y;
            for j in 0..3 {
                a[i][j] += x[i] * x[j];
            }
        }
    }
    a[0][0] += 1.0;
    a[1][1] += 4.0;
    a[2][2] += 4.0;

    if let Some(beta) = solve_3x3(a, b) {
        (
            beta[0].clamp(-3.5, 3.5),
            beta[1].clamp(-2.5, 2.5),
            beta[2].clamp(-2.5, 2.5),
        )
    } else {
        let mean = samples.iter().map(|(_, r)| *r).sum::<f64>() / samples.len() as f64;
        (mean.clamp(-3.5, 3.5), 0.0, 0.0)
    }
}

fn solve_3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut pivot = col;
        for row in (col + 1)..3 {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        if a[pivot][col].abs() < 1e-10 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let diag = a[col][col];
        for row in (col + 1)..3 {
            let f = a[row][col] / diag;
            for k in col..3 {
                a[row][k] -= f * a[col][k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0_f64; 3];
    for i in (0..3).rev() {
        let mut sum = b[i];
        for j in (i + 1)..3 {
            sum -= a[i][j] * x[j];
        }
        x[i] = sum / a[i][i];
    }
    Some(x)
}

pub fn eval_harmonic(coeffs: (f64, f64, f64), local_hour: f64) -> f64 {
    let th = 2.0 * std::f64::consts::PI * local_hour / 24.0;
    (coeffs.0 + coeffs.1 * th.cos() + coeffs.2 * th.sin()).clamp(-3.5, 3.5)
}

/// Lead-time aware model weight tilt calibrated from our 12-city ERA5 decay benchmark:
/// - Day 0–1 (<=24h): favor high-resolution physical NWP (ICON, ECMWF IFS, MET Norway).
/// - Day 2–5 (>24h): smoothly ramp weight toward AI graph model (ECMWF AIFS) & IFS,
///   while tapering shorter-horizon deterministic physics feeds.
pub fn lead_time_weight_factor(provider_id: &str, lead_hours: f64) -> f64 {
    if lead_hours <= 24.0 {
        return match provider_id {
            "open_meteo_hrrr" | "open_meteo_arome" => 1.18,
            "open_meteo_ukmo" => 1.12,
            "open_meteo_icon" => 1.08,
            "open_meteo_ecmwf" | "met_norway" => 1.06,
            "open_meteo_aifs" => 0.98,
            _ => 1.0,
        };
    }
    let t = ((lead_hours - 24.0) / 96.0).clamp(0.0, 1.0);
    match provider_id {
        "open_meteo_aifs" => 0.98 + 0.34 * t,
        "open_meteo_ecmwf" => 1.06 + 0.06 * t,
        "open_meteo_hrrr" | "open_meteo_arome" => 1.18 - 0.38 * t,
        "open_meteo_ukmo" => 1.12 - 0.16 * t,
        "open_meteo_icon" => 1.08 - 0.24 * t,
        "open_meteo_gfs" => 1.00 - 0.12 * t,
        "open_meteo_jma" | "open_meteo_gem" => 1.00 - 0.20 * t,
        _ => 1.0,
    }
}

/// Hybrid Conformalized Quantile Regression (CQR) interval combining multiplicative
/// scale (`conformal_scale`) and additive floor padding (`cqr_pad_c`).
pub fn cqr_interval(
    center: f64,
    raw_p10: f64,
    raw_p90: f64,
    conformal_scale: f64,
    cqr_pad_c: f64,
) -> (f64, f64) {
    let scale = conformal_scale.clamp(0.75, 2.5);
    let pad = cqr_pad_c.max(0.0);
    let half_lo = (center - raw_p10).max(0.25) * scale + pad;
    let half_hi = (raw_p90 - center).max(0.25) * scale + pad;
    (center - half_lo, center + half_hi)
}

/// Pool Adjacent Violators (PAV) monotone isotonic probability calibration.
/// Given pairs `(probs[i], labels[i])` with `labels[i] in {0, 1}`, returns calibrated
/// probabilities in `[0, 1]` ordered identically to the input slice.
pub fn isotonic_calibrate_probs(probs: &[f64], labels: &[f64]) -> Vec<f64> {
    let n = probs.len().min(labels.len());
    if n == 0 {
        return vec![];
    }
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| {
        probs[a]
            .partial_cmp(&probs[b])
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Stack of (sum_y, count) blocks
    let mut blocks: Vec<(f64, usize)> = Vec::with_capacity(n);
    for &i in &idx {
        let y = labels[i].clamp(0.0, 1.0);
        blocks.push((y, 1));
        while blocks.len() >= 2 {
            let len = blocks.len();
            let prev = blocks[len - 2];
            let curr = blocks[len - 1];
            if prev.0 / prev.1 as f64 > curr.0 / curr.1 as f64 {
                blocks[len - 2] = (prev.0 + curr.0, prev.1 + curr.1);
                blocks.pop();
            } else {
                break;
            }
        }
    }

    let mut out = vec![0.0_f64; n];
    let mut pos = 0usize;
    for (sum_y, count) in blocks {
        let val = (sum_y / count as f64).clamp(0.0, 1.0);
        for _ in 0..count {
            out[idx[pos]] = val;
            pos += 1;
        }
    }
    out
}

/// Summarize up to 16 upcoming 15-minute precipitation slots (4h horizon).
/// Returns `(status, starts_in_min, ends_in_min, peak_mm_h, is_snow)`.
pub fn summarize_minutely15_nowcast(
    now_utc: i64,
    timestamps: &[i64],
    precip_mm: &[f64],
    snowfall_cm: &[f64],
) -> (&'static str, Option<i32>, Option<i32>, f64, bool) {
    let n = timestamps.len().min(precip_mm.len());
    let mut slots: Vec<(i64, f64, f64)> = Vec::with_capacity(16);
    for i in 0..n {
        let ts = timestamps[i];
        if ts < now_utc - 900 {
            continue;
        }
        let p = precip_mm[i];
        let s = snowfall_cm.get(i).copied().unwrap_or(0.0);
        slots.push((
            ts,
            if p.is_finite() { p.max(0.0) } else { 0.0 },
            if s.is_finite() { s.max(0.0) } else { 0.0 },
        ));
        if slots.len() >= 16 {
            break;
        }
    }
    if slots.is_empty() {
        return ("dry", None, None, 0.0, false);
    }

    let is_wet = |p: f64, s: f64| p >= 0.05 || s >= 0.02;
    let peak_mm_h = slots
        .iter()
        .map(|(_, p, s)| p.max(s * 10.0) * 4.0)
        .fold(0.0_f64, f64::max);
    let is_snow = slots.iter().any(|(_, _, s)| *s >= 0.02);

    if !slots.iter().any(|(_, p, s)| is_wet(*p, *s)) {
        return ("dry", None, None, 0.0, false);
    }

    if is_wet(slots[0].1, slots[0].2) {
        if let Some((end_ts, _, _)) = slots.iter().skip(1).find(|(_, p, s)| !is_wet(*p, *s)) {
            let ends_min = ((*end_ts - now_utc).max(15 * 60) as f64 / 60.0).round() as i32;
            ("ending", None, Some(ends_min), (peak_mm_h * 10.0).round() / 10.0, is_snow)
        } else {
            ("ongoing", None, None, (peak_mm_h * 10.0).round() / 10.0, is_snow)
        }
    } else {
        let start_idx = slots
            .iter()
            .position(|(_, p, s)| is_wet(*p, *s))
            .unwrap_or(0);
        let starts_min =
            ((slots[start_idx].0 - now_utc).max(60) as f64 / 60.0).round() as i32;
        let ends_min = slots
            .iter()
            .skip(start_idx + 1)
            .find(|(_, p, s)| !is_wet(*p, *s))
            .map(|(end_ts, _, _)| {
                ((*end_ts - now_utc).max((starts_min as i64 + 15) * 60) as f64 / 60.0).round()
                    as i32
            });
        (
            "starting",
            Some(starts_min),
            ends_min,
            (peak_mm_h * 10.0).round() / 10.0,
            is_snow,
        )
    }
}

/// Estimate aurora visibility probability (%) and minimum visible geomagnetic latitude (°)
/// from station latitude and planetary Kp index (0–9).
pub fn aurora_visibility_pct(lat_deg: f64, kp_index: f64) -> (f64, f64) {
    let kp = if kp_index.is_finite() {
        kp_index.clamp(0.0, 9.0)
    } else {
        0.0
    };
    let min_lat = (66.5 - 2.3 * kp).clamp(42.0, 67.0);
    let delta = lat_deg.abs() - min_lat;
    let raw_prob = 100.0 / (1.0 + (-0.45 * (delta + 1.5)).exp());
    let kp_scale = if kp < 1.0 { (kp / 1.0).max(0.15) } else { 1.0 };
    let prob = (raw_prob * kp_scale).clamp(0.0, 99.0);
    ((prob * 10.0).round() / 10.0, (min_lat * 10.0).round() / 10.0)
}

/// Saturation vapor pressure (hPa) over liquid water via Bolton (1980) Magnus formula.
pub fn sat_vapor_pressure_hpa(temp_c: f64) -> f64 {
    if !temp_c.is_finite() {
        return 0.0;
    }
    6.112 * ((17.67 * temp_c) / (temp_c + 243.5)).exp()
}

/// Saturation mixing ratio (g/kg) at temperature (°C) and pressure (hPa).
pub fn sat_mixing_ratio_g_kg(temp_c: f64, pressure_hpa: f64) -> f64 {
    if !temp_c.is_finite() || !pressure_hpa.is_finite() || pressure_hpa <= 50.0 {
        return 0.0;
    }
    let es = sat_vapor_pressure_hpa(temp_c);
    let denom = (pressure_hpa - es).max(1.0);
    (621.97 * es / denom).clamp(0.0, 120.0)
}

/// Relative humidity (%) from air temperature (°C) and dew point (°C) using Magnus formula,
/// clamped to `5.0..=100.0`.
pub fn rh_from_temp_dewpoint(temp_c: f64, dew_point_c: f64) -> f64 {
    if !temp_c.is_finite() || !dew_point_c.is_finite() {
        return 50.0;
    }
    let td = dew_point_c.min(temp_c);
    let rh = 100.0 * ((17.625 * td) / (243.04 + td) - (17.625 * temp_c) / (243.04 + temp_c)).exp();
    rh.clamp(5.0, 100.0)
}

/// Pseudo-adiabatic lapse rate `dT / d(ln P)` in Kelvin (equals °C) per unit `ln(P)`.
/// Used to integrate moist adiabats and parcel ascent curves on Skew-T log-P diagrams.
pub fn moist_adiabat_dt_dlnp(temp_c: f64, pressure_hpa: f64) -> f64 {
    let t_k = (temp_c + 273.15).max(150.0);
    let p = pressure_hpa.clamp(50.0, 1100.0);
    let rd = 287.05;
    let rv = 461.5;
    let cp = 1004.0;
    let lv = 2.501e6;
    let ws = (sat_mixing_ratio_g_kg(temp_c, p) / 1000.0).max(0.0);
    let num = (rd * t_k / cp) * (1.0 + (lv * ws) / (rd * t_k));
    let den = 1.0 + (lv * lv * ws) / (cp * rv * t_k * t_k);
    (num / den).clamp(15.0, 90.0)
}

/// Return tuple for `multi_var_nowcast_deltas`:
/// `(raw_temp_delta_c, applied_temp_delta_c, confidence, applied_td_delta_c, applied_wind_delta_ms, applied_pressure_delta_hpa)`.
pub type MultiVarNowcastDeltas = (f64, f64, f64, Option<f64>, Option<f64>, Option<f64>);

/// Multi-variable METAR / PWS nowcast assimilation delta calculator shared across Rust & WASM.
#[allow(clippy::too_many_arguments)]
pub fn multi_var_nowcast_deltas(
    obs_temp_c: f64,
    pred_temp_c: f64,
    obs_td_c: Option<f64>,
    pred_td_c: f64,
    obs_wind_ms: Option<f64>,
    pred_wind_ms: f64,
    obs_press_hpa: Option<f64>,
    pred_press_hpa: f64,
    obs_age_min: f64,
    dist_km: f64,
    station_elev_m: Option<f64>,
    city_elev_m: f64,
) -> Option<MultiVarNowcastDeltas> {
    let (raw_t, applied_t, conf) = nowcast_nudge_params(
        obs_temp_c,
        pred_temp_c,
        obs_age_min,
        dist_km,
        station_elev_m,
        city_elev_m,
    )?;
    let elev_diff_m = station_elev_m.map(|se| city_elev_m - se).unwrap_or(0.0);

    let applied_td = obs_td_c
        .filter(|v| v.is_finite() && (-90.0..=60.0).contains(v))
        .map(|td| {
            let adj_td = td - 0.002 * elev_diff_m;
            (adj_td - pred_td_c).clamp(-6.0, 6.0) * conf
        });
    let applied_wind = obs_wind_ms
        .filter(|v| v.is_finite() && (0.0..=120.0).contains(v))
        .map(|w| (w - pred_wind_ms).clamp(-8.0, 8.0) * conf * 0.75);
    let applied_press = obs_press_hpa
        .filter(|v| v.is_finite() && (870.0..=1085.0).contains(v))
        .map(|p| (p - pred_press_hpa).clamp(-12.0, 12.0) * conf * 0.85);

    Some((raw_t, applied_t, conf, applied_td, applied_wind, applied_press))
}

/// Thermodynamic & kinematic severe-weather indices computed from a vertical sounding profile.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundingIndices {
    pub cape_j_kg: f64,
    pub cin_j_kg: f64,
    pub lfc_hpa: Option<f64>,
    pub el_hpa: Option<f64>,
    pub lifted_index: f64,
    pub k_index: f64,
    pub shear_0_1km_ms: f64,
    pub shear_0_6km_ms: f64,
    pub srh_0_3km_m2s2: f64,
}

fn interp_at_pressure(ps: &[f64], ys: &[f64], target_p: f64) -> Option<f64> {
    if ps.len() < 2 || ys.len() < 2 {
        return None;
    }
    let n = ps.len().min(ys.len());
    for i in 0..n - 1 {
        let p0 = ps[i];
        let p1 = ps[i + 1];
        if (p0 >= target_p && target_p >= p1) || (p1 >= target_p && target_p >= p0) {
            let denom = p1 - p0;
            if denom.abs() < 1e-9 {
                return Some(ys[i]);
            }
            let frac = (target_p - p0) / denom;
            return Some(ys[i] + frac * (ys[i + 1] - ys[i]));
        }
    }
    None
}

fn interp_uv_at_height(hs: &[f64], us: &[f64], vs: &[f64], target_h: f64) -> Option<(f64, f64)> {
    let n = hs.len().min(us.len()).min(vs.len());
    if n < 2 {
        return None;
    }
    if target_h <= hs[0] {
        return Some((us[0], vs[0]));
    }
    if target_h >= hs[n - 1] {
        return Some((us[n - 1], vs[n - 1]));
    }
    for i in 0..n - 1 {
        let h0 = hs[i];
        let h1 = hs[i + 1];
        if h0 <= target_h && target_h <= h1 {
            let denom = (h1 - h0).max(1e-6);
            let f = (target_h - h0) / denom;
            return Some((us[i] + f * (us[i + 1] - us[i]), vs[i] + f * (vs[i + 1] - vs[i])));
        }
    }
    None
}

/// Compute CAPE, CIN, LFC, EL, Lifted Index, K-Index, 0–1 km / 0–6 km bulk wind shear,
/// and right-moving Bunkers 0–3 km Storm-Relative Helicity from pressure-ordered sounding levels.
pub fn compute_sounding_indices(
    p_hpa: &[f64],
    t_c: &[f64],
    td_c: &[f64],
    height_m: &[f64],
    wind_ms: &[f64],
    wind_dir_deg: &[f64],
) -> SoundingIndices {
    let n = p_hpa
        .len()
        .min(t_c.len())
        .min(td_c.len())
        .min(height_m.len())
        .min(wind_ms.len())
        .min(wind_dir_deg.len());
    if n < 2 {
        return SoundingIndices {
            cape_j_kg: 0.0,
            cin_j_kg: 0.0,
            lfc_hpa: None,
            el_hpa: None,
            lifted_index: 0.0,
            k_index: 0.0,
            shear_0_1km_ms: 0.0,
            shear_0_6km_ms: 0.0,
            srh_0_3km_m2s2: 0.0,
        };
    }

    // Sort descending by pressure (surface -> aloft)
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| p_hpa[b].partial_cmp(&p_hpa[a]).unwrap_or(std::cmp::Ordering::Equal));
    let ps: Vec<f64> = order.iter().map(|&i| p_hpa[i]).collect();
    let ts: Vec<f64> = order.iter().map(|&i| t_c[i]).collect();
    let tds: Vec<f64> = order.iter().map(|&i| td_c[i].min(t_c[i])).collect();
    let hs: Vec<f64> = order.iter().map(|&i| height_m[i]).collect();
    let us: Vec<f64> = order
        .iter()
        .map(|&i| -wind_ms[i] * wind_dir_deg[i].to_radians().sin())
        .collect();
    let vs: Vec<f64> = order
        .iter()
        .map(|&i| -wind_ms[i] * wind_dir_deg[i].to_radians().cos())
        .collect();

    // Surface parcel ascent with 10 hPa steps from surface to top pressure
    let p_sfc = ps[0];
    let t_sfc = ts[0];
    let td_sfc = tds[0];
    let p_top = ps[n - 1].max(150.0);
    let lcl_h_agl = lcl_cloud_base_m(t_sfc, td_sfc);
    let p_lcl = p_sfc * ((t_sfc - 0.0098 * lcl_h_agl + 273.15) / (t_sfc + 273.15)).max(0.2).powf(3.496);

    let rd = 287.05;
    let step = 10.0;
    let mut p_cur = p_sfc;
    let mut t_par = t_sfc;
    let mut cape = 0.0_f64;
    let mut cin = 0.0_f64;
    let mut lfc_hpa: Option<f64> = None;
    let mut el_hpa: Option<f64> = None;
    let mut prev_buoy = 0.0_f64;
    let mut t_par_500 = t_sfc;

    while p_cur - step >= p_top {
        let p_next = p_cur - step;
        let p_mid = 0.5 * (p_cur + p_next);
        let dlnp = (p_next / p_cur).ln(); // negative
        let t_next = if p_mid > p_lcl {
            // Dry adiabatic ascent
            (t_par + 273.15) * (p_next / p_cur).powf(0.2857) - 273.15
        } else {
            // Pseudo-adiabatic ascent (RK2 midpoint)
            let k1 = moist_adiabat_dt_dlnp(t_par, p_cur);
            let t_guess = t_par + 0.5 * dlnp * k1;
            let k2 = moist_adiabat_dt_dlnp(t_guess, p_mid);
            t_par + dlnp * k2
        };

        let t_par_mid = 0.5 * (t_par + t_next);
        if p_cur >= 500.0 && p_next <= 500.0 {
            let f = (500.0 - p_cur) / (p_next - p_cur);
            t_par_500 = t_par + f * (t_next - t_par);
        }

        if let Some(t_env) = interp_at_pressure(&ps, &ts, p_mid) {
            let diff = t_par_mid - t_env;
            let energy = rd * diff * (p_cur / p_next).ln();
            if diff > 0.0 {
                cape += energy;
                if lfc_hpa.is_none() && p_mid <= p_lcl + 40.0 {
                    lfc_hpa = Some((p_mid).round());
                }
            } else if p_mid > 400.0 && lfc_hpa.is_none() {
                cin += energy; // negative
            }
            if prev_buoy > 0.0 && diff <= 0.0 && lfc_hpa.is_some() {
                el_hpa = Some(p_mid.round());
            }
            prev_buoy = diff;
        }

        p_cur = p_next;
        t_par = t_next;
    }

    let t500_env = interp_at_pressure(&ps, &ts, 500.0).unwrap_or(ts[n - 1]);
    let lifted_index = t500_env - t_par_500;

    let t850 = interp_at_pressure(&ps, &ts, 850.0).unwrap_or(t_sfc);
    let td850 = interp_at_pressure(&ps, &tds, 850.0).unwrap_or(td_sfc);
    let t700 = interp_at_pressure(&ps, &ts, 700.0).unwrap_or(t850 - 8.0);
    let td700 = interp_at_pressure(&ps, &tds, 700.0).unwrap_or(td850 - 10.0);
    let k_index = (t850 - t500_env) + td850 - (t700 - td700);

    // AGL heights for kinematic shear & SRH
    let h_sfc = hs[0];
    let hs_agl: Vec<f64> = hs.iter().map(|&h| (h - h_sfc).max(0.0)).collect();
    let vec_diff = |h_lo: f64, h_hi: f64| -> f64 {
        match (
            interp_uv_at_height(&hs_agl, &us, &vs, h_lo),
            interp_uv_at_height(&hs_agl, &us, &vs, h_hi),
        ) {
            (Some((u0, v0)), Some((u1, v1))) => ((u1 - u0).powi(2) + (v1 - v0).powi(2)).sqrt(),
            _ => 0.0,
        }
    };
    let shear_0_1km = vec_diff(0.0, 1000.0);
    let shear_0_6km = vec_diff(0.0, 6000.0);

    // Bunkers right-moving storm motion & 0–3 km SRH
    let mut u_sum = 0.0;
    let mut v_sum = 0.0;
    let mut cnt = 0.0;
    for hk in [0.0, 1000.0, 2000.0, 3000.0, 4000.0, 5000.0, 6000.0] {
        if let Some((u, v)) = interp_uv_at_height(&hs_agl, &us, &vs, hk) {
            u_sum += u;
            v_sum += v;
            cnt += 1.0;
        }
    }
    let (u_mean, v_mean) = if cnt > 0.0 {
        (u_sum / cnt, v_sum / cnt)
    } else {
        (us[0], vs[0])
    };
    let (u0, v0) = interp_uv_at_height(&hs_agl, &us, &vs, 0.0).unwrap_or((us[0], vs[0]));
    let (u6, v6) = interp_uv_at_height(&hs_agl, &us, &vs, 6000.0).unwrap_or((us[n - 1], vs[n - 1]));
    let sx = u6 - u0;
    let sy = v6 - v0;
    let smag = (sx * sx + sy * sy).sqrt().max(1e-6);
    // 7.5 m/s perpendicular right-of-shear offset
    let cx = u_mean + 7.5 * (sy / smag);
    let cy = v_mean - 7.5 * (sx / smag);

    let mut srh = 0.0;
    let steps_h = [0.0, 500.0, 1000.0, 1500.0, 2000.0, 2500.0, 3000.0];
    for w in steps_h.windows(2) {
        if let (Some((ua, va)), Some((ub, vb))) = (
            interp_uv_at_height(&hs_agl, &us, &vs, w[0]),
            interp_uv_at_height(&hs_agl, &us, &vs, w[1]),
        ) {
            let sr_ua = ua - cx;
            let sr_va = va - cy;
            let sr_ub = ub - cx;
            let sr_vb = vb - cy;
            srh += sr_ub * sr_va - sr_ua * sr_vb;
        }
    }

    SoundingIndices {
        cape_j_kg: cape.max(0.0).round(),
        cin_j_kg: cin.min(0.0).round(),
        lfc_hpa,
        el_hpa,
        lifted_index: (lifted_index * 10.0).round() / 10.0,
        k_index: (k_index * 10.0).round() / 10.0,
        shear_0_1km_ms: (shear_0_1km * 10.0).round() / 10.0,
        shear_0_6km_ms: (shear_0_6km * 10.0).round() / 10.0,
        srh_0_3km_m2s2: srh.round(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_isotonic_calibrate_probs_monotone() {
        let probs = [0.1, 0.3, 0.4, 0.7, 0.9];
        let labels = [0.0, 1.0, 0.0, 1.0, 1.0];
        let cal = isotonic_calibrate_probs(&probs, &labels);
        assert_eq!(cal.len(), 5);
        for i in 1..cal.len() {
            assert!(cal[i] + 1e-9 >= cal[i - 1], "expected monotone: {cal:?}");
        }
        assert!((cal[1] - 0.5).abs() < 1e-9);
        assert!((cal[2] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn test_lead_time_weight_factor_tilt() {
        let icon_d1 = lead_time_weight_factor("open_meteo_icon", 12.0);
        let aifs_d1 = lead_time_weight_factor("open_meteo_aifs", 12.0);
        assert!(icon_d1 > aifs_d1);

        let icon_d5 = lead_time_weight_factor("open_meteo_icon", 120.0);
        let aifs_d5 = lead_time_weight_factor("open_meteo_aifs", 120.0);
        assert!(aifs_d5 > 1.30);
        assert!(aifs_d5 > icon_d5);
        assert!((lead_time_weight_factor("unknown", 72.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_cqr_interval_monotonic() {
        let (lo, hi) = cqr_interval(10.0, 9.5, 10.6, 1.2, 0.4);
        assert!(lo < 9.5 && hi > 10.6);
        assert!((lo - (10.0 - 0.5 * 1.2 - 0.4)).abs() < 1e-9);
        assert!((hi - (10.0 + 0.6 * 1.2 + 0.4)).abs() < 1e-9);
    }

    #[test]
    fn test_nowcast_nudge_decay_and_bounds() {
        // Too far or too stale -> None
        assert!(nowcast_nudge_params(10.0, 6.0, 10.0, 50.0, Some(10.0), 10.0).is_none());
        assert!(nowcast_nudge_params(10.0, 6.0, 120.0, 5.0, Some(10.0), 10.0).is_none());
        assert!(nowcast_nudge_params(10.0, 6.0, -30.0, 5.0, Some(10.0), 10.0).is_none());
        // Elevation adjustment: station 200m lower than city -> adjust obs temp down by 1.3°C
        let (raw, applied, conf) =
            nowcast_nudge_params(10.0, 6.0, 11.0, 5.0, Some(0.0), 200.0).unwrap();
        assert!((raw - 2.7).abs() < 1e-6);
        assert!(conf > 0.75 && conf <= 0.92);
        assert!(applied > 2.0 && applied < raw);
        // Extreme outlier clamped to ±6°C before confidence scaling
        let (_, extreme_applied, ext_conf) =
            nowcast_nudge_params(30.0, 5.0, 0.0, 0.0, Some(0.0), 0.0).unwrap();
        assert!((extreme_applied - 6.0 * ext_conf).abs() < 1e-6);
        // Smooth decay to zero at h >= 8
        let d0 = nowcast_nudge_at_lead(applied, 0.0, NOWCAST_DECAY_TAU_HOURS);
        let d3 = nowcast_nudge_at_lead(applied, 3.0, NOWCAST_DECAY_TAU_HOURS);
        let d7 = nowcast_nudge_at_lead(applied, 7.0, NOWCAST_DECAY_TAU_HOURS);
        let d8 = nowcast_nudge_at_lead(applied, 8.0, NOWCAST_DECAY_TAU_HOURS);
        assert!(d0 > d3 && d3 > d7 && d7 > 0.0);
        assert_eq!(d8, 0.0);
        assert_eq!(nowcast_nudge_at_lead(applied, -1.0, NOWCAST_DECAY_TAU_HOURS), 0.0);
        // Haversine sanity check: NYC to London ~5570 km
        let nyc_lon = haversine_km(40.7128, -74.0060, 51.5072, -0.1276);
        assert!((nyc_lon - 5570.0).abs() < 30.0);
    }

    #[test]
    fn test_regional_lead_time_weight_factor() {
        let hrrr_d1 = lead_time_weight_factor("open_meteo_hrrr", 6.0);
        let arome_d1 = lead_time_weight_factor("open_meteo_arome", 12.0);
        let ukmo_d1 = lead_time_weight_factor("open_meteo_ukmo", 12.0);
        let icon_d1 = lead_time_weight_factor("open_meteo_icon", 12.0);
        assert!(hrrr_d1 > ukmo_d1 && ukmo_d1 > icon_d1);
        assert!((hrrr_d1 - arome_d1).abs() < 1e-9);

        let hrrr_d5 = lead_time_weight_factor("open_meteo_hrrr", 120.0);
        let aifs_d5 = lead_time_weight_factor("open_meteo_aifs", 120.0);
        assert!(aifs_d5 > hrrr_d5);
        assert!((hrrr_d5 - 0.80).abs() < 1e-9);
    }

    #[test]
    fn test_pro_atmosphere_math_helpers() {
        assert!((lcl_cloud_base_m(20.0, 12.0) - 1000.0).abs() < 1e-6);
        assert_eq!(lcl_cloud_base_m(10.0, 12.0), 0.0);
        assert!(freezing_level_msl_m(13.0, 0.0) > 1900.0);
        assert_eq!(flight_category(Some(10_000.0), Some(2_000.0)), "VFR");
        assert_eq!(flight_category(Some(5_000.0), Some(600.0)), "MVFR");
        assert_eq!(flight_category(Some(2_000.0), Some(250.0)), "IFR");
        assert_eq!(flight_category(Some(500.0), Some(100.0)), "LIFR");
        assert!(stargazing_score(0.0, 0.0, 0.0, 40.0, 2.0, 0.0) > 95.0);
        assert!(stargazing_score(100.0, 90.0, 80.0, 95.0, 12.0, 80.0) < 10.0);
        let illum = moon_illumination_pct(947_182_440); // reference new moon
        assert!(illum < 1.0);
        let full = moon_illumination_pct(947_182_440 + (14.765 * 86_400.0) as i64);
        assert!(full > 99.0);
    }

    #[test]
    fn test_summarize_minutely15_nowcast() {
        let now = 1_700_000_000_i64;
        let ts: Vec<i64> = (0..8).map(|i| now + i * 900).collect();

        // Dry
        let (st, s, e, peak, snow) =
            summarize_minutely15_nowcast(now, &ts, &[0.0; 8], &[0.0; 8]);
        assert_eq!((st, s, e, peak, snow), ("dry", None, None, 0.0, false));

        // Starting in 30 min, ending in 75 min
        let (st, s, e, peak, snow) = summarize_minutely15_nowcast(
            now,
            &ts,
            &[0.0, 0.0, 0.4, 0.6, 0.3, 0.0, 0.0, 0.0],
            &[0.0; 8],
        );
        assert_eq!(st, "starting");
        assert_eq!(s, Some(30));
        assert_eq!(e, Some(75));
        assert!((peak - 2.4).abs() < 1e-6);
        assert!(!snow);

        // Ending snow
        let (st, s, e, _peak, snow) = summarize_minutely15_nowcast(
            now,
            &ts,
            &[0.2, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            &[0.1, 0.05, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        );
        assert_eq!(st, "ending");
        assert_eq!(s, None);
        assert_eq!(e, Some(30));
        assert!(snow);

        // Ongoing
        let (st, s, e, _peak, _) =
            summarize_minutely15_nowcast(now, &ts, &[0.3; 8], &[0.0; 8]);
        assert_eq!((st, s, e), ("ongoing", None, None));
    }

    #[test]
    fn test_aurora_visibility_pct() {
        let (high_prob, high_min_lat) = aurora_visibility_pct(64.1, 6.0);
        let (mid_prob, mid_min_lat) = aurora_visibility_pct(40.7, 1.0);
        assert!(high_prob > 80.0);
        assert!(mid_prob < 5.0);
        assert!(high_prob > mid_prob);
        assert!(high_min_lat < mid_min_lat);
    }

    #[test]
    fn test_sounding_thermo_and_multi_var_nowcast() {
        assert!((sat_vapor_pressure_hpa(0.0) - 6.112).abs() < 0.01);
        assert!(sat_mixing_ratio_g_kg(20.0, 1000.0) > 14.0);
        assert!((rh_from_temp_dewpoint(20.0, 20.0) - 100.0).abs() < 1e-6);
        let rh = rh_from_temp_dewpoint(20.0, 10.0);
        assert!(rh > 50.0 && rh < 55.0);
        let slope = moist_adiabat_dt_dlnp(20.0, 850.0);
        assert!(slope > 25.0 && slope < 75.0);

        let ps = [1000.0, 925.0, 850.0, 700.0, 500.0, 300.0];
        let ts = [28.0, 21.0, 15.0, 2.0, -18.0, -45.0];
        let tds = [22.0, 16.0, 12.0, -4.0, -28.0, -52.0];
        let hs = [110.0, 780.0, 1500.0, 3050.0, 5650.0, 9300.0];
        let ws = [4.0, 8.0, 12.0, 16.0, 24.0, 34.0];
        let dirs = [150.0, 175.0, 200.0, 230.0, 255.0, 270.0];
        let idx = compute_sounding_indices(&ps, &ts, &tds, &hs, &ws, &dirs);
        assert!(idx.cape_j_kg > 500.0);
        assert!(idx.lifted_index < 0.0);
        assert!(idx.k_index > 20.0);
        assert!(idx.shear_0_6km_ms > idx.shear_0_1km_ms);
        assert!(idx.srh_0_3km_m2s2.is_finite());

        let (raw_t, app_t, conf, app_td, app_w, app_p) = multi_var_nowcast_deltas(
            12.0,
            9.0,
            Some(8.0),
            6.0,
            Some(6.0),
            3.0,
            Some(1020.0),
            1014.0,
            5.0,
            0.0,
            Some(10.0),
            10.0,
        )
        .unwrap();
        assert!((raw_t - 3.0).abs() < 1e-6);
        assert!(app_t > 2.0 && conf > 0.85);
        assert!(app_td.unwrap() > 1.0);
        assert!(app_w.unwrap() > 1.5);
        assert!(app_p.unwrap() > 3.5);
    }
}
