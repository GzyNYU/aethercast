pub mod aux_feeds;
pub mod commercial;
pub mod met_norway;
pub mod open_meteo;

use crate::types::{City, ProviderForecast};
use anyhow::Result;
use async_trait::async_trait;
use reqwest::Client;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct ProviderMeta {
    pub id: &'static str,
    pub display_name: &'static str,
    pub description_zh: &'static str,
    pub description_en: &'static str,
    pub tier: &'static str,
    pub requires_key: bool,
    pub default_enabled: bool,
    pub default_weight: f64,
    pub daily_quota_limit: u64,
}

#[derive(Debug, Clone)]
pub struct FetchContext {
    pub city: City,
    pub api_key: Option<String>,
    pub forecast_days: u8,
}

#[async_trait]
pub trait WeatherProvider: Send + Sync {
    fn meta(&self) -> ProviderMeta;
    async fn fetch(&self, client: &Client, ctx: &FetchContext) -> Result<ProviderForecast>;
}

/// Build the full pluggable provider registry:
/// - 6 zero-key out-of-the-box independent NWP & meteorological sources
/// - 3 pluggable commercial/user-key sources (OpenWeatherMap, WeatherAPI, QWeather)
pub fn build_default_providers() -> Vec<Arc<dyn WeatherProvider>> {
    vec![
        Arc::new(open_meteo::OpenMeteoModelProvider::ecmwf()),
        Arc::new(open_meteo::OpenMeteoModelProvider::ecmwf_aifs()),
        Arc::new(open_meteo::OpenMeteoModelProvider::gfs()),
        Arc::new(open_meteo::OpenMeteoModelProvider::icon()),
        Arc::new(open_meteo::OpenMeteoModelProvider::jma()),
        Arc::new(open_meteo::OpenMeteoModelProvider::gem()),
        Arc::new(open_meteo::OpenMeteoModelProvider::hrrr()),
        Arc::new(open_meteo::OpenMeteoModelProvider::arome()),
        Arc::new(open_meteo::OpenMeteoModelProvider::ukmo()),
        Arc::new(met_norway::MetNorwayProvider),
        Arc::new(commercial::OpenWeatherMapProvider),
        Arc::new(commercial::WeatherApiProvider),
        Arc::new(commercial::QWeatherProvider),
    ]
}
