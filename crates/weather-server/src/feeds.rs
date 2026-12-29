use crate::{ApiError, AppState};
use axum::{
    extract::{Path, Query, State},
    http::header,
    response::IntoResponse,
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;
use weather_core::types::PwsObservation;

fn escape_ics(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\n', "\\n")
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Optional query/JSON body supporting both native AetherCast keys and Ecowitt/WU sensor aliases.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct PwsIngestPayload {
    pub city_id: Option<String>,
    pub station_name: Option<String>,
    pub observed_at_utc: Option<i64>,
    // Native metric fields
    pub temp_c: Option<f64>,
    pub dew_point_c: Option<f64>,
    pub humidity_pct: Option<f64>,
    pub wind_speed_ms: Option<f64>,
    pub pressure_hpa: Option<f64>,
    pub source: Option<String>,
    // Ecowitt / Weather Underground imperial aliases
    pub tempf: Option<f64>,
    pub humidity: Option<f64>,
    pub windspeedmph: Option<f64>,
    pub baromrelin: Option<f64>,
    pub baromabsin: Option<f64>,
    #[serde(rename = "PASSKEY")]
    pub passkey: Option<String>,
}

/// Normalize either native metric JSON or Ecowitt/WU imperial aliases into metric `PwsObservation`.
pub fn normalize_pws_payload(p: &PwsIngestPayload, default_city_id: &str) -> Option<PwsObservation> {
    let temp_c = p
        .temp_c
        .or_else(|| p.tempf.map(|f| (f - 32.0) * 5.0 / 9.0))
        .filter(|v| v.is_finite() && (-90.0..=60.0).contains(v))?;
    let humidity_pct = p
        .humidity_pct
        .or(p.humidity)
        .filter(|v| v.is_finite() && (0.0..=100.0).contains(v))
        .map(|v| (v * 10.0).round() / 10.0);
    let dew_point_c = p
        .dew_point_c
        .filter(|v| v.is_finite() && (-90.0..=60.0).contains(v))
        .or_else(|| humidity_pct.map(|rh| weather_core::physics::dew_point_c(temp_c, rh)))
        .map(|v| (v * 10.0).round() / 10.0);
    let wind_speed_ms = p
        .wind_speed_ms
        .or_else(|| p.windspeedmph.map(|mph| mph * 0.44704))
        .filter(|v| v.is_finite() && (0.0..=120.0).contains(v))
        .map(|v| (v * 10.0).round() / 10.0);
    let pressure_hpa = p
        .pressure_hpa
        .or_else(|| p.baromrelin.or(p.baromabsin).map(|inhg| inhg * 33.8639))
        .filter(|v| v.is_finite() && (870.0..=1085.0).contains(v))
        .map(|v| (v * 10.0).round() / 10.0);

    let city_id = p
        .city_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_city_id)
        .to_string();
    let station_name = p
        .station_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| p.passkey.as_deref().map(|k| &k[..k.len().min(8)]))
        .unwrap_or("Home")
        .to_string();
    let source = p
        .source
        .clone()
        .unwrap_or_else(|| if p.tempf.is_some() { "ecowitt".to_string() } else { "http".to_string() });

    Some(PwsObservation {
        city_id,
        station_name,
        observed_at_utc: p.observed_at_utc.unwrap_or_else(|| Utc::now().timestamp()),
        temp_c: (temp_c * 10.0).round() / 10.0,
        dew_point_c,
        humidity_pct,
        wind_speed_ms,
        pressure_hpa,
        source,
    })
}

pub async fn ingest_pws_observe(
    State(e): State<AppState>,
    Query(q): Query<PwsIngestPayload>,
    body: Option<Json<PwsIngestPayload>>,
) -> Result<impl IntoResponse, ApiError> {
    let payload = body.map(|b| b.0).unwrap_or(q);
    let default_city = e
        .list_cities()?
        .into_iter()
        .next()
        .map(|c| c.id)
        .unwrap_or_else(|| "city-london".to_string());
    let Some(obs) = normalize_pws_payload(&payload, &default_city) else {
        return Ok((
            axum::http::StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Missing or invalid temp_c / tempf reading" })),
        ));
    };
    e.upsert_pws_observation(&obs)?;
    Ok((
        axum::http::StatusCode::OK,
        Json(json!({ "ok": true, "observation": obs })),
    ))
}

pub async fn get_pws_latest(
    State(e): State<AppState>,
    Path(city_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let obs = e.get_latest_pws_observation(&city_id)?;
    Ok(Json(json!({ "city_id": city_id, "observation": obs })))
}

pub async fn get_calendar_ics(
    State(e): State<AppState>,
    Path(city_id_raw): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let city_id = city_id_raw.strip_suffix(".ics").unwrap_or(&city_id_raw);
    let rep = e.fetch_city_weather(city_id, 7, false).await?;
    let now_stamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//AetherCast//Weather Fusion Calendar//EN".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        "METHOD:PUBLISH".to_string(),
        format!("X-WR-CALNAME:{} Weather (AetherCast)", escape_ics(&rep.city.name)),
        format!("X-WR-TIMEZONE:{}", escape_ics(&rep.city.timezone)),
    ];

    for d in &rep.daily {
        let dt_compact = d.date.replace('-', "");
        let next_day = chrono::NaiveDate::parse_from_str(&d.date, "%Y-%m-%d")
            .ok()
            .and_then(|nd| nd.succ_opt())
            .map(|nd| nd.format("%Y%m%d").to_string())
            .unwrap_or_else(|| dt_compact.clone());
        let summary = format!(
            "{} · {:.0}°/{:.0}°C · Rain {:.0}%",
            d.condition.label_en, d.temp_max, d.temp_min, d.precip_prob_max
        );
        let desc = format!(
            "Spread {:.1}°C · Consensus {:.0}% · Precip {:.1} mm · Max wind {:.1} m/s · Humidity {:.0}%",
            d.temp_spread_max, d.consensus_avg, d.precip_sum_mm, d.wind_speed_max, d.humidity_avg
        );
        lines.push("BEGIN:VEVENT".to_string());
        lines.push(format!("UID:aethercast-{}-{}@local", rep.city.id, dt_compact));
        lines.push(format!("DTSTAMP:{now_stamp}"));
        lines.push(format!("DTSTART;VALUE=DATE:{dt_compact}"));
        lines.push(format!("DTEND;VALUE=DATE:{next_day}"));
        lines.push(format!("SUMMARY:{}", escape_ics(&summary)));
        lines.push(format!("DESCRIPTION:{}", escape_ics(&desc)));
        lines.push("END:VEVENT".to_string());
    }
    lines.push("END:VCALENDAR".to_string());
    let body = format!("{}\r\n", lines.join("\r\n"));

    Ok((
        [
            (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=900"),
        ],
        body,
    ))
}

pub async fn get_alerts_atom(
    State(e): State<AppState>,
    Path(city_id_raw): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let city_id = city_id_raw.strip_suffix(".xml").unwrap_or(&city_id_raw);
    let rep = e.fetch_city_weather(city_id, 5, false).await?;
    let updated = DateTime::from_timestamp(rep.fetched_at_utc, 0)
        .unwrap_or_else(Utc::now)
        .to_rfc3339();

    let mut entries = String::new();
    for (i, a) in rep.alerts.iter().enumerate() {
        let ts = a
            .effective_utc
            .and_then(|t| DateTime::from_timestamp(t, 0))
            .map(|d| d.to_rfc3339())
            .unwrap_or_else(|| updated.clone());
        entries.push_str(&format!(
            "<entry><id>urn:aethercast:{}:official:{i}</id><title>[{}] {}</title><updated>{}</updated><summary>{}</summary></entry>\n",
            escape_xml(&rep.city.id),
            escape_xml(&a.severity),
            escape_xml(&a.headline),
            escape_xml(&ts),
            escape_xml(&a.description)
        ));
    }
    for (i, ca) in rep.custom_alerts.iter().enumerate() {
        entries.push_str(&format!(
            "<entry><id>urn:aethercast:{}:rule:{i}</id><title>Custom Rule: {}</title><updated>{}</updated><summary>{}</summary></entry>\n",
            escape_xml(&rep.city.id),
            escape_xml(&ca.metric),
            escape_xml(&updated),
            escape_xml(&ca.message_en)
        ));
    }
    for (i, da) in rep.divergence_alerts.iter().enumerate() {
        entries.push_str(&format!(
            "<entry><id>urn:aethercast:{}:div:{i}</id><title>Model Divergence: {}</title><updated>{}</updated><summary>{}</summary></entry>\n",
            escape_xml(&rep.city.id),
            escape_xml(&da.severity),
            escape_xml(&updated),
            escape_xml(&da.summary_en)
        ));
    }
    if entries.is_empty() {
        entries.push_str(&format!(
            "<entry><id>urn:aethercast:{}:status</id><title>All Clear — {} ({:.1}°C)</title><updated>{}</updated><summary>No active severe weather alerts or high model divergence.</summary></entry>\n",
            escape_xml(&rep.city.id),
            escape_xml(&rep.city.name),
            rep.current.temp_c,
            escape_xml(&updated)
        ));
    }

    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>AetherCast Weather Alerts — {}</title>
  <id>urn:aethercast:alerts:{}</id>
  <updated>{}</updated>
  {}
</feed>
"#,
        escape_xml(&rep.city.name),
        escape_xml(&rep.city.id),
        escape_xml(&updated),
        entries
    );

    Ok((
        [
            (header::CONTENT_TYPE, "application/atom+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        xml,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_ecowitt_imperial_to_metric() {
        let p = PwsIngestPayload {
            city_id: Some("city-nyc".into()),
            station_name: Some("Rooftop".into()),
            tempf: Some(68.0),
            humidity: Some(50.0),
            windspeedmph: Some(10.0),
            baromrelin: Some(29.92),
            ..Default::default()
        };
        let obs = normalize_pws_payload(&p, "fallback").unwrap();
        assert_eq!(obs.city_id, "city-nyc");
        assert_eq!(obs.source, "ecowitt");
        assert!((obs.temp_c - 20.0).abs() < 0.1);
        assert!((obs.wind_speed_ms.unwrap() - 4.5).abs() < 0.1);
        assert!((obs.pressure_hpa.unwrap() - 1013.2).abs() < 0.2);
        assert!(obs.dew_point_c.unwrap() < obs.temp_c);
    }

    #[test]
    fn test_escape_ics_and_xml() {
        assert_eq!(escape_ics("A;B,C\nD"), "A\\;B\\,C\\nD");
        assert_eq!(escape_xml("<a&b>"), "&lt;a&amp;b&gt;");
    }
}
