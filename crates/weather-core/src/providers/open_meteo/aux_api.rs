use crate::physics::aqi_category;
use crate::types::{AirQualitySnapshot, City, HourlyAqi, PollenSnapshot};
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct GeocodingResp {
    results: Option<Vec<GeocodingItem>>,
}

#[derive(Debug, Deserialize)]
struct GeocodingItem {
    id: i64,
    name: String,
    latitude: f64,
    longitude: f64,
    elevation: Option<f64>,
    country: Option<String>,
    country_code: Option<String>,
    admin1: Option<String>,
    timezone: Option<String>,
}

pub async fn search_cities(client: &Client, query: &str, lang: &str) -> Result<Vec<City>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(vec![]);
    }
    let language = if lang.starts_with("zh") { "zh" } else { "en" };
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=10&language={}&format=json",
        urlencoding::encode(trimmed),
        language
    );
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Geocoding API HTTP {}", resp.status()));
    }
    let parsed: GeocodingResp = resp.json().await?;
    let cities = parsed
        .results
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(idx, item)| City {
            id: format!("om-{}", item.id),
            name: item.name.clone(),
            local_name: Some(item.name),
            country: item.country.unwrap_or_else(|| "Unknown".to_string()),
            country_code: item.country_code.unwrap_or_else(|| "XX".to_string()),
            admin1: item.admin1,
            lat: item.latitude,
            lon: item.longitude,
            elevation_m: item.elevation.unwrap_or(0.0),
            timezone: item.timezone.unwrap_or_else(|| "UTC".to_string()),
            group_tag: "Saved".to_string(),
            sort_order: idx as i32,
        })
        .collect();
    Ok(cities)
}

#[derive(Debug, Deserialize)]
struct ElevationResp {
    elevation: Option<Vec<f64>>,
}

pub async fn fetch_elevation(client: &Client, lat: f64, lon: f64) -> f64 {
    let url = format!(
        "https://api.open-meteo.com/v1/elevation?latitude={:.5}&longitude={:.5}",
        lat, lon
    );
    if let Ok(resp) = client.get(&url).send().await {
        if let Ok(parsed) = resp.json::<ElevationResp>().await {
            if let Some(v) = parsed.elevation.and_then(|e| e.into_iter().next()) {
                return v;
            }
        }
    }
    0.0
}

#[derive(Debug, Deserialize)]
struct AqiCurrent {
    us_aqi: Option<f64>,
    european_aqi: Option<f64>,
    pm2_5: Option<f64>,
    pm10: Option<f64>,
    ozone: Option<f64>,
    nitrogen_dioxide: Option<f64>,
    sulphur_dioxide: Option<f64>,
    carbon_monoxide: Option<f64>,
    uv_index: Option<f64>,
    alder_pollen: Option<f64>,
    birch_pollen: Option<f64>,
    grass_pollen: Option<f64>,
    mugwort_pollen: Option<f64>,
    ragweed_pollen: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct AqiHourly {
    time: Option<Vec<i64>>,
    us_aqi: Option<Vec<Option<f64>>>,
    pm2_5: Option<Vec<Option<f64>>>,
    pm10: Option<Vec<Option<f64>>>,
}

#[derive(Debug, Deserialize)]
struct AqiResp {
    current: Option<AqiCurrent>,
    hourly: Option<AqiHourly>,
}

pub async fn fetch_air_quality(client: &Client, lat: f64, lon: f64) -> Result<AirQualitySnapshot> {
    let url = format!(
        "https://air-quality-api.open-meteo.com/v1/air-quality?latitude={:.5}&longitude={:.5}&current=us_aqi,european_aqi,pm2_5,pm10,ozone,nitrogen_dioxide,sulphur_dioxide,carbon_monoxide,uv_index,alder_pollen,birch_pollen,grass_pollen,mugwort_pollen,ragweed_pollen&hourly=us_aqi,pm2_5,pm10&forecast_days=3&timeformat=unixtime",
        lat, lon
    );
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Open-Meteo AQI HTTP {}", resp.status()));
    }
    let parsed: AqiResp = resp.json().await?;
    let cur = parsed.current.ok_or_else(|| anyhow!("AQI missing current"))?;
    let (cat_zh, cat_en) = aqi_category(cur.us_aqi.unwrap_or(0.0));

    let pollen_vals = [
        cur.alder_pollen,
        cur.birch_pollen,
        cur.grass_pollen,
        cur.mugwort_pollen,
        cur.ragweed_pollen,
    ];
    let pollen = if pollen_vals.iter().any(|v| v.is_some()) {
        let max_p = pollen_vals
            .iter()
            .flatten()
            .copied()
            .fold(0.0_f64, f64::max);
        let (rz, re) = if max_p >= 120.0 {
            ("高过敏风险", "High")
        } else if max_p >= 40.0 {
            ("中等风险", "Moderate")
        } else if max_p >= 10.0 {
            ("轻度风险", "Low")
        } else {
            ("极低", "Minimal")
        };
        Some(PollenSnapshot {
            alder: cur.alder_pollen,
            birch: cur.birch_pollen,
            grass: cur.grass_pollen,
            mugwort: cur.mugwort_pollen,
            ragweed: cur.ragweed_pollen,
            risk_zh: rz.to_string(),
            risk_en: re.to_string(),
        })
    } else {
        None
    };

    let mut hourly = vec![];
    if let Some(h) = parsed.hourly {
        let times = h.time.unwrap_or_default();
        let aqis = h.us_aqi.unwrap_or_default();
        let pm25s = h.pm2_5.unwrap_or_default();
        let pm10s = h.pm10.unwrap_or_default();
        for (i, &ts) in times.iter().enumerate() {
            hourly.push(HourlyAqi {
                timestamp: ts,
                us_aqi: aqis.get(i).copied().flatten(),
                pm2_5: pm25s.get(i).copied().flatten(),
                pm10: pm10s.get(i).copied().flatten(),
            });
        }
    }

    Ok(AirQualitySnapshot {
        us_aqi: cur.us_aqi,
        european_aqi: cur.european_aqi,
        pm2_5: cur.pm2_5,
        pm10: cur.pm10,
        ozone: cur.ozone,
        no2: cur.nitrogen_dioxide,
        so2: cur.sulphur_dioxide,
        co: cur.carbon_monoxide,
        uv_index: cur.uv_index,
        category_zh: cat_zh.to_string(),
        category_en: cat_en.to_string(),
        pollen,
        hourly,
    })
}

