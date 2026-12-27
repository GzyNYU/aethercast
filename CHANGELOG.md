# Changelog

All notable changes to **AetherCast** are documented in this file.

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
