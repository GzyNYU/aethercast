use crate::physics::{from_owm_id, from_qweather_icon, from_weatherapi_code, is_daytime_utc};
use crate::providers::{FetchContext, ProviderMeta, WeatherProvider};
use crate::types::{HourlyDataPoint, ProviderForecast, WeatherAlert};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Instant;

// ---------------------------------------------------------------------------
// 1. OpenWeatherMap (One Call 3.0 with automatic fallback to 2.5 Forecast)
// ---------------------------------------------------------------------------
pub struct OpenWeatherMapProvider;

#[derive(Debug, Deserialize)]
struct OwmOneCallResp {
    timezone: Option<String>,
    hourly: Option<Vec<OwmHourlyItem>>,
    alerts: Option<Vec<OwmAlertItem>>,
}

#[derive(Debug, Deserialize)]
struct OwmHourlyItem {
    dt: i64,
    temp: Option<f64>,
    humidity: Option<f64>,
    pressure: Option<f64>,
    wind_speed: Option<f64>,
    wind_deg: Option<f64>,
    pop: Option<f64>,
    uvi: Option<f64>,
    clouds: Option<f64>,
    rain: Option<OwmPrecipObj>,
    snow: Option<OwmPrecipObj>,
    weather: Option<Vec<OwmWeatherTag>>,
}

#[derive(Debug, Deserialize)]
struct OwmPrecipObj {
    #[serde(rename = "1h")]
    one_h: Option<f64>,
    #[serde(rename = "3h")]
    three_h: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct OwmWeatherTag {
    id: i32,
}

#[derive(Debug, Deserialize)]
struct OwmAlertItem {
    sender_name: Option<String>,
    event: Option<String>,
    start: Option<i64>,
    end: Option<i64>,
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OwmForecast25Resp {
    list: Option<Vec<Owm25Item>>,
}

#[derive(Debug, Deserialize)]
struct Owm25Item {
    dt: i64,
    main: Option<Owm25Main>,
    wind: Option<Owm25Wind>,
    clouds: Option<Owm25Clouds>,
    pop: Option<f64>,
    rain: Option<OwmPrecipObj>,
    snow: Option<OwmPrecipObj>,
    weather: Option<Vec<OwmWeatherTag>>,
}

#[derive(Debug, Deserialize)]
struct Owm25Main {
    temp: Option<f64>,
    humidity: Option<f64>,
    pressure: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct Owm25Wind {
    speed: Option<f64>,
    deg: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct Owm25Clouds {
    all: Option<f64>,
}

#[async_trait]
impl WeatherProvider for OpenWeatherMapProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: "openweathermap",
            display_name: "OpenWeatherMap",
            description_zh: "兼容原版 OpenWeatherMap（自动优先 One Call 3.0，免费 Key 自动回退 2.5 Forecast）",
            description_en: "OpenWeatherMap One Call 3.0 with automatic fallback to 2.5 Forecast (optional API Key)",
            tier: "key_plugin",
            requires_key: true,
            default_enabled: false,
            default_weight: 1.15,
            daily_quota_limit: 1000,
        }
    }

    async fn fetch(&self, client: &Client, ctx: &FetchContext) -> Result<ProviderForecast> {
        let key = ctx
            .api_key
            .as_deref()
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| anyhow!("OpenWeatherMap API Key not configured"))?;
        let start = Instant::now();

        let oc_url = format!(
            "https://api.openweathermap.org/data/3.0/onecall?lat={:.5}&lon={:.5}&appid={}&units=metric&exclude=minutely",
            ctx.city.lat, ctx.city.lon, key
        );
        let oc_resp = client.get(&oc_url).send().await;
        if let Ok(r) = oc_resp {
            if r.status().is_success() {
                let parsed: OwmOneCallResp = r.json().await?;
                let points: Vec<HourlyDataPoint> = parsed
                    .hourly
                    .unwrap_or_default()
                    .into_iter()
                    .map(|h| {
                        let precip = h
                            .rain
                            .and_then(|x| x.one_h)
                            .unwrap_or(0.0)
                            + h.snow.and_then(|x| x.one_h).unwrap_or(0.0);
                        let is_day = is_daytime_utc(ctx.city.lat, ctx.city.lon, h.dt);
                        let cond = h
                            .weather
                            .and_then(|w| w.first().map(|t| from_owm_id(t.id, is_day)));
                        HourlyDataPoint {
                            timestamp: h.dt,
                            temp_c: h.temp,
                            humidity_pct: h.humidity,
                            pressure_hpa: h.pressure,
                            wind_speed_ms: h.wind_speed,
                            wind_dir_deg: h.wind_deg,
                            precip_mm: Some(precip),
                            precip_prob_pct: h.pop.map(|p| p * 100.0),
                            uv_index: h.uvi,
                            cloud_cover_pct: h.clouds,
                            condition: cond,
                        }
                    })
                    .collect();
                let alerts: Vec<WeatherAlert> = parsed
                    .alerts
                    .unwrap_or_default()
                    .into_iter()
                    .map(|a| WeatherAlert {
                        source: a.sender_name.unwrap_or_else(|| "OpenWeatherMap".to_string()),
                        event: a.event.clone().unwrap_or_else(|| "Weather Alert".to_string()),
                        severity: "Moderate".to_string(),
                        headline: a.event.unwrap_or_default(),
                        description: a.description.unwrap_or_default(),
                        effective_utc: a.start,
                        expires_utc: a.end,
                        geometry_geojson: None,
                    })
                    .collect();
                return Ok(ProviderForecast {
                    provider_id: "openweathermap".to_string(),
                    provider_name: "OpenWeatherMap".to_string(),
                    tier: "key_plugin".to_string(),
                    fetched_at_utc: Utc::now().timestamp(),
                    latency_ms: start.elapsed().as_millis() as u64,
                    grid_elevation_m: None,
                    timezone: parsed.timezone,
                    raw_sample: Some(json!({"api": "onecall_3.0", "points": points.len()})),
                    hourly: points,
                    alerts,
                    from_cache: false,
                    stale: false,
                });
            }
        }

        // Fallback to free 5-day / 3-hour 2.5 Forecast endpoint
        let f25_url = format!(
            "https://api.openweathermap.org/data/2.5/forecast?lat={:.5}&lon={:.5}&appid={}&units=metric",
            ctx.city.lat, ctx.city.lon, key
        );
        let r25 = client.get(&f25_url).send().await?;
        if !r25.status().is_success() {
            return Err(anyhow!("OpenWeatherMap HTTP {}", r25.status()));
        }
        let parsed: OwmForecast25Resp = r25.json().await?;
        let points: Vec<HourlyDataPoint> = parsed
            .list
            .unwrap_or_default()
            .into_iter()
            .map(|it| {
                let precip_3h = it.rain.and_then(|r| r.three_h).unwrap_or(0.0)
                    + it.snow.and_then(|s| s.three_h).unwrap_or(0.0);
                let is_day = is_daytime_utc(ctx.city.lat, ctx.city.lon, it.dt);
                let cond = it
                    .weather
                    .and_then(|w| w.first().map(|t| from_owm_id(t.id, is_day)));
                HourlyDataPoint {
                    timestamp: it.dt,
                    temp_c: it.main.as_ref().and_then(|m| m.temp),
                    humidity_pct: it.main.as_ref().and_then(|m| m.humidity),
                    pressure_hpa: it.main.as_ref().and_then(|m| m.pressure),
                    wind_speed_ms: it.wind.as_ref().and_then(|w| w.speed),
                    wind_dir_deg: it.wind.as_ref().and_then(|w| w.deg),
                    precip_mm: Some(precip_3h / 3.0),
                    precip_prob_pct: it.pop.map(|p| p * 100.0),
                    uv_index: None,
                    cloud_cover_pct: it.clouds.and_then(|c| c.all),
                    condition: cond,
                }
            })
            .collect();

        Ok(ProviderForecast {
            provider_id: "openweathermap".to_string(),
            provider_name: "OpenWeatherMap".to_string(),
            tier: "key_plugin".to_string(),
            fetched_at_utc: Utc::now().timestamp(),
            latency_ms: start.elapsed().as_millis() as u64,
            grid_elevation_m: None,
            timezone: None,
            raw_sample: Some(json!({"api": "forecast_2.5", "points": points.len()})),
            hourly: points,
            alerts: vec![],
            from_cache: false,
            stale: false,
        })
    }
}

// ---------------------------------------------------------------------------
// 2. WeatherAPI.com
// ---------------------------------------------------------------------------
pub struct WeatherApiProvider;

#[derive(Debug, Deserialize)]
struct WaResp {
    location: Option<WaLocation>,
    forecast: Option<WaForecast>,
    alerts: Option<WaAlerts>,
}

#[derive(Debug, Deserialize)]
struct WaLocation {
    tz_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WaForecast {
    forecastday: Vec<WaForecastDay>,
}

#[derive(Debug, Deserialize)]
struct WaForecastDay {
    hour: Vec<WaHour>,
}

#[derive(Debug, Deserialize)]
struct WaHour {
    time_epoch: i64,
    temp_c: Option<f64>,
    humidity: Option<f64>,
    pressure_mb: Option<f64>,
    wind_kph: Option<f64>,
    wind_degree: Option<f64>,
    precip_mm: Option<f64>,
    chance_of_rain: Option<f64>,
    chance_of_snow: Option<f64>,
    uv: Option<f64>,
    cloud: Option<f64>,
    is_day: Option<i32>,
    condition: Option<WaCond>,
}

#[derive(Debug, Deserialize)]
struct WaCond {
    code: i32,
}

#[derive(Debug, Deserialize)]
struct WaAlerts {
    alert: Option<Vec<WaAlertItem>>,
}

#[derive(Debug, Deserialize)]
struct WaAlertItem {
    event: Option<String>,
    severity: Option<String>,
    headline: Option<String>,
    desc: Option<String>,
}

#[async_trait]
impl WeatherProvider for WeatherApiProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: "weatherapi",
            display_name: "WeatherAPI.com",
            description_zh: "兼容原版 WeatherAPI.com（支持逐小时预报与灾害预警，需配置 Key）",
            description_en: "WeatherAPI.com hourly forecast & alerts (optional API Key)",
            tier: "key_plugin",
            requires_key: true,
            default_enabled: false,
            default_weight: 1.15,
            daily_quota_limit: 1000,
        }
    }

    async fn fetch(&self, client: &Client, ctx: &FetchContext) -> Result<ProviderForecast> {
        let key = ctx
            .api_key
            .as_deref()
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| anyhow!("WeatherAPI Key not configured"))?;
        let start = Instant::now();
        let days = ctx.forecast_days.clamp(1, 7);
        let url = format!(
            "https://api.weatherapi.com/v1/forecast.json?key={}&q={:.5},{:.5}&days={}&aqi=no&alerts=yes",
            key, ctx.city.lat, ctx.city.lon, days
        );
        let resp = client.get(&url).send().await.context("weatherapi HTTP failed")?;
        if !resp.status().is_success() {
            return Err(anyhow!("WeatherAPI HTTP {}", resp.status()));
        }
        let parsed: WaResp = resp.json().await?;
        let mut points = Vec::new();
        if let Some(fc) = parsed.forecast {
            for day in fc.forecastday {
                for h in day.hour {
                    let is_day = h
                        .is_day
                        .map(|v| v == 1)
                        .unwrap_or_else(|| is_daytime_utc(ctx.city.lat, ctx.city.lon, h.time_epoch));
                    let pop = match (h.chance_of_rain, h.chance_of_snow) {
                        (Some(r), Some(s)) => Some(r.max(s)),
                        (Some(r), None) => Some(r),
                        (None, Some(s)) => Some(s),
                        _ => None,
                    };
                    points.push(HourlyDataPoint {
                        timestamp: h.time_epoch,
                        temp_c: h.temp_c,
                        humidity_pct: h.humidity,
                        pressure_hpa: h.pressure_mb,
                        wind_speed_ms: h.wind_kph.map(|k| k / 3.6),
                        wind_dir_deg: h.wind_degree,
                        precip_mm: h.precip_mm,
                        precip_prob_pct: pop,
                        uv_index: h.uv,
                        cloud_cover_pct: h.cloud,
                        condition: h.condition.map(|c| from_weatherapi_code(c.code, is_day)),
                    });
                }
            }
        }
        let alerts: Vec<WeatherAlert> = parsed
            .alerts
            .and_then(|a| a.alert)
            .unwrap_or_default()
            .into_iter()
            .map(|a| WeatherAlert {
                source: "WeatherAPI".to_string(),
                event: a.event.unwrap_or_else(|| "Alert".to_string()),
                severity: a.severity.unwrap_or_else(|| "Moderate".to_string()),
                headline: a.headline.unwrap_or_default(),
                description: a.desc.unwrap_or_default(),
                effective_utc: None,
                expires_utc: None,
                geometry_geojson: None,
            })
            .collect();

        Ok(ProviderForecast {
            provider_id: "weatherapi".to_string(),
            provider_name: "WeatherAPI.com".to_string(),
            tier: "key_plugin".to_string(),
            fetched_at_utc: Utc::now().timestamp(),
            latency_ms: start.elapsed().as_millis() as u64,
            grid_elevation_m: None,
            timezone: parsed.location.and_then(|l| l.tz_id),
            raw_sample: Some(json!({"points": points.len(), "alerts": alerts.len()})),
            hourly: points,
            alerts,
            from_cache: false,
            stale: false,
        })
    }
}

// ---------------------------------------------------------------------------
// 3. QWeather (和风天气 — China high-resolution gridded + Chinese alerts)
// ---------------------------------------------------------------------------
pub struct QWeatherProvider;

#[derive(Debug, Deserialize)]
struct QwResp {
    code: Option<String>,
    hourly: Option<Vec<QwHour>>,
}

#[derive(Debug, Deserialize)]
struct QwHour {
    #[serde(rename = "fxTime")]
    fx_time: String,
    temp: Option<String>,
    icon: Option<String>,
    #[serde(rename = "wind360")]
    wind360: Option<String>,
    #[serde(rename = "windSpeed")]
    wind_speed: Option<String>,
    humidity: Option<String>,
    pop: Option<String>,
    precip: Option<String>,
    pressure: Option<String>,
    cloud: Option<String>,
}

fn parse_str_f64(s: Option<String>) -> Option<f64> {
    s.and_then(|v| v.parse::<f64>().ok())
}

#[async_trait]
impl WeatherProvider for QWeatherProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: "qweather",
            display_name: "和风天气 QWeather",
            description_zh: "中国国内高精度格点预报与官方中文预警（支持免费开发 Key 或自定义 Host: key@host）",
            description_en: "QWeather high-resolution China & global gridded forecast + official CN alerts (optional API Key)",
            tier: "key_plugin",
            requires_key: true,
            default_enabled: false,
            default_weight: 1.30,
            daily_quota_limit: 1000,
        }
    }

    async fn fetch(&self, client: &Client, ctx: &FetchContext) -> Result<ProviderForecast> {
        let raw_key = ctx
            .api_key
            .as_deref()
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| anyhow!("QWeather API Key not configured"))?;
        let start = Instant::now();

        // Allow "KEY" (defaults to devapi.qweather.com) or "KEY@your-custom-host.qweatherapi.com"
        let (key, host) = match raw_key.split_once('@') {
            Some((k, h)) => (k.trim(), h.trim().trim_start_matches("https://").trim_end_matches('/')),
            None => (raw_key.trim(), "devapi.qweather.com"),
        };

        let loc = format!("{:.2},{:.2}", ctx.city.lon, ctx.city.lat);
        let url = format!("https://{}/v7/weather/72h?location={}", host, loc);
        let resp = client
            .get(&url)
            .header("X-QW-Api-Key", key)
            .send()
            .await
            .context("qweather HTTP failed")?;
        if !resp.status().is_success() {
            return Err(anyhow!("QWeather HTTP {}", resp.status()));
        }
        let parsed: QwResp = resp.json().await?;
        if parsed.code.as_deref() != Some("200") {
            return Err(anyhow!("QWeather code {:?}", parsed.code));
        }
        let mut points = Vec::new();
        for h in parsed.hourly.unwrap_or_default() {
            let Ok(dt) = DateTime::parse_from_rfc3339(&h.fx_time) else {
                continue;
            };
            let ts = dt.timestamp();
            let is_day = is_daytime_utc(ctx.city.lat, ctx.city.lon, ts);
            points.push(HourlyDataPoint {
                timestamp: ts,
                temp_c: parse_str_f64(h.temp),
                humidity_pct: parse_str_f64(h.humidity),
                pressure_hpa: parse_str_f64(h.pressure),
                wind_speed_ms: parse_str_f64(h.wind_speed).map(|kph| kph / 3.6),
                wind_dir_deg: parse_str_f64(h.wind360),
                precip_mm: parse_str_f64(h.precip),
                precip_prob_pct: parse_str_f64(h.pop),
                uv_index: None,
                cloud_cover_pct: parse_str_f64(h.cloud),
                condition: h.icon.map(|ic| from_qweather_icon(&ic, is_day)),
            });
        }

        // Also opportunistically fetch official Chinese warnings
        let warn_url = format!("https://{}/v7/warning/now?location={}", host, loc);
        let mut alerts = Vec::new();
        if let Ok(wr) = client.get(&warn_url).header("X-QW-Api-Key", key).send().await {
            if let Ok(v) = wr.json::<Value>().await {
                if let Some(arr) = v.get("warning").and_then(|w| w.as_array()) {
                    for item in arr {
                        alerts.push(WeatherAlert {
                            source: "和风天气 / 中国气象局".to_string(),
                            event: item.get("typeName").and_then(|x| x.as_str()).unwrap_or("气象预警").to_string(),
                            severity: item.get("level").and_then(|x| x.as_str()).unwrap_or("Moderate").to_string(),
                            headline: item.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            description: item.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            effective_utc: item.get("startTime").and_then(|x| x.as_str()).and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp()),
                            expires_utc: item.get("endTime").and_then(|x| x.as_str()).and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp()),
                            geometry_geojson: None,
                        });
                    }
                }
            }
        }

        Ok(ProviderForecast {
            provider_id: "qweather".to_string(),
            provider_name: "和风天气 QWeather".to_string(),
            tier: "key_plugin".to_string(),
            fetched_at_utc: Utc::now().timestamp(),
            latency_ms: start.elapsed().as_millis() as u64,
            grid_elevation_m: None,
            timezone: Some("Asia/Shanghai".to_string()),
            raw_sample: Some(json!({"points": points.len(), "alerts": alerts.len()})),
            hourly: points,
            alerts,
            from_cache: false,
            stale: false,
        })
    }
}
