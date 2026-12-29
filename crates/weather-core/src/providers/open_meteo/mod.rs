mod archive;
mod aux_api;
mod ensemble;
mod forecast;
mod pro_nowcast;
mod spatial;

pub use archive::{
    compute_lead_time_curves, fetch_archive_truth_temps, fetch_climate_anomaly,
    fetch_historical_dataset, fetch_lead_time_decay, HistoricalDataset, HistoricalModelSeries,
};
pub use aux_api::{fetch_air_quality, fetch_elevation, search_cities};
pub use ensemble::{fetch_ecmwf_ensemble, parse_ecmwf_ensemble};
pub use forecast::{fetch_open_meteo_batch, parse_model_from_open_meteo};
pub use pro_nowcast::{fetch_minutely15_nowcast, fetch_pro_atmosphere};
pub use spatial::{fetch_batch_coords_hourly, fetch_spatial_field_grid};

use crate::providers::ProviderMeta;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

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

