use axum::{
    extract::{Path, Query, Request, State},
    http::{HeaderValue, Method, StatusCode},
    middleware::{self, Next},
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

/// Optional Bearer token guard when `AETHERCAST_ADMIN_TOKEN` is set in env.
async fn admin_auth_middleware(req: Request, next: Next) -> Response {
    if let Ok(expected) = std::env::var("AETHERCAST_ADMIN_TOKEN") {
        if !expected.trim().is_empty() {
            let auth_ok = req
                .headers()
                .get(axum::http::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .map(|h| h == format!("Bearer {}", expected.trim()))
                .unwrap_or(false);
            if !auth_ok {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": "Unauthorized: set Authorization: Bearer <AETHERCAST_ADMIN_TOKEN>" })),
                )
                    .into_response();
            }
        }
    }
    next.run(req).await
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

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let engine = Arc::new(WeatherEngine::new_default()?);
    let cors = build_cors_layer();

    // Read-only public routes
    let read_routes = Router::new()
        .route("/health", get(health))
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
        .route("/alerts/rules", get(list_alert_rules));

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
        .layer(middleware::from_fn(admin_auth_middleware));

    let api = read_routes.merge(protected_routes);

    let static_dir = std::env::var("AETHERCAST_STATIC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("apps/web/dist"));

    let mut app = Router::new()
        .nest("/api", api)
        .with_state(engine.clone())
        .layer(cors)
        .layer(CompressionLayer::new());

    if static_dir.exists() {
        let index_html = static_dir.join("index.html");
        let serve = ServeDir::new(&static_dir).fallback(ServeFile::new(index_html));
        app = app.fallback_service(serve);
    }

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

    let addr = SocketAddr::from((bind_ip, port));
    tracing::info!("AetherCast Weather Server v4.1 listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok", "service": "aethercast-weather-server", "version": env!("CARGO_PKG_VERSION") }))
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
    let msg = body
        .message
        .unwrap_or_else(|| "AetherCast v4.1 test alert — Sentinel webhook is connected.".to_string());
    let delivered = dispatch_notification(&e.client, &cfg, "AetherCast Test Alert", &msg).await?;
    Ok(Json(json!({ "ok": true, "delivered": delivered })))
}
