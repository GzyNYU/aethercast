# Changelog

All notable changes to **AetherCast** are documented in this file.

## [Unreleased]

### Added
- **Track A — Hardcore Meteorology Depth**
  - **Shared Skew-T Thermodynamics & Severe Indices** (`weather-math` + `weather-wasm` 72 KB): Added `sat_vapor_pressure_hpa`, `sat_mixing_ratio_g_kg`, `rh_from_temp_dewpoint`, `moist_adiabat_dt_dlnp`, and `compute_sounding_indices` (`CAPE`, `CIN`, `LFC`, `EL`, `LI`, `K-Index`, `0–1 km` & `0–6 km` shear, `0–3 km SRH`). Rendered moist adiabats, saturation mixing ratio lines, CIN shading, LFC/EL markers in `SkewTSoundingSvg`, and an 8-cell `[data-testid="sounding-indices"]` readout in `ProWorkbenchView`.
  - **Wind `P10–P90` Uncertainty Bands**: Added `wind_p10_ms` / `wind_p90_ms` to `FusedHourlyPoint` across Rust & Web engines and surfaced the range inside `CockpitMetricsGrid`.
  - **30-Year ERA5 Climate Anomaly**: Added `fetch_climate_anomaly` (`archive-api.open-meteo.com/v1/archive`, `1996–2025`, `±3` day circular DOY window, 24h cache) and displayed `[data-testid="climate-anomaly-pill"]` in `CockpitView`.
  - **Multi-Variable METAR Verification**: Extended `weather-cli/src/verify.rs` (split from `main.rs`, **`1,203 → 622` LOC**) to score Temp, Dew Point, Wind, and Pressure with backward-compatible JSON deserialization and multi-variable SVG summary footer.
- **Track B — Differentiation & Daily Utility**
  - **PWS `0 km` Microclimate Assimilation**: Added SQLite `pws_observations` persistence, `POST /api/pws/observe` (supporting both native metric JSON and Ecowitt/WU imperial fields), `GET /api/pws/{city_id}`, optional MQTT reverse subscribe (`AETHERCAST_MQTT_PWS_TOPIC`), `0 km` anchor precedence (`<= 60 min`) over airport METAR, and a teal `PWS 0 km Microclimate` badge in `MetarTruthCard`.
  - **Zero-Frontend Subscription Feeds**: Added `GET /api/calendar/{city_id}.ics` (RFC 5545 7-day forecast feed) and `GET /api/alerts/{city_id}.xml` (Atom 1.0 severe/custom/divergence alert feed), with copyable URL pills in `TelemetrySettingsView`.
  - **Best Outdoor Window Optimizer UI**: Added Tauri `find_best_weather_windows` command, `transport.findBestWindows` (with demo-mode client scoring fallback), and `BestWindowsCard` in `TripPlannerView` covering 8 activities, `2h/3h/4h/6h` durations, Top-3 ranked slots, and one-click `.ics` export.
  - **`⌘K` Command Palette**: Upgraded `CitySearchModal` into a full keyboard-navigable (`↑`/`↓`/`Enter`/`Esc`) palette combining global city search with view navigation, theme/unit/language toggles, force refresh, shortcuts modal, and `/api/docs`.
- **Track C — Architecture & AI Scale**
  - **Production Server Hardening**: Extracted `crates/weather-server/src/{feeds,middleware}.rs`; added `/healthz` & `/readyz` probes, sliding-window per-IP rate limiting (`AETHERCAST_RATE_LIMIT_RPM`, default `120`), pure-Rust FIPS 180-4 / RFC 2104 `HMAC-SHA256` webhook signing (`X-AetherCast-Signature-256`, `AETHERCAST_WEBHOOK_SECRET`), and 3-attempt retry backoff.
  - **7th MCP Tool `compare_cities_weather` & HTTP Security**: Registered `compare_cities_weather` (`2–5` cities, read-only annotations, `ui://aethercast/weather-card.html`), added `renderCompareCities` to `packages/aethercast-mcp-app`, and hardened `--http` mode with localhost/allowlist `Origin` validation (`403`) and optional `AETHERCAST_MCP_TOKEN` Bearer auth (`401`).
  - **Rust↔TypeScript Schema Contract Tests**: Added `test_schema_contract_json_keys` & `test_pws_overrides_airport_metar` in `weather-core`, plus `apps/web/src/lib/__tests__/contract.test.ts`.

## [5.2.0] — 2026-12-28

### Added
- **Multi-Variable 0–6h METAR Assimilation** — Extends `apply_metar_nowcast_assimilation` beyond temperature to assimilate airport dew point (with consistent Magnus RH recalculation and `Td <= T`), wind speed, and altimeter pressure with exponential decay and bounds checking; surfaces compact `Td`, `Wind`, and `P` delta pills inside `MetarTruthCard`.
- **Automated METAR Benchmark SVG & 6h Verification Cadence** — Added `--svg-out` and pure-Rust `render_metar_benchmark_svg` to `aethercast verify-score`, updated `.github/workflows/verify-metar.yml` to run every 6 hours, generated `docs/assets/metar-benchmark.svg`, and embedded it in `README.md`.
- **OpenAPI 3.1 Specification & Zero-CDN API Explorer** — Added `GET /api/openapi.json` (`3.1.0`) and self-contained interactive `GET /api/docs` with live GET "Try It" requests.
- **Config Export / Import REST & UI** — Added `GET /api/config/export` (`schema_version: 1`) and bearer-guarded `POST /api/config/import`, paired with a **Config Backup & Developer API** card in `TelemetrySettingsView`.
- **Bilingual Desktop Tray Menu & Global Shortcuts Modal** — Syncs all resident macOS/desktop tray menu labels dynamically between `zh` and `en`, and adds `ShortcutsModal` (`?`, `1–7`, `R`, `Esc`, `⌘K`/`Ctrl+K`, `⌘⇧W`/`Ctrl+Shift+W`).
- **MCP Tool Annotations & Advisory Security Audit** — Added `annotations` (`title`, `readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`, `openWorldHint: true`) to all 6 MCP tools, OCI metadata labels in `Dockerfile.mcp`, HTTP integration tests in `weather-server`, frontend unit/store Vitest suites, and an advisory `security` job in `.github/workflows/ci.yml`.

### Changed
- **Modular Codebase Splits** — Split `open_meteo.rs` (1,408 LOC) into 7 focused modules under `providers/open_meteo/`, and extracted `SkewTSoundingSvg`, `HodographSvg`, `CockpitAlertsStack`, `CockpitMetricsGrid`, `tripPlannerConfig`, and `TripHeroCard`.

## [5.1.0] — 2026-12-28

### Added
- **15-Minute Hyperlocal Precipitation Nowcast (`minutely_15`)** — Shared `summarize_minutely15_nowcast` in `weather-math` (+ `weather-wasm`), parallel Open-Meteo `minutely_15` fetcher in `weather-core` & `liveWebEngine.ts`, compact 4-hour `PrecipNowcastBar.tsx` on the Cockpit, and live rain/snow countdown badges in the macOS menu bar tray.
- **Standard Skew-T log-P Sounding & 0–6 km Hodograph** — Upgraded `ProWorkbenchView.tsx` to a meteorological Skew-T log-P diagram (log-pressure axis, 45° skewed isotherms with 0°C highlight, dry adiabats, surface parcel ascent, CAPE shading, and Northern Hemisphere wind barbs) alongside a concentric altitude-colored 0–6 km Hodograph with bulk shear readout.
- **NOAA SWPC Space Weather & Aurora Watch** — Zero-key real-time planetary `Kp` index, `G0–G5` geomagnetic scale, 1-minute solar wind speed (`km/s`), and latitude-aware aurora visibility probability inside `weather-math` / `weather-wasm`, `weather-core`, `liveWebEngine.ts`, and `ProWorkbenchView`.
- **Map Severe Alert Polygons (NOAA/NWS GeoJSON)** — Preserves official `geometry_geojson` polygons on US alerts and overlays severity-colored filled/dashed alert zones on the MapLibre radar map (`Alert Zones` toggle pill + active count badge).
- **True 1-Bit Floyd-Steinberg E-Ink PNG Endpoint & Hardware Templates** — Pure-Rust `resvg` + `png` rasterizer (`GET /api/card/{city_id}.png?theme=eink`) outputting true 1-bit grayscale `800×480` PNGs with cached `FontdbResolver::system()`, `fonts-dejavu-core` in Docker, plus ready-to-use `integrations/eink/esphome-aethercast-eink.yaml` and `trmnl-plugin.json`.
- **Desktop Menu Bar Launch at Login** — Added desktop-only `tauri-plugin-autostart` (`autostart:default` capability) with a live `Launch at Login` menu check item alongside resident close-to-tray mode and 15-min background refresh.
- **Best Outdoor Weather Window Optimizer (CLI / REST / MCP App)** — Added `find_best_weather_windows` in `weather-core::planner` scanning 1–7 days across 8 activities (`hiking`, `cycling`, `running`, `stargazing`, `photography`, `sailing`, `drone_flight`, `outdoor_dining`), exposed via `GET /api/window/{city_id}`, `aethercast window`, and 6th MCP tool `find_best_weather_window` with interactive MCP App card (`renderBestWindows`).

## [5.0.0] — 2026-12-28

### Added
- **Live Showcase Gallery (`docs/assets/`)** — Added automated headless-Chrome capture script (`scripts/capture-showcase.mjs`) generating high-DPI screenshots of Cockpit + METAR Truth, 850 hPa WebGL wind + isobars, interactive SEP-1865 MCP App card, Pro Atmospheric Workbench, and 800×480 E-Ink SVG card.
- **Home Assistant MQTT Auto-Discovery & HACS Blueprint** — Optional `rumqttc` background publisher in `weather-server` (`AETHERCAST_MQTT_URL`), `GET /api/ha/weather/{city_id}`, HACS custom component under `integrations/homeassistant/`, and `docs/HOME_ASSISTANT.md`.
- **Dynamic Dark & E-Ink SVG Weather Cards** — Pure-Rust `GET /api/card/{city_id}.svg?theme=dark|eink&units=metric|imperial` with XML escaping and P10–P90 CQR sparklines for READMEs, dashboards, TRMNL, Kindle & ESP32 displays.
- **Prometheus `/metrics` & Grafana Dashboard** — OpenMetrics endpoint exposing fused temps, P10/P90 bounds, divergence, consensus ratio, METAR assimilation delta, latency & request counters, plus `docs/grafana-dashboard.json`.
- **Pro Atmospheric Workbench (`Pro Lab` · Aviation / Alpine / Stargazing / Marine)** — Added `lcl_cloud_base_m`, `freezing_level_msl_m`, `flight_category`, `stargazing_score`, and `moon_illumination_pct` to `weather-math` + `weather-wasm` (52 KB `.wasm`); `1000–300 hPa` vertical sounding + Open-Meteo Marine integration across `weather-core`, `weather-server` (`/api/pro/city/{id}`), Tauri desktop (`get_pro_atmosphere`), CLI (`aethercast pro`), MCP (`get_pro_atmosphere`), and lazy-loaded `ProWorkbenchView.tsx`.
- **Mobile Store & WidgetKit Readiness** — Added Android Fastlane/F-Droid/IzzyOnDroid metadata + `packaging/android/obtainium.json`, upgraded `AetherCastWidget.swift` with `.accessoryCircular` gauge & `metarDeltaC`, enriched `widget_snapshot.json`, updated `docs/IOS_WIDGET_GUIDE.md` with TestFlight/App Store checklists, and updated `docs/privacy.html` & `docs/support.html`.
- **Official MCP Registry OIDC Automation** — Published `io.github.GzyNYU/aethercast` to `registry.modelcontextprotocol.io` via `.github/workflows/publish-mcp.yml` and unscoped `aethercast-mcp` npm package.

## [4.2.0] — 2026-12-27

### Added
- **0–6h METAR Nowcast Bias Assimilation (`weather-math` + `weather-wasm` + `weather-core`)** — Distance- & staleness-gated airport observation nudging (`<= 45 km`, `-15..95 min`) with lapse-rate elevation alignment, `±6°C` outlier clamping, exponential decay (`τ = 3.5h`, zero at `h >= 8`), and strict P10/P25/P50/P75/P90 quantile ordering. On live 11-airport METAR verification, mean `|Δ vs METAR|` dropped **`1.61°C → 0.67°C` (`-58%`, 11/11 airports improved)**.
- **Independent Out-of-Sample Airport METAR Verification Pipeline** — Added `aethercast verify-capture` / `verify-score` and twice-daily `.github/workflows/verify-metar.yml` queuing `+6h / +12h / +24h / +48h` forecasts in `docs/verification/forecasts_pending.jsonl` and scoring them against real AviationWeather airport thermometers (zero ERA5 dependency) directly inside `docs/BENCHMARKS.md`.
- **Auto-Enabled High-Resolution Regional NWP (Zero-Key)** — Added **NOAA HRRR (3 km, CONUS)**, **Météo-France AROME HD (2 km, Western/Central Europe)**, and **UK Met Office (UK/North Sea)** with geographic activation gating, Day-1 boosted lead-time weights, and GFS/HRRR collinearity discounting (`0.88`).
- **Hardened `aethercast-mcp` (`npx`) Launcher** — Added Intel Mac (`darwin/x64`) support and mandatory SHA-256 verification against GitHub Release `SHA256SUMS.txt` before binary extraction.
- **UI & Distribution Polish** — Added `Nowcast Assimilated` badge & pre-assimilation comparison row inside `MetarTruthCard.tsx`, regional model colors, crates.io metadata for `weather-math` & `weather-cli`, Obtainium Android instructions, and updated `v4.2.0` `docs/LAUNCH.md` drafts.

## [4.1.0] — 2026-12-27

### Added
- **Interactive MCP App (SEP-1865)** — Self-contained `ui://aethercast/weather-card.html` (`@modelcontextprotocol/ext-apps`, 521 KB embedded in `aethercast-mcp`) rendering inline SVG multi-model spaghetti + P10–P90 CQR bands, quick city switcher (`app.callServerTool`), 6-waypoint route corridor risks, and Day 1→5 AI vs Physics backtest charts right inside AI conversations.
- **Upper-Air Atmospheric Levels (`850 hPa` / `500 hPa`) & WebGL GPU Wind Shader** — Batched 5×5 viewport grid now supports `Surface`, `850 hPa`, and `500 hPa` geopotential height contours & velocity-colored WebGL GPU wind streamlines (`WindFieldCanvas.tsx` with automatic Canvas2D fallback).
- **PAV Isotonic Precipitation Calibration & Wind MAE** — Added `isotonic_calibrate_probs` (Pool Adjacent Violators) to `weather-math` + `weather-wasm` (41 KB `.wasm`), 5-bin precipitation reliability curves, and wind MAE tracking inside `BacktestLabView`.
- **Signed Android Release APK** — Added release keystore signing & `apksigner verify` in `release.yml` so Android APKs install directly on devices.
- **10× Faster Native Multi-Arch Docker CI** — Replaced QEMU emulation (`40m`) with parallel native `ubuntu-latest` + `ubuntu-24.04-arm` digest builds merged via `docker buildx imagetools create`.
- **SQLite `cqr_pad_c` Persistence & Live `Sat IR` Web Fix** — Persisted additive CQR floor padding into SQLite (`source_priors`) for exact backtest-to-realtime calibration parity, and enabled RainViewer infrared satellite clouds on the live GitHub Pages PWA.
- **Modular Frontend Refactor & Mobile E2E Regression** — Extracted `WindFieldCanvas`, `SpatialFieldCanvas`, `MapPinCard`, `ProvidersTelemetryStrip`, `BacktestLeaderboardTable`, and `PackingAndRisksGrid`; upgraded `tests/e2e/smoke.mjs` with Desktop upper-air/route checks and `390×844` mobile overflow assertions.
- **Open-Source Growth Assets** — Added `1280×640` `docs/assets/social-preview.png`, OG/Twitter meta tags, Live METAR `Δ vs Fused` benchmark column, and updated GitHub Topics + Discussions.

## [4.0.0] — 2026-12-27

### Added
- **Shared Rust → WebAssembly Engine (`crates/weather-math` + `crates/weather-wasm`)** — Extracted all pure meteorological physics & fusion math into a zero-I/O crate compiled to a 33 KB browser `.wasm` bundle powering the live PWA.
- **Lead-Time Aware Fusion & Hybrid CQR Calibration** — Dynamically shifts weights from high-resolution NWP (`ICON`/`IFS`/`MET`) on Day 1 toward `ECMWF AIFS (AI)` on Days 2–5, with sharper causal Hedge (`η=2.6`) and multiplicative + additive CQR calibration. Global 12-city Mean MAE dropped **`0.576°C → 0.518°C`** (**-37.6% vs v1 median**, **12/12 cities improved**, P10–P90 coverage **`76.4%–88.9%`**).
- **Global Severe Weather Alerts** — Added European **MeteoAlarm** (24 countries, Atom XML) and Japan **JMA** public advisories alongside **NOAA/NWS (US)**.
- **Live METAR Model Leaderboard (`MetarTruthCard.tsx`)** — Expandable real-time ranking of every active model and AetherCast fusion against nearest airport ICAO thermometer readings.
- **RainViewer Infrared Satellite Layer (`Sat IR`)** — Added independent infrared cloud overlay toggle in `RadarMapView` (`MapControlsBar.tsx`).
- **Active Weather Sentinel (`crates/weather-core/src/notify.rs`)** — Supports Generic JSON, Discord, Telegram Bot API, and `ntfy.sh` via `aethercast watch`, background `weather-server` loop, and `POST /api/alerts/test-webhook`.
- **MCP Server v2 (`crates/weather-mcp`)** — Added `resources` (`weather://benchmarks/latest`, `weather://methodology`), `prompts` (`daily_weather_briefing`, `commute_hazard_check`, `model_accuracy_audit`), `--http <addr>` Streamable HTTP mode, `packages/aethercast-mcp` (`npx`), `server.json`, and `smithery.yaml`.
- **Multi-Arch Docker GHCR (`docker.yml`)** — Publishes `linux/amd64` + `linux/arm64` images bundling `weather-server`, `aethercast`, and `aethercast-mcp`.
- **Subpath-Safe Offline PWA, Android CI & iOS WidgetKit Blueprint** — Relative `manifest.json`/`sw.js` for `/demo/`, non-blocking Android APK release job, `widget_snapshot.json` writer, and SwiftUI `AetherCastWidget.swift` guide.
- **Community Launch Kit (`docs/LAUNCH.md`)** — Ready-to-publish Show HN, Reddit, and X/Twitter posts citing verified v4.0.0 data.

## [3.0.0] — 2026-12-27

### Added
- **`aethercast-mcp` (Model Context Protocol Server)** — Standard JSON-RPC 2.0 MCP server (`crates/weather-mcp`) exposing 4 tools (`get_weather_forecast`, `run_model_backtest`, `plan_trip_weather`, `get_route_weather`) to Claude Desktop, Cursor, and Antigravity.
- **`aethercast` CLI (`crates/weather-cli`)** — Native terminal tool supporting `forecast`, `backtest`, `route`, and `benchmark` (automated 12-city global climate-zone ERA5 + Lead-Time AI vs. Physics report).
- **Live Global Web Edition (`docs/demo/`)** — Upgraded GitHub Pages demo with a browser-native CORS multi-source engine (`liveWebEngine.ts`): real-time global search, click-anywhere fusion, 2D wind streamlines, isobars, thermal overlay, and OSRM route weather with zero backend required.
- **2D Spatial Meteorological Fields** — `5×5` batched Open-Meteo viewport grid driving bilinear-interpolated wind streamlines, pressure **Isobars** (`H`/`L` centers), and **Thermal** overlay on the radar map.
- **OSRM Route Corridor Weather (`A → B`)** — Real road-geometry sampling across 6 ETA-aligned waypoints with rain, crosswind, and ice/snow risk scoring (`0–100`) and shareable route briefs.
- **Weekly Automated 12-City Benchmark** — `.github/workflows/benchmark.yml` refreshing [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md) every Sunday.
- **Local-First Config Sync (JSON Export/Import)** — Move watchlists, alert rules, and preferences across devices with zero cloud account.
- **Quality & Resilience** — Moka L1 caching for `ECMWF ENS` (30m) & spatial grid (15m), precipitation **Brier Skill Score (BSS)**, Rust **`proptest`** invariant fuzzing, and **Vitest** unit test suite.

## [2.4.0] — 2026-12-27

### Added
- **51-Member ECMWF IFS Ensemble Envelope** — Fetches Open-Meteo Ensemble API (`ecmwf_ifs025`, 51 members) alongside deterministic models; overlays chaotic P10–P90 spread and P50 median in the Spaghetti Chart (`ECMWF ENS (51)` toggle).
- **Lead-Time Skill Decay Curve (Day 1 → Day 5: AI vs. Physics)** — Powered by Open-Meteo Previous Runs API comparing `ECMWF IFS`, `ECMWF AIFS (AI)`, `NOAA GFS`, `DWD ICON`, and multi-model fusion across Days 1, 2, 3, and 5 inside Backtest Lab.
- **Outdoor WBGT Heat-Stress Metric** — Computes Wet-Bulb Globe Temperature in Rust (`weather-core/src/physics.rs`) with color-coded safety badge in the Cockpit Thermodynamics card.
- **Backtest Report Exports** — One-click **CSV**, **JSON**, and **Markdown** export in Backtest Lab (with iOS share-sheet & clipboard fallback).
- **Radar Map Forecast Timeline (+48h)** — Toggle between `Live Radar (Past 2h)` and `Forecast (+48h)` with animated city markers, forecast wind particles, and floating `T+h` HUD card.
- **In-App Auto-Updater (Tauri v2)** — Ed25519-signed GitHub Releases updater (`tauri-plugin-updater` + `tauri-plugin-process`) with **Check for Updates / Update & Restart** inside the About modal and automated `latest.json` publishing.
- **Desktop Tray Live Summary & Mini Widget Mode** — Live forecast summary/range rows inside the tray menu plus one-click toggle between compact `420×720` always-on-top mini widget and full `1440×920` desktop window.
- **4-Platform Release Matrix** — Native CI builds for **Windows x64** (`.exe` / `.msi`), **macOS Apple Silicon** (`.dmg`), **macOS Intel** (`.dmg`), and **Linux x64** (`.AppImage` / `.deb`).
- **Headless Chrome E2E Smoke Suite** — `tests/e2e/smoke.mjs` integrated into GitHub Actions CI.
- **Zero-Install Live Demo (`docs/demo/`)** — Interactive snapshot-backed web demo hosted on GitHub Pages.
- **Open-Source Documentation & Governance** — `docs/METHODOLOGY.md` whitepaper, `CHANGELOG.md`, `CONTRIBUTING.md`, Issue/PR templates, Homebrew Tap cask, and Winget manifests.

## [2.3.1] — 2026-12-27

### Added
- **Windows x86_64 Desktop Support** — Multi-resolution `icon.ico`, NSIS (`.exe`) & MSI (`.msi`) bundling with WebView2 bootstrapper, `Ctrl+Shift+W` global summon shortcut, `Ctrl+K` search badge, reliable `unminimize()` tray restoration, OS-specific top-bar padding, and `windows-latest` CI verification.

## [2.3.0] — 2026-12-26

### Added
- **ECMWF AIFS (`AI`)** as the 7th zero-key source (6-in-1 Open-Meteo batch coalescing + ERA5 backtesting).
- **Simple / Pro Dual Experience** persisted across restarts.
- **iOS Native Scaffold** via Tauri v2 (geolocation, haptics, dark LaunchScreen, portrait lock, opaque AppIcon).
- **English-first README, GitHub Pages, Privacy Policy & MIT License.**
