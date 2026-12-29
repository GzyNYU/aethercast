use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct City {
    pub id: String,
    pub name: String,
    pub local_name: Option<String>,
    pub country: String,
    pub country_code: String,
    pub admin1: Option<String>,
    pub lat: f64,
    pub lon: f64,
    pub elevation_m: f64,
    pub timezone: String,
    pub group_tag: String,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeatherCategory {
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    FreezingRain,
    Sleet,
    Snow,
    Thunderstorm,
}

impl WeatherCategory {
    pub fn hazard_level(self) -> u8 {
        match self {
            WeatherCategory::Clear | WeatherCategory::PartlyCloudy | WeatherCategory::Cloudy => 0,
            WeatherCategory::Fog | WeatherCategory::Drizzle => 1,
            WeatherCategory::Rain | WeatherCategory::Sleet | WeatherCategory::Snow => 2,
            WeatherCategory::FreezingRain | WeatherCategory::Thunderstorm => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            WeatherCategory::Clear => "晴朗",
            WeatherCategory::PartlyCloudy => "多云",
            WeatherCategory::Cloudy => "阴天",
            WeatherCategory::Fog => "雾/霾",
            WeatherCategory::Drizzle => "毛毛雨",
            WeatherCategory::Rain => "降雨",
            WeatherCategory::FreezingRain => "冻雨",
            WeatherCategory::Sleet => "雨夹雪",
            WeatherCategory::Snow => "降雪",
            WeatherCategory::Thunderstorm => "雷暴",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            WeatherCategory::Clear => "Clear",
            WeatherCategory::PartlyCloudy => "Partly Cloudy",
            WeatherCategory::Cloudy => "Overcast",
            WeatherCategory::Fog => "Fog",
            WeatherCategory::Drizzle => "Drizzle",
            WeatherCategory::Rain => "Rain",
            WeatherCategory::FreezingRain => "Freezing Rain",
            WeatherCategory::Sleet => "Sleet",
            WeatherCategory::Snow => "Snow",
            WeatherCategory::Thunderstorm => "Thunderstorm",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanonicalCondition {
    pub category: WeatherCategory,
    pub intensity: u8,
    pub is_day: bool,
    pub label_zh: String,
    pub label_en: String,
}

impl CanonicalCondition {
    pub fn new(category: WeatherCategory, intensity: u8, is_day: bool) -> Self {
        let clamped = intensity.clamp(1, 4);
        let prefix_zh = match (category, clamped) {
            (WeatherCategory::Rain, 1) => "小雨",
            (WeatherCategory::Rain, 2) => "中雨",
            (WeatherCategory::Rain, 3) => "大雨",
            (WeatherCategory::Rain, 4) => "暴雨",
            (WeatherCategory::Snow, 1) => "小雪",
            (WeatherCategory::Snow, 2) => "中雪",
            (WeatherCategory::Snow, 3) => "大雪",
            (WeatherCategory::Snow, 4) => "暴雪",
            (WeatherCategory::Thunderstorm, 3 | 4) => "强雷暴",
            _ => category.label_zh(),
        };
        let prefix_en = match (category, clamped) {
            (WeatherCategory::Rain, 1) => "Light Rain",
            (WeatherCategory::Rain, 2) => "Moderate Rain",
            (WeatherCategory::Rain, 3) => "Heavy Rain",
            (WeatherCategory::Rain, 4) => "Extreme Rain",
            (WeatherCategory::Snow, 1) => "Light Snow",
            (WeatherCategory::Snow, 2) => "Moderate Snow",
            (WeatherCategory::Snow, 3) => "Heavy Snow",
            (WeatherCategory::Snow, 4) => "Blizzard",
            (WeatherCategory::Thunderstorm, 3 | 4) => "Severe Thunderstorm",
            _ => category.label_en(),
        };
        Self {
            category,
            intensity: clamped,
            is_day,
            label_zh: prefix_zh.to_string(),
            label_en: prefix_en.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyDataPoint {
    pub timestamp: i64,
    pub temp_c: Option<f64>,
    pub humidity_pct: Option<f64>,
    pub pressure_hpa: Option<f64>,
    pub wind_speed_ms: Option<f64>,
    pub wind_dir_deg: Option<f64>,
    pub precip_mm: Option<f64>,
    pub precip_prob_pct: Option<f64>,
    pub uv_index: Option<f64>,
    pub cloud_cover_pct: Option<f64>,
    pub condition: Option<CanonicalCondition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherAlert {
    pub source: String,
    pub event: String,
    pub severity: String,
    pub headline: String,
    pub description: String,
    pub effective_utc: Option<i64>,
    pub expires_utc: Option<i64>,
    #[serde(default)]
    pub geometry_geojson: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderForecast {
    pub provider_id: String,
    pub provider_name: String,
    pub tier: String,
    pub fetched_at_utc: i64,
    pub latency_ms: u64,
    pub grid_elevation_m: Option<f64>,
    pub timezone: Option<String>,
    pub hourly: Vec<HourlyDataPoint>,
    pub alerts: Vec<WeatherAlert>,
    pub from_cache: bool,
    pub stale: bool,
    pub raw_sample: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyAqi {
    pub timestamp: i64,
    pub us_aqi: Option<f64>,
    pub pm2_5: Option<f64>,
    pub pm10: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PollenSnapshot {
    pub alder: Option<f64>,
    pub birch: Option<f64>,
    pub grass: Option<f64>,
    pub mugwort: Option<f64>,
    pub ragweed: Option<f64>,
    pub risk_zh: String,
    pub risk_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AirQualitySnapshot {
    pub us_aqi: Option<f64>,
    pub european_aqi: Option<f64>,
    pub pm2_5: Option<f64>,
    pub pm10: Option<f64>,
    pub ozone: Option<f64>,
    pub no2: Option<f64>,
    pub so2: Option<f64>,
    pub co: Option<f64>,
    pub uv_index: Option<f64>,
    pub category_zh: String,
    pub category_en: String,
    pub pollen: Option<PollenSnapshot>,
    pub hourly: Vec<HourlyAqi>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetarObservation {
    pub icao_id: String,
    pub station_name: Option<String>,
    pub observed_at_utc: i64,
    pub temp_c: Option<f64>,
    pub dew_point_c: Option<f64>,
    pub wind_speed_ms: Option<f64>,
    pub wind_dir_deg: Option<f64>,
    pub altimeter_hpa: Option<f64>,
    pub raw_ob: Option<String>,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
    #[serde(default)]
    pub elevation_m: Option<f64>,
    #[serde(default)]
    pub distance_km: Option<f64>,
    #[serde(default)]
    pub flight_category: Option<String>,
    #[serde(default)]
    pub visibility_m: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundingLevel {
    pub pressure_hpa: u16,
    pub height_m: f64,
    pub temp_c: f64,
    pub dew_point_c: f64,
    pub humidity_pct: f64,
    pub wind_speed_ms: f64,
    pub wind_dir_deg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarineSnapshot {
    pub wave_height_m: f64,
    pub wave_period_s: f64,
    pub wave_direction_deg: f64,
    pub swell_height_m: f64,
    pub swell_period_s: f64,
    pub swell_direction_deg: f64,
    pub sea_surface_temp_c: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Minutely15Point {
    pub timestamp: i64,
    pub precip_mm: f64,
    pub snowfall_cm: f64,
    pub weather_code: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrecipNowcastSummary {
    pub points: Vec<Minutely15Point>,
    pub status: String,
    pub starts_in_min: Option<i32>,
    pub ends_in_min: Option<i32>,
    pub peak_mm_h: f64,
    pub is_snow: bool,
    pub headline_en: String,
    pub headline_zh: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpaceWeatherSnapshot {
    pub kp_index: f64,
    pub geomagnetic_scale: String,
    pub solar_wind_kms: Option<f64>,
    pub aurora_probability_pct: f64,
    pub min_aurora_lat_deg: f64,
    pub observed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankedWeatherWindow {
    pub rank: u8,
    pub score: f64,
    pub start_utc: i64,
    pub end_utc: i64,
    pub start_local: String,
    pub end_local: String,
    pub avg_temp_c: f64,
    pub max_precip_prob_pct: f64,
    pub total_precip_mm: f64,
    pub max_wind_ms: f64,
    pub avg_cloud_pct: f64,
    pub avg_consensus_pct: f64,
    pub reason_en: String,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BestWindowReport {
    pub city_id: String,
    pub city_name: String,
    pub activity: String,
    pub duration_hours: u8,
    pub days_scanned: u8,
    pub generated_at_utc: i64,
    pub windows: Vec<RankedWeatherWindow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClimateAnomaly {
    pub normal_mean_c: f64,
    pub delta_c: f64,
    pub percentile: f64,
    pub baseline_years: u16,
    pub label_en: String,
    pub label_zh: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PwsObservation {
    pub city_id: String,
    pub station_name: String,
    pub observed_at_utc: i64,
    pub temp_c: f64,
    #[serde(default)]
    pub dew_point_c: Option<f64>,
    #[serde(default)]
    pub humidity_pct: Option<f64>,
    #[serde(default)]
    pub wind_speed_ms: Option<f64>,
    #[serde(default)]
    pub pressure_hpa: Option<f64>,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProAtmosphereReport {
    pub city_id: String,
    pub city_name: String,
    pub lat: f64,
    pub lon: f64,
    pub elevation_m: f64,
    pub generated_at_utc: i64,
    pub surface_temp_c: f64,
    pub surface_dew_point_c: f64,
    pub lcl_cloud_base_m: f64,
    pub freezing_level_m: f64,
    pub cape_j_kg: f64,
    pub visibility_m: f64,
    pub flight_category: String,
    pub cloud_low_pct: f64,
    pub cloud_mid_pct: f64,
    pub cloud_high_pct: f64,
    pub stargazing_score: f64,
    pub moon_illumination_pct: f64,
    pub sounding: Vec<SoundingLevel>,
    pub marine: Option<MarineSnapshot>,
    #[serde(default)]
    pub space_weather: Option<SpaceWeatherSnapshot>,
    #[serde(default)]
    pub sounding_indices: Option<SoundingIndices>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NowcastAssimilationMeta {
    pub applied: bool,
    pub station_icao: String,
    pub distance_km: f64,
    pub obs_age_min: f64,
    pub raw_delta_c: f64,
    pub applied_t0_delta_c: f64,
    pub confidence: f64,
    pub decay_tau_hours: f64,
    pub pre_assimilation_temp_c: f64,
    #[serde(default)]
    pub applied_dew_point_delta_c: Option<f64>,
    #[serde(default)]
    pub applied_wind_delta_ms: Option<f64>,
    #[serde(default)]
    pub applied_pressure_delta_hpa: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FusionMode {
    DynamicHuber,
    BaselineMedian,
    SimpleMean,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsensusTier {
    High,
    Moderate,
    Divergent,
}

fn default_one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceContribution {
    pub provider_id: String,
    pub provider_name: String,
    pub raw_temp_c: Option<f64>,
    pub elevation_adjusted_temp_c: Option<f64>,
    pub bias_adjusted_temp_c: Option<f64>,
    pub diurnal_bias_applied_c: f64,
    pub collinearity_discount: f64,
    #[serde(default = "default_one")]
    pub lead_time_factor: f64,
    pub weight: f64,
    pub effective_weight: f64,
    pub mad_z_score: Option<f64>,
    pub is_outlier: bool,
    pub humidity_pct: Option<f64>,
    pub pressure_hpa: Option<f64>,
    pub wind_speed_ms: Option<f64>,
    pub wind_dir_deg: Option<f64>,
    pub precip_mm: Option<f64>,
    pub precip_prob_pct: Option<f64>,
    pub condition: Option<CanonicalCondition>,
    pub latency_ms: u64,
    pub from_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FusedHourlyPoint {
    pub timestamp: i64,
    pub temp_c: f64,
    pub temp_p10: f64,
    pub temp_p25: f64,
    pub temp_p75: f64,
    pub temp_p90: f64,
    pub temp_min: f64,
    pub temp_max: f64,
    pub temp_spread_std: f64,
    /// True uncalibrated v1 baseline median (computed directly on raw source temps!)
    pub temp_baseline_median: f64,
    pub temp_simple_mean: f64,
    pub conformal_scale_applied: f64,
    pub feels_like_c: f64,
    pub dew_point_c: f64,
    pub wet_bulb_c: f64,
    #[serde(default)]
    pub wbgt_c: f64,
    pub vpd_kpa: f64,
    pub humidity_pct: f64,
    pub pressure_hpa: f64,
    pub wind_speed_ms: f64,
    #[serde(default)]
    pub wind_p10_ms: f64,
    #[serde(default)]
    pub wind_p90_ms: f64,
    pub wind_dir_deg: f64,
    pub wind_dir_consensus: f64,
    pub precip_mm: f64,
    pub precip_p10: f64,
    pub precip_p90: f64,
    pub precip_prob_pct: f64,
    pub uv_index: f64,
    pub cloud_cover_pct: f64,
    pub condition: CanonicalCondition,
    pub hazard_preserved: bool,
    pub consensus_score: f64,
    pub consensus_tier: ConsensusTier,
    pub outlier_count: usize,
    pub active_sources: usize,
    pub effective_independent_sources: f64,
    pub contributions: Vec<SourceContribution>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FusedDailySummary {
    pub date: String,
    pub timestamp_utc: i64,
    pub temp_max: f64,
    pub temp_min: f64,
    pub temp_spread_max: f64,
    pub precip_sum_mm: f64,
    pub precip_prob_max: f64,
    pub wind_speed_max: f64,
    pub wind_dir_deg: f64,
    pub humidity_avg: f64,
    pub uv_max: f64,
    pub consensus_avg: f64,
    pub condition: CanonicalCondition,
    pub sunrise_utc: i64,
    pub sunset_utc: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DivergenceAlert {
    pub timestamp: i64,
    pub metric: String,
    pub severity: String,
    pub spread_value: f64,
    pub min_provider: String,
    pub min_value: f64,
    pub max_provider: String,
    pub max_value: f64,
    pub summary_zh: String,
    pub summary_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRunStatus {
    pub provider_id: String,
    pub provider_name: String,
    pub tier: String,
    pub ok: bool,
    pub latency_ms: u64,
    pub from_cache: bool,
    pub stale: bool,
    pub batched: bool,
    pub points_count: usize,
    pub grid_elevation_m: Option<f64>,
    pub weight_used: f64,
    pub bias_correction_c: f64,
    pub has_diurnal_harmonic: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomAlertRule {
    pub id: String,
    pub city_id: String,
    /// "temp_drop_24h" | "precip_prob" | "divergence_spread" | "aqi_high" | "temp_below" | "temp_above"
    pub metric: String,
    pub threshold: f64,
    pub enabled: bool,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggeredCustomAlert {
    pub rule_id: String,
    pub metric: String,
    pub observed_value: f64,
    pub threshold: f64,
    pub message_zh: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnsembleHourlySpread {
    pub timestamp: i64,
    pub member_count: usize,
    pub p10_c: f64,
    pub p50_c: f64,
    pub p90_c: f64,
    pub std_c: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnsembleSnapshot {
    pub model: String,
    pub member_count: usize,
    pub hourly: Vec<EnsembleHourlySpread>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FusedWeatherReport {
    pub city: City,
    pub fetched_at_utc: i64,
    pub is_partial: bool,
    pub active_source_count: usize,
    pub total_enabled_sources: usize,
    pub used_offline_fallback: bool,
    pub has_learned_priors: bool,
    pub current: FusedHourlyPoint,
    pub hourly: Vec<FusedHourlyPoint>,
    pub daily: Vec<FusedDailySummary>,
    pub aqi: Option<AirQualitySnapshot>,
    pub alerts: Vec<WeatherAlert>,
    pub custom_alerts: Vec<TriggeredCustomAlert>,
    pub divergence_alerts: Vec<DivergenceAlert>,
    pub provider_statuses: Vec<ProviderRunStatus>,
    pub metar_observation: Option<MetarObservation>,
    #[serde(default)]
    pub nowcast_assimilation: Option<NowcastAssimilationMeta>,
    #[serde(default)]
    pub ensemble: Option<EnsembleSnapshot>,
    #[serde(default)]
    pub precip_nowcast: Option<PrecipNowcastSummary>,
    #[serde(default)]
    pub climate_anomaly: Option<ClimateAnomaly>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderTelemetry {
    pub provider_id: String,
    pub display_name: String,
    pub description_zh: String,
    pub description_en: String,
    pub tier: String,
    pub enabled: bool,
    pub requires_key: bool,
    pub has_api_key: bool,
    pub masked_api_key: Option<String>,
    pub key_storage_backend: String,
    pub circuit_state: String,
    pub success_count: u64,
    pub failure_count: u64,
    pub cache_hits: u64,
    pub not_modified_304_hits: u64,
    pub batch_coalesced_hits: u64,
    pub avg_latency_ms: f64,
    pub p95_latency_ms: u64,
    pub last_error: Option<String>,
    pub last_success_utc: Option<i64>,
    pub daily_requests: u64,
    pub daily_quota_limit: u64,
    pub base_weight: f64,
    pub last_raw_sample: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfigUpdate {
    pub provider_id: String,
    pub enabled: Option<bool>,
    pub api_key: Option<String>,
    pub base_weight: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadarFrame {
    pub time: i64,
    pub path: String,
    pub tile_url_template: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadarFrames {
    pub host: String,
    pub generated_utc: i64,
    pub past: Vec<RadarFrame>,
    pub nowcast: Vec<RadarFrame>,
    pub satellite: Vec<RadarFrame>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelAccuracyEntry {
    pub model_id: String,
    pub display_name: String,
    pub is_fusion: bool,
    pub sample_count: usize,
    pub mae_temp_c: f64,
    pub rmse_temp_c: f64,
    pub mean_bias_c: f64,
    pub mae_wind_ms: f64,
    pub brier_precip: f64,
    pub crps_temp_c: f64,
    pub skill_vs_median_pct: f64,
    pub learned_weight: f64,
    pub harmonic_b0: f64,
    pub harmonic_b1_cos: f64,
    pub harmonic_b2_sin: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestHourlyPoint {
    pub timestamp: i64,
    pub truth_temp_c: f64,
    pub fused_v2_temp_c: f64,
    pub fused_p10_c: f64,
    pub fused_p90_c: f64,
    pub median_v1_temp_c: f64,
    pub model_temps: std::collections::HashMap<String, f64>,
    pub truth_precip_mm: f64,
    pub fused_precip_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyBiasRow {
    pub model_id: String,
    pub display_name: String,
    pub bias_by_hour: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrecipReliabilityBin {
    pub bin_center_pct: f64,
    pub forecast_mean_pct: f64,
    pub observed_freq_pct: f64,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AblationSummary {
    pub best_single_model: String,
    pub best_single_mae: f64,
    pub v1_median_mae: f64,
    pub v2_dynamic_mae: f64,
    pub v2_crps: f64,
    pub v1_crps: f64,
    pub p10_p90_coverage_pct: f64,
    pub learned_conformal_scale: f64,
    #[serde(default)]
    pub cqr_pad_c: f64,
    pub improvement_vs_v1_pct: f64,
    pub improvement_vs_best_single_pct: f64,
    #[serde(default)]
    pub brier_skill_score_precip: f64,
    #[serde(default)]
    pub calibrated_bss_precip: f64,
    #[serde(default)]
    pub v1_wind_mae_ms: f64,
    #[serde(default)]
    pub v2_wind_mae_ms: f64,
    #[serde(default)]
    pub precip_reliability_bins: Vec<PrecipReliabilityBin>,
    pub summary_zh: String,
    pub summary_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeadTimeCurvePoint {
    pub lead_days: u8,
    pub mae_c: f64,
    pub rmse_c: f64,
    pub bias_c: f64,
    pub sample_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeadTimeModelCurve {
    pub model_id: String,
    pub display_name: String,
    pub is_ai: bool,
    pub is_fusion: bool,
    pub points: Vec<LeadTimeCurvePoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestReport {
    pub city: City,
    pub start_date: String,
    pub end_date: String,
    pub total_hours: usize,
    pub truth_source: String,
    pub leaderboard: Vec<ModelAccuracyEntry>,
    pub hourly_series: Vec<BacktestHourlyPoint>,
    pub bias_by_hour: Vec<HourlyBiasRow>,
    pub ablation: AblationSummary,
    pub weights_updated: bool,
    #[serde(default)]
    pub lead_time_curves: Vec<LeadTimeModelCurve>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeadTimeBucketMetric {
    pub lead_hours: i64,
    pub sample_count: usize,
    pub mae_temp_c: f64,
    pub mean_bias_c: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotVerificationReport {
    pub city_id: String,
    pub total_snapshots_stored: usize,
    pub reconciled_samples: usize,
    pub buckets: Vec<LeadTimeBucketMetric>,
    pub note_zh: String,
    pub note_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityWindow {
    pub activity_id: String,
    pub title_zh: String,
    pub title_en: String,
    pub start_utc: i64,
    pub end_utc: i64,
    pub score: f64,
    pub avg_temp_c: f64,
    pub max_precip_prob: f64,
    pub avg_wind_ms: f64,
    pub avg_consensus: f64,
    pub reason_zh: String,
    pub reason_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripPlanRequest {
    pub city_id: Option<String>,
    /// Optional ad-hoc global location (e.g., searched "Manhattan, New York") without adding to watchlist
    pub custom_city: Option<City>,
    /// Target local date YYYY-MM-DD (empty string -> today)
    #[serde(default)]
    pub target_date: String,
    /// "city_walk" | "running_cycling" | "camping_hiking" | "photography" | "commute_drive" | "outdoor_dining"
    #[serde(default = "default_activity")]
    pub activity: String,
    /// "daytime" | "morning" | "afternoon" | "evening" | "all_24h"
    #[serde(default = "default_time_window")]
    pub time_window: String,
}

fn default_activity() -> String {
    "city_walk".to_string()
}
fn default_time_window() -> String {
    "daytime".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripSubScores {
    pub thermal_comfort: f64,
    pub precip_safety: f64,
    pub wind_comfort: f64,
    pub forecast_certainty: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripPeriodBlock {
    pub period_id: String,
    pub label_zh: String,
    pub label_en: String,
    pub score: f64,
    pub temp_min: f64,
    pub temp_max: f64,
    pub feels_like_avg: f64,
    pub precip_prob_max: f64,
    pub precip_sum_mm: f64,
    pub wind_max_ms: f64,
    pub consensus_avg: f64,
    pub condition: CanonicalCondition,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripHourSlot {
    pub timestamp: i64,
    pub local_hour: u32,
    pub score: f64,
    pub temp_c: f64,
    pub feels_like_c: f64,
    pub temp_p10: f64,
    pub temp_p90: f64,
    pub precip_prob_pct: f64,
    pub precip_mm: f64,
    pub wind_speed_ms: f64,
    pub wind_dir_deg: f64,
    pub consensus_score: f64,
    pub condition: CanonicalCondition,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackingItem {
    pub category: String,
    pub priority: String,
    pub title_zh: String,
    pub title_en: String,
    pub detail_zh: String,
    pub detail_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripRiskFlag {
    pub severity: String,
    pub title_zh: String,
    pub title_en: String,
    pub detail_zh: String,
    pub detail_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripPlanReport {
    pub city: City,
    pub target_date: String,
    pub activity_id: String,
    pub activity_title_zh: String,
    pub activity_title_en: String,
    pub time_window: String,
    pub overall_score: f64,
    pub verdict_tier: String,
    pub verdict_zh: String,
    pub verdict_en: String,
    pub headline_zh: String,
    pub headline_en: String,
    pub sub_scores: TripSubScores,
    pub sunrise_utc: Option<i64>,
    pub sunset_utc: Option<i64>,
    pub best_window: Option<ActivityWindow>,
    pub periods: Vec<TripPeriodBlock>,
    pub hourly_slots: Vec<TripHourSlot>,
    pub packing_checklist: Vec<PackingItem>,
    pub risk_flags: Vec<TripRiskFlag>,
    pub next_72h_windows: Vec<ActivityWindow>,
    pub available_dates: Vec<String>,
    pub generated_at_utc: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourcePrior {
    pub weight: f64,
    pub bias_c: f64,
    /// 24h Fourier diurnal harmonic coefficients: b(h) = b0 + b1*cos(2pi*h/24) + b2*sin(2pi*h/24)
    pub harmonic_b0: f64,
    pub harmonic_b1_cos: f64,
    pub harmonic_b2_sin: f64,
    pub has_harmonic: bool,
    pub conformal_scale: f64,
    #[serde(default)]
    pub cqr_pad_c: f64,
    pub mae_temp_c: Option<f64>,
    pub sample_count: usize,
    pub is_learned: bool,
}

impl SourcePrior {
    /// Evaluate diurnal bias at local hour h in [0, 23].
    pub fn bias_at_hour(&self, local_hour: f64) -> f64 {
        if self.has_harmonic {
            let theta = 2.0 * std::f64::consts::PI * local_hour / 24.0;
            (self.harmonic_b0 + self.harmonic_b1_cos * theta.cos() + self.harmonic_b2_sin * theta.sin())
                .clamp(-4.0, 4.0)
        } else {
            self.bias_c.clamp(-4.0, 4.0)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpatialGridPoint {
    pub lat: f64,
    pub lon: f64,
    pub temp_c: f64,
    pub wind_speed_ms: f64,
    pub wind_dir_deg: f64,
    pub pressure_hpa: f64,
    pub precip_mm: f64,
    pub cloud_cover_pct: f64,
    #[serde(default)]
    pub geopotential_height_m: Option<f64>,
}

fn default_surface_level() -> String {
    "surface".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpatialWeatherGrid {
    pub rows: usize,
    pub cols: usize,
    pub south: f64,
    pub west: f64,
    pub north: f64,
    pub east: f64,
    pub forecast_hour_offset: u8,
    #[serde(default = "default_surface_level")]
    pub level: String,
    pub points: Vec<SpatialGridPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteWeatherRequest {
    pub origin_query: String,
    pub destination_query: String,
    #[serde(default)]
    pub depart_in_hours: u8,
    #[serde(default = "default_route_mode")]
    pub mode: String,
}

fn default_route_mode() -> String {
    "driving".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteWaypointWeather {
    pub index: usize,
    pub progress_pct: f64,
    pub lat: f64,
    pub lon: f64,
    pub eta_utc: i64,
    pub distance_km: f64,
    pub temp_c: f64,
    pub precip_mm: f64,
    pub precip_prob_pct: f64,
    pub wind_speed_ms: f64,
    pub wind_dir_deg: f64,
    pub condition: CanonicalCondition,
    pub risk_level: String,
    pub risk_note_en: String,
    pub risk_note_zh: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteWeatherReport {
    pub origin_name: String,
    pub destination_name: String,
    pub mode: String,
    pub total_distance_km: f64,
    pub total_duration_min: f64,
    pub depart_utc: i64,
    pub safety_score: f64,
    pub verdict_en: String,
    pub verdict_zh: String,
    pub geometry: Vec<[f64; 2]>,
    pub waypoints: Vec<RouteWaypointWeather>,
}

pub fn mask_secret(secret: &str) -> String {
    let trimmed = secret.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 6 {
        "••••••".to_string()
    } else {
        let head: String = chars[..3].iter().collect();
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("{}••••{}", head, tail)
    }
}
