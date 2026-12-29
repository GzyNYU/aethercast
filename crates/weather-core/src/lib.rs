pub mod assimilation;
pub mod backtest;
pub mod fusion;
pub mod notify;
pub mod orchestrator;
pub mod physics;
pub mod planner;
pub mod providers;
pub mod resilience;
pub mod route;
pub mod storage;
pub mod types;

pub use orchestrator::WeatherEngine;

#[cfg(test)]
mod tests {
    use crate::backtest::{evaluate_dataset, fit_diurnal_harmonic};
    use crate::fusion::{
        align_provider_to_grid, collinearity_discount, empirical_crps, evaluate_custom_rules,
        fuse_forecasts, fuse_wind_vectors, mad_z_scores, median, weighted_huber,
    };
    use crate::physics::{dew_point_c, feels_like_c, lapse_rate_adjust, pchip_interpolate, wet_bulb_c};
    use crate::planner::build_trip_plan;
    use crate::providers::open_meteo::{
        parse_model_from_open_meteo, HistoricalDataset, HistoricalModelSeries, OpenMeteoModelProvider,
        OpenMeteoResponse,
    };
    use crate::providers::WeatherProvider;
    use crate::resilience::{CircuitState, ProviderHealth};
    use crate::types::{
        mask_secret, CanonicalCondition, City, CustomAlertRule, FusedWeatherReport,
        HourlyDataPoint, ProviderForecast, SourcePrior, TripPlanRequest, WeatherCategory,
    };
    use chrono::Utc;
    use std::collections::HashMap;

    fn sample_city(elev_m: f64) -> City {
        City {
            id: "test-city".to_string(),
            name: "Lhasa".to_string(),
            local_name: Some("拉萨".to_string()),
            country: "China".to_string(),
            country_code: "CN".to_string(),
            admin1: Some("Tibet".to_string()),
            lat: 29.6525,
            lon: 91.1721,
            elevation_m: elev_m,
            timezone: "Asia/Shanghai".to_string(),
            group_tag: "Test".to_string(),
            sort_order: 0,
        }
    }

    #[test]
    fn test_elevation_lapse_rate_adjustment() {
        let (adj, applied) = lapse_rate_adjust(20.0, Some(2650.0), 3650.0);
        assert!(applied);
        assert!((adj - 13.5).abs() < 1e-6);

        let (adj2, applied2) = lapse_rate_adjust(20.0, Some(40.0), 50.0);
        assert!(!applied2);
        assert!((adj2 - 20.0).abs() < 1e-6);
    }

    #[test]
    fn test_thermodynamics_bounds() {
        let td = dew_point_c(25.0, 60.0);
        assert!(td < 25.0 && td > 15.0);
        let tw = wet_bulb_c(30.0, 70.0);
        assert!(tw < 30.0 && tw > 24.0);
        let wc = feels_like_c(-5.0, 50.0, 8.0);
        assert!(wc < -5.0);
        let hi = feels_like_c(34.0, 75.0, 1.0);
        assert!(hi > 38.0);
    }

    #[test]
    fn test_pchip_monotonicity_no_overshoot() {
        let xs = [0.0, 3.0, 6.0, 9.0];
        let ys = [10.0, 10.0, 20.0, 20.0];
        let targets = [1.0, 2.0, 4.0, 5.0, 7.0, 8.0];
        let out = pchip_interpolate(&xs, &ys, &targets);
        for v in &out {
            assert!(*v >= 10.0 - 1e-6 && *v <= 20.0 + 1e-6, "overshoot detected: {}", v);
        }
        assert!(out[2] > 10.0 && out[2] < out[3] && out[3] < 20.0);
    }

    #[test]
    fn test_wind_vector_wraparound_359_and_1_deg() {
        let (speed, dir, consensus) = fuse_wind_vectors(&[(5.0, 359.0, 1.0), (5.0, 1.0, 1.0)]);
        assert!((speed - 5.0).abs() < 0.1);
        assert!(dir < 2.0 || dir > 358.0, "Expected North (~0°), got {}°", dir);
        assert!(consensus > 0.99);

        let (_, _, low_r) = fuse_wind_vectors(&[(5.0, 90.0, 1.0), (5.0, 270.0, 1.0)]);
        assert!(low_r < 0.05);
    }

    #[test]
    fn test_wind_vector_pchip_interpolation_across_3h_gap() {
        let base_t = 1_760_000_000_i64;
        let t0 = (base_t / 3600) * 3600;
        let pf = ProviderForecast {
            provider_id: "met_norway".into(),
            provider_name: "MET".into(),
            tier: "free_official".into(),
            fetched_at_utc: t0,
            latency_ms: 50,
            grid_elevation_m: None,
            timezone: None,
            hourly: vec![
                HourlyDataPoint {
                    timestamp: t0,
                    temp_c: Some(10.0),
                    humidity_pct: None,
                    pressure_hpa: None,
                    wind_speed_ms: Some(6.0),
                    wind_dir_deg: Some(350.0),
                    precip_mm: None,
                    precip_prob_pct: None,
                    uv_index: None,
                    cloud_cover_pct: None,
                    condition: None,
                },
                HourlyDataPoint {
                    timestamp: t0 + 3 * 3600,
                    temp_c: Some(13.0),
                    humidity_pct: None,
                    pressure_hpa: None,
                    wind_speed_ms: Some(6.0),
                    wind_dir_deg: Some(10.0),
                    precip_mm: None,
                    precip_prob_pct: None,
                    uv_index: None,
                    cloud_cover_pct: None,
                    condition: None,
                },
            ],
            alerts: vec![],
            from_cache: false,
            stale: false,
            raw_sample: None,
        };
        let grid = vec![t0, t0 + 3600, t0 + 2 * 3600, t0 + 3 * 3600];
        let aligned = align_provider_to_grid(&pf, &grid);
        assert_eq!(aligned.len(), 4);
        // Intermediate wind directions between 350° and 10° must stay near North (350..360 or 0..10), NEVER 180°!
        for pt in &aligned {
            let d = pt.wind_dir_deg.unwrap();
            assert!(d >= 349.0 || d <= 11.0, "Wraparound failed in PCHIP wind interpolation: {}°", d);
        }
    }

    #[test]
    fn test_mad_outlier_and_huber_robustness_under_corrupt_source() {
        let vals = [19.8, 20.1, 20.0, 20.3, 19.9, 55.0];
        let weights = [1.0; 6];
        let zs = mad_z_scores(&vals, 0.35);
        assert!(zs[5].abs() > 3.5);

        let mut adj_w = weights;
        adj_w[5] *= 0.1;
        let (fused, _) = weighted_huber(&vals, &adj_w, 1.5);
        assert!((fused - 20.05).abs() < 0.3);
    }

    #[test]
    fn test_honest_v1_baseline_uncontaminated_by_v2_bias_calibration() {
        let city = sample_city(50.0);
        let now_h = (Utc::now().timestamp() / 3600) * 3600;
        let make_pf = |id: &str, temp: f64| ProviderForecast {
            provider_id: id.into(),
            provider_name: id.into(),
            tier: "free_nwp".into(),
            fetched_at_utc: now_h,
            latency_ms: 80,
            grid_elevation_m: Some(50.0),
            timezone: Some("Asia/Shanghai".into()),
            hourly: vec![HourlyDataPoint {
                timestamp: now_h,
                temp_c: Some(temp),
                humidity_pct: Some(50.0),
                pressure_hpa: Some(1013.0),
                wind_speed_ms: Some(2.0),
                wind_dir_deg: Some(180.0),
                precip_mm: Some(0.0),
                precip_prob_pct: Some(0.0),
                uv_index: Some(1.0),
                cloud_cover_pct: Some(10.0),
                condition: Some(CanonicalCondition::new(WeatherCategory::Clear, 1, true)),
            }],
            alerts: vec![],
            from_cache: false,
            stale: false,
            raw_sample: None,
        };
        let pfs = vec![make_pf("m1", 23.0), make_pf("m2", 23.0), make_pf("m3", 23.0)];
        let mut priors = HashMap::new();
        for id in ["m1", "m2", "m3"] {
            priors.insert(
                id.to_string(),
                SourcePrior {
                    weight: 1.0,
                    bias_c: 3.0,
                    harmonic_b0: 3.0,
                    harmonic_b1_cos: 0.0,
                    harmonic_b2_sin: 0.0,
                    has_harmonic: true,
                    conformal_scale: 1.0,
                    cqr_pad_c: 0.0,
                    mae_temp_c: Some(1.0),
                    sample_count: 50,
                    is_learned: true,
                },
            );
        }
        let res = fuse_forecasts(&city, &pfs, &priors, 1);
        let p0 = &res.hourly[0];
        // Honest v1 median MUST stay at raw 23.0°C while v2 applies bias calibration (~20.6°C)!
        assert!((p0.temp_baseline_median - 23.0).abs() < 1e-6);
        assert!(p0.temp_c < 21.0);
    }

    #[test]
    fn test_diurnal_harmonic_recovers_zero_mean_day_night_bias() {
        // Model is +2°C warm at midnight (h=0) and -2°C cold at noon (h=12) => daily mean = 0!
        let samples: Vec<(f64, f64)> = (0..72)
            .map(|i| {
                let h = (i % 24) as f64;
                let bias = 2.0 * (2.0 * std::f64::consts::PI * h / 24.0).cos();
                (h, bias)
            })
            .collect();
        let (b0, b1, b2) = fit_diurnal_harmonic(&samples);
        assert!(b0.abs() < 0.15, "mean offset should be ~0, got {}", b0);
        assert!(b1 > 1.7, "cosine amplitude should recover ~2.0, got {}", b1);
        assert!(b2.abs() < 0.15, "sine component should be ~0, got {}", b2);
    }

    #[test]
    fn test_collinearity_discount_and_crps() {
        let active = ["open_meteo_ecmwf", "met_norway", "open_meteo_gfs"];
        // Beijing (non-Nordic): MET Norway gets discounted to avoid ECMWF double counting
        assert!(collinearity_discount("met_norway", &active, 39.9, 116.4) < 0.85);
        // Oslo (Nordic MEPS): no discount
        assert_eq!(collinearity_discount("met_norway", &active, 59.9, 10.7), 1.0);

        // CRPS of sharp accurate ensemble < CRPS of biased ensemble
        let good = empirical_crps(&[19.8, 20.0, 20.2], 20.0);
        let bad = empirical_crps(&[24.8, 25.0, 25.2], 20.0);
        assert!(good < 0.2 && bad > 4.5);
    }

    #[test]
    fn test_open_meteo_5in1_batch_fixture_parser() {
        let fixture = serde_json::json!({
            "elevation": 49.0,
            "timezone": "Asia/Shanghai",
            "hourly": {
                "time": [1760000000, 1760003600],
                "temperature_2m_ecmwf_ifs025": [-5.2, -4.8],
                "temperature_2m_gfs_seamless": [-3.1, -2.9],
                "relative_humidity_2m_ecmwf_ifs025": [40.0, 42.0],
                "wind_speed_10m_ecmwf_ifs025": [3.5, 4.0],
                "wind_direction_10m_ecmwf_ifs025": [310.0, 315.0],
                "weather_code_ecmwf_ifs025": [0, 1]
            }
        });
        let parsed: OpenMeteoResponse = serde_json::from_value(fixture).unwrap();
        let city = sample_city(49.0);
        let ecmwf = OpenMeteoModelProvider::ecmwf();
        let gfs = OpenMeteoModelProvider::gfs();

        let pf_e = parse_model_from_open_meteo(&parsed, &city, &ecmwf.meta(), "ecmwf_ifs025", 120, true).unwrap();
        let pf_g = parse_model_from_open_meteo(&parsed, &city, &gfs.meta(), "gfs_seamless", 120, true).unwrap();
        assert_eq!(pf_e.hourly.len(), 2);
        assert_eq!(pf_e.hourly[0].temp_c, Some(-5.2));
        assert_eq!(pf_g.hourly[0].temp_c, Some(-3.1));
    }

    #[test]
    fn test_full_fusion_hazard_preservation_and_chaos_resilience() {
        let city = sample_city(50.0);
        let now_h = (Utc::now().timestamp() / 3600) * 3600;
        let make_pf = |id: &str, temp: f64, cat: WeatherCategory| ProviderForecast {
            provider_id: id.to_string(),
            provider_name: id.to_string(),
            tier: "free_nwp".to_string(),
            fetched_at_utc: now_h,
            latency_ms: 120,
            grid_elevation_m: Some(50.0),
            timezone: Some("Asia/Shanghai".to_string()),
            hourly: vec![HourlyDataPoint {
                timestamp: now_h,
                temp_c: Some(temp),
                humidity_pct: Some(60.0),
                pressure_hpa: Some(1012.0),
                wind_speed_ms: Some(4.0),
                wind_dir_deg: Some(358.0),
                precip_mm: Some(2.0),
                precip_prob_pct: Some(70.0),
                uv_index: Some(3.0),
                cloud_cover_pct: Some(65.0),
                condition: Some(CanonicalCondition::new(cat, 3, true)),
            }],
            alerts: vec![],
            from_cache: false,
            stale: false,
            raw_sample: None,
        };

        let pfs = vec![
            make_pf("m1", -12.0, WeatherCategory::Cloudy),
            make_pf("m2", -11.6, WeatherCategory::Cloudy),
            make_pf("m3", -12.2, WeatherCategory::Cloudy),
            make_pf("m4", -11.9, WeatherCategory::Thunderstorm),
            make_pf("m5", -11.8, WeatherCategory::Thunderstorm),
            make_pf("m_corrupt", 999.0, WeatherCategory::Clear),
        ];

        let res = fuse_forecasts(&city, &pfs, &HashMap::new(), 1);
        let p0 = &res.hourly[0];
        assert_eq!(p0.active_sources, 5);
        assert!((p0.temp_c - (-11.9)).abs() < 0.3);
        assert!(p0.temp_p10 <= p0.temp_c && p0.temp_c <= p0.temp_p90);
        assert!(p0.hazard_preserved);
        assert_eq!(p0.condition.category, WeatherCategory::Thunderstorm);

        // Custom alert rule test: temp below -10°C should trigger!
        let rules = vec![CustomAlertRule {
            id: "r1".into(),
            city_id: city.id.clone(),
            metric: "temp_below".into(),
            threshold: -10.0,
            enabled: true,
            label: "低温预警".into(),
        }];
        let hits = evaluate_custom_rules(&rules, &res.hourly, None);
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn test_circuit_breaker_and_quota_enforcement() {
        let mut h = ProviderHealth::default();
        assert_eq!(h.state, CircuitState::Closed);
        assert!(h.allow_request_with_quota(2));
        h.record_failure("timeout 1".into());
        h.record_failure("timeout 2".into());
        // Daily quota = 2 now exhausted -> blocked even before breaker opens!
        assert!(!h.allow_request_with_quota(2));

        // Unlimited quota -> 3rd failure opens breaker
        h.record_failure("timeout 3".into());
        assert_eq!(h.state, CircuitState::Open);
        assert!(!h.allow_request());
        h.cooldown = std::time::Duration::from_millis(0);
        assert!(h.allow_request());
        assert_eq!(h.state, CircuitState::HalfOpen);
        h.record_success(85, None);
        assert_eq!(h.state, CircuitState::Closed);
    }

    #[test]
    fn test_causal_backtest_with_diurnal_harmonics_and_conformal_coverage() {
        let city = sample_city(50.0);
        let n = 144usize;
        let base_ts = 1_760_000_000_i64;
        let timestamps: Vec<i64> = (0..n).map(|i| base_ts + (i as i64) * 3600).collect();
        let truth_temp: Vec<Option<f64>> = (0..n)
            .map(|i| Some(15.0 + 6.0 * ((i as f64) * std::f64::consts::PI / 12.0).sin()))
            .collect();
        let truth_precip = vec![Some(0.0); n];
        let truth_wind = vec![Some(3.0); n];

        let m_a: Vec<Option<f64>> = truth_temp
            .iter()
            .enumerate()
            .map(|(i, t)| t.map(|v| v + if i % 2 == 0 { 0.2 } else { -0.2 }))
            .collect();
        let m_b: Vec<Option<f64>> = truth_temp
            .iter()
            .enumerate()
            .map(|(i, t)| t.map(|v| v + 2.5 + 1.5 * ((i as f64) * std::f64::consts::PI / 12.0).cos()))
            .collect();
        let m_c: Vec<Option<f64>> = truth_temp.iter().map(|t| t.map(|v| v + 2.8)).collect();

        let ds = HistoricalDataset {
            timestamps,
            truth_temp,
            truth_precip: truth_precip.clone(),
            truth_wind: truth_wind.clone(),
            model_series: vec![
                HistoricalModelSeries {
                    model_id: "model_a".into(),
                    display_name: "Model A".into(),
                    temp_c: m_a,
                    precip_mm: truth_precip.clone(),
                    wind_ms: truth_wind.clone(),
                },
                HistoricalModelSeries {
                    model_id: "model_b".into(),
                    display_name: "Model B".into(),
                    temp_c: m_b,
                    precip_mm: truth_precip.clone(),
                    wind_ms: truth_wind.clone(),
                },
                HistoricalModelSeries {
                    model_id: "model_c".into(),
                    display_name: "Model C".into(),
                    temp_c: m_c,
                    precip_mm: truth_precip,
                    wind_ms: truth_wind,
                },
            ],
        };

        let report = evaluate_dataset(&city, "2026-12-10", "2026-12-16", &ds).unwrap();
        assert!(report.ablation.v2_dynamic_mae < report.ablation.v1_median_mae * 0.5);
        assert!(report.ablation.v2_crps < report.ablation.v1_crps);
        assert!(report.ablation.learned_conformal_scale >= 0.75);
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
    }

    #[test]
    fn test_secret_masking_and_trip_planner_scoring() {
        assert_eq!(mask_secret("sk-1234567890abcdef"), "sk-••••cdef");
        assert_eq!(mask_secret("short"), "••••••");

        let city = sample_city(15.0);
        let now_h = (Utc::now().timestamp() / 3600) * 3600;
        let hourly_pts: Vec<HourlyDataPoint> = (0..48)
            .map(|h| HourlyDataPoint {
                timestamp: now_h + h * 3600,
                temp_c: Some(2.0 + (h % 24) as f64 * 0.2),
                humidity_pct: Some(55.0),
                pressure_hpa: Some(1018.0),
                wind_speed_ms: Some(8.5),
                wind_dir_deg: Some(300.0),
                precip_mm: Some(0.0),
                precip_prob_pct: Some(10.0),
                uv_index: Some(2.0),
                cloud_cover_pct: Some(20.0),
                condition: Some(CanonicalCondition::new(WeatherCategory::Clear, 1, true)),
            })
            .collect();
        let pf = ProviderForecast {
            provider_id: "open_meteo_ecmwf".into(),
            provider_name: "ECMWF".into(),
            tier: "free_nwp".into(),
            fetched_at_utc: now_h,
            latency_ms: 90,
            grid_elevation_m: Some(15.0),
            timezone: Some("Asia/Shanghai".into()),
            hourly: hourly_pts,
            alerts: vec![],
            from_cache: false,
            stale: false,
            raw_sample: None,
        };
        let fusion = fuse_forecasts(&city, &[pf], &HashMap::new(), 2);
        let report = FusedWeatherReport {
            city: city.clone(),
            fetched_at_utc: now_h,
            is_partial: false,
            active_source_count: 1,
            total_enabled_sources: 1,
            used_offline_fallback: false,
            has_learned_priors: false,
            current: fusion.hourly[0].clone(),
            hourly: fusion.hourly,
            daily: fusion.daily.clone(),
            aqi: None,
            alerts: vec![],
            custom_alerts: vec![],
            divergence_alerts: vec![],
            provider_statuses: vec![],
            metar_observation: None,
            nowcast_assimilation: None,
            ensemble: None,
            precip_nowcast: None,
            climate_anomaly: None,
        };
        let target_date = report.daily.get(1).map(|d| d.date.clone()).unwrap_or_default();
        let plan = build_trip_plan(
            &report,
            &TripPlanRequest {
                city_id: Some(city.id.clone()),
                custom_city: None,
                target_date: target_date.clone(),
                activity: "city_walk".into(),
                time_window: "daytime".into(),
            },
        );
        assert_eq!(plan.target_date, target_date);
        assert!(!plan.hourly_slots.is_empty());
        assert!(!plan.packing_checklist.is_empty());
        // Gusty 8.5 m/s wind should flag breeze risk!
        assert!(plan.risk_flags.iter().any(|r| r.title_en.contains("Gusty")));

        // Verify best window optimizer prefers clear night for stargazing & avoids storm for drone_flight
        let mut storm_report = report.clone();
        storm_report.city.timezone = "UTC".to_string();
        for (i, pt) in storm_report.hourly.iter_mut().enumerate() {
            let hour_of_day = i % 24;
            if (2..=4).contains(&hour_of_day) {
                // Clear calm night
                pt.condition = CanonicalCondition::new(WeatherCategory::Clear, 0, false);
                pt.cloud_cover_pct = 5.0;
                pt.humidity_pct = 40.0;
                pt.wind_speed_ms = 1.5;
                pt.precip_prob_pct = 0.0;
                pt.precip_mm = 0.0;
            } else if (10..=14).contains(&hour_of_day) {
                // Calm dry sunny midday
                pt.condition = CanonicalCondition::new(WeatherCategory::Clear, 0, true);
                pt.cloud_cover_pct = 15.0;
                pt.wind_speed_ms = 2.0;
                pt.precip_prob_pct = 0.0;
                pt.precip_mm = 0.0;
            } else {
                // Stormy high-wind hours
                pt.condition = CanonicalCondition::new(WeatherCategory::Thunderstorm, 95, true);
                pt.cloud_cover_pct = 95.0;
                pt.wind_speed_ms = 15.0;
                pt.precip_prob_pct = 90.0;
                pt.precip_mm = 6.0;
            }
        }
        let star = crate::planner::find_best_weather_windows(&storm_report, "stargazing", 3, 2);
        assert!(!star.windows.is_empty());
        assert!(star.windows[0].avg_cloud_pct < 20.0);

        let drone = crate::planner::find_best_weather_windows(&storm_report, "drone_flight", 3, 2);
        assert!(!drone.windows.is_empty());
        assert!(drone.windows[0].max_wind_ms < 5.0);
        assert!(drone.windows[0].total_precip_mm < 0.5);
    }

    #[test]
    fn test_engine_opens_custom_db_path() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("aethercast_test_{}_{}", std::process::id(), nanos));
        let db_path = dir.join("weather_v2.db");
        let engine = crate::WeatherEngine::new_with_db_path(&db_path).expect("open custom db");
        let cities = engine.list_cities().expect("list cities");
        assert!(!cities.is_empty());
        assert!(db_path.exists());
        drop(engine);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_ecmwf_aifs_ai_model_registered() {
        let aifs = OpenMeteoModelProvider::ecmwf_aifs();
        assert_eq!(aifs.meta.id, "open_meteo_aifs");
        assert_eq!(aifs.meta.tier, "free_ai");
        assert_eq!(
            crate::providers::open_meteo::model_param_for_provider_id("open_meteo_aifs"),
            Some("ecmwf_aifs025_single")
        );
        let all = crate::providers::build_default_providers();
        assert!(all.iter().any(|p| p.meta().id == "open_meteo_aifs"));
    }

    #[test]
    fn test_wbgt_heat_stress_bounds() {
        let hot_humid = crate::physics::wbgt_c(34.0, 80.0, 1.0, 9.0);
        let cool_breezy = crate::physics::wbgt_c(12.0, 45.0, 6.0, 2.0);
        assert!(hot_humid > 30.0 && hot_humid < 45.0, "hot_humid={hot_humid}");
        assert!(cool_breezy < 15.0 && cool_breezy > 0.0, "cool_breezy={cool_breezy}");
        assert!(hot_humid > cool_breezy);
    }

    #[test]
    fn test_parse_ecmwf_ensemble_51_members() {
        let mut hourly = serde_json::Map::new();
        hourly.insert("time".to_string(), serde_json::json!([1700000000_i64, 1700003600_i64]));
        hourly.insert("temperature_2m".to_string(), serde_json::json!([10.0, 12.0]));
        for m in 1..=50 {
            let off = (m as f64 - 25.0) * 0.1;
            hourly.insert(
                format!("temperature_2m_member{m:02}"),
                serde_json::json!([10.0 + off, 12.0 + off * 1.5]),
            );
        }
        let resp: crate::providers::open_meteo::OpenMeteoResponse =
            serde_json::from_value(serde_json::json!({ "hourly": hourly })).unwrap();
        let snap = crate::providers::open_meteo::parse_ecmwf_ensemble(&resp).unwrap();
        assert_eq!(snap.member_count, 51);
        assert_eq!(snap.hourly.len(), 2);
        assert!(snap.hourly[0].p10_c < snap.hourly[0].p50_c);
        assert!(snap.hourly[0].p50_c < snap.hourly[0].p90_c);
        assert!(snap.hourly[1].std_c > snap.hourly[0].std_c);
    }

    #[test]
    fn test_compute_lead_time_curves_fixture() {
        let mut map = std::collections::HashMap::new();
        map.insert("time".to_string(), serde_json::json!([1_i64, 2_i64, 3_i64, 4_i64]));
        for (param, base_err) in [
            ("ecmwf_ifs025", 0.5_f64),
            ("ecmwf_aifs025_single", 0.4_f64),
            ("gfs_seamless", 0.9_f64),
            ("icon_seamless", 1.1_f64),
        ] {
            map.insert(
                format!("temperature_2m_{param}"),
                serde_json::json!([10.0, 11.0, 12.0, 13.0]),
            );
            for d in [1_u8, 2, 3, 5] {
                let err = base_err * (d as f64) * 0.5;
                map.insert(
                    format!("temperature_2m_previous_day{d}_{param}"),
                    serde_json::json!([10.0 + err, 11.0 + err, 12.0 + err, 13.0 + err]),
                );
            }
        }
        let curves = crate::providers::open_meteo::compute_lead_time_curves(&map);
        assert_eq!(curves.len(), 5);
        assert!(curves[0].is_fusion);
        let aifs = curves.iter().find(|c| c.is_ai).unwrap();
        assert_eq!(aifs.points.len(), 4);
        assert!(aifs.points[3].mae_c > aifs.points[0].mae_c);
    }

    mod prop_tests {
        use super::*;
        use proptest::prelude::*;

        proptest! {
            #[test]
            fn prop_wbgt_finite_and_bounded(
                temp in -40.0_f64..50.0,
                rh in 1.0_f64..100.0,
                wind in 0.0_f64..40.0,
                uv in 0.0_f64..14.0
            ) {
                let v = crate::physics::wbgt_c(temp, rh, wind, uv);
                prop_assert!(v.is_finite());
                prop_assert!((-50.0..=55.0).contains(&v));
            }

            #[test]
            fn prop_fusion_invariants_never_panic(
                t1 in -60.0_f64..55.0,
                t2 in -60.0_f64..55.0,
                t3 in -60.0_f64..55.0,
                w1 in 0.0_f64..35.0,
                d1 in 0.0_f64..360.0,
            ) {
                let city = sample_city(100.0);
                let now_h = (Utc::now().timestamp() / 3600) * 3600;
                let mk = |id: &str, t: f64| ProviderForecast {
                    provider_id: id.into(),
                    provider_name: id.into(),
                    tier: "free_nwp".into(),
                    fetched_at_utc: now_h,
                    latency_ms: 10,
                    grid_elevation_m: None,
                    timezone: None,
                    hourly: vec![HourlyDataPoint {
                        timestamp: now_h,
                        temp_c: Some(t),
                        humidity_pct: Some(55.0),
                        pressure_hpa: Some(1013.0),
                        wind_speed_ms: Some(w1),
                        wind_dir_deg: Some(d1),
                        precip_mm: Some(0.0),
                        precip_prob_pct: Some(10.0),
                        uv_index: Some(3.0),
                        cloud_cover_pct: Some(40.0),
                        condition: None,
                    }],
                    alerts: vec![],
                    from_cache: false,
                    stale: false,
                    raw_sample: None,
                };
                let res = fuse_forecasts(&city, &[mk("a", t1), mk("b", t2), mk("c", t3)], &HashMap::new(), 1);
                let p = &res.hourly[0];
                prop_assert!(p.temp_c.is_finite());
                prop_assert!(p.temp_p10 <= p.temp_p90 + 1e-6);
                prop_assert!(p.dew_point_c <= p.temp_c + 1e-6);
                prop_assert!(p.wind_dir_deg >= 0.0 && p.wind_dir_deg < 360.0);
            }

            #[test]
            fn prop_ensemble_quantiles_monotonic(
                m0 in -30.0_f64..45.0,
                m1 in -30.0_f64..45.0,
                m2 in -30.0_f64..45.0,
                m3 in -30.0_f64..45.0,
                m4 in -30.0_f64..45.0,
            ) {
                let mut hourly = serde_json::Map::new();
                hourly.insert("time".to_string(), serde_json::json!([1700000000_i64]));
                hourly.insert("temperature_2m".to_string(), serde_json::json!([m0]));
                hourly.insert("temperature_2m_member01".to_string(), serde_json::json!([m1]));
                hourly.insert("temperature_2m_member02".to_string(), serde_json::json!([m2]));
                hourly.insert("temperature_2m_member03".to_string(), serde_json::json!([m3]));
                hourly.insert("temperature_2m_member04".to_string(), serde_json::json!([m4]));
                let resp: OpenMeteoResponse =
                    serde_json::from_value(serde_json::json!({ "hourly": hourly })).unwrap();
                let snap = crate::providers::open_meteo::parse_ecmwf_ensemble(&resp).unwrap();
                let h = &snap.hourly[0];
                prop_assert!(h.p10_c <= h.p50_c + 1e-6);
                prop_assert!(h.p50_c <= h.p90_c + 1e-6);
                prop_assert!(h.std_c >= 0.0);
            }
        }
    }

    #[test]
    fn test_storage_cqr_pad_round_trip() {
        let storage = crate::storage::Storage::open_in_memory().unwrap();
        storage
            .upsert_source_prior(
                "city-london",
                "open_meteo_ecmwf",
                1.42,
                -0.15,
                0.26,
                144,
                (-0.1, 0.2, -0.05),
                1.28,
                0.62,
            )
            .unwrap();
        let configs = storage.get_provider_configs().unwrap();
        let priors = storage.get_source_priors("city-london", &configs);
        let p = priors.get("open_meteo_ecmwf").unwrap();
        assert!(p.is_learned);
        assert!((p.conformal_scale - 1.28).abs() < 1e-6);
        assert!((p.cqr_pad_c - 0.62).abs() < 1e-6);
    }

    #[test]
    fn test_metar_nowcast_assimilation_reduces_residual_and_decays() {
        let city = sample_city(10.0);
        let now_h = (chrono::Utc::now().timestamp() / 3600) * 3600;
        let hourly_pts: Vec<HourlyDataPoint> = (0..12)
            .map(|h| HourlyDataPoint {
                timestamp: now_h + h * 3600,
                temp_c: Some(5.0),
                humidity_pct: Some(60.0),
                pressure_hpa: Some(1013.0),
                wind_speed_ms: Some(3.0),
                wind_dir_deg: Some(180.0),
                precip_mm: Some(0.0),
                precip_prob_pct: Some(0.0),
                uv_index: Some(1.0),
                cloud_cover_pct: Some(20.0),
                condition: Some(CanonicalCondition::new(WeatherCategory::Clear, 1, true)),
            })
            .collect();
        let pf = ProviderForecast {
            provider_id: "open_meteo_ecmwf".into(),
            provider_name: "ECMWF IFS".into(),
            tier: "free_nwp".into(),
            fetched_at_utc: now_h,
            latency_ms: 50,
            grid_elevation_m: Some(city.elevation_m),
            timezone: Some("UTC".into()),
            hourly: hourly_pts,
            alerts: vec![],
            from_cache: false,
            stale: false,
            raw_sample: None,
        };
        let mut fusion = fuse_forecasts(&city, &[pf], &HashMap::new(), 1);
        let orig_t0 = fusion.hourly[0].temp_c;
        let orig_t9 = fusion.hourly[9].temp_c;
        let metar = crate::types::MetarObservation {
            icao_id: "TEST".into(),
            station_name: Some("Test Airport".into()),
            observed_at_utc: chrono::Utc::now().timestamp() - 600,
            temp_c: Some(8.5),
            dew_point_c: Some(2.5),
            wind_speed_ms: Some(7.0),
            wind_dir_deg: Some(180.0),
            altimeter_hpa: Some(1020.0),
            raw_ob: None,
            lat: Some(city.lat + 0.03),
            lon: Some(city.lon + 0.03),
            elevation_m: Some(city.elevation_m),
            distance_km: Some(4.0),
            flight_category: Some("VFR".into()),
            visibility_m: Some(16_093.0),
        };
        let orig_wind_t0 = fusion.hourly[0].wind_speed_ms;
        let orig_press_t0 = fusion.hourly[0].pressure_hpa;
        let meta = crate::fusion::apply_metar_nowcast_assimilation(
            &city,
            &metar,
            &mut fusion.hourly,
            &mut fusion.daily,
        )
        .expect("assimilation should apply for close, fresh METAR");
        assert!(meta.applied);
        assert!(meta.applied_t0_delta_c > 2.0);
        assert!(meta.applied_dew_point_delta_c.is_some());
        assert!(meta.applied_wind_delta_ms.unwrap() > 1.5);
        assert!(meta.applied_pressure_delta_hpa.unwrap() > 3.0);
        assert!((fusion.hourly[0].temp_c - 8.5).abs() < (orig_t0 - 8.5).abs() - 2.0);
        assert!((fusion.hourly[0].wind_speed_ms - 7.0).abs() < (orig_wind_t0 - 7.0).abs());
        assert!((fusion.hourly[0].pressure_hpa - 1020.0).abs() < (orig_press_t0 - 1020.0).abs());
        assert!((fusion.hourly[9].temp_c - orig_t9).abs() < 1e-9);
        assert!((fusion.hourly[9].wind_speed_ms - 3.0).abs() < 1e-9);
        assert!((fusion.hourly[9].pressure_hpa - 1013.0).abs() < 1e-9);
        for pt in &fusion.hourly {
            assert!(pt.temp_p10 <= pt.temp_p25 + 1e-6);
            assert!(pt.temp_p25 <= pt.temp_c + 1e-6);
            assert!(pt.temp_c <= pt.temp_p75 + 1e-6);
            assert!(pt.temp_p75 <= pt.temp_p90 + 1e-6);
            assert!(pt.dew_point_c <= pt.temp_c + 1e-6);
            assert!((5.0..=100.0).contains(&pt.humidity_pct));
            assert!((870.0..=1085.0).contains(&pt.pressure_hpa));
        }
    }

    #[test]
    fn test_schema_contract_json_keys() {
        let city = sample_city(11.0);
        let now_h = (chrono::Utc::now().timestamp() / 3600) * 3600;
        let hourly_pts: Vec<HourlyDataPoint> = (0..6)
            .map(|i| HourlyDataPoint {
                timestamp: now_h + i * 3600,
                temp_c: Some(12.0 + i as f64 * 0.5),
                humidity_pct: Some(65.0),
                pressure_hpa: Some(1015.0),
                wind_speed_ms: Some(3.5),
                wind_dir_deg: Some(210.0),
                precip_mm: Some(0.0),
                precip_prob_pct: Some(10.0),
                uv_index: Some(1.0),
                cloud_cover_pct: Some(30.0),
                condition: Some(CanonicalCondition::new(WeatherCategory::PartlyCloudy, 1, true)),
            })
            .collect();
        let pf = ProviderForecast {
            provider_id: "open_meteo_ecmwf".into(),
            provider_name: "ECMWF IFS".into(),
            tier: "free_nwp".into(),
            fetched_at_utc: now_h,
            latency_ms: 40,
            grid_elevation_m: Some(city.elevation_m),
            timezone: Some("UTC".into()),
            hourly: hourly_pts,
            alerts: vec![],
            from_cache: false,
            stale: false,
            raw_sample: None,
        };
        let mut fusion = fuse_forecasts(&city, &[pf], &HashMap::new(), 1);
        let pws = crate::types::PwsObservation {
            city_id: city.id.clone(),
            station_name: "Roof-1".into(),
            observed_at_utc: chrono::Utc::now().timestamp() - 120,
            temp_c: 14.2,
            dew_point_c: Some(7.0),
            humidity_pct: Some(62.0),
            wind_speed_ms: Some(2.4),
            pressure_hpa: Some(1017.0),
            source: "ecowitt".into(),
        };
        let pws_metar = crate::types::MetarObservation {
            icao_id: format!("PWS:{}", pws.station_name),
            station_name: Some(format!("{} (PWS · 0 km)", pws.station_name)),
            observed_at_utc: pws.observed_at_utc,
            temp_c: Some(pws.temp_c),
            dew_point_c: pws.dew_point_c,
            wind_speed_ms: pws.wind_speed_ms,
            wind_dir_deg: None,
            altimeter_hpa: pws.pressure_hpa,
            raw_ob: None,
            lat: Some(city.lat),
            lon: Some(city.lon),
            elevation_m: Some(city.elevation_m),
            distance_km: Some(0.0),
            flight_category: None,
            visibility_m: None,
        };
        let assim = crate::fusion::apply_metar_nowcast_assimilation(
            &city,
            &pws_metar,
            &mut fusion.hourly,
            &mut fusion.daily,
        );
        let report = FusedWeatherReport {
            city: city.clone(),
            fetched_at_utc: now_h,
            is_partial: false,
            active_source_count: 1,
            total_enabled_sources: 1,
            used_offline_fallback: false,
            has_learned_priors: false,
            current: fusion.hourly[0].clone(),
            hourly: fusion.hourly,
            daily: fusion.daily,
            aqi: None,
            alerts: vec![],
            custom_alerts: vec![],
            divergence_alerts: vec![],
            provider_statuses: vec![],
            metar_observation: Some(pws_metar),
            nowcast_assimilation: assim,
            ensemble: None,
            precip_nowcast: None,
            climate_anomaly: Some(crate::types::ClimateAnomaly {
                normal_mean_c: 10.5,
                delta_c: 3.7,
                percentile: 88.0,
                baseline_years: 30,
                label_en: "Warmer than 30y norm".into(),
                label_zh: "较30年常年偏暖".into(),
            }),
        };

        let rjson = serde_json::to_value(&report).unwrap();
        for key in [
            "city",
            "fetched_at_utc",
            "current",
            "hourly",
            "daily",
            "metar_observation",
            "nowcast_assimilation",
            "climate_anomaly",
        ] {
            assert!(rjson.get(key).is_some(), "missing report key: {key}");
        }
        for key in ["wind_p10_ms", "wind_p90_ms", "wind_speed_ms", "temp_p10", "temp_p90"] {
            assert!(rjson["current"].get(key).is_some(), "missing current key: {key}");
        }
        for key in [
            "applied",
            "applied_t0_delta_c",
            "applied_dew_point_delta_c",
            "applied_wind_delta_ms",
            "applied_pressure_delta_hpa",
        ] {
            assert!(
                rjson["nowcast_assimilation"].get(key).is_some(),
                "missing assimilation key: {key}"
            );
        }
        for key in ["normal_mean_c", "delta_c", "percentile", "baseline_years", "label_en", "label_zh"] {
            assert!(
                rjson["climate_anomaly"].get(key).is_some(),
                "missing climate_anomaly key: {key}"
            );
        }

        let pro = crate::types::ProAtmosphereReport {
            city_id: city.id.clone(),
            city_name: city.name.clone(),
            lat: city.lat,
            lon: city.lon,
            elevation_m: city.elevation_m,
            generated_at_utc: now_h,
            surface_temp_c: 14.2,
            surface_dew_point_c: 7.0,
            lcl_cloud_base_m: 900.0,
            freezing_level_m: 2500.0,
            cape_j_kg: 200.0,
            visibility_m: 10000.0,
            flight_category: "VFR".into(),
            cloud_low_pct: 20.0,
            cloud_mid_pct: 15.0,
            cloud_high_pct: 10.0,
            stargazing_score: 72.0,
            moon_illumination_pct: 18.0,
            sounding: vec![],
            marine: None,
            space_weather: None,
            sounding_indices: Some(crate::types::SoundingIndices {
                cape_j_kg: 200.0,
                cin_j_kg: -25.0,
                lfc_hpa: Some(850.0),
                el_hpa: Some(400.0),
                lifted_index: -0.5,
                k_index: 24.0,
                shear_0_1km_ms: 4.5,
                shear_0_6km_ms: 12.0,
                srh_0_3km_m2s2: 85.0,
            }),
        };
        let pjson = serde_json::to_value(&pro).unwrap();
        for key in [
            "cape_j_kg",
            "cin_j_kg",
            "lfc_hpa",
            "el_hpa",
            "lifted_index",
            "k_index",
            "shear_0_1km_ms",
            "shear_0_6km_ms",
            "srh_0_3km_m2s2",
        ] {
            assert!(
                pjson["sounding_indices"].get(key).is_some(),
                "missing sounding_indices key: {key}"
            );
        }

        let pws_json = serde_json::to_value(&pws).unwrap();
        for key in [
            "city_id",
            "station_name",
            "observed_at_utc",
            "temp_c",
            "dew_point_c",
            "humidity_pct",
            "wind_speed_ms",
            "pressure_hpa",
            "source",
        ] {
            assert!(pws_json.get(key).is_some(), "missing pws key: {key}");
        }

        let win = crate::planner::find_best_weather_windows(&report, "hiking", 3, 1);
        let wjson = serde_json::to_value(&win).unwrap();
        for key in ["city_id", "city_name", "activity", "duration_hours", "days_scanned", "windows"] {
            assert!(wjson.get(key).is_some(), "missing best window key: {key}");
        }
    }

    #[test]
    fn test_pws_overrides_airport_metar() {
        let engine = crate::WeatherEngine::new_in_memory().expect("in-memory engine");
        let city = engine.list_cities().unwrap().into_iter().next().unwrap();
        let now_utc = chrono::Utc::now().timestamp();
        let pws = crate::types::PwsObservation {
            city_id: city.id.clone(),
            station_name: "Balcony-01".into(),
            observed_at_utc: now_utc - 300,
            temp_c: 19.6,
            dew_point_c: None,
            humidity_pct: Some(55.0),
            wind_speed_ms: Some(1.8),
            pressure_hpa: Some(1018.2),
            source: "mqtt".into(),
        };
        engine.upsert_pws_observation(&pws).unwrap();
        let loaded = engine
            .get_latest_pws_observation(&city.id)
            .unwrap()
            .expect("PWS should be stored and returned");
        assert_eq!(loaded.station_name, "Balcony-01");
        assert!((now_utc - loaded.observed_at_utc) <= 3600);
        let dew = loaded
            .dew_point_c
            .or_else(|| loaded.humidity_pct.map(|rh| weather_math::dew_point_c(loaded.temp_c, rh)));
        let anchor = crate::types::MetarObservation {
            icao_id: format!("PWS:{}", loaded.station_name),
            station_name: Some(format!("{} (PWS · 0 km)", loaded.station_name)),
            observed_at_utc: loaded.observed_at_utc,
            temp_c: Some(loaded.temp_c),
            dew_point_c: dew,
            wind_speed_ms: loaded.wind_speed_ms,
            wind_dir_deg: None,
            altimeter_hpa: loaded.pressure_hpa,
            raw_ob: None,
            lat: Some(city.lat),
            lon: Some(city.lon),
            elevation_m: Some(city.elevation_m),
            distance_km: Some(0.0),
            flight_category: None,
            visibility_m: None,
        };
        assert_eq!(anchor.icao_id, "PWS:Balcony-01");
        assert_eq!(anchor.distance_km, Some(0.0));
        assert!(anchor.dew_point_c.is_some());
    }
}
