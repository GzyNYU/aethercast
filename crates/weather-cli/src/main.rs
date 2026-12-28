use anyhow::{anyhow, Result};
use chrono::Utc;
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use weather_core::notify::{dispatch_notification, evaluate_sentinel_alerts, SentinelConfig};
use weather_core::providers::aux_feeds::fetch_metar_history_by_icao;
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

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PendingVerificationRecord {
    issued_at_utc: i64,
    city: String,
    icao: String,
    target_utc: i64,
    lead_hours: u8,
    fused_temp_c: f64,
    pre_assim_temp_c: f64,
    models: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct VerificationBucket {
    model_id: String,
    lead_hours: u8,
    abs_err_sum: f64,
    bias_sum: f64,
    count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct MetarScoresStore {
    updated_at_utc: i64,
    pending_count: usize,
    total_scored_pairs: u64,
    buckets: Vec<VerificationBucket>,
}

const VERIFY_SECTION_HEADING: &str = "## Independent Out-of-Sample Airport METAR Verification";

fn render_metar_verification_section(store: &MetarScoresStore) -> String {
    let mut lines = vec![
        VERIFY_SECTION_HEADING.to_string(),
        "".to_string(),
        "Strictly out-of-sample verification against **real physical airport METAR thermometers** (zero ERA5 dependency), automatically updated by `.github/workflows/verify-metar.yml`.".to_string(),
        "".to_string(),
    ];
    if store.buckets.is_empty() {
        lines.push(format!(
            "> Pending first +6h maturation window ({} captured forecast targets queued for scoring).",
            store.pending_count
        ));
        lines.push("".to_string());
        return lines.join("\n");
    }
    let mut by_model: BTreeMap<String, BTreeMap<u8, &VerificationBucket>> = BTreeMap::new();
    for b in &store.buckets {
        by_model
            .entry(b.model_id.clone())
            .or_default()
            .insert(b.lead_hours, b);
    }
    lines.push(format!(
        "**Updated:** {} UTC · **Scored Forecast Pairs:** {} · **Queued Pending:** {}",
        chrono::DateTime::from_timestamp(store.updated_at_utc, 0)
            .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_else(|| "—".into()),
        store.total_scored_pairs,
        store.pending_count
    ));
    lines.push("".to_string());
    lines.push("| Model / Strategy | +6h MAE (°C) | +12h MAE (°C) | +24h MAE (°C) | +48h MAE (°C) | Samples |".to_string());
    lines.push("| :--- | :---: | :---: | :---: | :---: | :---: |".to_string());

    let label_for = |id: &str| -> String {
        match id {
            "aethercast_fused" => "**AetherCast Fused (Assimilated)**".to_string(),
            "aethercast_pre_assim" => "AetherCast Fused (Pre-Assim)".to_string(),
            "open_meteo_ecmwf" => "ECMWF IFS".to_string(),
            "open_meteo_aifs" => "ECMWF AIFS (AI)".to_string(),
            "open_meteo_icon" => "DWD ICON".to_string(),
            "open_meteo_gfs" => "NOAA GFS".to_string(),
            "open_meteo_jma" => "JMA GSM/MSM".to_string(),
            "open_meteo_gem" => "CMC GEM".to_string(),
            "open_meteo_hrrr" => "NOAA HRRR (3km)".to_string(),
            "open_meteo_arome" => "Météo-France AROME (2km)".to_string(),
            "open_meteo_ukmo" => "UK Met Office".to_string(),
            "met_norway" => "MET Norway".to_string(),
            other => other.to_string(),
        }
    };

    let mut rows: Vec<(f64, String)> = Vec::new();
    for (model_id, leads) in &by_model {
        let mut total_n = 0u64;
        let mut weighted_err = 0.0;
        let cell = |lh: u8| -> String {
            leads
                .get(&lh)
                .filter(|b| b.count > 0)
                .map(|b| format!("{:.2}", b.abs_err_sum / b.count as f64))
                .unwrap_or_else(|| "—".into())
        };
        for b in leads.values() {
            total_n += b.count;
            weighted_err += b.abs_err_sum;
        }
        let sort_key = if total_n > 0 {
            weighted_err / total_n as f64
        } else {
            999.0
        };
        rows.push((
            sort_key,
            format!(
                "| {} | {} | {} | {} | {} | {} |",
                label_for(model_id),
                cell(6),
                cell(12),
                cell(24),
                cell(48),
                total_n
            ),
        ));
    }
    rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for (_, row) in rows {
        lines.push(row);
    }
    lines.push("".to_string());
    lines.join("\n")
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render_metar_benchmark_svg(store: &MetarScoresStore) -> String {
    let mut by_model: BTreeMap<String, BTreeMap<u8, &VerificationBucket>> = BTreeMap::new();
    for b in &store.buckets {
        by_model
            .entry(b.model_id.clone())
            .or_default()
            .insert(b.lead_hours, b);
    }

    let label_for = |id: &str| -> &'static str {
        match id {
            "aethercast_fused" => "AetherCast Fused (Assimilated)",
            "aethercast_pre_assim" => "AetherCast Fused (Pre-Assim)",
            "open_meteo_ecmwf" => "ECMWF IFS",
            "open_meteo_aifs" => "ECMWF AIFS (AI)",
            "open_meteo_icon" => "DWD ICON",
            "open_meteo_gfs" => "NOAA GFS",
            "open_meteo_jma" => "JMA GSM/MSM",
            "open_meteo_gem" => "CMC GEM",
            "open_meteo_hrrr" => "NOAA HRRR (3km)",
            "open_meteo_arome" => "Météo-France AROME (2km)",
            "open_meteo_ukmo" => "UK Met Office",
            "met_norway" => "MET Norway",
            _ => "Unknown Model",
        }
    };

    let color_for = |id: &str| -> &'static str {
        match id {
            "aethercast_fused" => "#10b981",
            "aethercast_pre_assim" => "#34d399",
            "open_meteo_ecmwf" => "#38bdf8",
            "open_meteo_aifs" => "#a855f7",
            "open_meteo_gfs" => "#f59e0b",
            "open_meteo_icon" => "#60a5fa",
            _ => "#64748b",
        }
    };

    struct BarRow {
        id: String,
        label: String,
        mae: f64,
        samples: u64,
        leads: Vec<u8>,
    }

    let mut rows: Vec<BarRow> = Vec::new();
    for (model_id, leads) in &by_model {
        let mut total_n = 0u64;
        let mut weighted_err = 0.0;
        let mut lead_list = Vec::new();
        for (&lh, b) in leads {
            if b.count > 0 {
                total_n += b.count;
                weighted_err += b.abs_err_sum;
                lead_list.push(lh);
            }
        }
        if total_n > 0 {
            let lbl = label_for(model_id);
            rows.push(BarRow {
                label: if lbl == "Unknown Model" {
                    model_id.clone()
                } else {
                    lbl.to_string()
                },
                id: model_id.clone(),
                mae: weighted_err / total_n as f64,
                samples: total_n,
                leads: lead_list,
            });
        }
    }
    rows.sort_by(|a, b| a.mae.partial_cmp(&b.mae).unwrap_or(std::cmp::Ordering::Equal));
    rows.truncate(10);

    let updated = chrono::DateTime::from_timestamp(store.updated_at_utc, 0)
        .map(|d| d.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|| "Pending".into());

    let max_mae = rows
        .iter()
        .map(|r| r.mae)
        .fold(1.0_f64, f64::max)
        .max(1.5)
        * 1.12;

    let mut active_leads: Vec<u8> = store
        .buckets
        .iter()
        .filter(|b| b.count > 0)
        .map(|b| b.lead_hours)
        .collect();
    active_leads.sort();
    active_leads.dedup();

    let mut svg = String::new();
    svg.push_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="820" height="400" viewBox="0 0 820 400" role="img" aria-label="AetherCast Live Airport METAR Verification Leaderboard">"#,
    );
    svg.push_str(
        r##"<defs>
  <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0%" stop-color="#0b1120"/>
    <stop offset="100%" stop-color="#111a2e"/>
  </linearGradient>
</defs>
<rect width="820" height="400" rx="18" fill="url(#bg)" stroke="#1e293b" stroke-width="1.5"/>"##,
    );

    svg.push_str(r##"<text x="30" y="42" fill="#f8fafc" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="18" font-weight="700">Live Out-of-Sample Airport METAR Benchmark</text>"##);
    svg.push_str(&format!(
        r##"<text x="30" y="64" fill="#94a3b8" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="11.5">Updated {} · {} scored pairs · {} pending targets · Lower MAE is better</text>"##,
        escape_xml(&updated),
        store.total_scored_pairs,
        store.pending_count
    ));

    // Lead-time badges on top right
    let badge_leads = [6u8, 12, 24, 48];
    for (i, lh) in badge_leads.iter().enumerate() {
        let active = active_leads.contains(lh);
        let x = 576 + i * 54;
        let fill = if active { "#064e3b" } else { "#0f172a" };
        let stroke = if active { "#10b981" } else { "#334155" };
        let text_fill = if active { "#6ee7b7" } else { "#64748b" };
        svg.push_str(&format!(
            r##"<rect x="{x}" y="26" width="46" height="22" rx="11" fill="{fill}" stroke="{stroke}" stroke-width="1"/>
<text x="{}" y="41" text-anchor="middle" fill="{text_fill}" font-family="ui-monospace,SFMono-Regular,monospace" font-size="10.5" font-weight="600">+{lh}h</text>"##,
            x + 23
        ));
    }

    svg.push_str(r##"<line x1="30" y1="80" x2="790" y2="80" stroke="#1e293b" stroke-width="1"/>"##);

    if rows.is_empty() {
        svg.push_str(
            r##"<text x="410" y="210" text-anchor="middle" fill="#94a3b8" font-family="ui-sans-serif,system-ui,sans-serif" font-size="14">Awaiting first +6h airport METAR maturation window...</text>"##,
        );
    } else {
        let bar_x = 275.0;
        let max_bar_w = 405.0;
        let start_y = 104.0;
        let row_h = 27.5;
        for (idx, row) in rows.iter().enumerate() {
            let y = start_y + idx as f64 * row_h;
            let bar_w = ((row.mae / max_mae) * max_bar_w).max(6.0);
            let color = color_for(&row.id);
            let is_fused = row.id == "aethercast_fused";
            if is_fused {
                svg.push_str(&format!(
                    r##"<rect x="24" y="{:.1}" width="772" height="24" rx="6" fill="#10b981" fill-opacity="0.10" stroke="#10b981" stroke-opacity="0.28"/>"##,
                    y - 4.0
                ));
            }
            let lbl_fill = if is_fused { "#6ee7b7" } else { "#e2e8f0" };
            let lbl_weight = if is_fused { "700" } else { "500" };
            svg.push_str(&format!(
                r##"<text x="34" y="{ty:.1}" fill="{lbl_fill}" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="11.5" font-weight="{lbl_weight}">#{idx_p}  {lbl}</text>
<rect x="{bx:.0}" y="{by:.1}" width="{mw:.0}" height="12" rx="6" fill="#1e293b"/>
<rect x="{bx:.0}" y="{by:.1}" width="{bw:.1}" height="12" rx="6" fill="{color}"/>
<text x="692" y="{ty:.1}" fill="#f8fafc" font-family="ui-monospace,SFMono-Regular,monospace" font-size="11.5" font-weight="600">{mae:.2}°C</text>
<text x="786" y="{ty:.1}" text-anchor="end" fill="#64748b" font-family="ui-monospace,SFMono-Regular,monospace" font-size="10.5">n={samples}</text>"##,
                ty = y + 12.0,
                lbl_fill = lbl_fill,
                lbl_weight = lbl_weight,
                idx_p = idx + 1,
                lbl = escape_xml(&row.label),
                bx = bar_x,
                by = y + 2.0,
                mw = max_bar_w,
                bw = bar_w,
                color = color,
                mae = row.mae,
                samples = row.samples
            ));
            let _ = row.leads.len();
        }
    }

    svg.push_str(
        r##"<text x="30" y="382" fill="#475569" font-family="ui-sans-serif,system-ui,sans-serif" font-size="10">Source: Automated 6h cadence via .github/workflows/verify-metar.yml · Real airport METAR thermometers (zero ERA5 dependency) · github.com/GzyNYU/aethercast</text>"##,
    );
    svg.push_str("</svg>\n");
    svg
}

fn upsert_verify_section(md_path: &PathBuf, section: &str) -> Result<()> {
    let existing = std::fs::read_to_string(md_path).unwrap_or_default();
    let updated = if let Some(idx) = existing.find(VERIFY_SECTION_HEADING) {
        let prefix = existing[..idx].trim_end();
        format!("{prefix}\n\n{section}")
    } else if existing.trim().is_empty() {
        section.to_string()
    } else {
        format!("{}\n\n{section}", existing.trim_end())
    };
    if let Some(parent) = md_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(md_path, updated)?;
    Ok(())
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
            let now_utc = Utc::now().timestamp();
            let cutoff_utc = now_utc - 14 * 86400;

            let mut records: Vec<PendingVerificationRecord> = std::fs::read_to_string(&out)
                .unwrap_or_default()
                .lines()
                .filter_map(|l| serde_json::from_str::<PendingVerificationRecord>(l).ok())
                .filter(|r| r.issued_at_utc >= cutoff_utc)
                .collect();
            let mut seen: HashSet<(i64, String, i64)> = records
                .iter()
                .map(|r| (r.issued_at_utc / 3600, r.city.clone(), r.target_utc))
                .collect();

            let mut added = 0usize;
            for city in &cities {
                print!("Capturing {} ({})... ", city.name, benchmark_icao_fallback(&city.id));
                match engine.fetch_fused_weather(city, 3, true, None::<fn(_)>).await {
                    Ok(rep) => {
                        let icao = rep
                            .metar_observation
                            .as_ref()
                            .map(|m| m.icao_id.clone())
                            .unwrap_or_else(|| benchmark_icao_fallback(&city.id).to_string());
                        let t0_ts = rep.hourly.first().map(|h| h.timestamp).unwrap_or(now_utc);
                        let t0_nudge = rep
                            .nowcast_assimilation
                            .as_ref()
                            .map(|a| a.applied_t0_delta_c)
                            .unwrap_or(0.0);
                        let tau = rep
                            .nowcast_assimilation
                            .as_ref()
                            .map(|a| a.decay_tau_hours)
                            .unwrap_or(3.5);
                        let mut city_added = 0usize;
                        for lead_h in [6u8, 12, 24, 48] {
                            let target_ts = t0_ts + (lead_h as i64) * 3600;
                            let Some(pt) = rep
                                .hourly
                                .iter()
                                .min_by_key(|h| (h.timestamp - target_ts).abs())
                            else {
                                continue;
                            };
                            if (pt.timestamp - target_ts).abs() > 1800 {
                                continue;
                            }
                            let key = (now_utc / 3600, city.name.clone(), pt.timestamp);
                            if !seen.insert(key) {
                                continue;
                            }
                            let applied_lead = if (lead_h as f64) < 8.0 && t0_nudge.abs() > 0.0 {
                                let taper = ((8.0 - lead_h as f64) / 2.0).clamp(0.0, 1.0);
                                t0_nudge * (-(lead_h as f64) / tau).exp() * taper
                            } else {
                                0.0
                            };
                            let mut models = BTreeMap::new();
                            for c in &pt.contributions {
                                if let Some(t) = c.bias_adjusted_temp_c.or(c.raw_temp_c) {
                                    models.insert(c.provider_id.clone(), (t * 100.0).round() / 100.0);
                                }
                            }
                            records.push(PendingVerificationRecord {
                                issued_at_utc: now_utc,
                                city: city.name.clone(),
                                icao: icao.clone(),
                                target_utc: pt.timestamp,
                                lead_hours: lead_h,
                                fused_temp_c: (pt.temp_c * 100.0).round() / 100.0,
                                pre_assim_temp_c: ((pt.temp_c - applied_lead) * 100.0).round() / 100.0,
                                models,
                            });
                            city_added += 1;
                            added += 1;
                        }
                        println!("OK (+{city_added} targets, ICAO {icao})");
                    }
                    Err(e) => {
                        eprintln!("SKIP ({e})");
                    }
                }
                tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            }

            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let jsonl = records
                .iter()
                .filter_map(|r| serde_json::to_string(r).ok())
                .collect::<Vec<_>>()
                .join("\n");
            std::fs::write(&out, if jsonl.is_empty() { String::new() } else { format!("{jsonl}\n") })?;
            println!("Captured {added} new targets ({} total pending) -> {}", records.len(), out.display());
        }
        Commands::VerifyScore {
            pending,
            scores,
            benchmark_md,
            svg_out,
        } => {
            let now_utc = Utc::now().timestamp();
            let all_pending: Vec<PendingVerificationRecord> = std::fs::read_to_string(&pending)
                .unwrap_or_default()
                .lines()
                .filter_map(|l| serde_json::from_str::<PendingVerificationRecord>(l).ok())
                .collect();

            let mut store: MetarScoresStore = std::fs::read_to_string(&scores)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();

            let matured_icaos: Vec<String> = all_pending
                .iter()
                .filter(|r| r.target_utc <= now_utc - 1800)
                .map(|r| r.icao.clone())
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();

            let obs_all = if matured_icaos.is_empty() {
                vec![]
            } else {
                let refs: Vec<&str> = matured_icaos.iter().map(|s| s.as_str()).collect();
                fetch_metar_history_by_icao(&engine.client, &refs, 72)
                    .await
                    .unwrap_or_default()
            };

            let mut bucket_map: BTreeMap<(String, u8), VerificationBucket> = store
                .buckets
                .into_iter()
                .map(|b| ((b.model_id.clone(), b.lead_hours), b))
                .collect();

            let mut remaining = Vec::new();
            let mut scored_now = 0u64;
            for rec in all_pending {
                if rec.target_utc > now_utc - 1800 {
                    remaining.push(rec);
                    continue;
                }
                let matched = obs_all
                    .iter()
                    .filter(|o| o.icao_id.eq_ignore_ascii_case(&rec.icao) && o.temp_c.is_some())
                    .min_by_key(|o| (o.observed_at_utc - rec.target_utc).abs())
                    .filter(|o| (o.observed_at_utc - rec.target_utc).abs() <= 2100);

                if let Some(obs) = matched {
                    let y = obs.temp_c.unwrap();
                    let mut add_err = |model_id: &str, pred: f64| {
                        let e = pred - y;
                        let b = bucket_map
                            .entry((model_id.to_string(), rec.lead_hours))
                            .or_insert_with(|| VerificationBucket {
                                model_id: model_id.to_string(),
                                lead_hours: rec.lead_hours,
                                ..Default::default()
                            });
                        b.abs_err_sum += e.abs();
                        b.bias_sum += e;
                        b.count += 1;
                    };
                    add_err("aethercast_fused", rec.fused_temp_c);
                    add_err("aethercast_pre_assim", rec.pre_assim_temp_c);
                    for (mid, pred) in &rec.models {
                        add_err(mid, *pred);
                    }
                    scored_now += 1;
                } else if now_utc - rec.target_utc < 72 * 3600 {
                    // Keep until observation arrives or window expires
                    remaining.push(rec);
                }
            }

            store.updated_at_utc = now_utc;
            store.pending_count = remaining.len();
            store.total_scored_pairs += scored_now;
            store.buckets = bucket_map.into_values().collect();

            if let Some(parent) = pending.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let rem_jsonl = remaining
                .iter()
                .filter_map(|r| serde_json::to_string(r).ok())
                .collect::<Vec<_>>()
                .join("\n");
            std::fs::write(&pending, if rem_jsonl.is_empty() { String::new() } else { format!("{rem_jsonl}\n") })?;

            if let Some(parent) = scores.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&scores, serde_json::to_string_pretty(&store)?)?;

            let section = render_metar_verification_section(&store);
            upsert_verify_section(&benchmark_md, &section)?;
            if let Some(parent) = svg_out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&svg_out, render_metar_benchmark_svg(&store))?;
            println!(
                "Scored {scored_now} matured records ({} total scored, {} pending) -> {} & {}",
                store.total_scored_pairs,
                store.pending_count,
                benchmark_md.display(),
                svg_out.display()
            );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_metar_benchmark_svg() {
        let store = MetarScoresStore {
            updated_at_utc: 1798440465,
            pending_count: 133,
            total_scored_pairs: 11,
            buckets: vec![
                VerificationBucket {
                    model_id: "aethercast_fused".into(),
                    lead_hours: 6,
                    abs_err_sum: 11.77,
                    bias_sum: -7.57,
                    count: 11,
                },
                VerificationBucket {
                    model_id: "open_meteo_ecmwf".into(),
                    lead_hours: 6,
                    abs_err_sum: 17.4,
                    bias_sum: -11.8,
                    count: 11,
                },
                VerificationBucket {
                    model_id: "open_meteo_aifs".into(),
                    lead_hours: 12,
                    abs_err_sum: 10.5,
                    bias_sum: -5.0,
                    count: 10,
                },
            ],
        };
        let svg = render_metar_benchmark_svg(&store);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("AetherCast Fused (Assimilated)"));
        assert!(svg.contains("ECMWF IFS"));
        assert!(svg.contains("ECMWF AIFS (AI)"));
        assert!(svg.contains("+6h"));
        assert!(svg.contains("+12h"));
        assert!(svg.contains("11 scored pairs"));
        assert!(svg.contains("133 pending targets"));
        assert!(svg.contains("#10b981"));
        assert!(svg.trim_end().ends_with("</svg>"));
    }
}
