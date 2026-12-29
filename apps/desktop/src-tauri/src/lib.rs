use std::sync::Arc;
#[cfg(desktop)]
use std::sync::Mutex;
#[cfg(desktop)]
use tauri::LogicalSize;
#[cfg(desktop)]
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri::{AppHandle, Emitter, Manager, State};
#[cfg(desktop)]
use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;
#[cfg(desktop)]
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_notification::{NotificationExt, PermissionState};
#[cfg(desktop)]
use tauri_plugin_updater::UpdaterExt;
use weather_core::types::{
    BacktestReport, BestWindowReport, City, CustomAlertRule, FusedWeatherReport, ProAtmosphereReport,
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
    alert_line: MenuItem<tauri::Wry>,
    show_item: MenuItem<tauri::Wry>,
    pro_item: MenuItem<tauri::Wry>,
    next_city_item: MenuItem<tauri::Wry>,
    mini_item: MenuItem<tauri::Wry>,
    refresh_item: MenuItem<tauri::Wry>,
    autostart_item: CheckMenuItem<tauri::Wry>,
    keep_item: CheckMenuItem<tauri::Wry>,
    quit_item: MenuItem<tauri::Wry>,
    mini_mode: Mutex<bool>,
    keep_in_tray: Mutex<bool>,
    active_city_id: Mutex<Option<String>>,
    unit: Mutex<String>,
    lang: Mutex<String>,
}

#[cfg(desktop)]
fn format_tray_temp(temp_c: f64, unit: &str) -> String {
    match unit {
        "imperial" => format!("{:.1}°F", temp_c * 9.0 / 5.0 + 32.0),
        "scientific" => format!("{:.1}K", temp_c + 273.15),
        _ => format!("{:.1}°C", temp_c),
    }
}

fn write_widget_snapshot(app: &AppHandle, report: &FusedWeatherReport) {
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
}

#[cfg(desktop)]
fn update_tray_label(app: &AppHandle, report: &FusedWeatherReport, unit: &str, lang: &str) {
    if let Some(handles) = app.try_state::<TrayMenuHandles>() {
        *handles.active_city_id.lock().unwrap() = Some(report.city.id.clone());
        *handles.unit.lock().unwrap() = unit.to_string();
        *handles.lang.lock().unwrap() = lang.to_string();
    }

    if let Some(tray) = app.tray_by_id("aethercast-tray") {
        let city_label = if lang == "zh" {
            report.city.local_name.as_deref().unwrap_or(&report.city.name)
        } else {
            &report.city.name
        };
        let t_str = format_tray_temp(report.current.temp_c, unit);
        let precip_badge = match report.precip_nowcast.as_ref() {
            Some(nc) if nc.status == "starting" => {
                if let Some(m) = nc.starts_in_min {
                    if m <= 120 {
                        let icon = if nc.is_snow { "❄️" } else { "☔" };
                        format!(" · {icon}{m}m")
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                }
            }
            Some(nc) if nc.status == "ongoing" || nc.status == "ending" => {
                if nc.is_snow { " · ❄️".to_string() } else { " · ☔".to_string() }
            }
            _ => String::new(),
        };
        let has_alert = !report.alerts.is_empty() || !report.custom_alerts.is_empty();
        let title = if has_alert {
            format!("{} {}{} ⚠️", city_label, t_str, precip_badge)
        } else {
            format!("{} {}{}", city_label, t_str, precip_badge)
        };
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
            let details_text = if let Some(assim) = report.nowcast_assimilation.as_ref().filter(|a| a.applied) {
                format!(
                    "P10–90 {}~{} · METAR {} Δ{:+.1}°C · {:.1}m/s",
                    p10, p90, assim.station_icao, assim.applied_t0_delta_c, report.current.wind_speed_ms
                )
            } else if let Some(metar) = report.metar_observation.as_ref() {
                format!(
                    "P10–90 {}~{} · METAR {} · {:.1}m/s",
                    p10, p90, metar.icao_id, report.current.wind_speed_ms
                )
            } else {
                format!(
                    "P10–90 {}~{} · {:.1}mm/h · {:.1}m/s",
                    p10, p90, report.current.precip_mm, report.current.wind_speed_ms
                )
            };
            let _ = handles.details.set_text(details_text);

            let alert_text = if let Some(alert) = report.alerts.first() {
                format!("⚠️ {}", alert.headline)
            } else if let Some(ca) = report.custom_alerts.first() {
                let msg = if lang == "zh" { &ca.message_zh } else { &ca.message_en };
                format!("⚠️ {}", msg)
            } else if let Some(nc) = report.precip_nowcast.as_ref().filter(|n| n.status != "dry") {
                if lang == "zh" {
                    format!("{} {}", if nc.is_snow { "❄️" } else { "☔" }, nc.headline_zh)
                } else {
                    format!("{} {}", if nc.is_snow { "❄️" } else { "☔" }, nc.headline_en)
                }
            } else if lang == "zh" {
                "当前无生效气象预警".to_string()
            } else {
                "No active severe alerts".to_string()
            };
            let _ = handles.alert_line.set_text(alert_text);

            // Sync all menu labels with active runtime language (zh / en)
            if lang == "zh" {
                #[cfg(target_os = "macos")]
                let _ = handles.show_item.set_text("显示 / 隐藏 AetherCast (⌘⇧W)");
                #[cfg(not(target_os = "macos"))]
                let _ = handles.show_item.set_text("显示 / 隐藏 AetherCast (Ctrl+Shift+W)");
                let _ = handles.pro_item.set_text("打开专业大气实验室 (Pro Lab)");
                let _ = handles.next_city_item.set_text("切换到下一个关注城市");
                let _ = handles.mini_item.set_text("切换迷你挂件模式 (420×720)");
                let _ = handles.refresh_item.set_text("立即刷新预报");
                let _ = handles.autostart_item.set_text("开机自启动");
                let _ = handles.keep_item.set_text("关闭窗口时驻留菜单栏");
                let _ = handles.quit_item.set_text("退出 AetherCast");
            } else {
                #[cfg(target_os = "macos")]
                let _ = handles.show_item.set_text("Show / Hide AetherCast (⌘⇧W)");
                #[cfg(not(target_os = "macos"))]
                let _ = handles.show_item.set_text("Show / Hide AetherCast (Ctrl+Shift+W)");
                let _ = handles.pro_item.set_text("Open Pro Atmospheric Lab");
                let _ = handles.next_city_item.set_text("Next Pinned City");
                let _ = handles.mini_item.set_text("Toggle Mini Widget (420×720)");
                let _ = handles.refresh_item.set_text("Refresh Forecast Now");
                let _ = handles.autostart_item.set_text("Launch at Login");
                let _ = handles.keep_item.set_text("Keep in Menu Bar on Close");
                let _ = handles.quit_item.set_text("Quit AetherCast");
            }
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

    write_widget_snapshot(&app, &report);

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
async fn find_best_weather_windows(
    engine: State<'_, EngineState>,
    city_id: String,
    activity: String,
    hours: u8,
    days: u8,
) -> Result<BestWindowReport, String> {
    engine
        .find_best_weather_windows(&city_id, &activity, hours, days)
        .await
        .map_err(|e| e.to_string())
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
    let details_item = MenuItem::with_id(app, "details", "10+ zero-key NWP & AI sources", false, None::<&str>)?;
    let alert_item = MenuItem::with_id(app, "alert_line", "Checking active alerts...", false, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let show_item = MenuItem::with_id(app, "show", show_label, true, None::<&str>)?;
    let pro_item = MenuItem::with_id(app, "open_pro", "Open Pro Atmospheric Lab", true, None::<&str>)?;
    let next_city_item = MenuItem::with_id(app, "next_city", "Next Pinned City", true, None::<&str>)?;
    let mini_item = MenuItem::with_id(app, "mini_mode", "Toggle Mini Widget (420×720)", true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", "Refresh Forecast Now", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart_item = CheckMenuItem::with_id(app, "launch_at_login", "Launch at Login", true, autostart_on, None::<&str>)?;
    let autostart_menu_handle = autostart_item.clone();
    let keep_item = CheckMenuItem::with_id(app, "keep_in_tray", "Keep in Menu Bar on Close", true, true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit AetherCast", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &summary_item,
            &details_item,
            &alert_item,
            &sep1,
            &show_item,
            &pro_item,
            &next_city_item,
            &mini_item,
            &refresh_item,
            &sep2,
            &autostart_item,
            &keep_item,
            &quit_item,
        ],
    )?;

    app.manage(TrayMenuHandles {
        summary: summary_item,
        details: details_item,
        alert_line: alert_item,
        show_item: show_item.clone(),
        pro_item: pro_item.clone(),
        next_city_item: next_city_item.clone(),
        mini_item: mini_item.clone(),
        refresh_item: refresh_item.clone(),
        autostart_item: autostart_item.clone(),
        keep_item: keep_item.clone(),
        quit_item: quit_item.clone(),
        mini_mode: Mutex::new(false),
        keep_in_tray: Mutex::new(true),
        active_city_id: Mutex::new(None),
        unit: Mutex::new("metric".to_string()),
        lang: Mutex::new("zh".to_string()),
    });

    let mut tray_builder = TrayIconBuilder::with_id("aethercast-tray")
        .menu(&menu)
        .tooltip("AetherCast · Weather Visualizer v5.2")
        .title("AetherCast")
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.unminimize();
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "open_pro" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.unminimize();
                    let _ = w.show();
                    let _ = w.set_focus();
                }
                let _ = app.emit("tray-navigate", "pro");
            }
            "next_city" => {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    let Some(engine) = app_clone.try_state::<EngineState>() else {
                        return;
                    };
                    let Ok(cities) = engine.list_cities() else {
                        return;
                    };
                    if cities.is_empty() {
                        return;
                    }
                    let (current_id, unit, lang) = app_clone
                        .try_state::<TrayMenuHandles>()
                        .map(|h| {
                            (
                                h.active_city_id.lock().unwrap().clone(),
                                h.unit.lock().unwrap().clone(),
                                h.lang.lock().unwrap().clone(),
                            )
                        })
                        .unwrap_or((None, "metric".to_string(), "zh".to_string()));
                    let next_idx = current_id
                        .as_deref()
                        .and_then(|id| cities.iter().position(|c| c.id == id))
                        .map(|i| (i + 1) % cities.len())
                        .unwrap_or(0);
                    let next_city = cities[next_idx].clone();
                    if let Ok(report) = engine
                        .fetch_fused_weather(&next_city, 7, false, None::<fn(FusedWeatherReport)>)
                        .await
                    {
                        update_tray_label(&app_clone, &report, &unit, &lang);
                        write_widget_snapshot(&app_clone, &report);
                    }
                    let _ = app_clone.emit("tray-select-city", &next_city.id);
                });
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
            "launch_at_login" => {
                let manager = app.autolaunch();
                let currently_on = manager.is_enabled().unwrap_or(false);
                let _ = if currently_on {
                    manager.disable()
                } else {
                    manager.enable()
                };
                let _ = autostart_menu_handle.set_checked(manager.is_enabled().unwrap_or(!currently_on));
            }
            "keep_in_tray" => {
                if let Some(handles) = app.try_state::<TrayMenuHandles>() {
                    let mut keep = handles.keep_in_tray.lock().unwrap();
                    *keep = !*keep;
                }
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

    // Startup tray hydration (3s delay) + 15-minute background refresh & custom alert patrol
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let resolve_target = |h: &AppHandle, eng: &WeatherEngine| {
            let (city_id, unit, lang) = h
                .try_state::<TrayMenuHandles>()
                .map(|st| {
                    (
                        st.active_city_id.lock().unwrap().clone(),
                        st.unit.lock().unwrap().clone(),
                        st.lang.lock().unwrap().clone(),
                    )
                })
                .unwrap_or((None, "metric".to_string(), "zh".to_string()));
            let city = eng.list_cities().ok().and_then(|cities| {
                if let Some(id) = city_id.as_deref() {
                    cities.iter().find(|c| c.id == id).cloned()
                } else {
                    None
                }
                .or_else(|| cities.into_iter().next())
            });
            (city, unit, lang)
        };

        let (startup_city, unit, lang) = resolve_target(&handle, &bg_engine);
        if let Some(city) = startup_city {
            if let Ok(report) = bg_engine
                .fetch_fused_weather(&city, 7, false, None::<fn(FusedWeatherReport)>)
                .await
            {
                update_tray_label(&handle, &report, &unit, &lang);
                write_widget_snapshot(&handle, &report);
            }
        }

        let mut interval = tokio::time::interval(std::time::Duration::from_secs(900));
        interval.tick().await; // skip immediate tick right after startup hydration
        loop {
            interval.tick().await;
            let (target_city, unit, lang) = resolve_target(&handle, &bg_engine);
            if let Some(city) = target_city {
                if let Ok(report) = bg_engine
                    .fetch_fused_weather(&city, 7, true, None::<fn(FusedWeatherReport)>)
                    .await
                {
                    update_tray_label(&handle, &report, &unit, &lang);
                    write_widget_snapshot(&handle, &report);
                    let _ = handle.emit("tray-report-updated", &report);
                }
            }

            let hits = bg_engine.patrol_custom_alerts().await;
            for (city, ca) in hits.into_iter().take(2) {
                let (title, body) = if lang == "zh" {
                    let cname = city.local_name.as_deref().unwrap_or(&city.name);
                    (format!("AetherCast 巡检预警 · {}", cname), ca.message_zh)
                } else {
                    (format!("AetherCast Alert · {}", city.name), ca.message_en)
                };
                let _ = handle
                    .notification()
                    .builder()
                    .title(title)
                    .body(body)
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
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let keep = window
                    .app_handle()
                    .try_state::<TrayMenuHandles>()
                    .map(|h| *h.keep_in_tray.lock().unwrap())
                    .unwrap_or(false);
                if keep {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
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
            find_best_weather_windows,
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
        .build(tauri::generate_context!())
        .expect("error while building AetherCast application")
        .run(|app_handle, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } = event
            {
                if !has_visible_windows {
                    if let Some(w) = app_handle.get_webview_window("main") {
                        let _ = w.unminimize();
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
            }
            let _ = (&app_handle, &event);
        });
}
