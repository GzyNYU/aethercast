use crate::types::{CanonicalCondition, WeatherCategory};
use chrono::{Datelike, TimeZone, Utc};

/// Standard environmental temperature lapse rate: -6.5 °C per 1000m elevation gain.
pub const STANDARD_LAPSE_RATE_C_PER_M: f64 = 0.0065;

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
    let v_kmh = (wind_speed_ms.max(0.0)) * 3.6;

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

    // Steadman apparent temperature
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
    // Interior derivatives: weighted harmonic mean when slopes share sign
    for i in 1..(n - 1) {
        if delta[i - 1] * delta[i] > 0.0 {
            let w1 = 2.0 * h[i] + h[i - 1];
            let w2 = h[i] + 2.0 * h[i - 1];
            d[i] = (w1 + w2) / (w1 / delta[i - 1] + w2 / delta[i]);
        } else {
            d[i] = 0.0;
        }
    }

    // Endpoint slopes (non-centered three-point shape-preserving formula)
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
            // Binary search for interval [i, i+1]
            let idx = match xs.binary_search_by(|v| v.partial_cmp(&tx).unwrap_or(std::cmp::Ordering::Equal)) {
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

/// NOAA simplified solar position calculation returning (sunrise_utc, sunset_utc) for a UTC date.
pub fn sunrise_sunset_utc(lat: f64, lon: f64, day_midnight_utc: i64) -> (i64, i64) {
    let dt = Utc
        .timestamp_opt(day_midnight_utc, 0)
        .single()
        .unwrap_or_else(Utc::now);
    let doy = dt.ordinal() as f64;
    let gamma = 2.0 * std::f64::consts::PI / 365.0 * (doy - 1.0);
    let eqtime = 229.18
        * (0.000075
            + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let decl = 0.006918
        - 0.399912 * gamma.cos()
        + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();

    let lat_rad = lat.to_radians();
    let zenith_rad = 90.833_f64.to_radians();
    let cos_ha =
        (zenith_rad.cos() / (lat_rad.cos() * decl.cos())) - lat_rad.tan() * decl.tan();

    // Polar day / night fallback
    let ha_deg = if cos_ha >= 1.0 {
        0.0
    } else if cos_ha <= -1.0 {
        180.0
    } else {
        cos_ha.acos().to_degrees()
    };

    let sunrise_min = 720.0 - 4.0 * (lon + ha_deg) - eqtime;
    let sunset_min = 720.0 - 4.0 * (lon - ha_deg) - eqtime;

    let day_start = Utc
        .with_ymd_and_hms(dt.year(), dt.month(), dt.day(), 0, 0, 0)
        .single()
        .map(|d| d.timestamp())
        .unwrap_or(day_midnight_utc);

    (
        day_start + (sunrise_min * 60.0) as i64,
        day_start + (sunset_min * 60.0) as i64,
    )
}

/// Determine whether a UTC timestamp is during daytime at (lat, lon).
pub fn is_daytime_utc(lat: f64, lon: f64, timestamp_utc: i64) -> bool {
    let (sr, ss) = sunrise_sunset_utc(lat, lon, timestamp_utc);
    // Normalize into the same 24h cycle relative to sunrise
    let mut t = timestamp_utc;
    while t < sr - 43200 {
        t += 86400;
    }
    while t > sr + 43200 {
        t -= 86400;
    }
    t >= sr && t <= ss
}

/// WMO weather interpretation code (0-99) -> CanonicalCondition
pub fn from_wmo_code(code: i32, is_day: bool) -> CanonicalCondition {
    let (cat, intensity) = match code {
        0 | 1 => (WeatherCategory::Clear, 1),
        2 => (WeatherCategory::PartlyCloudy, 1),
        3 => (WeatherCategory::Cloudy, 2),
        45 | 48 => (WeatherCategory::Fog, 2),
        51 => (WeatherCategory::Drizzle, 1),
        53 => (WeatherCategory::Drizzle, 2),
        55 => (WeatherCategory::Drizzle, 3),
        56 | 57 => (WeatherCategory::FreezingRain, 2),
        61 | 80 => (WeatherCategory::Rain, 1),
        63 | 81 => (WeatherCategory::Rain, 2),
        65 | 82 => (WeatherCategory::Rain, 3),
        66 | 67 => (WeatherCategory::FreezingRain, 3),
        71 | 77 | 85 => (WeatherCategory::Snow, 1),
        73 => (WeatherCategory::Snow, 2),
        75 | 86 => (WeatherCategory::Snow, 3),
        95 => (WeatherCategory::Thunderstorm, 2),
        96 | 99 => (WeatherCategory::Thunderstorm, 4),
        _ => (WeatherCategory::PartlyCloudy, 1),
    };
    CanonicalCondition::new(cat, intensity, is_day)
}

/// MET Norway symbol_code (e.g., "heavyrainandthunder_day", "clearsky_night") -> CanonicalCondition
pub fn from_met_norway_symbol(symbol: &str, fallback_is_day: bool) -> CanonicalCondition {
    let s = symbol.to_lowercase();
    let is_day = if s.ends_with("_night") {
        false
    } else if s.ends_with("_day") {
        true
    } else {
        fallback_is_day
    };

    let intensity = if s.contains("heavy") {
        3
    } else if s.contains("light") {
        1
    } else {
        2
    };

    let cat = if s.contains("thunder") {
        WeatherCategory::Thunderstorm
    } else if s.contains("sleet") {
        WeatherCategory::Sleet
    } else if s.contains("snow") {
        WeatherCategory::Snow
    } else if s.contains("rain") {
        WeatherCategory::Rain
    } else if s.contains("fog") {
        WeatherCategory::Fog
    } else if s.contains("cloudy") && !s.contains("partly") {
        WeatherCategory::Cloudy
    } else if s.contains("partly") || s.contains("fair") {
        WeatherCategory::PartlyCloudy
    } else {
        WeatherCategory::Clear
    };

    CanonicalCondition::new(cat, intensity, is_day)
}

/// OpenWeatherMap condition ID (200-804) -> CanonicalCondition
pub fn from_owm_id(id: i32, is_day: bool) -> CanonicalCondition {
    let (cat, intensity) = match id {
        200..=232 => (WeatherCategory::Thunderstorm, if id == 202 || id == 212 { 3 } else { 2 }),
        300..=321 => (WeatherCategory::Drizzle, 1),
        500 | 520 => (WeatherCategory::Rain, 1),
        501 | 521 => (WeatherCategory::Rain, 2),
        502..=504 | 522 | 531 => (WeatherCategory::Rain, 3),
        511 => (WeatherCategory::FreezingRain, 3),
        600 | 620 => (WeatherCategory::Snow, 1),
        601 | 621 => (WeatherCategory::Snow, 2),
        602 | 622 => (WeatherCategory::Snow, 3),
        611..=616 => (WeatherCategory::Sleet, 2),
        701..=781 => (WeatherCategory::Fog, 2),
        800 => (WeatherCategory::Clear, 1),
        801 | 802 => (WeatherCategory::PartlyCloudy, 1),
        803 | 804 => (WeatherCategory::Cloudy, 2),
        _ => (WeatherCategory::PartlyCloudy, 1),
    };
    CanonicalCondition::new(cat, intensity, is_day)
}

/// WeatherAPI.com condition code -> CanonicalCondition
pub fn from_weatherapi_code(code: i32, is_day: bool) -> CanonicalCondition {
    let (cat, intensity) = match code {
        1000 => (WeatherCategory::Clear, 1),
        1003 => (WeatherCategory::PartlyCloudy, 1),
        1006 | 1009 => (WeatherCategory::Cloudy, 2),
        1030 | 1135 | 1147 => (WeatherCategory::Fog, 2),
        1063 | 1150 | 1153 | 1180 | 1183 | 1240 => (WeatherCategory::Rain, 1),
        1186 | 1189 | 1243 => (WeatherCategory::Rain, 2),
        1192 | 1195 | 1246 => (WeatherCategory::Rain, 3),
        1072 | 1168 | 1171 | 1198 | 1201 => (WeatherCategory::FreezingRain, 3),
        1069 | 1204 | 1207 | 1249 | 1252 => (WeatherCategory::Sleet, 2),
        1066 | 1114 | 1210 | 1213 | 1255 => (WeatherCategory::Snow, 1),
        1216 | 1219 => (WeatherCategory::Snow, 2),
        1117 | 1222 | 1225 | 1258 => (WeatherCategory::Snow, 3),
        1087 | 1273 | 1276 | 1279 | 1282 => (WeatherCategory::Thunderstorm, 3),
        _ => (WeatherCategory::PartlyCloudy, 1),
    };
    CanonicalCondition::new(cat, intensity, is_day)
}

/// QWeather (和风天气) icon code -> CanonicalCondition
pub fn from_qweather_icon(icon: &str, is_day: bool) -> CanonicalCondition {
    let code: i32 = icon.parse().unwrap_or(101);
    let (cat, intensity) = match code {
        100 | 150 => (WeatherCategory::Clear, 1),
        101..=103 | 151..=153 => (WeatherCategory::PartlyCloudy, 1),
        104 => (WeatherCategory::Cloudy, 2),
        300 | 305 | 309 | 350 => (WeatherCategory::Rain, 1),
        301 | 306 | 314 | 315 | 351 => (WeatherCategory::Rain, 2),
        307 | 308 | 310..=312 | 316..=318 => (WeatherCategory::Rain, 3),
        302..=304 => (WeatherCategory::Thunderstorm, 3),
        313 => (WeatherCategory::FreezingRain, 3),
        400 | 407 | 457 => (WeatherCategory::Snow, 1),
        401 | 408 => (WeatherCategory::Snow, 2),
        402 | 403 | 409 | 410 => (WeatherCategory::Snow, 3),
        404..=406 | 456 => (WeatherCategory::Sleet, 2),
        500..=515 => (WeatherCategory::Fog, 2),
        _ => (WeatherCategory::PartlyCloudy, 1),
    };
    CanonicalCondition::new(cat, intensity, is_day)
}

pub fn aqi_category(us_aqi: f64) -> (&'static str, &'static str) {
    if us_aqi <= 50.0 {
        ("优", "Good")
    } else if us_aqi <= 100.0 {
        ("良", "Moderate")
    } else if us_aqi <= 150.0 {
        ("轻度污染", "Unhealthy for Sensitive")
    } else if us_aqi <= 200.0 {
        ("中度污染", "Unhealthy")
    } else if us_aqi <= 300.0 {
        ("重度污染", "Very Unhealthy")
    } else {
        ("严重污染", "Hazardous")
    }
}
