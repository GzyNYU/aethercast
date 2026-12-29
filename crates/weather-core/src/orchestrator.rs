use crate::backtest::{reconcile_city_snapshots, run_historical_backtest};
use crate::fusion::{apply_metar_nowcast_assimilation, evaluate_custom_rules, fuse_forecasts};
use crate::planner::{build_trip_plan, find_best_weather_windows as compute_best_windows};
use crate::providers::aux_feeds::{
    fetch_global_alerts, fetch_nearest_metar, fetch_rainviewer_frames,
};
use crate::providers::met_norway::{MetNorwayFetchOutcome, MetNorwayProvider};
use crate::providers::open_meteo::{
    fetch_air_quality, fetch_climate_anomaly, fetch_ecmwf_ensemble, fetch_elevation,
    fetch_minutely15_nowcast, fetch_open_meteo_batch, fetch_pro_atmosphere,
    fetch_spatial_field_grid, model_param_for_provider_id, regional_model_applies, search_cities,
};
use crate::providers::{build_default_providers, FetchContext, ProviderMeta, WeatherProvider};
use crate::resilience::ResilienceHub;
use crate::route::build_route_weather_report;
use crate::storage::Storage;
use crate::types::{
    mask_secret, BacktestReport, BestWindowReport, City, ClimateAnomaly, CustomAlertRule,
    FusedWeatherReport, MetarObservation, ProAtmosphereReport, ProviderConfigUpdate,
    ProviderForecast, ProviderRunStatus, ProviderTelemetry, PwsObservation, RadarFrames,
    RouteWeatherReport, RouteWeatherRequest, SnapshotVerificationReport, SpatialWeatherGrid,
    TriggeredCustomAlert, TripPlanReport, TripPlanRequest,
};
use anyhow::{anyhow, Result};
use chrono::Utc;
use futures::stream::{FuturesUnordered, StreamExt};
use parking_lot::Mutex;
use reqwest::Client;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const FRESH_CACHE_TTL_SECS: i64 = 600;
const CLIMATE_CACHE_TTL_SECS: i64 = 86_400;

pub struct WeatherEngine {
    pub client: Client,
    pub storage: Arc<Storage>,
    pub resilience: Arc<ResilienceHub>,
    pub providers: Vec<Arc<dyn WeatherProvider>>,
    climate_cache: Mutex<HashMap<String, (i64, ClimateAnomaly)>>,
}

impl WeatherEngine {
    pub fn new_default() -> Result<Self> {
        let db_path = std::env::var("AETHERCAST_DB_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                dirs::data_local_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("aethercast")
                    .join("weather_v2.db")
            });
        Self::new_with_db_path(db_path)
    }

    pub fn new_with_db_path<P: AsRef<std::path::Path>>(db_path: P) -> Result<Self> {
        Self::with_storage(Storage::open(db_path)?)
    }

    pub fn new_in_memory() -> Result<Self> {
        Self::with_storage(Storage::open_in_memory()?)
    }

    pub fn with_storage(storage: Storage) -> Result<Self> {
        let providers = build_default_providers();
        let metas: Vec<_> = providers.iter().map(|p| p.meta()).collect();
        storage.ensure_provider_defaults(&metas)?;

        let client = Client::builder()
            .timeout(Duration::from_secs(9))
            .connect_timeout(Duration::from_secs(4))
            .pool_max_idle_per_host(8)
            .build()?;

        Ok(Self {
            client,
            storage: Arc::new(storage),
            resilience: Arc::new(ResilienceHub::new()),
            providers,
            climate_cache: Mutex::new(HashMap::new()),
        })
    }

    pub fn upsert_pws_observation(&self, obs: &PwsObservation) -> Result<()> {
        self.storage.upsert_pws_observation(obs)
    }

    pub fn get_latest_pws_observation(&self, city_id: &str) -> Result<Option<PwsObservation>> {
        self.storage.get_latest_pws_observation(city_id)
    }

    pub fn list_cities(&self) -> Result<Vec<City>> {
        self.storage.list_cities()
    }

    pub fn add_city(&self, city: City) -> Result<Vec<City>> {
        self.storage.upsert_city(&city)?;
        self.storage.list_cities()
    }

    pub fn reorder_cities(&self, ordered_ids: &[String]) -> Result<Vec<City>> {
        self.storage.reorder_cities(ordered_ids)
    }

    pub fn remove_city(&self, city_id: &str) -> Result<Vec<City>> {
        self.storage.delete_city(city_id)?;
        self.storage.list_cities()
    }

    pub async fn search_cities(&self, query: &str, lang: &str) -> Result<Vec<City>> {
        search_cities(&self.client, query, lang).await
    }

    pub async fn get_radar_frames(&self) -> Result<RadarFrames> {
        fetch_rainviewer_frames(&self.client).await
    }

    pub fn clear_all_caches(&self) {
        self.resilience.clear_cache();
        self.storage.clear_l2_cache();
    }

    pub fn reset_city_priors(&self, city_id: &str) -> Result<()> {
        self.storage.reset_city_priors(city_id)
    }

    pub fn list_alert_rules(&self, city_id: Option<&str>) -> Result<Vec<CustomAlertRule>> {
        self.storage.list_alert_rules(city_id)
    }

    pub fn upsert_alert_rule(&self, rule: CustomAlertRule) -> Result<Vec<CustomAlertRule>> {
        self.storage.upsert_alert_rule(&rule)?;
        self.storage.list_alert_rules(None)
    }

    pub fn delete_alert_rule(&self, id: &str) -> Result<Vec<CustomAlertRule>> {
        self.storage.delete_alert_rule(id)?;
        self.storage.list_alert_rules(None)
    }

    pub fn get_telemetry(&self) -> Result<Vec<ProviderTelemetry>> {
        let configs = self.storage.get_provider_configs()?;
        let backend = self.storage.key_storage_backend().to_string();
        let mut list = Vec::with_capacity(self.providers.len());
        for p in &self.providers {
            let meta = p.meta();
            let cfg = configs.get(meta.id);
            let h_arc = self.resilience.health_of(meta.id);
            let h = h_arc.lock();
            let raw_key = cfg.and_then(|c| c.api_key.as_deref()).filter(|k| !k.trim().is_empty());
            list.push(ProviderTelemetry {
                provider_id: meta.id.to_string(),
                display_name: meta.display_name.to_string(),
                description_zh: meta.description_zh.to_string(),
                description_en: meta.description_en.to_string(),
                tier: meta.tier.to_string(),
                enabled: cfg.map(|c| c.enabled).unwrap_or(meta.default_enabled),
                requires_key: meta.requires_key,
                has_api_key: raw_key.is_some(),
                masked_api_key: raw_key.map(mask_secret),
                key_storage_backend: backend.clone(),
                circuit_state: h.state.as_str().to_string(),
                success_count: h.success_count,
                failure_count: h.failure_count,
                cache_hits: h.cache_hits,
                not_modified_304_hits: h.not_modified_304_hits,
                batch_coalesced_hits: h.batch_coalesced_hits,
                avg_latency_ms: h.avg_latency_ms(),
                p95_latency_ms: h.p95_latency_ms(),
                last_error: h.last_error.clone(),
                last_success_utc: h.last_success_utc,
                daily_requests: h.daily_requests,
                daily_quota_limit: meta.daily_quota_limit,
                base_weight: cfg.map(|c| c.base_weight).unwrap_or(meta.default_weight),
                last_raw_sample: h.last_raw_sample.clone(),
            });
        }
        Ok(list)
    }

    pub fn update_provider_config(&self, upd: ProviderConfigUpdate) -> Result<Vec<ProviderTelemetry>> {
        self.storage.update_provider_config(&upd)?;
        let h_arc = self.resilience.health_of(&upd.provider_id);
        {
            let mut h = h_arc.lock();
            h.state = crate::resilience::CircuitState::Closed;
            h.consecutive_failures = 0;
            h.last_error = None;
        }
        self.get_telemetry()
    }

    pub async fn fetch_city_weather(
        &self,
        city_id: &str,
        forecast_days: u8,
        force_refresh: bool,
    ) -> Result<FusedWeatherReport> {
        let city = self
            .storage
            .get_city(city_id)?
            .ok_or_else(|| anyhow!("City not found: {}", city_id))?;
        self.fetch_fused_weather(&city, forecast_days, force_refresh, None::<fn(FusedWeatherReport)>)
            .await
    }

    pub async fn fetch_point_weather(
        &self,
        lat: f64,
        lon: f64,
        name: Option<String>,
        forecast_days: u8,
    ) -> Result<FusedWeatherReport> {
        let elev = fetch_elevation(&self.client, lat, lon).await;
        let label = name.unwrap_or_else(|| format!("{:.3}°, {:.3}°", lat, lon));
        let city = City {
            id: format!("pin-{:.3}-{:.3}", lat, lon),
            name: label.clone(),
            local_name: Some(label),
            country: "Custom Pin".to_string(),
            country_code: "PIN".to_string(),
            admin1: None,
            lat,
            lon,
            elevation_m: elev,
            timezone: "UTC".to_string(),
            group_tag: "MapPin".to_string(),
            sort_order: 999,
        };
        self.fetch_fused_weather(&city, forecast_days, false, None::<fn(FusedWeatherReport)>)
            .await
    }

    /// Core Progressive Concurrent Fan-Out:
    /// - Open-Meteo 5-in-1 Batch Coalescing (80% API quota savings!)
    /// - MET Norway If-Modified-Since / 304 conditional renewal
    /// - Bounded Moka L1 + SQLite L2 SWR & Offline fallback
    /// - Circuit Breakers + Daily Quota + Token Bucket rate limiters
    pub async fn fetch_fused_weather<F>(
        &self,
        city: &City,
        forecast_days: u8,
        force_refresh: bool,
        mut on_progress: Option<F>,
    ) -> Result<FusedWeatherReport>
    where
        F: FnMut(FusedWeatherReport) + Send,
    {
        let configs = self.storage.get_provider_configs()?;
        let priors = self.storage.get_source_priors(&city.id, &configs);
        let has_learned_priors = priors.values().any(|p| p.is_learned);
        let custom_rules = self.storage.list_alert_rules(Some(&city.id)).unwrap_or_default();

        let enabled_providers: Vec<_> = self
            .providers
            .iter()
            .filter(|p| {
                let meta = p.meta();
                let cfg = configs.get(meta.id);
                let enabled = cfg.map(|c| c.enabled).unwrap_or(meta.default_enabled);
                if !enabled {
                    return false;
                }
                if !regional_model_applies(meta.id, city.lat, city.lon) {
                    return false;
                }
                if meta.requires_key {
                    cfg.and_then(|c| c.api_key.as_ref())
                        .map(|k| !k.trim().is_empty())
                        .unwrap_or(false)
                } else {
                    true
                }
            })
            .cloned()
            .collect();

        if enabled_providers.is_empty() {
            return Err(anyhow!("No enabled weather providers"));
        }
        let total_enabled = enabled_providers.len();

        // Spawn auxiliary feeds concurrently with bounded timeouts (ENS cached in Moka L1)
        let aux_client = self.client.clone();
        let aux_resilience = self.resilience.clone();
        let aux_lat = city.lat;
        let aux_lon = city.lon;
        let aux_country_code = city.country_code.clone();
        let ens_days = forecast_days.min(7);
        let aux_handle = tokio::spawn(async move {
            let aqi_f = tokio::time::timeout(
                Duration::from_millis(2200),
                fetch_air_quality(&aux_client, aux_lat, aux_lon),
            );
            let nws_f = tokio::time::timeout(
                Duration::from_millis(2500),
                fetch_global_alerts(&aux_client, aux_lat, aux_lon, &aux_country_code),
            );
            let metar_f = tokio::time::timeout(
                Duration::from_millis(2200),
                fetch_nearest_metar(&aux_client, aux_lat, aux_lon),
            );
            let nowcast_f = fetch_minutely15_nowcast(&aux_client, aux_lat, aux_lon);
            let ens_key = format!("ens:{:.2}:{:.2}:{}", aux_lat, aux_lon, ens_days);
            let ens_f = async {
                if !force_refresh {
                    if let Some(cached) = aux_resilience.ensemble_cache.get(&ens_key).await {
                        return Some(cached);
                    }
                }
                let res = tokio::time::timeout(
                    Duration::from_millis(4500),
                    fetch_ecmwf_ensemble(&aux_client, aux_lat, aux_lon, ens_days),
                )
                .await
                .ok()
                .and_then(|r| r.ok());
                if let Some(ref snap) = res {
                    aux_resilience.ensemble_cache.insert(ens_key, snap.clone()).await;
                }
                res
            };
            let (aqi_r, nws_r, metar_r, ens_snap, precip_nowcast) =
                tokio::join!(aqi_f, nws_f, metar_f, ens_f, nowcast_f);
            (
                aqi_r.unwrap_or_else(|_| Err(anyhow!("AQI timeout"))),
                nws_r.unwrap_or_default(),
                metar_r.ok().flatten(),
                ens_snap,
                precip_nowcast,
            )
        });

        let mut collected: Vec<ProviderForecast> = Vec::new();
        let mut statuses: Vec<ProviderRunStatus> = Vec::new();
        let mut om_batch_targets: Vec<(ProviderMeta, &'static str)> = Vec::new();
        let mut other_providers: Vec<Arc<dyn WeatherProvider>> = Vec::new();

        // Step A: Fast-path L1/L2 cache check for all providers; partition uncached Open-Meteo models into 5-in-1 batch!
        for provider in enabled_providers {
            let meta = provider.meta();
            let cache_key = ResilienceHub::cache_key(meta.id, city.lat, city.lon, forecast_days);

            if !force_refresh {
                if let Some(entry) = self.resilience.get_l1(&cache_key).await {
                    if entry.is_fresh() {
                        self.resilience.health_of(meta.id).lock().record_cache_hit();
                        let mut pf = entry.forecast;
                        pf.from_cache = true;
                        pf.stale = false;
                        push_ok_status(&mut statuses, &meta, &pf, &priors, false);
                        collected.push(pf);
                        continue;
                    }
                }
                if let Some((mut pf, updated_at)) = self.storage.get_l2_cache(&cache_key) {
                    if Utc::now().timestamp() - updated_at <= FRESH_CACHE_TTL_SECS {
                        self.resilience.health_of(meta.id).lock().record_cache_hit();
                        pf.from_cache = true;
                        pf.stale = false;
                        self.resilience
                            .put_l1(cache_key, pf.clone(), FRESH_CACHE_TTL_SECS, None)
                            .await;
                        push_ok_status(&mut statuses, &meta, &pf, &priors, false);
                        collected.push(pf);
                        continue;
                    }
                }
            }

            if let Some(model_param) = model_param_for_provider_id(meta.id) {
                let allowed = self
                    .resilience
                    .health_of(meta.id)
                    .lock()
                    .allow_request_with_quota(meta.daily_quota_limit);
                if allowed {
                    om_batch_targets.push((meta, model_param));
                } else if let Some((mut pf, _)) = self.storage.get_l2_cache(&cache_key) {
                    pf.from_cache = true;
                    pf.stale = true;
                    push_ok_status(&mut statuses, &meta, &pf, &priors, false);
                    collected.push(pf);
                } else {
                    push_err_status(&mut statuses, &meta, &priors, "Circuit breaker / quota limit".into());
                }
            } else {
                other_providers.push(provider);
            }
        }

        // Step B: Launch Open-Meteo 5-in-1 batch AND all non-Open-Meteo providers concurrently!
        type TaskResult = Vec<(ProviderMeta, Result<ProviderForecast>, bool)>;
        let mut futs: FuturesUnordered<std::pin::Pin<Box<dyn std::future::Future<Output = TaskResult> + Send>>> =
            FuturesUnordered::new();

        if !om_batch_targets.is_empty() {
            let client = self.client.clone();
            let city_clone = city.clone();
            let resilience = self.resilience.clone();
            let storage = self.storage.clone();
            let batch_len = om_batch_targets.len();

            futs.push(Box::pin(async move {
                let sf_key = format!("om_batch:{:.2}:{:.2}:{}", city_clone.lat, city_clone.lon, forecast_days);
                let lock = resilience.singleflight_lock(&sf_key).await;
                let _guard = lock.lock().await;

                match fetch_open_meteo_batch(&client, &city_clone, forecast_days, &om_batch_targets).await {
                    Ok(results) => {
                        let mut out = Vec::with_capacity(results.len());
                        for (idx, (meta, res)) in results.into_iter().enumerate() {
                            let cache_key = ResilienceHub::cache_key(meta.id, city_clone.lat, city_clone.lon, forecast_days);
                            match res {
                                Ok(pf) => {
                                    {
                                        let h_arc = resilience.health_of(meta.id);
                                        let mut h = h_arc.lock();
                                        h.record_success(pf.latency_ms, pf.raw_sample.clone());
                                        // Only charge 1 actual HTTP call against the first model; others were batch-coalesced!
                                        if idx > 0 && batch_len > 1 {
                                            h.daily_requests = h.daily_requests.saturating_sub(1);
                                            h.record_batch_coalesced();
                                        }
                                    }
                                    resilience
                                        .put_l1(cache_key.clone(), pf.clone(), FRESH_CACHE_TTL_SECS, None)
                                        .await;
                                    storage.put_l2_cache(&cache_key, &pf);
                                    storage.record_snapshots(&city_clone.id, &pf);
                                    out.push((meta, Ok(pf), batch_len > 1));
                                }
                                Err(err) => {
                                    resilience.health_of(meta.id).lock().record_failure(err.to_string());
                                    if let Some((mut pf, _)) = storage.get_l2_cache(&cache_key) {
                                        pf.from_cache = true;
                                        pf.stale = true;
                                        out.push((meta, Ok(pf), false));
                                    } else {
                                        out.push((meta, Err(err), false));
                                    }
                                }
                            }
                        }
                        out
                    }
                    Err(batch_err) => {
                        let mut out = Vec::with_capacity(om_batch_targets.len());
                        for (meta, _) in om_batch_targets {
                            resilience.health_of(meta.id).lock().record_failure(batch_err.to_string());
                            let cache_key = ResilienceHub::cache_key(meta.id, city_clone.lat, city_clone.lon, forecast_days);
                            if let Some((mut pf, _)) = storage.get_l2_cache(&cache_key) {
                                pf.from_cache = true;
                                pf.stale = true;
                                out.push((meta, Ok(pf), false));
                            } else {
                                out.push((meta, Err(anyhow!("{}", batch_err)), false));
                            }
                        }
                        out
                    }
                }
            }));
        }

        for provider in other_providers {
            let client = self.client.clone();
            let resilience = self.resilience.clone();
            let storage = self.storage.clone();
            let city_clone = city.clone();
            let meta = provider.meta();
            let api_key = configs.get(meta.id).and_then(|c| c.api_key.clone());

            futs.push(Box::pin(async move {
                let cache_key = ResilienceHub::cache_key(meta.id, city_clone.lat, city_clone.lon, forecast_days);
                let lock = resilience.singleflight_lock(&cache_key).await;
                let _guard = lock.lock().await;

                let allowed = resilience
                    .health_of(meta.id)
                    .lock()
                    .allow_request_with_quota(meta.daily_quota_limit);
                if !allowed {
                    if let Some((mut pf, _)) = storage.get_l2_cache(&cache_key) {
                        pf.from_cache = true;
                        pf.stale = true;
                        return vec![(meta, Ok(pf), false)];
                    }
                    return vec![(meta, Err(anyhow!("Circuit breaker / quota limit")), false)];
                }

                let ctx = FetchContext {
                    city: city_clone.clone(),
                    api_key,
                    forecast_days,
                };

                // Special MET Norway protocol-compliant If-Modified-Since / 304 Not Modified path!
                if meta.id == "met_norway" {
                    let prev_l1 = resilience.get_l1(&cache_key).await;
                    let ims = prev_l1
                        .as_ref()
                        .and_then(|e| e.http_meta.as_ref())
                        .and_then(|m| m.last_modified.clone());
                    let met = MetNorwayProvider;
                    match met.fetch_conditional(&client, &ctx, ims.as_deref()).await {
                        Ok(MetNorwayFetchOutcome::Fresh(pf_box, http_meta)) => {
                            let pf = *pf_box;
                            resilience
                                .health_of(meta.id)
                                .lock()
                                .record_success(pf.latency_ms, pf.raw_sample.clone());
                            resilience
                                .put_l1(cache_key.clone(), pf.clone(), FRESH_CACHE_TTL_SECS, Some(http_meta))
                                .await;
                            storage.put_l2_cache(&cache_key, &pf);
                            storage.record_snapshots(&city_clone.id, &pf);
                            return vec![(meta, Ok(pf), false)];
                        }
                        Ok(MetNorwayFetchOutcome::NotModified(http_meta, latency_ms)) => {
                            if let Some(prev) = prev_l1 {
                                resilience.health_of(meta.id).lock().record_304_hit(latency_ms);
                                let mut pf = prev.forecast;
                                pf.from_cache = true;
                                pf.stale = false;
                                pf.latency_ms = latency_ms;
                                resilience
                                    .put_l1(cache_key, pf.clone(), FRESH_CACHE_TTL_SECS, Some(http_meta))
                                    .await;
                                return vec![(meta, Ok(pf), false)];
                            }
                        }
                        Err(err) => {
                            resilience.health_of(meta.id).lock().record_failure(err.to_string());
                            if let Some((mut pf, _)) = storage.get_l2_cache(&cache_key) {
                                pf.from_cache = true;
                                pf.stale = true;
                                return vec![(meta, Ok(pf), false)];
                            }
                            return vec![(meta, Err(err), false)];
                        }
                    }
                }

                match provider.fetch(&client, &ctx).await {
                    Ok(pf) => {
                        resilience
                            .health_of(meta.id)
                            .lock()
                            .record_success(pf.latency_ms, pf.raw_sample.clone());
                        resilience
                            .put_l1(cache_key.clone(), pf.clone(), FRESH_CACHE_TTL_SECS, None)
                            .await;
                        storage.put_l2_cache(&cache_key, &pf);
                        storage.record_snapshots(&city_clone.id, &pf);
                        vec![(meta, Ok(pf), false)]
                    }
                    Err(err) => {
                        resilience.health_of(meta.id).lock().record_failure(err.to_string());
                        if let Some((mut pf, _)) = storage.get_l2_cache(&cache_key) {
                            pf.from_cache = true;
                            pf.stale = true;
                            return vec![(meta, Ok(pf), false)];
                        }
                        vec![(meta, Err(err), false)]
                    }
                }
            }));
        }

        let mut emitted_partial = false;
        while let Some(batch) = futs.next().await {
            for (meta, res, batched) in batch {
                match res {
                    Ok(pf) => {
                        push_ok_status(&mut statuses, &meta, &pf, &priors, batched);
                        collected.push(pf);
                    }
                    Err(err) => {
                        push_err_status(&mut statuses, &meta, &priors, err.to_string());
                    }
                }
            }

            if !emitted_partial && collected.len() >= 2 && collected.len() < total_enabled {
                if let Some(ref mut cb) = on_progress {
                    let partial_fusion = fuse_forecasts(city, &collected, &priors, forecast_days);
                    if let Some(current) = partial_fusion.hourly.first().cloned() {
                        emitted_partial = true;
                        cb(FusedWeatherReport {
                            city: city.clone(),
                            fetched_at_utc: Utc::now().timestamp(),
                            is_partial: true,
                            active_source_count: collected.len(),
                            total_enabled_sources: total_enabled,
                            used_offline_fallback: collected.iter().any(|p| p.stale),
                            has_learned_priors,
                            current,
                            hourly: partial_fusion.hourly,
                            daily: partial_fusion.daily,
                            aqi: None,
                            alerts: vec![],
                            custom_alerts: vec![],
                            divergence_alerts: partial_fusion.divergence_alerts,
                            provider_statuses: statuses.clone(),
                            metar_observation: None,
                            nowcast_assimilation: None,
                            ensemble: None,
                            precip_nowcast: None,
                            climate_anomaly: None,
                        });
                    }
                }
            }
        }

        if collected.is_empty() {
            return Err(anyhow!(
                "All {} enabled weather providers failed and no offline cache was available",
                total_enabled
            ));
        }

        let mut resolved_city = city.clone();
        if resolved_city.timezone == "UTC" {
            if let Some(tz) = collected.iter().find_map(|p| p.timezone.clone()) {
                resolved_city.timezone = tz;
            }
        }

        let mut fusion = fuse_forecasts(&resolved_city, &collected, &priors, forecast_days);
        if fusion.hourly.is_empty() {
            return Err(anyhow!("Fusion produced empty timeline"));
        }

        let (aqi_res, nws_alerts, metar_obs_raw, ensemble, precip_nowcast) = aux_handle
            .await
            .unwrap_or((Err(anyhow!("aux join failed")), vec![], None, None, None));
        let aqi = aqi_res.ok();

        // PWS 0 km microclimate observation (<= 60 min old) takes precedence over distant airport METAR
        let now_utc = Utc::now().timestamp();
        let pws_anchor = self
            .storage
            .get_latest_pws_observation(&resolved_city.id)
            .ok()
            .flatten()
            .filter(|pws| (now_utc - pws.observed_at_utc) <= 3600 && (now_utc - pws.observed_at_utc) >= -900)
            .map(|pws| {
                let dew_point_c = pws.dew_point_c.or_else(|| {
                    pws.humidity_pct
                        .map(|rh| weather_math::dew_point_c(pws.temp_c, rh))
                });
                MetarObservation {
                    icao_id: format!("PWS:{}", pws.station_name),
                    station_name: Some(format!("{} (PWS · 0 km)", pws.station_name)),
                    observed_at_utc: pws.observed_at_utc,
                    temp_c: Some(pws.temp_c),
                    dew_point_c,
                    wind_speed_ms: pws.wind_speed_ms,
                    wind_dir_deg: None,
                    altimeter_hpa: pws.pressure_hpa,
                    raw_ob: None,
                    lat: Some(resolved_city.lat),
                    lon: Some(resolved_city.lon),
                    elevation_m: Some(resolved_city.elevation_m),
                    distance_km: Some(0.0),
                    flight_category: None,
                    visibility_m: None,
                }
            });
        let metar_obs = pws_anchor.or(metar_obs_raw);

        let nowcast_assimilation = metar_obs.as_ref().and_then(|metar| {
            apply_metar_nowcast_assimilation(&resolved_city, metar, &mut fusion.hourly, &mut fusion.daily)
        });
        let current = fusion.hourly[0].clone();

        // 30-year ERA5 climate anomaly (cached 24h per rounded lat/lon)
        let climate_key = format!("{:.2},{:.2}", resolved_city.lat, resolved_city.lon);
        let cached_climate = self
            .climate_cache
            .lock()
            .get(&climate_key)
            .filter(|(ts, _)| now_utc - *ts < CLIMATE_CACHE_TTL_SECS)
            .map(|(_, v)| v.clone());
        let climate_anomaly = if let Some(c) = cached_climate {
            Some(c)
        } else {
            let cur_mean = fusion
                .daily
                .first()
                .map(|d| 0.5 * (d.temp_max + d.temp_min))
                .unwrap_or(current.temp_c);
            let fetched = fetch_climate_anomaly(&self.client, resolved_city.lat, resolved_city.lon, cur_mean).await;
            if let Some(ref anom) = fetched {
                self.climate_cache
                    .lock()
                    .insert(climate_key, (now_utc, anom.clone()));
            }
            fetched
        };

        let mut all_alerts = nws_alerts;
        for pf in &collected {
            all_alerts.extend(pf.alerts.clone());
        }

        let triggered_custom = evaluate_custom_rules(&custom_rules, &fusion.hourly, aqi.as_ref());
        let used_offline_fallback = collected.iter().any(|p| p.stale);

        let final_report = FusedWeatherReport {
            city: resolved_city,
            fetched_at_utc: now_utc,
            is_partial: false,
            active_source_count: collected.len(),
            total_enabled_sources: total_enabled,
            used_offline_fallback,
            has_learned_priors,
            current,
            hourly: fusion.hourly,
            daily: fusion.daily,
            aqi,
            alerts: all_alerts,
            custom_alerts: triggered_custom,
            divergence_alerts: fusion.divergence_alerts,
            provider_statuses: statuses,
            metar_observation: metar_obs,
            nowcast_assimilation,
            ensemble,
            precip_nowcast,
            climate_anomaly,
        };

        if let Some(ref mut cb) = on_progress {
            cb(final_report.clone());
        }

        Ok(final_report)
    }

    pub async fn compare_cities(&self, city_ids: &[String], forecast_days: u8) -> Result<Vec<FusedWeatherReport>> {
        let mut futs = FuturesUnordered::new();
        for (idx, cid) in city_ids.iter().take(8).enumerate() {
            let cid = cid.clone();
            futs.push(async move {
                let res = self.fetch_city_weather(&cid, forecast_days, false).await;
                (idx, res)
            });
        }
        let mut pairs = Vec::new();
        while let Some((idx, res)) = futs.next().await {
            if let Ok(r) = res {
                pairs.push((idx, r));
            }
        }
        pairs.sort_by_key(|(idx, _)| *idx);
        Ok(pairs.into_iter().map(|(_, r)| r).collect())
    }

    pub async fn run_backtest(&self, city_id: &str, days: u8) -> Result<BacktestReport> {
        let city = self
            .storage
            .get_city(city_id)?
            .ok_or_else(|| anyhow!("City not found: {}", city_id))?;
        run_historical_backtest(&self.client, &self.storage, &city, days).await
    }

    pub async fn verify_city_snapshots(&self, city_id: &str) -> Result<SnapshotVerificationReport> {
        let city = self
            .storage
            .get_city(city_id)?
            .ok_or_else(|| anyhow!("City not found: {}", city_id))?;
        reconcile_city_snapshots(&self.client, &self.storage, &city).await
    }

    /// Pure deterministic Trip & Activity Meteorological Planner.
    /// Accepts either a saved `city_id` OR an arbitrary global `custom_city` (e.g. "Manhattan, New York").
    pub async fn plan_trip(&self, req: TripPlanRequest) -> Result<TripPlanReport> {
        let report = if let Some(custom_city) = req.custom_city.clone() {
            self.fetch_fused_weather(&custom_city, 7, false, None::<fn(FusedWeatherReport)>)
                .await?
        } else if let Some(ref cid) = req.city_id {
            self.fetch_city_weather(cid, 7, false).await?
        } else {
            let first = self
                .list_cities()?
                .into_iter()
                .next()
                .ok_or_else(|| anyhow!("No city specified for trip planner"))?;
            self.fetch_fused_weather(&first, 7, false, None::<fn(FusedWeatherReport)>)
                .await?
        };
        Ok(build_trip_plan(&report, &req))
    }

    pub async fn get_spatial_field(
        &self,
        south: f64,
        west: f64,
        north: f64,
        east: f64,
        hour_offset: u8,
        level: &str,
    ) -> Result<SpatialWeatherGrid> {
        let norm_level = match level.trim().to_ascii_lowercase().as_str() {
            "850hpa" | "850" => "850hpa",
            "500hpa" | "500" => "500hpa",
            _ => "surface",
        };
        let key = format!(
            "grid:{norm_level}:{:.1}:{:.1}:{:.1}:{:.1}:{}",
            south, west, north, east, hour_offset.min(47)
        );
        if let Some(cached) = self.resilience.grid_cache.get(&key).await {
            return Ok(cached);
        }
        let grid =
            fetch_spatial_field_grid(&self.client, south, west, north, east, hour_offset, norm_level)
                .await?;
        self.resilience.grid_cache.insert(key, grid.clone()).await;
        Ok(grid)
    }

    pub async fn plan_route_weather(&self, req: RouteWeatherRequest) -> Result<RouteWeatherReport> {
        build_route_weather_report(&self.client, &req).await
    }

    pub async fn get_pro_atmosphere(&self, city_id: &str) -> Result<ProAtmosphereReport> {
        let city = self
            .storage
            .get_city(city_id)?
            .ok_or_else(|| anyhow!("City not found: {city_id}"))?;
        self.get_pro_atmosphere_for_city(&city).await
    }

    pub async fn get_pro_atmosphere_for_city(&self, city: &City) -> Result<ProAtmosphereReport> {
        let metar = tokio::time::timeout(
            Duration::from_millis(2200),
            fetch_nearest_metar(&self.client, city.lat, city.lon),
        )
        .await
        .ok()
        .flatten();
        fetch_pro_atmosphere(&self.client, city, metar.as_ref()).await
    }

    pub async fn find_best_weather_windows(
        &self,
        city_id: &str,
        activity: &str,
        duration_hours: u8,
        days: u8,
    ) -> Result<BestWindowReport> {
        let report = self.fetch_city_weather(city_id, days.clamp(1, 7), false).await?;
        Ok(compute_best_windows(&report, activity, duration_hours, days))
    }

    pub async fn find_best_weather_windows_for_city(
        &self,
        city: &City,
        activity: &str,
        duration_hours: u8,
        days: u8,
    ) -> Result<BestWindowReport> {
        let report = self
            .fetch_fused_weather(city, days.clamp(1, 7), false, None::<fn(FusedWeatherReport)>)
            .await?;
        Ok(compute_best_windows(&report, activity, duration_hours, days))
    }

    /// Background alert patrol used by Tauri Desktop timer to check custom alert rules across cities.
    pub async fn patrol_custom_alerts(&self) -> Vec<(City, TriggeredCustomAlert)> {
        let Ok(rules) = self.storage.list_alert_rules(None) else {
            return vec![];
        };
        let mut city_ids: Vec<String> = rules
            .iter()
            .filter(|r| r.enabled)
            .map(|r| r.city_id.clone())
            .collect();
        city_ids.sort();
        city_ids.dedup();

        let mut hits = Vec::new();
        for cid in city_ids {
            if let Ok(report) = self.fetch_city_weather(&cid, 2, false).await {
                for ca in report.custom_alerts {
                    hits.push((report.city.clone(), ca));
                }
            }
        }
        hits
    }
}

fn push_ok_status(
    statuses: &mut Vec<ProviderRunStatus>,
    meta: &ProviderMeta,
    pf: &ProviderForecast,
    priors: &std::collections::HashMap<String, crate::types::SourcePrior>,
    batched: bool,
) {
    let prior = priors.get(meta.id);
    let w_used = prior.map(|p| p.weight).unwrap_or(meta.default_weight);
    let bias_c = prior.map(|p| p.bias_c).unwrap_or(0.0);
    let has_harmonic = prior.map(|p| p.has_harmonic).unwrap_or(false);
    statuses.push(ProviderRunStatus {
        provider_id: meta.id.to_string(),
        provider_name: meta.display_name.to_string(),
        tier: meta.tier.to_string(),
        ok: true,
        latency_ms: pf.latency_ms,
        from_cache: pf.from_cache,
        stale: pf.stale,
        batched,
        points_count: pf.hourly.len(),
        grid_elevation_m: pf.grid_elevation_m,
        weight_used: (w_used * 100.0).round() / 100.0,
        bias_correction_c: (bias_c * 100.0).round() / 100.0,
        has_diurnal_harmonic: has_harmonic,
        error: None,
    });
}

fn push_err_status(
    statuses: &mut Vec<ProviderRunStatus>,
    meta: &ProviderMeta,
    priors: &std::collections::HashMap<String, crate::types::SourcePrior>,
    err: String,
) {
    let prior = priors.get(meta.id);
    let w_used = prior.map(|p| p.weight).unwrap_or(meta.default_weight);
    let bias_c = prior.map(|p| p.bias_c).unwrap_or(0.0);
    let has_harmonic = prior.map(|p| p.has_harmonic).unwrap_or(false);
    statuses.push(ProviderRunStatus {
        provider_id: meta.id.to_string(),
        provider_name: meta.display_name.to_string(),
        tier: meta.tier.to_string(),
        ok: false,
        latency_ms: 0,
        from_cache: false,
        stale: false,
        batched: false,
        points_count: 0,
        grid_elevation_m: None,
        weight_used: (w_used * 100.0).round() / 100.0,
        bias_correction_c: (bias_c * 100.0).round() / 100.0,
        has_diurnal_harmonic: has_harmonic,
        error: Some(err),
    });
}
