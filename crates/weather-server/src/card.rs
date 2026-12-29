use chrono::Utc;
use std::sync::OnceLock;
use weather_core::types::FusedWeatherReport;

const CARD_FONT: &str = "DejaVu Sans, Helvetica, Arial, sans-serif";

fn cached_font_resolver() -> &'static resvg::usvg::FontdbResolver {
    static RESOLVER: OnceLock<resvg::usvg::FontdbResolver> = OnceLock::new();
    RESOLVER.get_or_init(resvg::usvg::FontdbResolver::system)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn fmt_temp_val(c: f64, imperial: bool) -> f64 {
    if imperial {
        c * 9.0 / 5.0 + 32.0
    } else {
        c
    }
}

fn fmt_wind(ms: f64, imperial: bool) -> String {
    if imperial {
        format!("{:.1} mph", ms * 2.23694)
    } else {
        format!("{:.1} m/s", ms)
    }
}

/// Render a self-contained dynamic SVG weather card for README embeds, dashboards,
/// or high-contrast monochrome E-Ink displays (TRMNL / Kindle / ESP32).
pub fn render_weather_card_svg(report: &FusedWeatherReport, theme: &str, units: &str) -> String {
    let imperial = units.eq_ignore_ascii_case("imperial");
    let u = if imperial { "°F" } else { "°C" };
    let city_name = esc(&report.city.name);
    let country = esc(&report.city.country_code);
    let cur = &report.current;
    let temp = fmt_temp_val(cur.temp_c, imperial);
    let feels = fmt_temp_val(cur.feels_like_c, imperial);
    let p10 = fmt_temp_val(cur.temp_p10, imperial);
    let p90 = fmt_temp_val(cur.temp_p90, imperial);
    let cond = esc(&cur.condition.label_en);
    let consensus = cur.consensus_score.round() as i32;
    let pop = cur.precip_prob_pct.round() as i32;
    let wind = fmt_wind(cur.wind_speed_ms, imperial);
    let updated = Utc::now().format("%H:%M UTC").to_string();
    let metar_line = match (&report.metar_observation, &report.nowcast_assimilation) {
        (Some(m), Some(a)) if a.applied => {
            let d = if imperial {
                a.applied_t0_delta_c * 9.0 / 5.0
            } else {
                a.applied_t0_delta_c
            };
            format!("METAR {} · Assim {:+.1}{}", esc(&m.icao_id), d, u)
        }
        (Some(m), _) => format!("METAR {}", esc(&m.icao_id)),
        _ => format!("{} active models", report.active_source_count),
    };
    let nowcast_line = match report.precip_nowcast.as_ref().filter(|n| n.status != "dry") {
        Some(nc) => format!(" · {}", esc(&nc.headline_en)),
        None => String::new(),
    };

    let slice: Vec<_> = report.hourly.iter().take(24).collect();
    if theme.eq_ignore_ascii_case("eink") {
        return render_eink_svg(
            report, &city_name, &country, temp, feels, p10, p90, u, &cond, consensus, pop, &wind,
            &format!("{metar_line}{nowcast_line}"), &updated, imperial, &slice,
        );
    }

    // Dark obsidian card (680x240)
    let (chart_x, chart_y, chart_w, chart_h) = (330.0_f64, 58.0_f64, 318.0_f64, 126.0_f64);
    let (band_path, line_path, min_lbl, max_lbl) =
        build_sparkline(&slice, chart_x, chart_y, chart_w, chart_h, imperial, u);

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="680" height="240" viewBox="0 0 680 240" role="img" aria-label="AetherCast {city_name}">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#070d19"/>
      <stop offset="100%" stop-color="#0f172a"/>
    </linearGradient>
    <linearGradient id="band" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#38bdf8" stop-opacity="0.30"/>
      <stop offset="100%" stop-color="#38bdf8" stop-opacity="0.06"/>
    </linearGradient>
  </defs>
  <rect x="1" y="1" width="678" height="238" rx="20" fill="url(#bg)" stroke="#1e293b" stroke-width="2"/>
  <text x="28" y="40" fill="#e2e8f0" font-family="{CARD_FONT}" font-size="20" font-weight="700">{city_name} <tspan fill="#64748b" font-size="14" font-weight="500">{country} · {elev:.0}m</tspan></text>
  <rect x="28" y="54" width="144" height="22" rx="11" fill="#0ea5e9" fill-opacity="0.16" stroke="#38bdf8" stroke-opacity="0.35"/>
  <text x="100" y="69" text-anchor="middle" fill="#7dd3fc" font-family="{CARD_FONT}" font-size="11" font-weight="600">{consensus}% Consensus</text>
  <text x="28" y="138" fill="#f8fafc" font-family="{CARD_FONT}" font-size="56" font-weight="800">{temp:.1}{u}</text>
  <text x="28" y="164" fill="#94a3b8" font-family="{CARD_FONT}" font-size="14" font-weight="500">{cond} · Feels {feels:.1}{u}</text>
  <text x="28" y="188" fill="#34d399" font-family="{CARD_FONT}" font-size="12" font-weight="600">P10–P90: {p10:.1} – {p90:.1}{u}</text>
  <text x="28" y="212" fill="#64748b" font-family="{CARD_FONT}" font-size="11">{metar_line} · Rain {pop}% · {wind}{nowcast_line}</text>
  <text x="330" y="40" fill="#94a3b8" font-family="{CARD_FONT}" font-size="11" font-weight="600">NEXT 24H · FUSED &amp; P10–P90 CQR BAND</text>
  <line x1="330" y1="184" x2="648" y2="184" stroke="#1e293b" stroke-width="1"/>
  <path d="{band_path}" fill="url(#band)"/>
  <path d="{line_path}" fill="none" stroke="#38bdf8" stroke-width="2.5" stroke-linejoin="round" stroke-linecap="round"/>
  <text x="648" y="54" text-anchor="end" fill="#64748b" font-family="{CARD_FONT}" font-size="10">{max_lbl}</text>
  <text x="648" y="198" text-anchor="end" fill="#64748b" font-family="{CARD_FONT}" font-size="10">{min_lbl}</text>
  <text x="648" y="214" text-anchor="end" fill="#475569" font-family="{CARD_FONT}" font-size="10">AetherCast · {updated}</text>
</svg>"##,
        elev = report.city.elevation_m
    )
}

#[allow(clippy::too_many_arguments)]
fn render_eink_svg(
    report: &FusedWeatherReport,
    city_name: &str,
    country: &str,
    temp: f64,
    feels: f64,
    p10: f64,
    p90: f64,
    u: &str,
    cond: &str,
    consensus: i32,
    pop: i32,
    wind: &str,
    metar_line: &str,
    updated: &str,
    imperial: bool,
    slice: &[&weather_core::types::FusedHourlyPoint],
) -> String {
    let (band_path, line_path, min_lbl, max_lbl) =
        build_sparkline(slice, 380.0, 118.0, 386.0, 178.0, imperial, u);

    let mut daily_cells = String::new();
    for (i, d) in report.daily.iter().take(4).enumerate() {
        let x = 34 + i * 186;
        let hi = fmt_temp_val(d.temp_max, imperial);
        let lo = fmt_temp_val(d.temp_min, imperial);
        let date_short = esc(d.date.get(5..).unwrap_or(&d.date));
        let dcond = esc(&d.condition.label_en);
        daily_cells.push_str(&format!(
            r##"<rect x="{x}" y="352" width="174" height="92" rx="10" fill="#ffffff" stroke="#000000" stroke-width="2"/>
  <text x="{tx}" y="378" fill="#000000" font-family="{CARD_FONT}" font-size="15" font-weight="700">{date_short}</text>
  <text x="{tx}" y="402" fill="#222222" font-family="{CARD_FONT}" font-size="13">{dcond}</text>
  <text x="{tx}" y="430" fill="#000000" font-family="{CARD_FONT}" font-size="19" font-weight="800">{hi:.0}° / {lo:.0}°</text>"##,
            tx = x + 14
        ));
    }

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="480" viewBox="0 0 800 480" role="img" aria-label="AetherCast E-Ink {city_name}">
  <rect x="0" y="0" width="800" height="480" fill="#ffffff"/>
  <rect x="14" y="14" width="772" height="452" rx="14" fill="#ffffff" stroke="#000000" stroke-width="3"/>
  <text x="34" y="58" fill="#000000" font-family="{CARD_FONT}" font-size="30" font-weight="800">{city_name} <tspan font-size="18" font-weight="500">{country}</tspan></text>
  <text x="766" y="56" text-anchor="end" fill="#000000" font-family="{CARD_FONT}" font-size="15" font-weight="700">AetherCast · {updated}</text>
  <line x1="34" y1="76" x2="766" y2="76" stroke="#000000" stroke-width="2"/>
  <text x="34" y="176" fill="#000000" font-family="{CARD_FONT}" font-size="88" font-weight="900">{temp:.1}{u}</text>
  <text x="34" y="216" fill="#000000" font-family="{CARD_FONT}" font-size="22" font-weight="700">{cond}</text>
  <text x="34" y="248" fill="#222222" font-family="{CARD_FONT}" font-size="16" font-weight="600">Feels {feels:.1}{u} · P10–P90 {p10:.1}–{p90:.1}{u}</text>
  <text x="34" y="278" fill="#000000" font-family="{CARD_FONT}" font-size="16" font-weight="700">Consensus {consensus}% · Rain {pop}% · {wind}</text>
  <text x="34" y="306" fill="#333333" font-family="{CARD_FONT}" font-size="13" font-weight="600">{metar_line}</text>
  <text x="380" y="106" fill="#000000" font-family="{CARD_FONT}" font-size="14" font-weight="700">NEXT 24H FORECAST ({min_lbl} – {max_lbl})</text>
  <rect x="380" y="118" width="386" height="178" fill="#f4f4f4" stroke="#000000" stroke-width="1.5"/>
  <path d="{band_path}" fill="#cccccc" fill-opacity="0.7"/>
  <path d="{line_path}" fill="none" stroke="#000000" stroke-width="3.5" stroke-linejoin="round"/>
  <line x1="34" y1="330" x2="766" y2="330" stroke="#000000" stroke-width="2"/>
  {daily_cells}
</svg>"##
    )
}

/// Rasterize an SVG weather card into PNG bytes using pure-Rust `resvg`.
/// When `dither_1bit` is true, applies Floyd-Steinberg error diffusion and outputs
/// a true 1-bit grayscale PNG ideal for TRMNL, ESP32, Waveshare & Kindle e-paper displays.
pub fn render_weather_card_png(svg: &str, dither_1bit: bool) -> anyhow::Result<Vec<u8>> {
    let opt = resvg::usvg::Options::default();
    let resolvers = resvg::usvg::Resolvers {
        font: cached_font_resolver(),
        ..resvg::usvg::Resolvers::default()
    };
    let tree = resvg::usvg::Tree::from_str(svg, &opt, &resolvers)?;
    let size = tree.size().to_int_size();
    let width = size.width();
    let height = size.height();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| anyhow::anyhow!("Invalid SVG pixmap dimensions"))?;
    if dither_1bit {
        pixmap.fill(resvg::tiny_skia::Color::WHITE);
    }
    resvg::render(&tree, resvg::tiny_skia::Transform::default(), &mut pixmap.as_mut());

    if !dither_1bit {
        return Ok(pixmap.encode_png()?);
    }

    let w = width as usize;
    let h = height as usize;
    let data = pixmap.data();
    let mut lum = vec![255.0_f32; w * h];
    for i in 0..(w * h) {
        let r = data[i * 4] as f32;
        let g = data[i * 4 + 1] as f32;
        let b = data[i * 4 + 2] as f32;
        let a = data[i * 4 + 3] as f32 / 255.0;
        // Premultiplied RGBA composited over white background
        let cr = r + 255.0 * (1.0 - a);
        let cg = g + 255.0 * (1.0 - a);
        let cb = b + 255.0 * (1.0 - a);
        lum[i] = (0.299 * cr + 0.587 * cg + 0.114 * cb).clamp(0.0, 255.0);
    }

    let row_bytes = w.div_ceil(8);
    let mut packed = vec![0_u8; row_bytes * h];
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let old = lum[idx];
            let new_val = if old >= 128.0 { 255.0 } else { 0.0 };
            let err = old - new_val;
            if new_val > 0.0 {
                packed[y * row_bytes + (x / 8)] |= 1_u8 << (7 - (x % 8));
            }
            if x + 1 < w {
                lum[idx + 1] += err * (7.0 / 16.0);
            }
            if y + 1 < h {
                if x > 0 {
                    lum[idx + w - 1] += err * (3.0 / 16.0);
                }
                lum[idx + w] += err * (5.0 / 16.0);
                if x + 1 < w {
                    lum[idx + w + 1] += err * (1.0 / 16.0);
                }
            }
        }
    }

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::One);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&packed)?;
    }
    Ok(out)
}

fn build_sparkline(
    slice: &[&weather_core::types::FusedHourlyPoint],
    x0: f64,
    y0: f64,
    w: f64,
    h: f64,
    imperial: bool,
    u: &str,
) -> (String, String, String, String) {
    if slice.len() < 2 {
        return (String::new(), String::new(), "—".into(), "—".into());
    }
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for p in slice {
        lo = lo.min(fmt_temp_val(p.temp_p10, imperial));
        hi = hi.max(fmt_temp_val(p.temp_p90, imperial));
    }
    let pad = ((hi - lo) * 0.12).max(0.5);
    let min_v = lo - pad;
    let max_v = hi + pad;
    let span = (max_v - min_v).max(1.0);
    let n = (slice.len() - 1) as f64;
    let px = |i: usize| x0 + (i as f64 / n) * w;
    let py = |v: f64| y0 + h - ((v - min_v) / span) * h;

    let mut upper = Vec::with_capacity(slice.len());
    let mut lower = Vec::with_capacity(slice.len());
    let mut line = Vec::with_capacity(slice.len());
    for (i, p) in slice.iter().enumerate() {
        let x = px(i);
        upper.push(format!("{x:.1},{:.1}", py(fmt_temp_val(p.temp_p90, imperial))));
        lower.push(format!("{x:.1},{:.1}", py(fmt_temp_val(p.temp_p10, imperial))));
        line.push(format!(
            "{} {x:.1},{:.1}",
            if i == 0 { "M" } else { "L" },
            py(fmt_temp_val(p.temp_c, imperial))
        ));
    }
    lower.reverse();
    let band_path = format!("M {} L {} Z", upper.join(" L "), lower.join(" L "));
    let line_path = line.join(" ");
    (band_path, line_path, format!("{lo:.1}{u}"), format!("{hi:.1}{u}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use weather_core::types::{
        CanonicalCondition, City, ConsensusTier, FusedDailySummary, FusedHourlyPoint,
        WeatherCategory,
    };

    fn sample_report(name: &str) -> FusedWeatherReport {
        let pt = FusedHourlyPoint {
            timestamp: 1_760_000_000,
            temp_c: 10.0,
            temp_p10: 8.5,
            temp_p25: 9.2,
            temp_p75: 10.8,
            temp_p90: 11.5,
            temp_min: 8.0,
            temp_max: 12.0,
            temp_spread_std: 1.0,
            temp_baseline_median: 9.8,
            temp_simple_mean: 9.9,
            conformal_scale_applied: 1.1,
            feels_like_c: 8.2,
            dew_point_c: 4.5,
            wet_bulb_c: 7.0,
            wbgt_c: 8.0,
            vpd_kpa: 0.4,
            humidity_pct: 68.0,
            pressure_hpa: 1015.0,
            wind_speed_ms: 4.2,
            wind_p10_ms: 2.5,
            wind_p90_ms: 6.0,
            wind_dir_deg: 210.0,
            wind_dir_consensus: 0.9,
            precip_mm: 0.0,
            precip_p10: 0.0,
            precip_p90: 0.2,
            precip_prob_pct: 15.0,
            uv_index: 2.0,
            cloud_cover_pct: 35.0,
            condition: CanonicalCondition::new(WeatherCategory::PartlyCloudy, 1, true),
            hazard_preserved: false,
            consensus_score: 91.0,
            consensus_tier: ConsensusTier::High,
            outlier_count: 0,
            active_sources: 6,
            effective_independent_sources: 5.5,
            contributions: vec![],
        };
        let mut h2 = pt.clone();
        h2.timestamp += 3600;
        h2.temp_c = 12.0;
        FusedWeatherReport {
            city: City {
                id: "city-test".into(),
                name: name.into(),
                local_name: None,
                country: "Test".into(),
                country_code: "GB".into(),
                admin1: None,
                lat: 51.5,
                lon: -0.1,
                elevation_m: 11.0,
                timezone: "UTC".into(),
                group_tag: "Global".into(),
                sort_order: 0,
            },
            fetched_at_utc: 1_760_000_000,
            is_partial: false,
            active_source_count: 6,
            total_enabled_sources: 6,
            used_offline_fallback: false,
            has_learned_priors: true,
            current: pt.clone(),
            hourly: vec![pt, h2],
            daily: vec![FusedDailySummary {
                date: "2026-12-28".into(),
                timestamp_utc: 1_760_000_000,
                temp_max: 12.0,
                temp_min: 6.0,
                temp_spread_max: 2.0,
                precip_sum_mm: 0.5,
                precip_prob_max: 20.0,
                wind_speed_max: 5.0,
                wind_dir_deg: 210.0,
                humidity_avg: 65.0,
                uv_max: 2.0,
                consensus_avg: 90.0,
                condition: CanonicalCondition::new(WeatherCategory::PartlyCloudy, 1, true),
                sunrise_utc: 1_760_000_000,
                sunset_utc: 1_760_030_000,
            }],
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
        }
    }

    #[test]
    fn test_svg_card_escaping_and_themes() {
        let rep = sample_report("St. John's <Test> & Co");
        let dark = render_weather_card_svg(&rep, "dark", "metric");
        assert!(dark.starts_with("<svg"));
        assert!(dark.contains("width=\"680\""));
        assert!(dark.contains("St. John&#39;s &lt;Test&gt; &amp; Co"));
        assert!(!dark.contains("<Test>"));

        let eink = render_weather_card_svg(&rep, "eink", "imperial");
        assert!(eink.contains("width=\"800\""));
        assert!(eink.contains("°F"));
        assert!(eink.contains("mph"));
    }

    #[test]
    fn test_render_eink_1bit_png_signature_and_dimensions() {
        let rep = sample_report("London");
        let svg = render_weather_card_svg(&rep, "eink", "metric");
        let bytes = render_weather_card_png(&svg, true).expect("1-bit PNG render failed");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        let decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
        let mut reader = decoder.read_info().expect("valid PNG header");
        let info = reader.info();
        assert_eq!(info.width, 800);
        assert_eq!(info.height, 480);
        assert_eq!(info.color_type, png::ColorType::Grayscale);
        assert_eq!(info.bit_depth, png::BitDepth::One);

        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let out_info = reader.next_frame(&mut buf).unwrap();
        let raw = &buf[..out_info.buffer_size()];
        let has_black = raw.iter().any(|&b| b != 0xFF);
        let has_white = raw.iter().any(|&b| b != 0x00);
        assert!(has_black && has_white, "expected both black and white pixels");
    }
}
