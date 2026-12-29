#![recursion_limit = "512"]

mod card;
mod feeds;
mod metrics;
mod middleware;
mod mqtt;
mod openapi;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, Method, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, post},
    Json, Router,
};
use futures::stream::Stream;
use serde::Deserialize;
use serde_json::json;
use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::StreamExt;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use weather_core::notify::{dispatch_notification, evaluate_sentinel_alerts, SentinelConfig};
use weather_core::types::{
    City, CustomAlertRule, ProviderConfigUpdate, RouteWeatherRequest, TripPlanRequest,
};
use weather_core::WeatherEngine;

type AppState = Arc<WeatherEngine>;

struct ApiError(anyhow::Error);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": self.0.to_string() })),
        )
            .into_response()
    }
}

impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(e: E) -> Self {
        Self(e.into())
    }
}

#[derive(Deserialize)]
struct SearchParams {
    q: String,
    #[serde(default = "default_lang")]
    lang: String,
}
fn default_lang() -> String {
    "zh".to_string()
}

#[derive(Deserialize)]
struct ForecastParams {
    #[serde(default = "default_days")]
    days: u8,
    #[serde(default)]
    refresh: bool,
}
fn default_days() -> u8 {
    7
}

#[derive(Deserialize)]
struct PointParams {
    lat: f64,
    lon: f64,
    name: Option<String>,
    #[serde(default = "default_days")]
    days: u8,
}

#[derive(Deserialize)]
struct CompareBody {
    city_ids: Vec<String>,
    #[serde(default = "default_compare_days")]
    days: u8,
}
fn default_compare_days() -> u8 {
    5
}

#[derive(Deserialize)]
struct ReorderBody {
    ordered_ids: Vec<String>,
}

#[derive(Deserialize)]
struct BacktestParams {
    #[serde(default = "default_bt_days")]
    days: u8,
}
fn default_bt_days() -> u8 {
    7
}

#[derive(Deserialize)]
struct AlertQuery {
    city_id: Option<String>,
}

#[derive(Deserialize)]
struct CardParams {
    #[serde(default = "default_card_theme")]
    theme: String,
    #[serde(default = "default_card_units")]
    units: String,
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    dither: Option<String>,
}

#[derive(Deserialize)]
struct WindowParams {
    #[serde(default = "default_window_activity")]
    activity: String,
    #[serde(default = "default_window_hours")]
    hours: u8,
    #[serde(default = "default_window_days")]
    days: u8,
}
fn default_window_activity() -> String {
    "hiking".to_string()
}
fn default_window_hours() -> u8 {
    3
}
fn default_window_days() -> u8 {
    5
}
fn default_card_theme() -> String {
    "dark".to_string()
}
fn default_card_units() -> String {
    "metric".to_string()
}

fn build_cors_layer() -> CorsLayer {
    let origins_raw = std::env::var("CORS_ORIGINS").unwrap_or_else(|_| {
        "http://localhost:5173,http://127.0.0.1:5173,http://localhost:8787,http://127.0.0.1:8787,tauri://localhost,http://tauri.localhost".to_string()
    });

    let base = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
        .allow_headers([
            axum::http::header::CONTENT_TYPE,
            axum::http::header::AUTHORIZATION,
        ]);

    if origins_raw.trim() == "*" {
        base.allow_origin(AllowOrigin::any())
    } else {
        let origins: Vec<HeaderValue> = origins_raw
            .split(',')
            .filter_map(|s| HeaderValue::from_str(s.trim()).ok())
            .collect();
        base.allow_origin(origins)
    }
}

fn build_router(
    engine: Arc<WeatherEngine>,
    admin_token: Option<String>,
    static_dir: Option<PathBuf>,
) -> Router {
    let rate_limit_rpm: u32 = std::env::var("AETHERCAST_RATE_LIMIT_RPM")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    build_router_with_limits(engine, admin_token, static_dir, rate_limit_rpm)
}

fn build_router_with_limits(
    engine: Arc<WeatherEngine>,
    admin_token: Option<String>,
    static_dir: Option<PathBuf>,
    rate_limit_rpm: u32,
) -> Router {
    let cors = build_cors_layer();

    // Read-only public routes
    let read_routes = Router::new()
        .route("/health", get(health))
        .route("/openapi.json", get(get_openapi_spec))
        .route("/docs", get(get_api_docs))
        .route("/config/export", get(export_config))
        .route("/cities", get(list_cities))
        .route("/cities/search", get(search_cities))
        .route("/weather/city/{id}", get(get_city_weather))
        .route("/weather/city/{id}/stream", get(stream_city_weather))
        .route("/weather/point", get(get_point_weather))
        .route("/weather/compare", post(compare_cities))
        .route("/radar/frames", get(get_radar_frames))
        .route("/map/field", get(get_spatial_field))
        .route("/backtest/{city_id}/snapshots", get(verify_snapshots))
        .route("/planner/trip", post(plan_trip))
        .route("/planner/route", post(plan_route_weather))
        .route("/telemetry", get(get_telemetry))
        .route("/alerts/rules", get(list_alert_rules))
        .route("/alerts/{city_id}", get(feeds::get_alerts_atom))
        .route("/calendar/{city_id}", get(feeds::get_calendar_ics))
        .route("/pws/{city_id}", get(feeds::get_pws_latest))
        .route("/metrics", get(get_metrics))
        .route("/card/{city_id}", get(get_weather_card))
        .route("/ha/weather/{city_id}", get(get_ha_weather))
        .route("/pro/city/{id}", get(get_pro_atmosphere))
        .route("/window/{city_id}", get(get_best_windows));

    // Mutating routes protected by optional AETHERCAST_ADMIN_TOKEN
    let protected_routes = Router::new()
        .route("/cities", post(add_city))
        .route("/cities/reorder", post(reorder_cities))
        .route("/cities/{id}", delete(remove_city))
        .route("/backtest/{city_id}", post(run_backtest))
        .route("/backtest/{city_id}/reset-priors", post(reset_priors))
        .route("/providers/config", post(update_provider_config))
        .route("/cache/clear", post(clear_cache))
        .route("/alerts/rules", post(upsert_alert_rule))
        .route("/alerts/rules/{id}", delete(delete_alert_rule))
        .route("/alerts/test-webhook", post(test_webhook))
        .route("/pws/observe", post(feeds::ingest_pws_observe))
        .route("/config/import", post(import_config))
        .layer(axum::middleware::from_fn(middleware::admin_auth_middleware))
        .layer(axum::Extension(middleware::AdminToken(admin_token)));

    let api = read_routes.merge(protected_routes);

    let mut app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(get_metrics))
        .nest("/api", api)
        .with_state(engine)
        .layer(axum::middleware::from_fn(middleware::rate_limit_middleware))
        .layer(axum::Extension(middleware::RateLimiter::new(rate_limit_rpm)))
        .layer(cors)
        .layer(CompressionLayer::new());

    if let Some(dir) = static_dir.filter(|p| p.exists()) {
        let index_html = dir.join("index.html");
        let serve = ServeDir::new(&dir).fallback(ServeFile::new(index_html));
        app = app.fallback_service(serve);
    }
    app
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let engine = Arc::new(WeatherEngine::new_default()?);
    let admin_token = std::env::var("AETHERCAST_ADMIN_TOKEN").ok();
    let static_dir = std::env::var("AETHERCAST_STATIC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("apps/web/dist"));
    let app = build_router(engine.clone(), admin_token, Some(static_dir));

    // Security default: bind 127.0.0.1 unless BIND_HOST=0.0.0.0 is explicitly configured
    let bind_ip: IpAddr = std::env::var("BIND_HOST")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(IpAddr::from([127, 0, 0, 1]));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8787);
    let engine_bg = engine.clone();
    let bg_webhook = std::env::var("AETHERCAST_WEBHOOK_URL").ok().filter(|s| !s.trim().is_empty());
    let bg_ntfy = std::env::var("AETHERCAST_NTFY_TOPIC").ok().filter(|s| !s.trim().is_empty());
    if bg_webhook.is_some() || bg_ntfy.is_some() {
        let interval_min: u64 = std::env::var("AETHERCAST_WATCH_INTERVAL_MIN")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(30)
            .max(5);
        let cfg = SentinelConfig {
            webhook_url: bg_webhook,
            webhook_secret: std::env::var("AETHERCAST_WEBHOOK_SECRET")
                .ok()
                .filter(|s| !s.trim().is_empty()),
            ntfy_topic: bg_ntfy,
            rain_prob_threshold: std::env::var("AETHERCAST_RAIN_PROB_THRESHOLD")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(60.0),
            divergence_threshold_c: std::env::var("AETHERCAST_DIVERGENCE_THRESHOLD_C")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(4.0),
            temp_below_c: std::env::var("AETHERCAST_TEMP_BELOW_C").ok().and_then(|s| s.parse().ok()),
            temp_above_c: std::env::var("AETHERCAST_TEMP_ABOVE_C").ok().and_then(|s| s.parse().ok()),
        };
        tracing::info!("Active Weather Sentinel enabled (every {} min)", interval_min);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(interval_min * 60)).await;
                if let Ok(cities) = engine_bg.list_cities() {
                    for city in cities.into_iter().take(6) {
                        if let Ok(rep) = engine_bg.fetch_fused_weather(&city, 2, false, None::<fn(_)>).await {
                            let alerts = evaluate_sentinel_alerts(&rep, &cfg);
                            if !alerts.is_empty() {
                                let title = format!("AetherCast Sentinel · {}", rep.city.name);
                                let body = alerts.join("\n");
                                if let Err(e) = dispatch_notification(&engine_bg.client, &cfg, &title, &body).await {
                                    tracing::warn!("Sentinel dispatch failed for {}: {}", rep.city.name, e);
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    if let Ok(mqtt_url) = std::env::var("AETHERCAST_MQTT_URL") {
        if !mqtt_url.trim().is_empty() {
            let cfg = mqtt::MqttConfig {
                url: mqtt_url.trim().to_string(),
                discovery_prefix: std::env::var("AETHERCAST_MQTT_PREFIX")
                    .unwrap_or_else(|_| "homeassistant".to_string()),
                interval_min: std::env::var("AETHERCAST_MQTT_INTERVAL_MIN")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(15),
                pws_topic: std::env::var("AETHERCAST_MQTT_PWS_TOPIC")
                    .ok()
                    .filter(|s| !s.trim().is_empty()),
            };
            mqtt::spawn_mqtt_publisher(engine.clone(), cfg);
        }
    }

    let addr = SocketAddr::from((bind_ip, port));
    tracing::info!(
        "AetherCast Weather Server v{} listening on http://{}",
        env!("CARGO_PKG_VERSION"),
        addr
    );

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok", "service": "aethercast-weather-server", "version": env!("CARGO_PKG_VERSION") }))
}

async fn healthz() -> impl IntoResponse {
    Json(json!({ "status": "ok", "service": "aethercast-weather-server", "version": env!("CARGO_PKG_VERSION") }))
}

async fn readyz(State(e): State<AppState>) -> Response {
    match e.list_cities() {
        Ok(cities) => (
            StatusCode::OK,
            Json(json!({ "status": "ready", "cities": cities.len(), "version": env!("CARGO_PKG_VERSION") })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "not_ready", "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn get_openapi_spec() -> impl IntoResponse {
    Json(openapi::openapi_spec())
}

async fn get_api_docs() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        openapi::interactive_docs_html(),
    )
}

#[derive(serde::Serialize, Deserialize)]
struct ConfigBackupPayload {
    #[serde(default = "default_schema_version")]
    schema_version: u32,
    #[serde(default)]
    exported_at_utc: i64,
    #[serde(default)]
    cities: Vec<City>,
    #[serde(default)]
    alert_rules: Vec<CustomAlertRule>,
}

fn default_schema_version() -> u32 {
    1
}

async fn export_config(State(e): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let payload = ConfigBackupPayload {
        schema_version: 1,
        exported_at_utc: chrono::Utc::now().timestamp(),
        cities: e.list_cities()?,
        alert_rules: e.list_alert_rules(None)?,
    };
    Ok((
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"aethercast-config.json\"",
            ),
        ],
        Json(payload),
    ))
}

async fn import_config(
    State(e): State<AppState>,
    Json(payload): Json<ConfigBackupPayload>,
) -> Result<impl IntoResponse, ApiError> {
    let mut imported_cities = 0usize;
    let mut imported_rules = 0usize;
    for city in payload.cities {
        e.add_city(city)?;
        imported_cities += 1;
    }
    for rule in payload.alert_rules {
        e.upsert_alert_rule(rule)?;
        imported_rules += 1;
    }
    Ok(Json(json!({
        "ok": true,
        "schema_version": payload.schema_version,
        "imported_cities": imported_cities,
        "imported_rules": imported_rules,
    })))
}

async fn get_metrics(State(e): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let cities = e.list_cities()?;
    let mut reports = Vec::new();
    for c in cities.into_iter().take(12) {
        if let Ok(r) = e.fetch_fused_weather(&c, 2, false, None::<fn(_)>).await {
            reports.push(r);
        }
    }
    let telemetry = e.get_telemetry()?;
    let body = metrics::render_prometheus_metrics(&reports, &telemetry);
    Ok((
        [(header::CONTENT_TYPE, "text/plain; version=0.0.4; charset=utf-8")],
        body,
    ))
}

async fn get_weather_card(
    State(e): State<AppState>,
    Path(city_id_raw): Path<String>,
    Query(p): Query<CardParams>,
) -> Result<Response, ApiError> {
    let want_png = city_id_raw.ends_with(".png")
        || p.format
            .as_deref()
            .is_some_and(|f| f.eq_ignore_ascii_case("png"));
    let city_id = city_id_raw
        .strip_suffix(".svg")
        .or_else(|| city_id_raw.strip_suffix(".png"))
        .unwrap_or(&city_id_raw);
    let rep = e.fetch_city_weather(city_id, 5, false).await?;
    let svg = card::render_weather_card_svg(&rep, &p.theme, &p.units);

    if want_png {
        let dither_1bit = match p.dither.as_deref() {
            Some(d) if d.eq_ignore_ascii_case("none") || d.eq_ignore_ascii_case("false") => false,
            Some(d) if d.eq_ignore_ascii_case("1bit") || d.eq_ignore_ascii_case("true") => true,
            _ => p.theme.eq_ignore_ascii_case("eink"),
        };
        let png_bytes = card::render_weather_card_png(&svg, dither_1bit)?;
        return Ok((
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "public, max-age=300"),
            ],
            png_bytes,
        )
            .into_response());
    }

    Ok((
        [
            (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        svg,
    )
        .into_response())
}

async fn get_best_windows(
    State(e): State<AppState>,
    Path(city_id): Path<String>,
    Query(p): Query<WindowParams>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(
        e.find_best_weather_windows(&city_id, &p.activity, p.hours, p.days)
            .await?,
    ))
}

fn ha_condition_slug(cat: weather_core::types::WeatherCategory, is_day: bool) -> &'static str {
    use weather_core::types::WeatherCategory;
    match cat {
        WeatherCategory::Clear => {
            if is_day { "sunny" } else { "clear-night" }
        }
        WeatherCategory::PartlyCloudy => "partlycloudy",
        WeatherCategory::Cloudy => "cloudy",
        WeatherCategory::Fog => "fog",
        WeatherCategory::Drizzle | WeatherCategory::Rain => "rainy",
        WeatherCategory::FreezingRain | WeatherCategory::Sleet => "snowy-rainy",
        WeatherCategory::Snow => "snowy",
        WeatherCategory::Thunderstorm => "lightning-rainy",
    }
}

async fn get_ha_weather(
    State(e): State<AppState>,
    Path(city_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let rep = e.fetch_city_weather(&city_id, 7, false).await?;
    let cur = &rep.current;
    let forecast: Vec<_> = rep
        .daily
        .iter()
        .map(|d| {
            json!({
                "datetime": format!("{}T12:00:00Z", d.date),
                "condition": ha_condition_slug(d.condition.category, true),
                "temperature": d.temp_max,
                "templow": d.temp_min,
                "precipitation_probability": d.precip_prob_max.round(),
                "precipitation": d.precip_sum_mm,
                "wind_speed": d.wind_speed_max,
            })
        })
        .collect();
    Ok(Json(json!({
        "city_id": rep.city.id,
        "city": rep.city.name,
        "condition": ha_condition_slug(cur.condition.category, cur.condition.is_day),
        "temperature": cur.temp_c,
        "apparent_temperature": cur.feels_like_c,
        "humidity": cur.humidity_pct.round(),
        "pressure": cur.pressure_hpa,
        "wind_speed": cur.wind_speed_ms,
        "wind_bearing": cur.wind_dir_deg,
        "temp_p10": cur.temp_p10,
        "temp_p90": cur.temp_p90,
        "temp_spread": ((cur.temp_max - cur.temp_min).max(0.0) * 100.0).round() / 100.0,
        "consensus_score": cur.consensus_score.round(),
        "precip_prob_pct": cur.precip_prob_pct.round(),
        "metar_assimilation_delta_c": rep.nowcast_assimilation.as_ref().filter(|a| a.applied).map(|a| a.applied_t0_delta_c).unwrap_or(0.0),
        "active_sources": rep.active_source_count,
        "alerts": rep.alerts.len() + rep.custom_alerts.len(),
        "forecast": forecast,
    })))
}

async fn get_pro_atmosphere(
    State(e): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.get_pro_atmosphere(&id).await?))
}

async fn list_cities(State(e): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.list_cities()?))
}

async fn add_city(
    State(e): State<AppState>,
    Json(city): Json<City>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.add_city(city)?))
}

async fn reorder_cities(
    State(e): State<AppState>,
    Json(body): Json<ReorderBody>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.reorder_cities(&body.ordered_ids)?))
}

async fn remove_city(
    State(e): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.remove_city(&id)?))
}

async fn search_cities(
    State(e): State<AppState>,
    Query(p): Query<SearchParams>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.search_cities(&p.q, &p.lang).await?))
}

async fn get_city_weather(
    State(e): State<AppState>,
    Path(id): Path<String>,
    Query(p): Query<ForecastParams>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.fetch_city_weather(&id, p.days, p.refresh).await?))
}

async fn stream_city_weather(
    State(e): State<AppState>,
    Path(id): Path<String>,
    Query(p): Query<ForecastParams>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let (tx, rx) = mpsc::channel::<Result<Event, Infallible>>(8);
    tokio::spawn(async move {
        let Ok(Some(city)) = e.storage.get_city(&id) else {
            let _ = tx
                .send(Ok(Event::default().event("error").data("City not found")))
                .await;
            return;
        };
        let tx_clone = tx.clone();
        let res = e
            .fetch_fused_weather(
                &city,
                p.days,
                p.refresh,
                Some(move |report| {
                    if let Ok(payload) = serde_json::to_string(&report) {
                        let _ = tx_clone.try_send(Ok(Event::default().event("update").data(payload)));
                    }
                }),
            )
            .await;
        if let Err(err) = res {
            let _ = tx
                .send(Ok(Event::default().event("error").data(err.to_string())))
                .await;
        }
    });
    let stream = ReceiverStream::new(rx).map(|item| item);
    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn get_point_weather(
    State(e): State<AppState>,
    Query(p): Query<PointParams>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.fetch_point_weather(p.lat, p.lon, p.name, p.days).await?))
}

async fn compare_cities(
    State(e): State<AppState>,
    Json(body): Json<CompareBody>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.compare_cities(&body.city_ids, body.days).await?))
}

async fn get_radar_frames(State(e): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.get_radar_frames().await?))
}

async fn run_backtest(
    State(e): State<AppState>,
    Path(city_id): Path<String>,
    Query(p): Query<BacktestParams>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.run_backtest(&city_id, p.days).await?))
}

async fn reset_priors(
    State(e): State<AppState>,
    Path(city_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    e.reset_city_priors(&city_id)?;
    Ok(Json(json!({ "ok": true })))
}

async fn verify_snapshots(
    State(e): State<AppState>,
    Path(city_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.verify_city_snapshots(&city_id).await?))
}

#[derive(Deserialize)]
struct SpatialFieldQuery {
    south: f64,
    west: f64,
    north: f64,
    east: f64,
    #[serde(default)]
    hour: u8,
    #[serde(default = "default_level")]
    level: String,
}

fn default_level() -> String {
    "surface".to_string()
}

async fn get_spatial_field(
    State(e): State<AppState>,
    Query(q): Query<SpatialFieldQuery>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(
        e.get_spatial_field(q.south, q.west, q.north, q.east, q.hour, &q.level)
            .await?,
    ))
}

async fn plan_trip(
    State(e): State<AppState>,
    Json(req): Json<TripPlanRequest>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.plan_trip(req).await?))
}

async fn plan_route_weather(
    State(e): State<AppState>,
    Json(req): Json<RouteWeatherRequest>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.plan_route_weather(req).await?))
}

async fn get_telemetry(State(e): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.get_telemetry()?))
}

async fn update_provider_config(
    State(e): State<AppState>,
    Json(upd): Json<ProviderConfigUpdate>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.update_provider_config(upd)?))
}

async fn clear_cache(State(e): State<AppState>) -> impl IntoResponse {
    e.clear_all_caches();
    Json(json!({ "ok": true }))
}

async fn list_alert_rules(
    State(e): State<AppState>,
    Query(q): Query<AlertQuery>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.list_alert_rules(q.city_id.as_deref())?))
}

async fn upsert_alert_rule(
    State(e): State<AppState>,
    Json(rule): Json<CustomAlertRule>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.upsert_alert_rule(rule)?))
}

async fn delete_alert_rule(
    State(e): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(e.delete_alert_rule(&id)?))
}

#[derive(Deserialize)]
struct TestWebhookBody {
    webhook_url: Option<String>,
    ntfy_topic: Option<String>,
    message: Option<String>,
}

async fn test_webhook(
    State(e): State<AppState>,
    Json(body): Json<TestWebhookBody>,
) -> Result<impl IntoResponse, ApiError> {
    let cfg = SentinelConfig {
        webhook_url: body.webhook_url,
        ntfy_topic: body.ntfy_topic,
        ..Default::default()
    };
    let msg = body.message.unwrap_or_else(|| {
        format!(
            "AetherCast v{} test alert — Sentinel webhook is connected.",
            env!("CARGO_PKG_VERSION")
        )
    });
    let delivered = dispatch_notification(&e.client, &cfg, "AetherCast Test Alert", &msg).await?;
    Ok(Json(json!({ "ok": true, "delivered": delivered })))
}

#[cfg(test)]
mod http_tests {
    use super::*;
    use axum::body::Body;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn test_app(admin_token: Option<&str>) -> Router {
        let engine = Arc::new(WeatherEngine::new_in_memory().expect("in-memory engine"));
        build_router(engine, admin_token.map(String::from), None)
    }

    #[tokio::test]
    async fn test_health_and_cities_endpoints() {
        use axum::http::Request;
        let app = test_app(None);
        let resp = app
            .clone()
            .oneshot(Request::get("/api/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        let val: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(val["status"], "ok");

        let cities_resp = app
            .oneshot(Request::get("/api/cities").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(cities_resp.status(), StatusCode::OK);
        let cbody = cities_resp.into_body().collect().await.unwrap().to_bytes();
        let cities: serde_json::Value = serde_json::from_slice(&cbody).unwrap();
        assert!(cities.as_array().unwrap().len() >= 4);
    }

    #[tokio::test]
    async fn test_admin_bearer_auth_guard() {
        use axum::http::Request;
        let app = test_app(Some("secret-tok"));
        let unauth = app
            .clone()
            .oneshot(Request::post("/api/cache/clear").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let authed = app
            .oneshot(
                Request::post("/api/cache/clear")
                    .header(header::AUTHORIZATION, "Bearer secret-tok")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(authed.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_openapi_docs_and_config_backup_round_trip() {
        use axum::http::Request;
        let app = test_app(Some("tok"));

        let spec_resp = app
            .clone()
            .oneshot(Request::get("/api/openapi.json").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(spec_resp.status(), StatusCode::OK);
        let spec_bytes = spec_resp.into_body().collect().await.unwrap().to_bytes();
        let spec: serde_json::Value = serde_json::from_slice(&spec_bytes).unwrap();
        assert_eq!(spec["openapi"], "3.1.0");
        assert!(spec["paths"]["/api/config/export"].is_object());
        assert!(spec["paths"]["/api/config/import"].is_object());
        assert!(spec["paths"]["/api/window/{city_id}"].is_object());

        let docs_resp = app
            .clone()
            .oneshot(Request::get("/api/docs").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(docs_resp.status(), StatusCode::OK);
        assert!(docs_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("text/html"));
        let docs_html = String::from_utf8(
            docs_resp.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
        .unwrap();
        assert!(docs_html.contains("/api/openapi.json"));
        assert!(!docs_html.contains("cdn."));

        let export_resp = app
            .clone()
            .oneshot(Request::get("/api/config/export").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(export_resp.status(), StatusCode::OK);
        let export_bytes = export_resp.into_body().collect().await.unwrap().to_bytes();
        let backup: serde_json::Value = serde_json::from_slice(&export_bytes).unwrap();
        assert_eq!(backup["schema_version"], 1);
        assert!(backup["cities"].as_array().unwrap().len() >= 4);

        let unauth_import = app
            .clone()
            .oneshot(
                Request::post("/api/config/import")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(export_bytes.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth_import.status(), StatusCode::UNAUTHORIZED);

        let ok_import = app
            .oneshot(
                Request::post("/api/config/import")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer tok")
                    .body(Body::from(export_bytes))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_import.status(), StatusCode::OK);
        let imp_bytes = ok_import.into_body().collect().await.unwrap().to_bytes();
        let imp: serde_json::Value = serde_json::from_slice(&imp_bytes).unwrap();
        assert_eq!(imp["ok"], true);
        assert!(imp["imported_cities"].as_u64().unwrap() >= 4);
    }

    #[tokio::test]
    async fn test_probes_pws_roundtrip_and_feeds() {
        use axum::http::Request;
        let engine = Arc::new(WeatherEngine::new_in_memory().expect("in-memory engine"));
        let app = build_router_with_limits(engine.clone(), Some("tok".into()), None, 100);

        let hz = app
            .clone()
            .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(hz.status(), StatusCode::OK);

        let rz = app
            .clone()
            .oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(rz.status(), StatusCode::OK);

        // Unauthenticated PWS push rejected when admin token is set
        let pws_unauth = app
            .clone()
            .oneshot(
                Request::post("/api/pws/observe")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"city_id":"city-london","temp_c":11.5}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pws_unauth.status(), StatusCode::UNAUTHORIZED);

        // Authenticated Ecowitt imperial PWS push normalized and stored
        let pws_ok = app
            .clone()
            .oneshot(
                Request::post("/api/pws/observe")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::AUTHORIZATION, "Bearer tok")
                    .body(Body::from(
                        r#"{"city_id":"city-london","station_name":"Roof-1","tempf":59.0,"humidity":70,"windspeedmph":5.0,"baromrelin":29.92}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pws_ok.status(), StatusCode::OK);

        let pws_get = app
            .clone()
            .oneshot(Request::get("/api/pws/city-london").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(pws_get.status(), StatusCode::OK);
        let pws_json: serde_json::Value =
            serde_json::from_slice(&pws_get.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert_eq!(pws_json["observation"]["station_name"], "Roof-1");
        assert!((pws_json["observation"]["temp_c"].as_f64().unwrap() - 15.0).abs() < 0.2);

        // Verify .ics and Atom XML routes exist and are registered in OpenAPI
        let spec_resp = app
            .oneshot(Request::get("/api/openapi.json").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let spec: serde_json::Value =
            serde_json::from_slice(&spec_resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        assert!(spec["paths"]["/healthz"].is_object());
        assert!(spec["paths"]["/readyz"].is_object());
        assert!(spec["paths"]["/api/pws/observe"].is_object());
        assert!(spec["paths"]["/api/pws/{city_id}"].is_object());
        assert!(spec["paths"]["/api/calendar/{city_id}"].is_object());
        assert!(spec["paths"]["/api/alerts/{city_id}"].is_object());
    }
}
