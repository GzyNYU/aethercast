mod verify;

use anyhow::{anyhow, Result};
use chrono::Utc;
use clap::{Parser, Subcommand};
use std::collections::BTreeMap;
use std::path::PathBuf;
use verify::{
    render_metar_verification_section, run_verify_capture, run_verify_score, MetarScoresStore,
    VERIFY_SECTION_HEADING,
};
use weather_core::notify::{dispatch_notification, evaluate_sentinel_alerts, SentinelConfig};
use weather_core::types::{City, RouteWeatherRequest};
use weather_core::WeatherEngine;

#[derive(Parser)]
#[command(
    name = "aethercast",
    version,
    about = "AetherCast CLI — 7-source weather fusion, 51-member ENS, ERA5 backtesting & route weather"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Fetch 7-source fused forecast + 51-member ECMWF ENS for any global city
    Forecast {
        query: String,
        #[arg(long, default_value_t = 5)]
        days: u8,
        #[arg(long, default_value = "metric")]
        unit: String,
        #[arg(long)]
        json: bool,
    },
    /// Run strictly causal ERA5 backtest + Day 1->5 AI vs Physics decay curve
    Backtest {
        query: String,
        #[arg(long, default_value_t = 7)]
        days: u8,
        #[arg(long)]
        json: bool,
    },
    /// Evaluate corridor weather along a driving or cycling route (OSRM + Open-Meteo)
    Route {
        origin: String,
        destination: String,
        #[arg(long, default_value_t = 0)]
        depart_in_hours: u8,
        #[arg(long, default_value = "driving")]
        mode: String,
        #[arg(long)]
        json: bool,
    },
    /// Run global 12-city AI (ECMWF AIFS) vs Physics ERA5 benchmark report
    Benchmark {
        #[arg(long, default_value_t = 7)]
        days: u8,
        #[arg(long, default_value = "docs/BENCHMARKS.md")]
        out: PathBuf,
    },
    /// Capture live forecasts across 12 benchmark cities for future out-of-sample METAR verification
    VerifyCapture {
        #[arg(long, default_value = "docs/verification/forecasts_pending.jsonl")]
        out: PathBuf,
    },
    /// Score matured forecasts against real historical airport METAR observations and update BENCHMARKS.md
    VerifyScore {
        #[arg(long, default_value = "docs/verification/forecasts_pending.jsonl")]
        pending: PathBuf,
        #[arg(long, default_value = "docs/verification/metar_scores.json")]
        scores: PathBuf,
        #[arg(long, default_value = "docs/BENCHMARKS.md")]
        benchmark_md: PathBuf,
        #[arg(long, default_value = "docs/assets/metar-benchmark.svg")]
        svg_out: PathBuf,
    },
    /// Active weather sentinel: evaluate forecast thresholds & dispatch Webhook / ntfy alerts
    Watch {
        query: String,
        #[arg(long)]
        webhook: Option<String>,
        #[arg(long)]
        ntfy: Option<String>,
        #[arg(long, default_value_t = 60.0)]
        rain_prob: f64,
        #[arg(long, default_value_t = 4.0)]
        divergence: f64,
        #[arg(long)]
        temp_below: Option<f64>,
        #[arg(long)]
        temp_above: Option<f64>,
        #[arg(long, default_value_t = 30)]
        interval_min: u64,
        #[arg(long)]
        once: bool,
    },
    /// Aviation, alpine, stargazing & marine vertical atmospheric workbench report
    Pro {
        query: String,
        #[arg(long)]
        json: bool,
    },
    /// Find top-3 optimal outdoor weather windows over the next 1-7 days
    Window {
        query: String,
        #[arg(long, default_value = "hiking")]
        activity: String,
        #[arg(long, default_value_t = 3)]
        hours: u8,
        #[arg(long, default_value_t = 5)]
        days: u8,
        #[arg(long)]
        json: bool,
    },
}

fn fmt_temp(c: f64, unit: &str) -> String {
    if unit.eq_ignore_ascii_case("imperial") {
        format!("{:.1}°F", c * 9.0 / 5.0 + 32.0)
    } else {
        format!("{:.1}°C", c)
    }
}

type BenchSpec = (&'static str, &'static str, &'static str, f64, f64, f64, &'static str, &'static str);

fn benchmark_cities() -> Vec<City> {
    let specs: [BenchSpec; 12] = [
        ("bench-london", "London", "GB", 51.5072, -0.1276, 11.0, "Europe/London", "Oceanic"),
        ("bench-newyork", "New York", "US", 40.7128, -74.0060, 10.0, "America/New_York", "Humid Subtropical"),
        ("bench-beijing", "Beijing", "CN", 39.9042, 116.4074, 43.0, "Asia/Shanghai", "East Asian Monsoon"),
        ("bench-tokyo", "Tokyo", "JP", 35.6762, 139.6503, 40.0, "Asia/Tokyo", "Humid Subtropical"),
        ("bench-lhasa", "Lhasa", "CN", 29.6525, 91.1721, 3656.0, "Asia/Shanghai", "Highland Plateau"),
        ("bench-zurich", "Zurich", "CH", 47.3769, 8.5417, 408.0, "Europe/Zurich", "Alpine Continental"),
        ("bench-singapore", "Singapore", "SG", 1.3521, 103.8198, 15.0, "Asia/Singapore", "Equatorial"),
        ("bench-sydney", "Sydney", "AU", -33.8688, 151.2093, 20.0, "Australia/Sydney", "Temperate Maritime"),
        ("bench-reykjavik", "Reykjavik", "IS", 64.1466, -21.9426, 14.0, "Atlantic/Reykjavik", "Subpolar Oceanic"),
        ("bench-denver", "Denver", "US", 39.7392, -104.9903, 1609.0, "America/Denver", "Semi-Arid High Plains"),
        ("bench-cairo", "Cairo", "EG", 30.0444, 31.2357, 23.0, "Africa/Cairo", "Hot Desert"),
        ("bench-saopaulo", "Sao Paulo", "BR", -23.5505, -46.6333, 760.0, "America/Sao_Paulo", "Tropical Highland"),
    ];
    specs
        .into_iter()
        .enumerate()
        .map(|(i, (id, name, cc, lat, lon, elev, tz, climate))| City {
            id: id.into(),
            name: name.into(),
            local_name: None,
            country: climate.into(),
            country_code: cc.into(),
            admin1: None,
            lat,
            lon,
            elevation_m: elev,
            timezone: tz.into(),
            group_tag: climate.into(),
            sort_order: i as i32,
        })
        .collect()
}

fn benchmark_icao_fallback(city_id: &str) -> &'static str {
    match city_id {
        "bench-london" => "EGLL",
        "bench-newyork" => "KJRB",
        "bench-beijing" => "ZBAA",
        "bench-tokyo" => "RJTT",
        "bench-lhasa" => "ZULS",
        "bench-zurich" => "LSZH",
        "bench-singapore" => "WSSS",
        "bench-sydney" => "YSSY",
        "bench-reykjavik" => "BIRK",
        "bench-denver" => "KDEN",
        "bench-cairo" => "HECA",
        "bench-saopaulo" => "SBSP",
        _ => "EGLL",
    }
}

async fn resolve_city(engine: &WeatherEngine, query: &str) -> Result<City> {
    let hits = engine.search_cities(query, "en").await?;
    hits.into_iter()
        .next()
        .ok_or_else(|| anyhow!("City not found: {query}"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let engine = WeatherEngine::new_in_memory()?;

    match cli.command {
        Commands::Forecast { query, days, unit, json } => {
            let city = resolve_city(&engine, &query).await?;
            let rep = engine
                .fetch_fused_weather(&city, days, false, None::<fn(_)>)
                .await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&rep)?);
                return Ok(());
            }
            let c = &rep.current;
            println!(
                "{} ({}, {:.0}m) — {} | Consensus {:.0}% (N_eff={:.1})",
                rep.city.name,
                rep.city.country,
                rep.city.elevation_m,
                c.condition.label_en,
                c.consensus_score,
                c.effective_independent_sources
            );
            println!(
                "  Temp: {}  (P10–P90: {} ~ {})  Feels: {}  WBGT: {}",
                fmt_temp(c.temp_c, &unit),
                fmt_temp(c.temp_p10, &unit),
                fmt_temp(c.temp_p90, &unit),
                fmt_temp(c.feels_like_c, &unit),
                fmt_temp(c.wbgt_c, &unit),
            );
            println!(
                "  Wind: {:.1} m/s @ {:.0}°  Precip: {:.2} mm/h ({:.0}%)  RH: {:.0}%  P: {:.1} hPa",
                c.wind_speed_ms, c.wind_dir_deg, c.precip_mm, c.precip_prob_pct, c.humidity_pct, c.pressure_hpa
            );
            if let Some(ens) = &rep.ensemble {
                if let Some(h0) = ens.hourly.first() {
                    println!(
                        "  {} ({} members): P10={} P50={} P90={} σ={:.2}°C",
                        ens.model,
                        ens.member_count,
                        fmt_temp(h0.p10_c, &unit),
                        fmt_temp(h0.p50_c, &unit),
                        fmt_temp(h0.p90_c, &unit),
                        h0.std_c
                    );
                }
            }
            println!("  Active sources: {}/{}", rep.active_source_count, rep.total_enabled_sources);
        }
        Commands::Backtest { query, days, json } => {
            let city = resolve_city(&engine, &query).await?;
            let _ = engine.add_city(city.clone())?;
            let bt = engine.run_backtest(&city.id, days).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&bt)?);
                return Ok(());
            }
            println!(
                "Backtest: {} ({} → {}, {}h) — ERA5 Truth",
                bt.city.name, bt.start_date, bt.end_date, bt.total_hours
            );
            println!("  {}", bt.ablation.summary_en);
            println!(
                "  {:<3} {:<34} {:>8} {:>8} {:>8} {:>8}",
                "#", "Model / Strategy", "MAE°C", "RMSE°C", "CRPS", "vs v1"
            );
            for (i, r) in bt.leaderboard.iter().enumerate() {
                println!(
                    "  {:<3} {:<34} {:>8.3} {:>8.3} {:>8.3} {:>+7.1}%",
                    i + 1,
                    r.display_name,
                    r.mae_temp_c,
                    r.rmse_temp_c,
                    r.crps_temp_c,
                    r.skill_vs_median_pct
                );
            }
        }
        Commands::Route {
            origin,
            destination,
            depart_in_hours,
            mode,
            json,
        } => {
            let report = engine
                .plan_route_weather(RouteWeatherRequest {
                    origin_query: origin,
                    destination_query: destination,
                    depart_in_hours,
                    mode,
                })
                .await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
                return Ok(());
            }
            println!(
                "Route: {} → {} ({}) | {:.1} km · {:.0} min | Safety Score: {:.0}/100",
                report.origin_name,
                report.destination_name,
                report.mode,
                report.total_distance_km,
                report.total_duration_min,
                report.safety_score
            );
            println!("  Verdict: {}", report.verdict_en);
            for w in &report.waypoints {
                println!(
                    "  [{:>3}% {:>5.1}km] {:>5.1}°C  {:>4.1}mm ({:>2.0}%)  wind {:>4.1}m/s  [{}] {}",
                    w.progress_pct as i32,
                    w.distance_km,
                    w.temp_c,
                    w.precip_mm,
                    w.precip_prob_pct,
                    w.wind_speed_ms,
                    w.risk_level.to_uppercase(),
                    w.risk_note_en
                );
            }
        }
        Commands::Benchmark { days, out } => {
            let cities = benchmark_cities();
            let mut model_sums: BTreeMap<String, (String, f64, f64, usize)> = BTreeMap::new();
            let mut lt_sums: BTreeMap<(String, u8), (String, f64, usize)> = BTreeMap::new();
            let mut city_rows = Vec::new();
            let mut metar_rows = Vec::new();
            let mut ok_count = 0usize;

            for city in &cities {
                eprint!("Benchmarking {} ({})... ", city.name, city.country);
                let _ = engine.add_city(city.clone());
                match engine.run_backtest(&city.id, days).await {
                    Ok(bt) => {
                        ok_count += 1;
                        eprintln!(
                            "OK (v2 MAE={:.2}°C, v1={:.2}°C, gain={:+.1}%, cov={:.1}%)",
                            bt.ablation.v2_dynamic_mae,
                            bt.ablation.v1_median_mae,
                            bt.ablation.improvement_vs_v1_pct,
                            bt.ablation.p10_p90_coverage_pct
                        );
                        city_rows.push(format!(
                            "| {} | {} | {:.0}m | {:.3} | {:.3} | {:+.1}% | {} ({:.3}) | {:.1}% |",
                            city.name,
                            city.country,
                            city.elevation_m,
                            bt.ablation.v2_dynamic_mae,
                            bt.ablation.v1_median_mae,
                            bt.ablation.improvement_vs_v1_pct,
                            bt.ablation.best_single_model,
                            bt.ablation.best_single_mae,
                            bt.ablation.p10_p90_coverage_pct
                        ));
                        // Best-effort live METAR airport ground-truth vs AetherCast Fused check (timeout bounded)
                        if let Ok(Ok(rep)) = tokio::time::timeout(
                            std::time::Duration::from_secs(6),
                            engine.fetch_fused_weather(city, 1, true, None::<fn(_)>),
                        )
                        .await
                        {
                            if let Some(metar) = &rep.metar_observation {
                                if let Some(obs_t) = metar.temp_c {
                                    let pre_t = rep
                                        .nowcast_assimilation
                                        .as_ref()
                                        .map(|a| a.pre_assimilation_temp_c)
                                        .unwrap_or(rep.current.temp_c);
                                    let delta_after = rep.current.temp_c - obs_t;
                                    let wind_s = metar
                                        .wind_speed_ms
                                        .map(|w| format!("{w:.1} m/s"))
                                        .unwrap_or_else(|| "—".into());
                                    metar_rows.push(format!(
                                        "| {} | `{}` | {:.1}°C | {:.1}°C | {:.1}°C | {:+.1}°C | {} |",
                                        city.name,
                                        metar.icao_id,
                                        obs_t,
                                        pre_t,
                                        rep.current.temp_c,
                                        delta_after,
                                        wind_s
                                    ));
                                }
                            }
                        }
                        for r in &bt.leaderboard {
                            let label = match r.model_id.as_str() {
                                "fusion_v2_huber" => "v2 Dynamic Huber + 24h Harmonic".to_string(),
                                "baseline_v1_median" => "v1 Static Median Baseline".to_string(),
                                _ => r.display_name.clone(),
                            };
                            let e = model_sums
                                .entry(r.model_id.clone())
                                .or_insert((label, 0.0, 0.0, 0));
                            e.1 += r.mae_temp_c;
                            e.2 += r.crps_temp_c;
                            e.3 += 1;
                        }
                        for c in &bt.lead_time_curves {
                            for p in &c.points {
                                let e = lt_sums
                                    .entry((c.model_id.clone(), p.lead_days))
                                    .or_insert((c.display_name.clone(), 0.0, 0));
                                e.1 += p.mae_c;
                                e.2 += 1;
                            }
                        }
                    }
                    Err(err) => {
                        eprintln!("SKIP ({err})");
                    }
                }
                // Gentle pacing to avoid upstream rate limits
                tokio::time::sleep(std::time::Duration::from_millis(900)).await;
            }

            if ok_count == 0 {
                return Err(anyhow!("All benchmark cities failed"));
            }

            let mut agg: Vec<(String, String, f64, f64, usize)> = model_sums
                .into_iter()
                .map(|(id, (label, ms, cs, n))| (id, label, ms / n as f64, cs / n as f64, n))
                .collect();
            agg.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

            let mut md = vec![
                "# Global Multi-Model Weather Benchmark".to_string(),
                "".to_string(),
                format!(
                    "**Generated:** {} UTC · **Cities Evaluated:** {}/12 · **Window:** {} days vs ERA5 Reanalysis Truth",
                    Utc::now().format("%Y-%m-%d %H:%M"),
                    ok_count,
                    days
                ),
                "".to_string(),
                "Automatically produced by `aethercast benchmark` (`.github/workflows/benchmark.yml`).".to_string(),
                "".to_string(),
                "## Global Average Leaderboard".to_string(),
                "".to_string(),
                "| Rank | Model / Strategy | Mean MAE (°C) | Mean CRPS | Cities |".to_string(),
                "| :---: | :--- | :---: | :---: | :---: |".to_string(),
            ];
            for (i, (_, label, mae, crps, n)) in agg.iter().enumerate() {
                let row_label = if i == 0 { format!("**{label}**") } else { label.clone() };
                md.push(format!("| {} | {} | {:.3} | {:.3} | {} |", i + 1, row_label, mae, crps, n));
            }

            md.push("".to_string());
            md.push("## Lead-Time Skill Decay (Global Mean MAE °C · AI vs. Physics)".to_string());
            md.push("".to_string());
            md.push("| Model | Day 1 | Day 2 | Day 3 | Day 5 |".to_string());
            md.push("| :--- | :---: | :---: | :---: | :---: |".to_string());
            for (id, label) in [
                ("fusion_multi_median", "Multi-Model Fusion"),
                ("open_meteo_ecmwf", "ECMWF IFS"),
                ("open_meteo_aifs", "ECMWF AIFS (AI)"),
                ("open_meteo_gfs", "NOAA GFS"),
                ("open_meteo_icon", "DWD ICON"),
            ] {
                let cell = |d: u8| -> String {
                    lt_sums
                        .get(&(id.to_string(), d))
                        .map(|(_, s, n)| format!("{:.3}", s / *n as f64))
                        .unwrap_or_else(|| "—".into())
                };
                md.push(format!("| {} | {} | {} | {} | {} |", label, cell(1), cell(2), cell(3), cell(5)));
            }

            md.push("".to_string());
            md.push("## Per-City Results Across Climate Zones".to_string());
            md.push("".to_string());
            md.push("| City | Climate Zone | Elev. | v2 MAE (°C) | v1 MAE (°C) | Gain vs v1 | Best Single (MAE) | P10–P90 Cov. |".to_string());
            md.push("| :--- | :--- | :---: | :---: | :---: | :---: | :--- | :---: |".to_string());
            md.extend(city_rows);
            if !metar_rows.is_empty() {
                md.push("".to_string());
                md.push("## Live METAR Airport Ground-Truth Spot Check".to_string());
                md.push("".to_string());
                md.push("| City | ICAO Station | Observed METAR | Pre-Assim Fused | Assimilated Fused | Δ After Assim | Wind |".to_string());
                md.push("| :--- | :---: | :---: | :---: | :---: | :---: | :---: |".to_string());
                md.extend(metar_rows);
            }
            // Preserve existing Independent Out-of-Sample Airport METAR Verification section
            let existing_md = std::fs::read_to_string(&out).unwrap_or_default();
            if let Some(idx) = existing_md.find(VERIFY_SECTION_HEADING) {
                md.push("".to_string());
                md.push(existing_md[idx..].trim_end().to_string());
            } else if let Ok(raw_scores) = std::fs::read_to_string("docs/verification/metar_scores.json") {
                if let Ok(store) = serde_json::from_str::<MetarScoresStore>(&raw_scores) {
                    md.push("".to_string());
                    md.push(render_metar_verification_section(&store).trim_end().to_string());
                }
            }
            md.push("".to_string());

            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&out, md.join("\n"))?;
            println!("Wrote benchmark report to {}", out.display());
        }
        Commands::VerifyCapture { out } => {
            let cities = benchmark_cities();
            run_verify_capture(&engine, &cities, benchmark_icao_fallback, &out).await?;
        }
        Commands::VerifyScore {
            pending,
            scores,
            benchmark_md,
            svg_out,
        } => {
            run_verify_score(&engine, &pending, &scores, &benchmark_md, &svg_out).await?;
        }
        Commands::Watch {
            query,
            webhook,
            ntfy,
            rain_prob,
            divergence,
            temp_below,
            temp_above,
            interval_min,
            once,
        } => {
            let city = resolve_city(&engine, &query).await?;
            let cfg = SentinelConfig {
                webhook_url: webhook,
                webhook_secret: std::env::var("AETHERCAST_WEBHOOK_SECRET")
                    .ok()
                    .filter(|s| !s.trim().is_empty()),
                ntfy_topic: ntfy,
                rain_prob_threshold: rain_prob,
                divergence_threshold_c: divergence,
                temp_below_c: temp_below,
                temp_above_c: temp_above,
            };
            loop {
                let rep = engine
                    .fetch_fused_weather(&city, 2, true, None::<fn(_)>)
                    .await?;
                let alerts = evaluate_sentinel_alerts(&rep, &cfg);
                if alerts.is_empty() {
                    println!(
                        "[{}] {} — OK ({:.1}°C, consensus {:.0}%, no threshold breached)",
                        Utc::now().format("%H:%M UTC"),
                        rep.city.name,
                        rep.current.temp_c,
                        rep.current.consensus_score
                    );
                } else {
                    let title = format!("AetherCast Alert · {}", rep.city.name);
                    let body = alerts.join("\n");
                    println!("[{}] {title}\n{body}", Utc::now().format("%H:%M UTC"));
                    if cfg.webhook_url.is_some() || cfg.ntfy_topic.is_some() {
                        match dispatch_notification(&engine.client, &cfg, &title, &body).await {
                            Ok(ch) => println!("  Delivered via: {}", ch.join(", ")),
                            Err(e) => eprintln!("  Delivery failed: {e}"),
                        }
                    }
                }
                if once {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(interval_min.max(1) * 60)).await;
            }
        }
        Commands::Pro { query, json } => {
            let city = resolve_city(&engine, &query).await?;
            let pro = engine.get_pro_atmosphere_for_city(&city).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&pro)?);
            } else {
                println!(
                    "{} ({:.0}m) · Flight: {} · LCL Cloud Base: {:.0}m AGL · 0°C Freezing: {:.0}m MSL · CAPE: {:.0} J/kg",
                    pro.city_name, pro.elevation_m, pro.flight_category, pro.lcl_cloud_base_m, pro.freezing_level_m, pro.cape_j_kg
                );
                println!(
                    "Stargazing: {:.0}/100 (Low {:.0}% / Mid {:.0}% / High {:.0}% · Moon {:.0}%)",
                    pro.stargazing_score, pro.cloud_low_pct, pro.cloud_mid_pct, pro.cloud_high_pct, pro.moon_illumination_pct
                );
                if let Some(m) = &pro.marine {
                    println!(
                        "Marine: Wave {:.2}m @ {:.1}s ({:.0}°) · Swell {:.2}m @ {:.1}s · SST {}",
                        m.wave_height_m,
                        m.wave_period_s,
                        m.wave_direction_deg,
                        m.swell_height_m,
                        m.swell_period_s,
                        m.sea_surface_temp_c.map(|v| format!("{v:.1}°C")).unwrap_or_else(|| "—".into())
                    );
                }
                for lvl in &pro.sounding {
                    println!(
                        "  {:4} hPa · {:5.0}m · T {:5.1}°C · Td {:5.1}°C · RH {:3.0}% · Wind {:4.1} m/s",
                        lvl.pressure_hpa, lvl.height_m, lvl.temp_c, lvl.dew_point_c, lvl.humidity_pct, lvl.wind_speed_ms
                    );
                }
            }
        }
        Commands::Window {
            query,
            activity,
            hours,
            days,
            json,
        } => {
            let city = resolve_city(&engine, &query).await?;
            let report = engine
                .find_best_weather_windows_for_city(&city, &activity, hours, days)
                .await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "Best {} windows for {} ({}h duration, scanning {}d):",
                    report.activity, report.city_name, report.duration_hours, report.days_scanned
                );
                for w in &report.windows {
                    println!(
                        "  #{} [{:.1}/100] {}–{} | {}",
                        w.rank, w.score, w.start_local, w.end_local, w.reason_en
                    );
                }
            }
        }
    }

    Ok(())
}

