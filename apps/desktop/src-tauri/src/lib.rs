use std::sync::Arc;
#[cfg(desktop)]
use std::sync::Mutex;
#[cfg(desktop)]
use tauri::LogicalSize;
#[cfg(desktop)]
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri::{AppHandle, Emitter, Manager, State};
#[cfg(desktop)]
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_notification::{NotificationExt, PermissionState};
#[cfg(desktop)]
use tauri_plugin_updater::UpdaterExt;
use weather_core::types::{
    BacktestReport, City, CustomAlertRule, FusedWeatherReport, ProAtmosphereReport,
    ProviderConfigUpdate, ProviderTelemetry, RadarFrames, RouteWeatherReport, RouteWeatherRequest,
    SnapshotVerificationReport, SpatialWeatherGrid, TripPlanReport, TripPlanRequest,
};
use weather_core::WeatherEngine;

type EngineState = Arc<WeatherEngine>;

#[derive(serde::Serialize)]
pub struct UpdateCheckResponse {
    pub available: bool,
    pub version: Option<String>,
    pub body: Option<String>,
    pub current_version: String,
}

#[cfg(desktop)]
struct TrayMenuHandles {
    summary: MenuItem<tauri::Wry>,
    details: MenuItem<tauri::Wry>,
    mini_mode: Mutex<bool>,
}

#[cfg(desktop)]
fn format_tray_temp(temp_c: f64, unit: &str) -> String {
    match unit {
        "imperial" => format!("{:.1}°F", temp_c * 9.0 / 5.0 + 32.0),
        "scientific" => format!("{:.1}K", temp_c + 273.15),
        _ => format!("{:.1}°C", temp_c),
    }
}

#[cfg(desktop)]
fn update_tray_label(app: &AppHandle, report: &FusedWeatherReport, unit: &str, lang: &str) {
    if let Some(tray) = app.tray_by_id("aethercast-tray") {
        let city_label = if lang == "zh" {
            report.city.local_name.as_deref().unwrap_or(&report.city.name)
        } else {
            &report.city.name
        };
        let t_str = format_tray_temp(report.current.temp_c, unit);
        let title = format!("{} {}", city_label, t_str);
        let _ = tray.set_title(Some(&title));

        let tooltip = if lang == "zh" {
            format!(
                "AetherCast · {} {} {} (共识度 {:.0}%)",
                city_label, report.current.condition.label_zh, t_str, report.current.consensus_score
            )
        } else {
            format!(
                "AetherCast · {} {} {} (Consensus {:.0}%)",
                city_label, report.current.condition.label_en, t_str, report.current.consensus_score
            )
        };
        let _ = tray.set_tooltip(Some(&tooltip));

        if let Some(handles) = app.try_state::<TrayMenuHandles>() {
            let cond = if lang == "zh" {
                &report.current.condition.label_zh
            } else {
                &report.current.condition.label_en
            };
            let _ = handles.summary.set_text(format!(
                "{} · {} {} ({:.0}% consensus)",
                city_label, t_str, cond, report.current.consensus_score
            ));
            let p10 = format_tray_temp(report.current.temp_p10, unit);
            let p90 = format_tray_temp(report.current.temp_p90, unit);
            let _ = handles.details.set_text(format!(
                "P10–90 {}~{} · {:.1}mm/h · {:.1}m/s",
                p10, p90, report.current.precip_mm, report.current.wind_speed_ms
            ));
        }
    }
}

fn show_notification_checked(app: &AppHandle, title: &str, body: &str) -> Result<(), String> {
    if !matches!(app.notification().permission_state(), Ok(PermissionState::Granted)) {
        let _ = app.notification().request_permission();
    }
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_cities(engine: State<'_, EngineState>) -> Result<Vec<City>, String> {
    engine.list_cities().map_err(|e| e.to_string())
}

#[tauri::command]
fn add_city(engine: State<'_, EngineState>, city: City) -> Result<Vec<City>, String> {
    engine.add_city(city).map_err(|e| e.to_string())
}

#[tauri::command]
fn reorder_cities(
    engine: State<'_, EngineState>,
    ordered_ids: Vec<String>,
) -> Result<Vec<City>, String> {
    engine.reorder_cities(&ordered_ids).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_city(engine: State<'_, EngineState>, city_id: String) -> Result<Vec<City>, String> {
    engine.remove_city(&city_id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn search_cities(
    engine: State<'_, EngineState>,
    query: String,
    lang: String,
) -> Result<Vec<City>, String> {
    engine
        .search_cities(&query, &lang)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn fetch_city_weather(
    app: AppHandle,
    engine: State<'_, EngineState>,
    city_id: String,
    days: u8,
    refresh: bool,
    unit: Option<String>,
    lang: Option<String>,
) -> Result<FusedWeatherReport, String> {
    let city = engine
        .storage
        .get_city(&city_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("City not found: {}", city_id))?;

    let app_clone = app.clone();
    let report = engine
        .fetch_fused_weather(
            &city,
            days,
            refresh,
            Some(move |partial: FusedWeatherReport| {
                let _ = app_clone.emit("weather-fusion-progress", &partial);
            }),
        )
        .await
        .map_err(|e| e.to_string())?;

    let lang_str = lang.as_deref().unwrap_or("zh");
    #[cfg(desktop)]
    update_tray_label(&app, &report, unit.as_deref().unwrap_or("metric"), lang_str);
    #[cfg(mobile)]
    let _ = &unit;

    // Persist compact snapshot for iOS WidgetKit extension / external desktop gadgets
    if let Ok(data_dir) = app.path().app_data_dir() {
        let _ = std::fs::create_dir_all(&data_dir);
        let snap = serde_json::json!({
            "cityName": report.city.name,
            "tempC": report.current.temp_c,
            "p10C": report.current.temp_p10,
            "p90C": report.current.temp_p90,
            "condition": report.current.condition.label_en,
            "consensusPct": report.current.consensus_score.round() as i32,
            "precipProbPct": report.current.precip_prob_pct.round() as i32,
            "wbgtC": report.current.wbgt_c,
            "metarDeltaC": report.nowcast_assimilation.as_ref().filter(|a| a.applied).map(|a| a.applied_t0_delta_c),
            "updatedAtEpoch": report.fetched_at_utc,
        });
        let _ = std::fs::write(data_dir.join("widget_snapshot.json"), snap.to_string());
    }

    if let Some(alert) = report.alerts.first() {
        let _ = show_notification_checked(
            &app,
            &format!("AetherCast 气象预警 · {}", report.city.name),
            &alert.headline,
        );
    } else if let Some(ca) = report.custom_alerts.first() {
        let _ = show_notification_checked(
            &app,
            &format!("AetherCast 自定义预警 · {}", report.city.name),
            if lang_str == "zh" { &ca.message_zh } else { &ca.message_en },
        );
    }

    Ok(report)
}

#[tauri::command]
async fn fetch_point_weather(
    engine: State<'_, EngineState>,
    lat: f64,
    lon: f64,
    name: Option<String>,
    days: u8,
) -> Result<FusedWeatherReport, String> {
    engine
        .fetch_point_weather(lat, lon, name, days)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn compare_cities(
    engine: State<'_, EngineState>,
    city_ids: Vec<String>,
    days: u8,
) -> Result<Vec<FusedWeatherReport>, String> {
    engine
        .compare_cities(&city_ids, days)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_radar_frames(engine: State<'_, EngineState>) -> Result<RadarFrames, String> {
    engine.get_radar_frames().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn run_backtest(
    engine: State<'_, EngineState>,
    city_id: String,
    days: u8,
) -> Result<BacktestReport, String> {
    engine
        .run_backtest(&city_id, days)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reset_city_priors(engine: State<'_, EngineState>, city_id: String) -> Result<(), String> {
    engine.reset_city_priors(&city_id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn verify_city_snapshots(
    engine: State<'_, EngineState>,
    city_id: String,
) -> Result<SnapshotVerificationReport, String> {
    engine
        .verify_city_snapshots(&city_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn plan_trip(
    engine: State<'_, EngineState>,
    req: TripPlanRequest,
) -> Result<TripPlanReport, String> {
    engine.plan_trip(req).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_spatial_field(
    engine: State<'_, EngineState>,
    south: f64,
    west: f64,
    north: f64,
    east: f64,
    hour: u8,
    level: Option<String>,
) -> Result<SpatialWeatherGrid, String> {
    engine
        .get_spatial_field(south, west, north, east, hour, level.as_deref().unwrap_or("surface"))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn plan_route_weather(
    engine: State<'_, EngineState>,
    req: RouteWeatherRequest,
) -> Result<RouteWeatherReport, String> {
    engine.plan_route_weather(req).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_pro_atmosphere(
    engine: State<'_, EngineState>,
    city_id: String,
) -> Result<ProAtmosphereReport, String> {
    engine.get_pro_atmosphere(&city_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn get_telemetry(engine: State<'_, EngineState>) -> Result<Vec<ProviderTelemetry>, String> {
    engine.get_telemetry().map_err(|e| e.to_string())
}

#[tauri::command]
fn update_provider_config(
    engine: State<'_, EngineState>,
    upd: ProviderConfigUpdate,
) -> Result<Vec<ProviderTelemetry>, String> {
    engine
        .update_provider_config(upd)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_cache(engine: State<'_, EngineState>) {
    engine.clear_all_caches();
}

#[tauri::command]
fn list_alert_rules(
    engine: State<'_, EngineState>,
    city_id: Option<String>,
) -> Result<Vec<CustomAlertRule>, String> {
    engine
        .list_alert_rules(city_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_alert_rule(
    engine: State<'_, EngineState>,
    rule: CustomAlertRule,
) -> Result<Vec<CustomAlertRule>, String> {
    engine.upsert_alert_rule(rule).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_alert_rule(
    engine: State<'_, EngineState>,
    id: String,
) -> Result<Vec<CustomAlertRule>, String> {
    engine.delete_alert_rule(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn send_native_notification(app: AppHandle, title: String, body: String) -> Result<(), String> {
    show_notification_checked(&app, &title, &body)
}

#[tauri::command]
async fn check_for_update(app: AppHandle) -> Result<UpdateCheckResponse, String> {
    let current_version = app.package_info().version.to_string();
    #[cfg(desktop)]
    {
        let updater = app.updater().map_err(|e| e.to_string())?;
        match updater.check().await.map_err(|e| e.to_string())? {
            Some(update) => Ok(UpdateCheckResponse {
                available: true,
                version: Some(update.version),
                body: update.body,
                current_version,
            }),
            None => Ok(UpdateCheckResponse {
                available: false,
                version: None,
                body: None,
                current_version,
            }),
        }
    }
    #[cfg(mobile)]
    {
        Ok(UpdateCheckResponse {
            available: false,
            version: None,
            body: None,
            current_version,
        })
    }
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let updater = app.updater().map_err(|e| e.to_string())?;
        let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
            return Err("Already up to date".to_string());
        };
        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(|e| e.to_string())?;
        app.restart();
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Err("In-app updates are managed by the App Store on mobile".to_string())
    }
}

fn init_engine(app: &tauri::App) -> Result<WeatherEngine, Box<dyn std::error::Error>> {
    #[cfg(desktop)]
    {
        let _ = app;
        Ok(WeatherEngine::new_default()?)
    }
    #[cfg(mobile)]
    {
        let dir = app.path().app_data_dir()?;
        Ok(WeatherEngine::new_with_db_path(dir.join("weather_v2.db"))?)
    }
}

#[cfg(desktop)]
fn setup_desktop_shell(app: &mut tauri::App, bg_engine: Arc<WeatherEngine>) -> tauri::Result<()> {
    // Register Cmd+Shift+W (macOS) / Ctrl+Shift+W (Windows/Linux) global summon shortcut
    #[cfg(target_os = "macos")]
    let (summon_mods, show_label) = (
        Modifiers::SUPER | Modifiers::SHIFT,
        "Show / Hide AetherCast (⌘⇧W)",
    );
    #[cfg(not(target_os = "macos"))]
    let (summon_mods, show_label) = (
        Modifiers::CONTROL | Modifiers::SHIFT,
        "Show / Hide AetherCast (Ctrl+Shift+W)",
    );
    let summon_shortcut = Shortcut::new(Some(summon_mods), Code::KeyW);
    let _ = app.global_shortcut().register(summon_shortcut);

    let summary_item = MenuItem::with_id(app, "summary", "AetherCast · Loading forecast...", false, None::<&str>)?;
    let details_item = MenuItem::with_id(app, "details", "7 zero-key sources (incl. AI)", false, None::<&str>)?;
    let show_item = MenuItem::with_id(app, "show", show_label, true, None::<&str>)?;
    let mini_item = MenuItem::with_id(app, "mini_mode", "Toggle Mini Widget (420×720)", true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", "Refresh Forecast Now", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit AetherCast", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&summary_item, &details_item, &show_item, &mini_item, &refresh_item, &quit_item],
    )?;

    app.manage(TrayMenuHandles {
        summary: summary_item,
        details: details_item,
        mini_mode: Mutex::new(false),
    });

    let mut tray_builder = TrayIconBuilder::with_id("aethercast-tray")
        .menu(&menu)
        .tooltip("AetherCast · Weather Visualizer v3.0")
        .title("AetherCast")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.unminimize();
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "mini_mode" => {
                if let (Some(w), Some(handles)) = (
                    app.get_webview_window("main"),
                    app.try_state::<TrayMenuHandles>(),
                ) {
                    let mut is_mini = handles.mini_mode.lock().unwrap();
                    *is_mini = !*is_mini;
                    if *is_mini {
                        let _ = w.set_min_size(Some(LogicalSize::new(380.0, 620.0)));
                        let _ = w.set_size(LogicalSize::new(420.0, 720.0));
                        let _ = w.set_always_on_top(true);
                    } else {
                        let _ = w.set_always_on_top(false);
                        let _ = w.set_min_size(Some(LogicalSize::new(1024.0, 680.0)));
                        let _ = w.set_size(LogicalSize::new(1440.0, 920.0));
                        let _ = w.center();
                    }
                    let _ = w.unminimize();
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "refresh" => {
                let _ = app.emit("tray-refresh-requested", ());
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.unminimize();
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        tray_builder = tray_builder.icon(icon.clone());
    }
    let _tray = tray_builder.build(app)?;

    // Background 30-minute silent custom alert patrol & tray refresher
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(1800));
        interval.tick().await; // skip immediate tick at launch
        loop {
            interval.tick().await;
            let hits = bg_engine.patrol_custom_alerts().await;
            for (city, ca) in hits.into_iter().take(2) {
                let cname = city.local_name.as_deref().unwrap_or(&city.name);
                let _ = handle
                    .notification()
                    .builder()
                    .title(format!("AetherCast 巡检预警 · {}", cname))
                    .body(&ca.message_zh)
                    .show();
            }
        }
    });

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt::try_init();

    let builder = tauri::Builder::default().plugin(tauri_plugin_notification::init());
    #[cfg(mobile)]
    let builder = builder
        .plugin(tauri_plugin_geolocation::init())
        .plugin(tauri_plugin_haptics::init());
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    if let Some(w) = app.get_webview_window("main") {
                        let visible = w.is_visible().unwrap_or(false);
                        let minimized = w.is_minimized().unwrap_or(false);
                        if visible && !minimized && w.is_focused().unwrap_or(false) {
                            let _ = w.hide();
                        } else {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                }
            })
            .build(),
    );

    builder
        .setup(|app| {
            let engine = Arc::new(init_engine(app)?);
            app.manage(engine.clone());
            #[cfg(desktop)]
            setup_desktop_shell(app, engine)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_cities,
            add_city,
            reorder_cities,
            remove_city,
            search_cities,
            fetch_city_weather,
            fetch_point_weather,
            compare_cities,
            get_radar_frames,
            run_backtest,
            reset_city_priors,
            verify_city_snapshots,
            plan_trip,
            get_spatial_field,
            plan_route_weather,
            get_pro_atmosphere,
            get_telemetry,
            update_provider_config,
            clear_cache,
            list_alert_rules,
            upsert_alert_rule,
            delete_alert_rule,
            send_native_notification,
            check_for_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running AetherCast desktop application");
}
