export interface City {
  id: string;
  name: string;
  local_name?: string | null;
  country: string;
  country_code: string;
  admin1?: string | null;
  lat: number;
  lon: number;
  elevation_m: number;
  timezone: string;
  group_tag: string;
  sort_order: number;
}

export type WeatherCategory =
  | 'clear'
  | 'partly_cloudy'
  | 'cloudy'
  | 'fog'
  | 'drizzle'
  | 'rain'
  | 'freezing_rain'
  | 'sleet'
  | 'snow'
  | 'thunderstorm';

export interface CanonicalCondition {
  category: WeatherCategory;
  intensity: number;
  is_day: boolean;
  label_zh: string;
  label_en: string;
}

export interface SourceContribution {
  provider_id: string;
  provider_name: string;
  raw_temp_c: number | null;
  elevation_adjusted_temp_c: number | null;
  bias_adjusted_temp_c: number | null;
  diurnal_bias_applied_c: number;
  collinearity_discount: number;
  weight: number;
  effective_weight: number;
  mad_z_score: number | null;
  is_outlier: boolean;
  humidity_pct: number | null;
  pressure_hpa: number | null;
  wind_speed_ms: number | null;
  wind_dir_deg: number | null;
  precip_mm: number | null;
  precip_prob_pct: number | null;
  condition: CanonicalCondition | null;
  latency_ms: number;
  from_cache: boolean;
}

export type ConsensusTier = 'high' | 'moderate' | 'divergent';

export interface FusedHourlyPoint {
  timestamp: number;
  temp_c: number;
  temp_p10: number;
  temp_p25: number;
  temp_p75: number;
  temp_p90: number;
  temp_min: number;
  temp_max: number;
  temp_spread_std: number;
  temp_baseline_median: number;
  temp_simple_mean: number;
  conformal_scale_applied: number;
  feels_like_c: number;
  dew_point_c: number;
  wet_bulb_c: number;
  wbgt_c?: number;
  vpd_kpa: number;
  humidity_pct: number;
  pressure_hpa: number;
  wind_speed_ms: number;
  wind_p10_ms?: number;
  wind_p90_ms?: number;
  wind_dir_deg: number;
  wind_dir_consensus: number;
  precip_mm: number;
  precip_p10: number;
  precip_p90: number;
  precip_prob_pct: number;
  uv_index: number;
  cloud_cover_pct: number;
  condition: CanonicalCondition;
  hazard_preserved: boolean;
  consensus_score: number;
  consensus_tier: ConsensusTier;
  outlier_count: number;
  active_sources: number;
  effective_independent_sources: number;
  contributions: SourceContribution[];
}

export interface FusedDailySummary {
  date: string;
  timestamp_utc: number;
  temp_max: number;
  temp_min: number;
  temp_spread_max: number;
  precip_sum_mm: number;
  precip_prob_max: number;
  wind_speed_max: number;
  wind_dir_deg: number;
  humidity_avg: number;
  uv_max: number;
  consensus_avg: number;
  condition: CanonicalCondition;
  sunrise_utc: number;
  sunset_utc: number;
}

export interface WeatherAlert {
  source: string;
  event: string;
  severity: string;
  headline: string;
  description: string;
  effective_utc: number | null;
  expires_utc: number | null;
  geometry_geojson?: Record<string, unknown> | null;
}

export interface CustomAlertRule {
  id: string;
  city_id: string;
  metric: 'temp_drop_24h' | 'precip_prob' | 'divergence_spread' | 'aqi_high' | 'temp_below' | 'temp_above' | string;
  threshold: number;
  enabled: boolean;
  label: string;
}

export interface TriggeredCustomAlert {
  rule_id: string;
  metric: string;
  observed_value: number;
  threshold: number;
  message_zh: string;
  message_en: string;
}

export interface DivergenceAlert {
  timestamp: number;
  metric: string;
  severity: string;
  spread_value: number;
  min_provider: string;
  min_value: number;
  max_provider: string;
  max_value: number;
  summary_zh: string;
  summary_en: string;
}

export interface HourlyAqi {
  timestamp: number;
  us_aqi: number | null;
  pm2_5: number | null;
  pm10: number | null;
}

export interface PollenSnapshot {
  alder: number | null;
  birch: number | null;
  grass: number | null;
  mugwort: number | null;
  ragweed: number | null;
  risk_zh: string;
  risk_en: string;
}

export interface AirQualitySnapshot {
  us_aqi: number | null;
  european_aqi: number | null;
  pm2_5: number | null;
  pm10: number | null;
  ozone: number | null;
  no2: number | null;
  so2: number | null;
  co: number | null;
  uv_index: number | null;
  category_zh: string;
  category_en: string;
  pollen: PollenSnapshot | null;
  hourly: HourlyAqi[];
}

export interface MetarObservation {
  icao_id: string;
  station_name: string | null;
  observed_at_utc: number;
  temp_c: number | null;
  dew_point_c: number | null;
  wind_speed_ms: number | null;
  wind_dir_deg: number | null;
  altimeter_hpa: number | null;
  raw_ob: string | null;
  lat?: number | null;
  lon?: number | null;
  elevation_m?: number | null;
  distance_km?: number | null;
  flight_category?: string | null;
  visibility_m?: number | null;
}

export interface SoundingLevel {
  pressure_hpa: number;
  height_m: number;
  temp_c: number;
  dew_point_c: number;
  humidity_pct: number;
  wind_speed_ms: number;
  wind_dir_deg: number;
}

export interface MarineSnapshot {
  wave_height_m: number;
  wave_period_s: number;
  wave_direction_deg: number;
  swell_height_m: number;
  swell_period_s: number;
  swell_direction_deg: number;
  sea_surface_temp_c: number | null;
}

export interface Minutely15Point {
  timestamp: number;
  precip_mm: number;
  snowfall_cm: number;
  weather_code: number;
}

export interface PrecipNowcastSummary {
  points: Minutely15Point[];
  status: string;
  starts_in_min: number | null;
  ends_in_min: number | null;
  peak_mm_h: number;
  is_snow: boolean;
  headline_en: string;
  headline_zh: string;
}

export interface SpaceWeatherSnapshot {
  kp_index: number;
  geomagnetic_scale: string;
  solar_wind_kms: number | null;
  aurora_probability_pct: number;
  min_aurora_lat_deg: number;
  observed_at: string;
}

export interface SoundingIndices {
  cape_j_kg: number;
  cin_j_kg: number;
  lfc_hpa: number | null;
  el_hpa: number | null;
  lifted_index: number;
  k_index: number;
  shear_0_1km_ms: number;
  shear_0_6km_ms: number;
  srh_0_3km_m2s2: number;
}

export interface ClimateAnomaly {
  normal_mean_c: number;
  delta_c: number;
  percentile: number;
  baseline_years: number;
  label_en: string;
  label_zh: string;
}

export interface PwsObservation {
  city_id: string;
  station_name: string;
  observed_at_utc: number;
  temp_c: number;
  dew_point_c?: number | null;
  humidity_pct?: number | null;
  wind_speed_ms?: number | null;
  pressure_hpa?: number | null;
  source: string;
}

export interface ProAtmosphereReport {
  city_id: string;
  city_name: string;
  lat: number;
  lon: number;
  elevation_m: number;
  generated_at_utc: number;
  surface_temp_c: number;
  surface_dew_point_c: number;
  lcl_cloud_base_m: number;
  freezing_level_m: number;
  cape_j_kg: number;
  visibility_m: number;
  flight_category: string;
  cloud_low_pct: number;
  cloud_mid_pct: number;
  cloud_high_pct: number;
  stargazing_score: number;
  moon_illumination_pct: number;
  sounding: SoundingLevel[];
  marine: MarineSnapshot | null;
  space_weather?: SpaceWeatherSnapshot | null;
  sounding_indices?: SoundingIndices | null;
}

export interface NowcastAssimilationMeta {
  applied: boolean;
  station_icao: string;
  distance_km: number;
  obs_age_min: number;
  raw_delta_c: number;
  applied_t0_delta_c: number;
  confidence: number;
  decay_tau_hours: number;
  pre_assimilation_temp_c: number;
  applied_dew_point_delta_c?: number | null;
  applied_wind_delta_ms?: number | null;
  applied_pressure_delta_hpa?: number | null;
}

export interface ProviderRunStatus {
  provider_id: string;
  provider_name: string;
  tier: string;
  ok: boolean;
  latency_ms: number;
  from_cache: boolean;
  stale: boolean;
  batched: boolean;
  points_count: number;
  grid_elevation_m: number | null;
  weight_used: number;
  bias_correction_c: number;
  has_diurnal_harmonic: boolean;
  error: string | null;
}

export interface EnsembleHourlySpread {
  timestamp: number;
  member_count: number;
  p10_c: number;
  p50_c: number;
  p90_c: number;
  std_c: number;
}

export interface EnsembleSnapshot {
  model: string;
  member_count: number;
  hourly: EnsembleHourlySpread[];
}

export interface FusedWeatherReport {
  city: City;
  fetched_at_utc: number;
  is_partial: boolean;
  active_source_count: number;
  total_enabled_sources: number;
  used_offline_fallback: boolean;
  has_learned_priors: boolean;
  current: FusedHourlyPoint;
  hourly: FusedHourlyPoint[];
  daily: FusedDailySummary[];
  aqi: AirQualitySnapshot | null;
  alerts: WeatherAlert[];
  custom_alerts: TriggeredCustomAlert[];
  divergence_alerts: DivergenceAlert[];
  provider_statuses: ProviderRunStatus[];
  metar_observation: MetarObservation | null;
  nowcast_assimilation?: NowcastAssimilationMeta | null;
  ensemble?: EnsembleSnapshot | null;
  precip_nowcast?: PrecipNowcastSummary | null;
  climate_anomaly?: ClimateAnomaly | null;
}

export interface ProviderTelemetry {
  provider_id: string;
  display_name: string;
  description_zh: string;
  description_en: string;
  tier: string;
  enabled: boolean;
  requires_key: boolean;
  has_api_key: boolean;
  masked_api_key: string | null;
  key_storage_backend: string;
  circuit_state: string;
  success_count: number;
  failure_count: number;
  cache_hits: number;
  not_modified_304_hits: number;
  batch_coalesced_hits: number;
  avg_latency_ms: number;
  p95_latency_ms: number;
  last_error: string | null;
  last_success_utc: number | null;
  daily_requests: number;
  daily_quota_limit: number;
  base_weight: number;
  last_raw_sample: unknown;
}

export interface ProviderConfigUpdate {
  provider_id: string;
  enabled?: boolean;
  api_key?: string;
  base_weight?: number;
}

export interface RadarFrame {
  time: number;
  path: string;
  tile_url_template: string;
}

export interface RadarFrames {
  host: string;
  generated_utc: number;
  past: RadarFrame[];
  nowcast: RadarFrame[];
  satellite: RadarFrame[];
}

export interface ModelAccuracyEntry {
  model_id: string;
  display_name: string;
  is_fusion: boolean;
  sample_count: number;
  mae_temp_c: number;
  rmse_temp_c: number;
  mean_bias_c: number;
  mae_wind_ms: number;
  brier_precip: number;
  crps_temp_c: number;
  skill_vs_median_pct: number;
  learned_weight: number;
  harmonic_b0: number;
  harmonic_b1_cos: number;
  harmonic_b2_sin: number;
}

export interface BacktestHourlyPoint {
  timestamp: number;
  truth_temp_c: number;
  fused_v2_temp_c: number;
  fused_p10_c: number;
  fused_p90_c: number;
  median_v1_temp_c: number;
  model_temps: Record<string, number>;
  truth_precip_mm: number;
  fused_precip_mm: number;
}

export interface HourlyBiasRow {
  model_id: string;
  display_name: string;
  bias_by_hour: number[];
}

export interface AblationSummary {
  best_single_model: string;
  best_single_mae: number;
  v1_median_mae: number;
  v2_dynamic_mae: number;
  v2_crps: number;
  v1_crps: number;
  p10_p90_coverage_pct: number;
  learned_conformal_scale: number;
  improvement_vs_v1_pct: number;
  improvement_vs_best_single_pct: number;
  brier_skill_score_precip?: number;
  calibrated_bss_precip?: number;
  v1_wind_mae_ms?: number;
  v2_wind_mae_ms?: number;
  precip_reliability_bins?: Array<{
    bin_center_pct: number;
    forecast_mean_pct: number;
    observed_freq_pct: number;
    count: number;
  }>;
  summary_zh: string;
  summary_en: string;
}

export interface LeadTimeCurvePoint {
  lead_days: number;
  mae_c: number;
  rmse_c: number;
  bias_c: number;
  sample_count: number;
}

export interface LeadTimeModelCurve {
  model_id: string;
  display_name: string;
  is_ai: boolean;
  is_fusion: boolean;
  points: LeadTimeCurvePoint[];
}

export interface BacktestReport {
  city: City;
  start_date: string;
  end_date: string;
  total_hours: number;
  truth_source: string;
  leaderboard: ModelAccuracyEntry[];
  hourly_series: BacktestHourlyPoint[];
  bias_by_hour: HourlyBiasRow[];
  ablation: AblationSummary;
  weights_updated: boolean;
  lead_time_curves?: LeadTimeModelCurve[];
}

export interface LeadTimeBucketMetric {
  lead_hours: number;
  sample_count: number;
  mae_temp_c: number;
  mean_bias_c: number;
}

export interface SnapshotVerificationReport {
  city_id: string;
  total_snapshots_stored: number;
  reconciled_samples: number;
  buckets: LeadTimeBucketMetric[];
  note_zh: string;
  note_en: string;
}

export interface ActivityWindow {
  activity_id: string;
  title_zh: string;
  title_en: string;
  start_utc: number;
  end_utc: number;
  score: number;
  avg_temp_c: number;
  max_precip_prob: number;
  avg_wind_ms: number;
  avg_consensus: number;
  reason_zh: string;
  reason_en: string;
}

export interface TripPlanRequest {
  city_id?: string | null;
  custom_city?: City | null;
  target_date: string;
  activity: 'city_walk' | 'running_cycling' | 'camping_hiking' | 'photography' | 'commute_drive' | 'outdoor_dining' | string;
  time_window: 'daytime' | 'morning' | 'afternoon' | 'evening' | 'all_24h' | string;
}

export interface TripSubScores {
  thermal_comfort: number;
  precip_safety: number;
  wind_comfort: number;
  forecast_certainty: number;
}

export interface TripPeriodBlock {
  period_id: string;
  label_zh: string;
  label_en: string;
  score: number;
  temp_min: number;
  temp_max: number;
  feels_like_avg: number;
  precip_prob_max: number;
  precip_sum_mm: number;
  wind_max_ms: number;
  consensus_avg: number;
  condition: CanonicalCondition;
}

export interface TripHourSlot {
  timestamp: number;
  local_hour: number;
  score: number;
  temp_c: number;
  feels_like_c: number;
  temp_p10: number;
  temp_p90: number;
  precip_prob_pct: number;
  precip_mm: number;
  wind_speed_ms: number;
  wind_dir_deg: number;
  consensus_score: number;
  condition: CanonicalCondition;
}

export interface PackingItem {
  category: string;
  priority: string;
  title_zh: string;
  title_en: string;
  detail_zh: string;
  detail_en: string;
}

export interface TripRiskFlag {
  severity: string;
  title_zh: string;
  title_en: string;
  detail_zh: string;
  detail_en: string;
}

export interface TripPlanReport {
  city: City;
  target_date: string;
  activity_id: string;
  activity_title_zh: string;
  activity_title_en: string;
  time_window: string;
  overall_score: number;
  verdict_tier: string;
  verdict_zh: string;
  verdict_en: string;
  headline_zh: string;
  headline_en: string;
  sub_scores: TripSubScores;
  sunrise_utc: number | null;
  sunset_utc: number | null;
  best_window: ActivityWindow | null;
  periods: TripPeriodBlock[];
  hourly_slots: TripHourSlot[];
  packing_checklist: PackingItem[];
  risk_flags: TripRiskFlag[];
  next_72h_windows: ActivityWindow[];
  available_dates: string[];
  generated_at_utc: number;
}

export interface SpatialGridPoint {
  lat: number;
  lon: number;
  temp_c: number;
  wind_speed_ms: number;
  wind_dir_deg: number;
  pressure_hpa: number;
  precip_mm: number;
  cloud_cover_pct: number;
  geopotential_height_m?: number | null;
}

export type AtmosphericLevel = 'surface' | '850hpa' | '500hpa';

export interface SpatialWeatherGrid {
  rows: number;
  cols: number;
  south: number;
  west: number;
  north: number;
  east: number;
  forecast_hour_offset: number;
  level?: AtmosphericLevel | string;
  points: SpatialGridPoint[];
}

export interface RouteWeatherRequest {
  origin_query: string;
  destination_query: string;
  depart_in_hours: number;
  mode: 'driving' | 'cycling' | string;
}

export interface RouteWaypointWeather {
  index: number;
  progress_pct: number;
  lat: number;
  lon: number;
  eta_utc: number;
  distance_km: number;
  temp_c: number;
  precip_mm: number;
  precip_prob_pct: number;
  wind_speed_ms: number;
  wind_dir_deg: number;
  condition: CanonicalCondition;
  risk_level: 'low' | 'moderate' | 'high' | string;
  risk_note_en: string;
  risk_note_zh: string;
}

export interface RouteWeatherReport {
  origin_name: string;
  destination_name: string;
  mode: string;
  total_distance_km: number;
  total_duration_min: number;
  depart_utc: number;
  safety_score: number;
  verdict_en: string;
  verdict_zh: string;
  geometry: [number, number][];
  waypoints: RouteWaypointWeather[];
}

export interface RankedWeatherWindow {
  rank: number;
  score: number;
  start_utc: number;
  end_utc: number;
  start_local: string;
  end_local: string;
  avg_temp_c: number;
  max_precip_prob_pct: number;
  total_precip_mm: number;
  max_wind_ms: number;
  avg_cloud_pct: number;
  avg_consensus_pct: number;
  reason_en: string;
  reason_zh: string;
}

export interface BestWindowReport {
  city_id: string;
  city_name: string;
  activity: string;
  duration_hours: number;
  days_scanned: number;
  generated_at_utc: number;
  windows: RankedWeatherWindow[];
}

export type UnitSystem = 'metric' | 'imperial' | 'scientific';
export type Lang = 'zh' | 'en';
export type ActiveView = 'cockpit' | 'map' | 'compare' | 'backtest' | 'planner' | 'pro' | 'telemetry';
