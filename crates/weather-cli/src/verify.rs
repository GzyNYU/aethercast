use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use weather_core::providers::aux_feeds::fetch_metar_history_by_icao;
use weather_core::types::City;
use weather_core::WeatherEngine;

pub const VERIFY_SECTION_HEADING: &str = "## Independent Out-of-Sample Airport METAR Verification";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingVerificationRecord {
    pub issued_at_utc: i64,
    pub city: String,
    pub icao: String,
    pub target_utc: i64,
    pub lead_hours: u8,
    pub fused_temp_c: f64,
    pub pre_assim_temp_c: f64,
    #[serde(default)]
    pub fused_dew_point_c: Option<f64>,
    #[serde(default)]
    pub fused_wind_ms: Option<f64>,
    #[serde(default)]
    pub fused_pressure_hpa: Option<f64>,
    pub models: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VerificationBucket {
    pub model_id: String,
    pub lead_hours: u8,
    pub abs_err_sum: f64,
    pub bias_sum: f64,
    pub count: u64,
    #[serde(default)]
    pub td_abs_err_sum: f64,
    #[serde(default)]
    pub td_count: u64,
    #[serde(default)]
    pub wind_abs_err_sum: f64,
    #[serde(default)]
    pub wind_count: u64,
    #[serde(default)]
    pub pressure_abs_err_sum: f64,
    #[serde(default)]
    pub pressure_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MetarScoresStore {
    pub updated_at_utc: i64,
    pub pending_count: usize,
    pub total_scored_pairs: u64,
    pub buckets: Vec<VerificationBucket>,
}

fn label_for(id: &str) -> String {
    match id {
        "aethercast_fused" => "AetherCast Fused (Assimilated)".to_string(),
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
}

fn color_for(id: &str) -> &'static str {
    match id {
        "aethercast_fused" => "#10b981",
        "aethercast_pre_assim" => "#34d399",
        "open_meteo_ecmwf" => "#38bdf8",
        "open_meteo_aifs" => "#a855f7",
        "open_meteo_gfs" => "#f59e0b",
        "open_meteo_icon" => "#60a5fa",
        _ => "#64748b",
    }
}

pub fn render_metar_verification_section(store: &MetarScoresStore) -> String {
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
        let disp = if model_id == "aethercast_fused" {
            format!("**{}**", label_for(model_id))
        } else {
            label_for(model_id)
        };
        rows.push((
            sort_key,
            format!(
                "| {} | {} | {} | {} | {} | {} |",
                disp,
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

    // Multi-variable fused summary (Temp / Dew Point / Wind / Pressure)
    let fused_buckets: Vec<&VerificationBucket> = store
        .buckets
        .iter()
        .filter(|b| b.model_id == "aethercast_fused")
        .collect();
    let td_n: u64 = fused_buckets.iter().map(|b| b.td_count).sum();
    let wind_n: u64 = fused_buckets.iter().map(|b| b.wind_count).sum();
    let press_n: u64 = fused_buckets.iter().map(|b| b.pressure_count).sum();
    if td_n > 0 || wind_n > 0 || press_n > 0 {
        let t_n: u64 = fused_buckets.iter().map(|b| b.count).sum();
        let t_mae = if t_n > 0 {
            format!("{:.2}°C", fused_buckets.iter().map(|b| b.abs_err_sum).sum::<f64>() / t_n as f64)
        } else {
            "—".into()
        };
        let td_mae = if td_n > 0 {
            format!("{:.2}°C (n={td_n})", fused_buckets.iter().map(|b| b.td_abs_err_sum).sum::<f64>() / td_n as f64)
        } else {
            "—".into()
        };
        let w_mae = if wind_n > 0 {
            format!("{:.2} m/s (n={wind_n})", fused_buckets.iter().map(|b| b.wind_abs_err_sum).sum::<f64>() / wind_n as f64)
        } else {
            "—".into()
        };
        let p_mae = if press_n > 0 {
            format!("{:.2} hPa (n={press_n})", fused_buckets.iter().map(|b| b.pressure_abs_err_sum).sum::<f64>() / press_n as f64)
        } else {
            "—".into()
        };
        lines.push("".to_string());
        lines.push("### Multi-Variable METAR Verification (AetherCast Fused)".to_string());
        lines.push("".to_string());
        lines.push("| Temp MAE | Dew Point MAE | Wind Speed MAE | Pressure MAE |".to_string());
        lines.push("| :---: | :---: | :---: | :---: |".to_string());
        lines.push(format!("| {t_mae} | {td_mae} | {w_mae} | {p_mae} |"));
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

pub fn render_metar_benchmark_svg(store: &MetarScoresStore) -> String {
    let mut by_model: BTreeMap<String, BTreeMap<u8, &VerificationBucket>> = BTreeMap::new();
    for b in &store.buckets {
        by_model
            .entry(b.model_id.clone())
            .or_default()
            .insert(b.lead_hours, b);
    }

    struct BarRow {
        id: String,
        label: String,
        mae: f64,
        samples: u64,
    }

    let mut rows: Vec<BarRow> = Vec::new();
    for (model_id, leads) in &by_model {
        let mut total_n = 0u64;
        let mut weighted_err = 0.0;
        for b in leads.values() {
            if b.count > 0 {
                total_n += b.count;
                weighted_err += b.abs_err_sum;
            }
        }
        if total_n > 0 {
            rows.push(BarRow {
                label: label_for(model_id),
                id: model_id.clone(),
                mae: weighted_err / total_n as f64,
                samples: total_n,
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

    let fused_buckets: Vec<&VerificationBucket> = store
        .buckets
        .iter()
        .filter(|b| b.model_id == "aethercast_fused")
        .collect();
    let td_n: u64 = fused_buckets.iter().map(|b| b.td_count).sum();
    let wind_n: u64 = fused_buckets.iter().map(|b| b.wind_count).sum();
    let press_n: u64 = fused_buckets.iter().map(|b| b.pressure_count).sum();
    let mv_summary = {
        let mut parts = Vec::new();
        if td_n > 0 {
            parts.push(format!(
                "Td {:.2}°C",
                fused_buckets.iter().map(|b| b.td_abs_err_sum).sum::<f64>() / td_n as f64
            ));
        }
        if wind_n > 0 {
            parts.push(format!(
                "Wind {:.2} m/s",
                fused_buckets.iter().map(|b| b.wind_abs_err_sum).sum::<f64>() / wind_n as f64
            ));
        }
        if press_n > 0 {
            parts.push(format!(
                "P {:.1} hPa",
                fused_buckets.iter().map(|b| b.pressure_abs_err_sum).sum::<f64>() / press_n as f64
            ));
        }
        if parts.is_empty() {
            "Multi-var tracking active (Td / Wind / Pressure)".to_string()
        } else {
            format!("Multi-var MAE: {}", parts.join(" · "))
        }
    };

    let mut svg = String::new();
    svg.push_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="820" height="416" viewBox="0 0 820 416" role="img" aria-label="AetherCast Live Airport METAR Verification Leaderboard">"#,
    );
    svg.push_str(
        r##"<defs>
  <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0%" stop-color="#0b1120"/>
    <stop offset="100%" stop-color="#111a2e"/>
  </linearGradient>
</defs>
<rect width="820" height="416" rx="18" fill="url(#bg)" stroke="#1e293b" stroke-width="1.5"/>"##,
    );
    svg.push_str(r##"<text x="30" y="42" fill="#f8fafc" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="18" font-weight="700">Live Out-of-Sample Airport METAR Benchmark</text>"##);
    svg.push_str(&format!(
        r##"<text x="30" y="64" fill="#94a3b8" font-family="ui-sans-serif,system-ui,-apple-system,sans-serif" font-size="11.5">Updated {} · {} scored pairs · {} pending targets · Lower MAE is better</text>"##,
        escape_xml(&updated),
        store.total_scored_pairs,
        store.pending_count
    ));

    for (i, lh) in [6u8, 12, 24, 48].iter().enumerate() {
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
        }
    }

    svg.push_str(&format!(
        r##"<text x="30" y="384" fill="#6ee7b7" font-family="ui-monospace,SFMono-Regular,monospace" font-size="10.5">{}</text>
<text x="30" y="402" fill="#475569" font-family="ui-sans-serif,system-ui,sans-serif" font-size="10">Source: Automated 6h cadence via .github/workflows/verify-metar.yml · Real airport METAR sensors (zero ERA5 dependency)</text></svg>
"##,
        escape_xml(&mv_summary)
    ));
    svg
}

pub fn upsert_verify_section(md_path: &PathBuf, section: &str) -> Result<()> {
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

pub async fn run_verify_capture(
    engine: &WeatherEngine,
    cities: &[City],
    icao_fallback: impl Fn(&str) -> &'static str,
    out: &PathBuf,
) -> Result<()> {
    let now_utc = Utc::now().timestamp();
    let cutoff_utc = now_utc - 14 * 86400;

    let mut records: Vec<PendingVerificationRecord> = std::fs::read_to_string(out)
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
    for city in cities {
        print!("Capturing {} ({})... ", city.name, icao_fallback(&city.id));
        match engine.fetch_fused_weather(city, 3, true, None::<fn(_)>).await {
            Ok(rep) => {
                let icao = rep
                    .metar_observation
                    .as_ref()
                    .filter(|m| !m.icao_id.starts_with("PWS:"))
                    .map(|m| m.icao_id.clone())
                    .unwrap_or_else(|| icao_fallback(&city.id).to_string());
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
                        fused_dew_point_c: Some((pt.dew_point_c * 100.0).round() / 100.0),
                        fused_wind_ms: Some((pt.wind_speed_ms * 100.0).round() / 100.0),
                        fused_pressure_hpa: Some((pt.pressure_hpa * 100.0).round() / 100.0),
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
    std::fs::write(out, if jsonl.is_empty() { String::new() } else { format!("{jsonl}\n") })?;
    println!("Captured {added} new targets ({} total pending) -> {}", records.len(), out.display());
    Ok(())
}

pub async fn run_verify_score(
    engine: &WeatherEngine,
    pending: &PathBuf,
    scores: &PathBuf,
    benchmark_md: &PathBuf,
    svg_out: &PathBuf,
) -> Result<()> {
    let now_utc = Utc::now().timestamp();
    let all_pending: Vec<PendingVerificationRecord> = std::fs::read_to_string(pending)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<PendingVerificationRecord>(l).ok())
        .collect();

    let mut store: MetarScoresStore = std::fs::read_to_string(scores)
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
            let mut add_err = |model_id: &str, pred: f64, include_mv: bool| {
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
                if include_mv {
                    if let (Some(ptd), Some(otd)) = (rec.fused_dew_point_c, obs.dew_point_c) {
                        b.td_abs_err_sum += (ptd - otd).abs();
                        b.td_count += 1;
                    }
                    if let (Some(pw), Some(ow)) = (rec.fused_wind_ms, obs.wind_speed_ms) {
                        b.wind_abs_err_sum += (pw - ow).abs();
                        b.wind_count += 1;
                    }
                    if let (Some(pp), Some(op)) = (rec.fused_pressure_hpa, obs.altimeter_hpa) {
                        b.pressure_abs_err_sum += (pp - op).abs();
                        b.pressure_count += 1;
                    }
                }
            };
            add_err("aethercast_fused", rec.fused_temp_c, true);
            add_err("aethercast_pre_assim", rec.pre_assim_temp_c, false);
            for (mid, pred) in &rec.models {
                add_err(mid, *pred, false);
            }
            scored_now += 1;
        } else if now_utc - rec.target_utc < 72 * 3600 {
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
    std::fs::write(pending, if rem_jsonl.is_empty() { String::new() } else { format!("{rem_jsonl}\n") })?;

    if let Some(parent) = scores.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(scores, serde_json::to_string_pretty(&store)?)?;

    let section = render_metar_verification_section(&store);
    upsert_verify_section(benchmark_md, &section)?;
    if let Some(parent) = svg_out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(svg_out, render_metar_benchmark_svg(&store))?;
    println!(
        "Scored {scored_now} matured records ({} total scored, {} pending) -> {} & {}",
        store.total_scored_pairs,
        store.pending_count,
        benchmark_md.display(),
        svg_out.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_metar_benchmark_svg_and_multivar() {
        // Legacy JSON without multi-var fields must deserialize cleanly
        let legacy_json = r#"{
            "updated_at_utc": 1798440465,
            "pending_count": 10,
            "total_scored_pairs": 5,
            "buckets": [{"model_id":"aethercast_fused","lead_hours":6,"abs_err_sum":5.0,"bias_sum":-2.0,"count":5}]
        }"#;
        let legacy: MetarScoresStore = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(legacy.buckets[0].td_count, 0);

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
                    td_abs_err_sum: 13.2,
                    td_count: 11,
                    wind_abs_err_sum: 16.5,
                    wind_count: 11,
                    pressure_abs_err_sum: 11.0,
                    pressure_count: 11,
                },
                VerificationBucket {
                    model_id: "open_meteo_ecmwf".into(),
                    lead_hours: 6,
                    abs_err_sum: 17.4,
                    bias_sum: -11.8,
                    count: 11,
                    ..Default::default()
                },
                VerificationBucket {
                    model_id: "open_meteo_aifs".into(),
                    lead_hours: 12,
                    abs_err_sum: 10.5,
                    bias_sum: -5.0,
                    count: 10,
                    ..Default::default()
                },
            ],
        };
        let svg = render_metar_benchmark_svg(&store);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("AetherCast Fused (Assimilated)"));
        assert!(svg.contains("Td 1.20°C"));
        assert!(svg.contains("Wind 1.50 m/s"));
        assert!(svg.contains("P 1.0 hPa"));
        assert!(svg.trim_end().ends_with("</svg>"));

        let md = render_metar_verification_section(&store);
        assert!(md.contains("Multi-Variable METAR Verification"));
        assert!(md.contains("1.20°C (n=11)"));
    }
}
