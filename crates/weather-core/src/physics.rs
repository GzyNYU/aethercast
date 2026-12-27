use crate::types::{CanonicalCondition, WeatherCategory};
use chrono::{Datelike, TimeZone, Utc};

pub use weather_math::{
    dew_point_c, feels_like_c, lapse_rate_adjust, pchip_interpolate, vpd_kpa, wbgt_c, wet_bulb_c,
    STANDARD_LAPSE_RATE_C_PER_M,
};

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
