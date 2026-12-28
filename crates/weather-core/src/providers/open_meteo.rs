use crate::physics::{aqi_category, from_wmo_code, is_daytime_utc};
use crate::providers::{FetchContext, ProviderMeta, WeatherProvider};
use crate::types::{
    AirQualitySnapshot, City, EnsembleHourlySpread, EnsembleSnapshot, HourlyAqi, HourlyDataPoint,
    LeadTimeCurvePoint, LeadTimeModelCurve, MarineSnapshot, MetarObservation, PollenSnapshot,
    ProAtmosphereReport, ProviderForecast, SoundingLevel, SpatialGridPoint, SpatialWeatherGrid,
};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use chrono::Utc;
use reqwest::Client;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Instant;

pub struct OpenMeteoModelProvider {
    pub meta: ProviderMeta,
    pub model_param: &'static str,
}

impl OpenMeteoModelProvider {
    pub fn ecmwf() -> Self {
        Self {
            meta: ProviderMeta {
                id: "open_meteo_ecmwf",
                display_name: "ECMWF IFS",
                description_zh: "欧洲中期天气预报中心高分辨率全球数值模型（全球公认精度标杆，免 Key，支持五合一批量合单）",
                description_en: "European Centre for Medium-Range Weather Forecasts IFS (global gold standard, zero-key, 5-in-1 batched)",
                tier: "free_nwp",
                requires_key: false,
                default_enabled: true,
                default_weight: 1.35,
                daily_quota_limit: 2000,
            },
            model_param: "ecmwf_ifs025",
        }
    }

    pub fn ecmwf_aifs() -> Self {
        Self {
            meta: ProviderMeta {
                id: "open_meteo_aifs",
                display_name: "ECMWF AIFS (AI)",
                description_zh: "欧洲中心新一代深度学习 AI 气象大模型（图神经网络端到端预报，免 Key，6 合 1 批量合单）",
                description_en: "ECMWF Artificial Intelligence Forecasting System (graph neural network global model, zero-key, 6-in-1 batched)",
                tier: "free_ai",
                requires_key: false,
                default_enabled: true,
                default_weight: 1.30,
                daily_quota_limit: 2000,
            },
            model_param: "ecmwf_aifs025_single",
        }
    }

    pub fn gfs() -> Self {
        Self {
            meta: ProviderMeta {
                id: "open_meteo_gfs",
                display_name: "NOAA GFS",
                description_zh: "美国国家气象局全球预报系统（长周期预报能力强，免 Key，支持五合一批量合单）",
                description_en: "NOAA Global Forecast System seamless feed (strong medium/long-range coverage, zero-key)",
                tier: "free_nwp",
                requires_key: false,
                default_enabled: true,
                default_weight: 1.10,
                daily_quota_limit: 2000,
            },
            model_param: "gfs_seamless",
        }
    }

    pub fn icon() -> Self {
        Self {
            meta: ProviderMeta {
                id: "open_meteo_icon",
                display_name: "DWD ICON",
                description_zh: "德国气象局非静力二十面体数值模型（对流与欧洲精细预报强，免 Key，支持五合一批量合单）",
                description_en: "German Weather Service non-hydrostatic ICON model (strong convective & European skill, zero-key)",
                tier: "free_nwp",
                requires_key: false,
                default_enabled: true,
                default_weight: 1.15,
                daily_quota_limit: 2000,
            },
            model_param: "icon_seamless",
        }
    }

    pub fn jma() -> Self {
        Self {
            meta: ProviderMeta {
                id: "open_meteo_jma",
                display_name: "JMA GSM/MSM",
                description_zh: "日本气象厅数值模型（东亚、中国沿海及西太平洋区域精度突出，免 Key，支持五合一批量合单）",
                description_en: "Japan Meteorological Agency model (strong East Asia & Pacific skill, zero-key)",
                tier: "free_nwp",
                requires_key: false,
                default_enabled: true,
                default_weight: 1.05,
                daily_quota_limit: 2000,
            },
            model_param: "jma_seamless",
        }
    }

    pub fn gem() -> Self {
        Self {
            meta: ProviderMeta {
                id: "open_meteo_gem",
                display_name: "CMC GEM",
                description_zh: "加拿大气象中心全球环境多尺度模型（北美及中高纬度表现稳健，免 Key，支持五合一批量合单）",
                description_en: "Canadian Meteorological Centre Global Environmental Multiscale model (zero-key)",
                tier: "free_nwp",
                requires_key: false,
                default_enabled: true,
                default_weight: 1.00,
                daily_quota_limit: 2000,
            },
            model_param: "gem_seamless",
        }
    }

    pub fn hrrr() -> Self {
        Self {
            meta: ProviderMeta {
                id: "open_meteo_hrrr",
                display_name: "NOAA HRRR (3km)",
                description_zh: "美国国家气象局 3km 高分辨率快速刷新区域模式（北美 0–18h 强对流/寒潮精度极高，免 Key 自动启用）",
                description_en: "NOAA High-Resolution Rapid Refresh 3km regional model (auto-enabled across CONUS, zero-key)",
                tier: "free_regional",
                requires_key: false,
                default_enabled: true,
                default_weight: 1.25,
                daily_quota_limit: 2000,
            },
            model_param: "gfs_hrrr",
        }
    }

    pub fn arome() -> Self {
        Self {
            meta: ProviderMeta {
                id: "open_meteo_arome",
                display_name: "Météo-France AROME (2km)",
                description_zh: "法国气象局 1.3–2.5km 超高分辨率非静力区域模式（西欧与阿尔卑斯地区自动启用，免 Key）",
                description_en: "Météo-France AROME HD 1.3–2.5km regional model (auto-enabled across Western/Central Europe, zero-key)",
                tier: "free_regional",
                requires_key: false,
                default_enabled: true,
                default_weight: 1.22,
                daily_quota_limit: 2000,
            },
            model_param: "meteofrance_arome_france_hd",
        }
    }

    pub fn ukmo() -> Self {
        Self {
            meta: ProviderMeta {
                id: "open_meteo_ukmo",
                display_name: "UK Met Office",
                description_zh: "英国气象局高分辨率统一模式（英国、爱尔兰及北海周边自动启用，免 Key）",
                description_en: "UK Met Office seamless high-resolution regional model (auto-enabled around UK/North Sea, zero-key)",
                tier: "free_regional",
                requires_key: false,
                default_enabled: true,
                default_weight: 1.15,
                daily_quota_limit: 2000,
            },
            model_param: "ukmo_seamless",
        }
    }
}

/// Geographic activation gate for high-resolution regional NWP feeds (global models always return `true`).
pub fn regional_model_applies(provider_id: &str, lat: f64, lon: f64) -> bool {
    match provider_id {
        "open_meteo_hrrr" => (22.0..=52.5).contains(&lat) && (-126.0..=-66.0).contains(&lon),
        "open_meteo_arome" => (38.0..=55.0).contains(&lat) && (-8.5..=15.5).contains(&lon),
        "open_meteo_ukmo" => (47.0..=61.0).contains(&lat) && (-11.0..=10.0).contains(&lon),
        _ => true,
    }
}

pub fn model_param_for_provider_id(provider_id: &str) -> Option<&'static str> {
    match provider_id {
        "open_meteo_ecmwf" => Some("ecmwf_ifs025"),
        "open_meteo_aifs" => Some("ecmwf_aifs025_single"),
        "open_meteo_gfs" => Some("gfs_seamless"),
        "open_meteo_icon" => Some("icon_seamless"),
        "open_meteo_jma" => Some("jma_seamless"),
        "open_meteo_gem" => Some("gem_seamless"),
        "open_meteo_hrrr" => Some("gfs_hrrr"),
        "open_meteo_arome" => Some("meteofrance_arome_france_hd"),
        "open_meteo_ukmo" => Some("ukmo_seamless"),
        _ => None,
    }
}

#[derive(Debug, Deserialize)]
pub struct OpenMeteoResponse {
    pub elevation: Option<f64>,
    pub timezone: Option<String>,
    pub hourly: Option<HashMap<String, Value>>,
}

fn extract_f64_series(map: &HashMap<String, Value>, base_key: &str, model: &str) -> Vec<Option<f64>> {
    let suffixed = format!("{base_key}_{model}");
    let val = if !model.is_empty() {
        map.get(&suffixed).or_else(|| map.get(base_key))
    } else {
        map.get(base_key)
    };
    match val.and_then(|v| v.as_array()) {
        Some(arr) => arr.iter().map(|x| x.as_f64()).collect(),
        None => vec![],
    }
}

fn extract_i64_series(map: &HashMap<String, Value>, key: &str) -> Vec<i64> {
    match map.get(key).and_then(|v| v.as_array()) {
        Some(arr) => arr.iter().filter_map(|x| x.as_i64()).collect(),
        None => vec![],
    }
}

/// Pure parser turning an Open-Meteo response into a ProviderForecast for a specific model_param.
/// Also directly unit-testable with recorded JSON fixtures!
pub fn parse_model_from_open_meteo(
    parsed: &OpenMeteoResponse,
    city: &City,
    meta: &ProviderMeta,
    model_param: &str,
    latency_ms: u64,
    batched: bool,
) -> Result<ProviderForecast> {
    let hourly_map = parsed
        .hourly
        .as_ref()
        .ok_or_else(|| anyhow!("{} missing hourly object", meta.id))?;

    let times = extract_i64_series(hourly_map, "time");
    let temps = extract_f64_series(hourly_map, "temperature_2m", model_param);
    let rhs = extract_f64_series(hourly_map, "relative_humidity_2m", model_param);
    let precips = extract_f64_series(hourly_map, "precipitation", model_param);
    let pops = extract_f64_series(hourly_map, "precipitation_probability", model_param);
    let wcodes = extract_f64_series(hourly_map, "weather_code", model_param);
    let pressures = extract_f64_series(hourly_map, "surface_pressure", model_param);
    let winds = extract_f64_series(hourly_map, "wind_speed_10m", model_param);
    let wdirs = extract_f64_series(hourly_map, "wind_direction_10m", model_param);
    let uvs = extract_f64_series(hourly_map, "uv_index", model_param);
    let clouds = extract_f64_series(hourly_map, "cloud_cover", model_param);

    let mut points = Vec::with_capacity(times.len());
    for (i, &ts) in times.iter().enumerate() {
        let temp = temps.get(i).copied().flatten();
        let rh = rhs.get(i).copied().flatten();
        let precip = precips.get(i).copied().flatten();
        let pop = pops.get(i).copied().flatten();
        let wcode = wcodes.get(i).copied().flatten().map(|v| v.round() as i32);
        let pressure = pressures.get(i).copied().flatten();
        let wind = winds.get(i).copied().flatten();
        let wdir = wdirs.get(i).copied().flatten();
        let uv = uvs.get(i).copied().flatten();
        let cloud = clouds.get(i).copied().flatten();

        if temp.is_none() && wind.is_none() && precip.is_none() {
            continue;
        }
        let is_day = is_daytime_utc(city.lat, city.lon, ts);
        let condition = wcode.map(|c| from_wmo_code(c, is_day));

        points.push(HourlyDataPoint {
            timestamp: ts,
            temp_c: temp,
            humidity_pct: rh,
            pressure_hpa: pressure,
            wind_speed_ms: wind,
            wind_dir_deg: wdir,
            precip_mm: precip,
            precip_prob_pct: pop,
            uv_index: uv,
            cloud_cover_pct: cloud,
            condition,
        });
    }

    let sample = json!({
        "model": model_param,
        "batched_5in1": batched,
        "elevation_m": parsed.elevation,
        "timezone": parsed.timezone,
        "points_count": points.len(),
        "first_point": points.first(),
    });

    Ok(ProviderForecast {
        provider_id: meta.id.to_string(),
        provider_name: meta.display_name.to_string(),
        tier: meta.tier.to_string(),
        fetched_at_utc: Utc::now().timestamp(),
        latency_ms,
        grid_elevation_m: parsed.elevation,
        timezone: parsed.timezone.clone(),
        hourly: points,
        alerts: vec![],
        from_cache: false,
        stale: false,
        raw_sample: Some(sample),
    })
}

/// 5-in-1 Open-Meteo Batch Coalescing Fetcher: fetches multiple NWP models in a SINGLE HTTP request
/// (cutting Open-Meteo API quota usage by up to 80%) and splits them into independent ProviderForecasts.
pub async fn fetch_open_meteo_batch(
    client: &Client,
    city: &City,
    forecast_days: u8,
    targets: &[(ProviderMeta, &'static str)],
) -> Result<Vec<(ProviderMeta, Result<ProviderForecast>)>> {
    if targets.is_empty() {
        return Ok(vec![]);
    }
    let start = Instant::now();
    let days = forecast_days.clamp(1, 10);
    let models_csv = targets
        .iter()
        .map(|(_, m)| *m)
        .collect::<Vec<_>>()
        .join(",");

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&hourly=temperature_2m,relative_humidity_2m,precipitation,precipitation_probability,weather_code,surface_pressure,wind_speed_10m,wind_direction_10m,uv_index,cloud_cover&models={}&wind_speed_unit=ms&precipitation_unit=mm&temperature_unit=celsius&timezone=auto&forecast_days={}&timeformat=unixtime",
        city.lat, city.lon, models_csv, days
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .context("open_meteo batch HTTP request failed")?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!(
            "open_meteo batch HTTP {}: {}",
            status,
            &body[..body.len().min(200)]
        ));
    }

    let parsed: OpenMeteoResponse = resp
        .json()
        .await
        .context("open_meteo batch JSON parse failed")?;
    let latency = start.elapsed().as_millis() as u64;
    let is_batched = targets.len() > 1;

    let mut out = Vec::with_capacity(targets.len());
    for (meta, model_param) in targets {
        let res = parse_model_from_open_meteo(&parsed, city, meta, model_param, latency, is_batched);
        out.push((meta.clone(), res));
    }
    Ok(out)
}

#[async_trait]
impl WeatherProvider for OpenMeteoModelProvider {
    fn meta(&self) -> ProviderMeta {
        self.meta.clone()
    }

    async fn fetch(&self, client: &Client, ctx: &FetchContext) -> Result<ProviderForecast> {
        let mut results = fetch_open_meteo_batch(
            client,
            &ctx.city,
            ctx.forecast_days,
            &[(self.meta.clone(), self.model_param)],
        )
        .await?;
        results
            .pop()
            .ok_or_else(|| anyhow!("Empty batch result"))?
            .1
    }
}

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

#[derive(Debug, Clone)]
pub struct HistoricalModelSeries {
    pub model_id: String,
    pub display_name: String,
    pub temp_c: Vec<Option<f64>>,
    pub precip_mm: Vec<Option<f64>>,
    pub wind_ms: Vec<Option<f64>>,
}

#[derive(Debug, Clone)]
pub struct HistoricalDataset {
    pub timestamps: Vec<i64>,
    pub truth_temp: Vec<Option<f64>>,
    pub truth_precip: Vec<Option<f64>>,
    pub truth_wind: Vec<Option<f64>>,
    pub model_series: Vec<HistoricalModelSeries>,
}

pub async fn fetch_historical_dataset(
    client: &Client,
    lat: f64,
    lon: f64,
    start_date: &str,
    end_date: &str,
) -> Result<HistoricalDataset> {
    let models = [
        ("open_meteo_ecmwf", "ECMWF IFS", "ecmwf_ifs025"),
        ("open_meteo_aifs", "ECMWF AIFS (AI)", "ecmwf_aifs025_single"),
        ("open_meteo_gfs", "NOAA GFS", "gfs_seamless"),
        ("open_meteo_icon", "DWD ICON", "icon_seamless"),
        ("open_meteo_jma", "JMA GSM/MSM", "jma_seamless"),
        ("open_meteo_gem", "CMC GEM", "gem_seamless"),
    ];
    let model_list = models.iter().map(|m| m.2).collect::<Vec<_>>().join(",");

    let fc_url = format!(
        "https://historical-forecast-api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&start_date={}&end_date={}&hourly=temperature_2m,precipitation,wind_speed_10m&models={}&wind_speed_unit=ms&timeformat=unixtime",
        lat, lon, start_date, end_date, model_list
    );
    let truth_url = format!(
        "https://archive-api.open-meteo.com/v1/archive?latitude={:.5}&longitude={:.5}&start_date={}&end_date={}&hourly=temperature_2m,precipitation,wind_speed_10m&wind_speed_unit=ms&timeformat=unixtime",
        lat, lon, start_date, end_date
    );

    let (fc_res, tr_res) = tokio::try_join!(
        async {
            let r = client.get(&fc_url).send().await?;
            if !r.status().is_success() {
                return Err(anyhow!("Historical Forecast API HTTP {}", r.status()));
            }
            Ok(r.json::<OpenMeteoResponse>().await?)
        },
        async {
            let r = client.get(&truth_url).send().await?;
            if !r.status().is_success() {
                return Err(anyhow!("Archive Truth API HTTP {}", r.status()));
            }
            Ok(r.json::<OpenMeteoResponse>().await?)
        }
    )?;

    let fc_map = fc_res
        .hourly
        .ok_or_else(|| anyhow!("Historical forecast missing hourly"))?;
    let tr_map = tr_res
        .hourly
        .ok_or_else(|| anyhow!("Archive truth missing hourly"))?;

    let timestamps = extract_i64_series(&tr_map, "time");
    let truth_temp = extract_f64_series(&tr_map, "temperature_2m", "");
    let truth_precip = extract_f64_series(&tr_map, "precipitation", "");
    let truth_wind = extract_f64_series(&tr_map, "wind_speed_10m", "");

    let mut model_series = Vec::new();
    for (id, name, param) in models {
        let t = extract_f64_series(&fc_map, "temperature_2m", param);
        let p = extract_f64_series(&fc_map, "precipitation", param);
        let w = extract_f64_series(&fc_map, "wind_speed_10m", param);
        if t.iter().any(|x| x.is_some()) {
            model_series.push(HistoricalModelSeries {
                model_id: id.to_string(),
                display_name: name.to_string(),
                temp_c: t,
                precip_mm: p,
                wind_ms: w,
            });
        }
    }

    Ok(HistoricalDataset {
        timestamps,
        truth_temp,
        truth_precip,
        truth_wind,
        model_series,
    })
}

/// Fetch ERA5 ground-truth hourly temperatures for reconciling collected forecast_snapshots.
pub async fn fetch_archive_truth_temps(
    client: &Client,
    lat: f64,
    lon: f64,
    start_date: &str,
    end_date: &str,
) -> Result<HashMap<i64, f64>> {
    let url = format!(
        "https://archive-api.open-meteo.com/v1/archive?latitude={:.5}&longitude={:.5}&start_date={}&end_date={}&hourly=temperature_2m&timeformat=unixtime",
        lat, lon, start_date, end_date
    );
    let r = client.get(&url).send().await?;
    if !r.status().is_success() {
        return Err(anyhow!("Archive API HTTP {}", r.status()));
    }
    let parsed: OpenMeteoResponse = r.json().await?;
    let map = parsed.hourly.ok_or_else(|| anyhow!("Archive missing hourly"))?;
    let times = extract_i64_series(&map, "time");
    let temps = extract_f64_series(&map, "temperature_2m", "");
    let mut out = HashMap::new();
    for (i, &ts) in times.iter().enumerate() {
        if let Some(t) = temps.get(i).copied().flatten() {
            out.insert(ts, t);
        }
    }
    Ok(out)
}

/// Fetch a 5x5 spatial weather field (surface OR 850hPa / 500hPa upper-air level)
/// across a map viewport in ONE Open-Meteo multi-point HTTP request.
pub async fn fetch_spatial_field_grid(
    client: &Client,
    south: f64,
    west: f64,
    north: f64,
    east: f64,
    hour_offset: u8,
    level: &str,
) -> Result<SpatialWeatherGrid> {
    let rows = 5usize;
    let cols = 5usize;
    let s = south.clamp(-80.0, 80.0);
    let n = north.clamp(s + 0.5, 85.0);
    let w = west.clamp(-180.0, 179.0);
    let e = east.clamp(w + 0.5, 180.0);

    let norm_level = match level.trim().to_ascii_lowercase().as_str() {
        "850hpa" | "850" => "850hpa",
        "500hpa" | "500" => "500hpa",
        _ => "surface",
    };

    let hourly_vars = match norm_level {
        "850hpa" => "temperature_850hPa,wind_speed_850hPa,wind_direction_850hPa,geopotential_height_850hPa",
        "500hpa" => "temperature_500hPa,wind_speed_500hPa,wind_direction_500hPa,geopotential_height_500hPa",
        _ => "temperature_2m,wind_speed_10m,wind_direction_10m,surface_pressure,precipitation,cloud_cover",
    };

    let mut coords: Vec<(f64, f64)> = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        let lat = s + (n - s) * (r as f64 / (rows - 1) as f64);
        for c in 0..cols {
            let lon = w + (e - w) * (c as f64 / (cols - 1) as f64);
            coords.push((lat, lon));
        }
    }

    let lats_csv = coords
        .iter()
        .map(|(la, _)| format!("{la:.3}"))
        .collect::<Vec<_>>()
        .join(",");
    let lons_csv = coords
        .iter()
        .map(|(_, lo)| format!("{lo:.3}"))
        .collect::<Vec<_>>()
        .join(",");

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lats_csv}&longitude={lons_csv}&hourly={hourly_vars}&wind_speed_unit=ms&forecast_days=3&timeformat=unixtime"
    );

    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Open-Meteo spatial grid HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await?;
    let items: Vec<OpenMeteoResponse> = if val.is_array() {
        serde_json::from_value(val)?
    } else {
        vec![serde_json::from_value(val)?]
    };

    let target_idx = (hour_offset.min(47)) as usize;
    let mut points = Vec::with_capacity(coords.len());
    for (i, (lat, lon)) in coords.into_iter().enumerate() {
        let hourly = items.get(i).and_then(|it| it.hourly.as_ref());
        let pick = |key: &str, fallback: f64| -> f64 {
            hourly
                .and_then(|h| h.get(key))
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.get(target_idx).or_else(|| arr.first()))
                .and_then(|v| v.as_f64())
                .filter(|v| v.is_finite())
                .unwrap_or(fallback)
        };
        let (temp_c, wind_speed_ms, wind_dir_deg, pressure_hpa, precip_mm, cloud_cover_pct, gh_m) =
            match norm_level {
                "850hpa" => (
                    pick("temperature_850hPa", 0.0),
                    pick("wind_speed_850hPa", 8.0),
                    pick("wind_direction_850hPa", 270.0),
                    850.0,
                    0.0,
                    0.0,
                    Some((pick("geopotential_height_850hPa", 1457.0) * 10.0).round() / 10.0),
                ),
                "500hpa" => (
                    pick("temperature_500hPa", -22.0),
                    pick("wind_speed_500hPa", 20.0),
                    pick("wind_direction_500hPa", 275.0),
                    500.0,
                    0.0,
                    0.0,
                    Some((pick("geopotential_height_500hPa", 5560.0) * 10.0).round() / 10.0),
                ),
                _ => (
                    pick("temperature_2m", 10.0),
                    pick("wind_speed_10m", 3.0),
                    pick("wind_direction_10m", 270.0),
                    pick("surface_pressure", 1013.2),
                    pick("precipitation", 0.0),
                    pick("cloud_cover", 0.0),
                    None,
                ),
            };
        points.push(SpatialGridPoint {
            lat: (lat * 1000.0).round() / 1000.0,
            lon: (lon * 1000.0).round() / 1000.0,
            temp_c: (temp_c * 10.0).round() / 10.0,
            wind_speed_ms: (wind_speed_ms * 10.0).round() / 10.0,
            wind_dir_deg: wind_dir_deg.rem_euclid(360.0),
            pressure_hpa: (pressure_hpa * 10.0).round() / 10.0,
            precip_mm: (precip_mm * 100.0).round() / 100.0,
            cloud_cover_pct: cloud_cover_pct.clamp(0.0, 100.0),
            geopotential_height_m: gh_m,
        });
    }

    Ok(SpatialWeatherGrid {
        rows,
        cols,
        south: s,
        west: w,
        north: n,
        east: e,
        forecast_hour_offset: hour_offset.min(47),
        level: norm_level.to_string(),
        points,
    })
}

/// Batch-fetch hourly forecast arrays for multiple coordinates (used by Route Corridor Weather).
pub async fn fetch_batch_coords_hourly(
    client: &Client,
    coords: &[(f64, f64)],
) -> Result<Vec<OpenMeteoResponse>> {
    if coords.is_empty() {
        return Ok(vec![]);
    }
    let lats_csv = coords
        .iter()
        .map(|(la, _)| format!("{la:.4}"))
        .collect::<Vec<_>>()
        .join(",");
    let lons_csv = coords
        .iter()
        .map(|(_, lo)| format!("{lo:.4}"))
        .collect::<Vec<_>>()
        .join(",");
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lats_csv}&longitude={lons_csv}&hourly=temperature_2m,precipitation,precipitation_probability,wind_speed_10m,wind_direction_10m,weather_code&wind_speed_unit=ms&forecast_days=4&timeformat=unixtime"
    );
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Open-Meteo batch coords HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await?;
    if val.is_array() {
        Ok(serde_json::from_value(val)?)
    } else {
        Ok(vec![serde_json::from_value(val)?])
    }
}

fn sorted_quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

/// Pure parser turning an Open-Meteo Ensemble API response (51 ECMWF IFS members) into percentile bands.
pub fn parse_ecmwf_ensemble(parsed: &OpenMeteoResponse) -> Result<EnsembleSnapshot> {
    let hourly = parsed
        .hourly
        .as_ref()
        .ok_or_else(|| anyhow!("ensemble response missing hourly object"))?;
    let times = extract_i64_series(hourly, "time");
    if times.is_empty() {
        return Err(anyhow!("ensemble response has empty time axis"));
    }

    let mut member_arrays: Vec<Vec<Option<f64>>> = hourly
        .iter()
        .filter(|(k, _)| k.starts_with("temperature_2m"))
        .filter_map(|(_, v)| {
            v.as_array()
                .map(|arr| arr.iter().map(|x| x.as_f64()).collect())
        })
        .collect();

    if member_arrays.is_empty() {
        return Err(anyhow!("ensemble response missing temperature_2m members"));
    }
    // Stable ordering isn't required for quantiles, keep all valid members
    member_arrays.shrink_to_fit();

    let mut out_hourly = Vec::with_capacity(times.len());
    let mut max_members = 0usize;
    for (i, &ts) in times.iter().enumerate() {
        let mut vals: Vec<f64> = member_arrays
            .iter()
            .filter_map(|arr| arr.get(i).copied().flatten())
            .filter(|v| v.is_finite())
            .collect();
        if vals.len() < 3 {
            continue;
        }
        vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = vals.len();
        max_members = max_members.max(n);
        let mean = vals.iter().sum::<f64>() / n as f64;
        let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64;
        out_hourly.push(EnsembleHourlySpread {
            timestamp: ts,
            member_count: n,
            p10_c: (sorted_quantile(&vals, 0.10) * 100.0).round() / 100.0,
            p50_c: (sorted_quantile(&vals, 0.50) * 100.0).round() / 100.0,
            p90_c: (sorted_quantile(&vals, 0.90) * 100.0).round() / 100.0,
            std_c: (var.sqrt() * 100.0).round() / 100.0,
        });
    }

    if out_hourly.is_empty() {
        return Err(anyhow!("ensemble response yielded no valid hourly spreads"));
    }

    Ok(EnsembleSnapshot {
        model: "ECMWF IFS ENS".to_string(),
        member_count: max_members,
        hourly: out_hourly,
    })
}

/// Fetch 51-member ECMWF IFS ensemble temperature spread from Open-Meteo Ensemble API (zero-key).
pub async fn fetch_ecmwf_ensemble(
    client: &Client,
    lat: f64,
    lon: f64,
    forecast_days: u8,
) -> Result<EnsembleSnapshot> {
    let days = forecast_days.clamp(1, 7);
    let url = format!(
        "https://ensemble-api.open-meteo.com/v1/ensemble?latitude={:.5}&longitude={:.5}&hourly=temperature_2m&models=ecmwf_ifs025&forecast_days={}&timeformat=unixtime",
        lat, lon, days
    );
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Ensemble API HTTP {}", resp.status()));
    }
    let parsed: OpenMeteoResponse = resp.json().await?;
    parse_ecmwf_ensemble(&parsed)
}

/// Pure parser computing Day 1 / 2 / 3 / 5 lead-time skill decay curves from Open-Meteo Previous Runs API.
pub fn compute_lead_time_curves(hourly: &HashMap<String, Value>) -> Vec<LeadTimeModelCurve> {
    let times = extract_i64_series(hourly, "time");
    if times.is_empty() {
        return vec![];
    }

    let models: [(&str, &str, &str, bool); 4] = [
        ("open_meteo_ecmwf", "ECMWF IFS", "ecmwf_ifs025", false),
        ("open_meteo_aifs", "ECMWF AIFS (AI)", "ecmwf_aifs025_single", true),
        ("open_meteo_gfs", "NOAA GFS", "gfs_seamless", false),
        ("open_meteo_icon", "DWD ICON", "icon_seamless", false),
    ];
    let leads: [u8; 4] = [1, 2, 3, 5];

    // Reference Day-0 analysis truth: prefer median across available models at each hour
    let day0_series: Vec<Vec<Option<f64>>> = models
        .iter()
        .map(|(_, _, param, _)| extract_f64_series(hourly, "temperature_2m", param))
        .collect();
    let truth: Vec<Option<f64>> = (0..times.len())
        .map(|i| {
            let mut vals: Vec<f64> = day0_series
                .iter()
                .filter_map(|s| s.get(i).copied().flatten())
                .filter(|v| v.is_finite())
                .collect();
            if vals.is_empty() {
                None
            } else {
                vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                Some(sorted_quantile(&vals, 0.5))
            }
        })
        .collect();

    let mut curves: Vec<LeadTimeModelCurve> = Vec::new();
    let mut prev_by_model_lead: Vec<Vec<Vec<Option<f64>>>> = Vec::with_capacity(models.len());

    for (id, name, param, is_ai) in models {
        let mut points = Vec::new();
        let mut per_lead = Vec::with_capacity(leads.len());
        for &d in &leads {
            let key = format!("temperature_2m_previous_day{d}");
            let series = extract_f64_series(hourly, &key, param);
            let mut n = 0usize;
            let mut abs_sum = 0.0;
            let mut sq_sum = 0.0;
            let mut bias_sum = 0.0;
            for (i, tr) in truth.iter().enumerate() {
                if let (Some(truth_t), Some(fc_t)) = (*tr, series.get(i).copied().flatten()) {
                    let err = fc_t - truth_t;
                    n += 1;
                    abs_sum += err.abs();
                    sq_sum += err * err;
                    bias_sum += err;
                }
            }
            per_lead.push(series);
            if n > 0 {
                points.push(LeadTimeCurvePoint {
                    lead_days: d,
                    mae_c: (abs_sum / n as f64 * 1000.0).round() / 1000.0,
                    rmse_c: ((sq_sum / n as f64).sqrt() * 1000.0).round() / 1000.0,
                    bias_c: (bias_sum / n as f64 * 1000.0).round() / 1000.0,
                    sample_count: n,
                });
            }
        }
        prev_by_model_lead.push(per_lead);
        if !points.is_empty() {
            curves.push(LeadTimeModelCurve {
                model_id: id.to_string(),
                display_name: name.to_string(),
                is_ai,
                is_fusion: false,
                points,
            });
        }
    }

    // Multi-model median fusion curve across the 4 models at each lead day
    let mut fusion_pts = Vec::new();
    for (li, &d) in leads.iter().enumerate() {
        let mut n = 0usize;
        let mut abs_sum = 0.0;
        let mut sq_sum = 0.0;
        let mut bias_sum = 0.0;
        for (i, tr) in truth.iter().enumerate() {
            let Some(truth_t) = *tr else { continue };
            let mut vals: Vec<f64> = prev_by_model_lead
                .iter()
                .filter_map(|m_leads| m_leads[li].get(i).copied().flatten())
                .filter(|v| v.is_finite())
                .collect();
            if vals.len() >= 2 {
                vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let fc_t = sorted_quantile(&vals, 0.5);
                let err = fc_t - truth_t;
                n += 1;
                abs_sum += err.abs();
                sq_sum += err * err;
                bias_sum += err;
            }
        }
        if n > 0 {
            fusion_pts.push(LeadTimeCurvePoint {
                lead_days: d,
                mae_c: (abs_sum / n as f64 * 1000.0).round() / 1000.0,
                rmse_c: ((sq_sum / n as f64).sqrt() * 1000.0).round() / 1000.0,
                bias_c: (bias_sum / n as f64 * 1000.0).round() / 1000.0,
                sample_count: n,
            });
        }
    }
    if !fusion_pts.is_empty() {
        curves.insert(
            0,
            LeadTimeModelCurve {
                model_id: "fusion_multi_median".to_string(),
                display_name: "Multi-Model Fusion".to_string(),
                is_ai: false,
                is_fusion: true,
                points: fusion_pts,
            },
        );
    }

    curves
}

/// Fetch Day 1/2/3/5 forecast skill decay curves from Open-Meteo Previous Runs API (zero-key).
pub async fn fetch_lead_time_decay(
    client: &Client,
    lat: f64,
    lon: f64,
    past_days: u8,
) -> Result<Vec<LeadTimeModelCurve>> {
    let pd = past_days.clamp(5, 14);
    let url = format!(
        "https://previous-runs-api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&past_days={}&forecast_days=1&hourly=temperature_2m,temperature_2m_previous_day1,temperature_2m_previous_day2,temperature_2m_previous_day3,temperature_2m_previous_day5&models=ecmwf_ifs025,ecmwf_aifs025_single,gfs_seamless,icon_seamless&timeformat=unixtime",
        lat, lon, pd
    );
    let resp = client.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Previous Runs API HTTP {}", resp.status()));
    }
    let parsed: OpenMeteoResponse = resp.json().await?;
    let hourly = parsed
        .hourly
        .ok_or_else(|| anyhow!("Previous Runs API missing hourly object"))?;
    Ok(compute_lead_time_curves(&hourly))
}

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
        cape_j_kg: cape.round(),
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
