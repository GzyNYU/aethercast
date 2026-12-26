use crate::physics::{from_met_norway_symbol, is_daytime_utc};
use crate::providers::{FetchContext, ProviderMeta, WeatherProvider};
use crate::resilience::HttpCacheMeta;
use crate::types::{HourlyDataPoint, ProviderForecast};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::json;
use std::time::Instant;

pub struct MetNorwayProvider;

#[derive(Debug, Deserialize)]
struct MetNoResp {
    geometry: Option<MetNoGeometry>,
    properties: Option<MetNoProps>,
}

#[derive(Debug, Deserialize)]
struct MetNoGeometry {
    coordinates: Option<Vec<f64>>,
}

#[derive(Debug, Deserialize)]
struct MetNoProps {
    timeseries: Vec<MetNoEntry>,
}

#[derive(Debug, Deserialize)]
struct MetNoEntry {
    time: String,
    data: MetNoData,
}

#[derive(Debug, Deserialize)]
struct MetNoData {
    instant: MetNoInstant,
    next_1_hours: Option<MetNoPeriod>,
    next_6_hours: Option<MetNoPeriod>,
}

#[derive(Debug, Deserialize)]
struct MetNoInstant {
    details: MetNoInstantDetails,
}

#[derive(Debug, Deserialize)]
struct MetNoInstantDetails {
    air_temperature: Option<f64>,
    relative_humidity: Option<f64>,
    air_pressure_at_sea_level: Option<f64>,
    wind_speed: Option<f64>,
    wind_from_direction: Option<f64>,
    ultraviolet_index_clear_sky: Option<f64>,
    cloud_area_fraction: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct MetNoPeriod {
    summary: Option<MetNoSummary>,
    details: Option<MetNoPeriodDetails>,
}

#[derive(Debug, Deserialize)]
struct MetNoSummary {
    symbol_code: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MetNoPeriodDetails {
    precipitation_amount: Option<f64>,
    probability_of_precipitation: Option<f64>,
}

pub enum MetNorwayFetchOutcome {
    Fresh(Box<ProviderForecast>, HttpCacheMeta),
    NotModified(HttpCacheMeta, u64),
}

fn parse_http_date_utc(raw: &str) -> Option<i64> {
    DateTime::parse_from_rfc2822(raw)
        .ok()
        .map(|d| d.timestamp())
}

impl MetNorwayProvider {
    /// Conditional fetch supporting MET Norway's required `If-Modified-Since` & `Expires` headers
    /// so returning `304 Not Modified` renews cached forecasts with zero payload transfer.
    pub async fn fetch_conditional(
        &self,
        client: &Client,
        ctx: &FetchContext,
        if_modified_since: Option<&str>,
    ) -> Result<MetNorwayFetchOutcome> {
        let start = Instant::now();
        let url = format!(
            "https://api.met.no/weatherapi/locationforecast/2.0/complete?lat={:.4}&lon={:.4}",
            ctx.city.lat, ctx.city.lon
        );

        let mut req = client.get(&url).header(
            reqwest::header::USER_AGENT,
            "AetherCast-WeatherVisualizer/2.2 (https://github.com/aethercast/weather-visualizer-v2)",
        );
        if let Some(ims) = if_modified_since {
            req = req.header(reqwest::header::IF_MODIFIED_SINCE, ims);
        }

        let resp = req.send().await.context("met_norway HTTP request failed")?;
        let latency_ms = start.elapsed().as_millis() as u64;

        let last_modified = resp
            .headers()
            .get(reqwest::header::LAST_MODIFIED)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
            .or_else(|| if_modified_since.map(str::to_string));
        let expires_at_utc = resp
            .headers()
            .get(reqwest::header::EXPIRES)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_http_date_utc);
        let http_meta = HttpCacheMeta {
            last_modified,
            expires_at_utc,
        };

        if resp.status() == StatusCode::NOT_MODIFIED {
            return Ok(MetNorwayFetchOutcome::NotModified(http_meta, latency_ms));
        }

        if !resp.status().is_success() {
            return Err(anyhow!("met_norway HTTP {}", resp.status()));
        }

        let parsed: MetNoResp = resp.json().await.context("met_norway JSON parse failed")?;
        let elev = parsed
            .geometry
            .and_then(|g| g.coordinates)
            .and_then(|c| c.get(2).copied());

        let series = parsed
            .properties
            .map(|p| p.timeseries)
            .unwrap_or_default();

        let cutoff = Utc::now().timestamp() + (ctx.forecast_days as i64) * 86400;
        let mut points = Vec::with_capacity(series.len());

        for entry in series {
            let Ok(dt) = DateTime::parse_from_rfc3339(&entry.time) else {
                continue;
            };
            let ts = dt.timestamp();
            if ts > cutoff {
                break;
            }
            let inst = entry.data.instant.details;
            let (precip, pop, symbol) = if let Some(n1) = entry.data.next_1_hours {
                (
                    n1.details.as_ref().and_then(|d| d.precipitation_amount),
                    n1.details.as_ref().and_then(|d| d.probability_of_precipitation),
                    n1.summary.and_then(|s| s.symbol_code),
                )
            } else if let Some(n6) = entry.data.next_6_hours {
                (
                    n6.details
                        .as_ref()
                        .and_then(|d| d.precipitation_amount)
                        .map(|v| v / 6.0),
                    n6.details.as_ref().and_then(|d| d.probability_of_precipitation),
                    n6.summary.and_then(|s| s.symbol_code),
                )
            } else {
                (None, None, None)
            };

            let is_day = is_daytime_utc(ctx.city.lat, ctx.city.lon, ts);
            let condition = symbol.map(|s| from_met_norway_symbol(&s, is_day));

            points.push(HourlyDataPoint {
                timestamp: ts,
                temp_c: inst.air_temperature,
                humidity_pct: inst.relative_humidity,
                pressure_hpa: inst.air_pressure_at_sea_level,
                wind_speed_ms: inst.wind_speed,
                wind_dir_deg: inst.wind_from_direction,
                precip_mm: precip,
                precip_prob_pct: pop,
                uv_index: inst.ultraviolet_index_clear_sky,
                cloud_cover_pct: inst.cloud_area_fraction,
                condition,
            });
        }

        let sample = json!({
            "elevation_m": elev,
            "points_count": points.len(),
            "expires_at_utc": http_meta.expires_at_utc,
            "last_modified": http_meta.last_modified,
            "first_point": points.first(),
        });

        Ok(MetNorwayFetchOutcome::Fresh(
            Box::new(ProviderForecast {
                provider_id: "met_norway".to_string(),
                provider_name: "MET Norway (Yr)".to_string(),
                tier: "free_official".to_string(),
                fetched_at_utc: Utc::now().timestamp(),
                latency_ms,
                grid_elevation_m: elev,
                timezone: None,
                hourly: points,
                alerts: vec![],
                from_cache: false,
                stale: false,
                raw_sample: Some(sample),
            }),
            http_meta,
        ))
    }
}

#[async_trait]
impl WeatherProvider for MetNorwayProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: "met_norway",
            display_name: "MET Norway (Yr)",
            description_zh: "挪威气象研究所独立官方接口（支持 If-Modified-Since / 304 零流量条件缓存，免 Key）",
            description_en: "Norwegian Meteorological Institute Locationforecast 2.0 (304 conditional caching, zero-key)",
            tier: "free_official",
            requires_key: false,
            default_enabled: true,
            default_weight: 1.25,
            daily_quota_limit: 1500,
        }
    }

    async fn fetch(&self, client: &Client, ctx: &FetchContext) -> Result<ProviderForecast> {
        match self.fetch_conditional(client, ctx, None).await? {
            MetNorwayFetchOutcome::Fresh(pf, _) => Ok(*pf),
            MetNorwayFetchOutcome::NotModified(_, _) => Err(anyhow!("Unexpected 304 without cache")),
        }
    }
}
