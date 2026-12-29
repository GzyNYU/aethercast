<div align="center">

<img src="docs/assets/icon.png" alt="AetherCast Logo" width="96" />

# AetherCast · v5.2

**Open-source multi-source weather fusion powered by a shared Rust/WASM engine, multi-variable 0–6h METAR assimilation, 15-min precipitation nowcast, Skew-T/Hodograph/Aurora, 1-bit E-Ink PNG cards, OpenAPI 3.1 `/api/docs`, Home Assistant MQTT & MCP Window Optimizer.**

![CI](https://github.com/GzyNYU/aethercast/actions/workflows/ci.yml/badge.svg)
![Release](https://img.shields.io/github/v/release/GzyNYU/aethercast?color=10b981)
![License: MIT](https://img.shields.io/badge/License-MIT-38bdf8.svg)
![Stack](https://img.shields.io/badge/Rust%20%2B%20WASM%20%2B%20Tauri%20v2-React%2019-8b5cf6.svg)
![MCP](https://img.shields.io/badge/AI%20Agents-MCP%20v2%20(stdio%20%2B%20HTTP)-f59e0b.svg)
[![GzyNYU/aethercast MCP server](https://glama.ai/mcp/servers/GzyNYU/aethercast/badges/score.svg)](https://glama.ai/mcp/servers/GzyNYU/aethercast)
![Docker](https://img.shields.io/badge/Docker-GHCR%20multi--arch-2496ED.svg)

[**▶ Open Live PWA Web App**](https://gzynyu.github.io/aethercast/demo/) · [12-City & METAR Benchmarks](docs/BENCHMARKS.md) · [Home Assistant & E-Ink](docs/HOME_ASSISTANT.md) · [Download Latest](https://github.com/GzyNYU/aethercast/releases/latest) · [Methodology](docs/METHODOLOGY.md) · [Launch Kit](docs/LAUNCH.md) · [Changelog](CHANGELOG.md)

</div>

---

<p align="center">
  <img src="docs/assets/social-preview.png" alt="AetherCast Social Preview & 12-City Benchmark" width="100%" />
</p>

## Live Showcase Gallery (v5.2)

| Cockpit + METAR Truth & Nowcast Assimilation | 850 hPa Upper-Air & WebGL Wind |
| :---: | :---: |
| <img src="docs/assets/cockpit-metar.png" alt="Cockpit with METAR Truth & 51-member ENS" width="100%" /> | <img src="docs/assets/webgl-upper-air.png" alt="850 hPa upper-air contours & WebGL wind" width="100%" /> |

| Interactive SEP-1865 MCP App Card | Pro Atmospheric Workbench (Sounding & Marine) |
| :---: | :---: |
| <img src="docs/assets/mcp-app-card.png" alt="Interactive MCP App Weather Card" width="100%" /> | <img src="docs/assets/pro-workbench.png" alt="Pro Atmospheric Workbench" width="100%" /> |

<p align="center">
  <img src="docs/assets/eink-card.png" alt="800x480 Monochrome E-Ink Weather Card" width="75%" /><br/>
  <sub>Live <code>GET /api/card/city-london.png?theme=eink</code> (true 1-bit Floyd-Steinberg PNG) &amp; <code>.svg</code> — ready for TRMNL, ESPHome, Kindle &amp; ESP32 e-paper displays</sub>
</p>

## Global 12-City Benchmark (v4.0 · 7-Day ERA5 Reanalysis · 12/12 Wins vs v1)

Updated automatically every Sunday via [`.github/workflows/benchmark.yml`](.github/workflows/benchmark.yml) — see full per-city results and **Live METAR Airport Ground-Truth** in [**`docs/BENCHMARKS.md`**](docs/BENCHMARKS.md).

| Rank | Model / Strategy | Mean MAE (°C) | Mean CRPS | Cities |
| :---: | :--- | :---: | :---: | :---: |
| 1 | **v2 Dynamic Huber + 24h Harmonic (v4.0 CQR)** | **0.518** | **0.527** | 12 |
| 2 | ECMWF IFS | 0.618 | 0.618 | 12 |
| 3 | v1 Static Median Baseline | 0.830 | 0.645 | 12 |
| 4 | **ECMWF AIFS (`AI`)** | 1.050 | 1.050 | 12 |
| 5 | DWD ICON | 1.353 | 1.353 | 12 |
| 6 | NOAA GFS | 1.560 | 1.560 | 12 |
| 7 | JMA GSM/MSM | 1.604 | 1.604 | 12 |
| 8 | CMC GEM | 1.882 | 1.882 | 12 |

- **-37.6% Mean MAE vs `v1` Static Median** (`0.518°C` vs `0.830°C`), beating **12/12 cities** (Denver **`+68.7%`**, Cairo **`+51.3%`**, New York **`+46.0%`**, Tokyo **`+43.4%`**, Singapore **`+43.0%`**).
- **-16.2% Mean MAE vs best single model** (`ECMWF IFS` `0.618°C`).
- **Lead-Time Tilt**: Day 1 favors high-resolution NWP (`ICON`/`IFS`/`MET`); Day 2–5 smoothly ramps toward `ECMWF AIFS (AI)` (Day 5: **`1.366°C`** vs IFS `1.625°C`).
- **Calibrated P10–P90 CQR Bands**: Every climate zone sits in **`76.4%–88.9%`** empirical coverage (avg `84.1%`).

<p align="center">
  <img src="docs/assets/metar-benchmark.svg" alt="Live Out-of-Sample Airport METAR Verification Leaderboard" width="95%" /><br/>
  <sub>Auto-generated every 6 hours from real airport METAR thermometers by <code>.github/workflows/verify-metar.yml</code></sub>
</p>

---

## What's New on `main` (Post-v5.2)

- **Hardcore Meteorology (`Track A`)** — Full Skew-T thermodynamics (moist adiabats, saturation mixing lines, CIN shading, LFC/EL markers, `CAPE/CIN/LI/K-Index/0–1 & 0–6 km shear/0–3 km SRH`) in shared Rust/WASM (`72 KB`), wind `P10–P90` uncertainty bands, 30-year ERA5 climate anomaly (`1996–2025`), and multi-variable METAR verification (`Temp/Td/Wind/Pressure`).
- **PWS Microclimate, Feeds & Daily Utility (`Track B`)** — `0 km` Personal Weather Station assimilation (`POST /api/pws/observe` native/Ecowitt/WU + `AETHERCAST_MQTT_PWS_TOPIC`), RFC 5545 `.ics` calendar (`GET /api/calendar/{city_id}.ics`) & Atom 1.0 alert feeds (`GET /api/alerts/{city_id}.xml`), **Best Outdoor Window Optimizer** UI with one-click `.ics` export, and a keyboard-navigable **`⌘K` Command Palette**.
- **Production Architecture & MCP Scale (`Track C`)** — `/healthz` & `/readyz` probes, per-IP rate limiting (`AETHERCAST_RATE_LIMIT_RPM`), pure-Rust `HMAC-SHA256` webhook signatures with retry backoff, 7th MCP tool **`compare_cities_weather`** + interactive comparison card + HTTP `Origin`/`Bearer` hardening, and Rust↔TS schema contract tests.

## What's New in v5.2

- **Multi-Variable 0–6h METAR Assimilation** — Extends real-time airport observation nudging to **dew point** (lapse-adjusted + Magnus RH recalculation, `Td <= T`), **wind speed**, and **altimeter pressure** with exponential decay and compact `Td` / `Wind` / `P` badges in `MetarTruthCard`.
- **Automated 6-Hour METAR Verification & Live SVG Leaderboard** — `verify-metar.yml` runs every 6 hours, generating [`docs/assets/metar-benchmark.svg`](docs/assets/metar-benchmark.svg) directly from real airport thermometers (embedded above).
- **OpenAPI 3.1 & Zero-CDN Interactive API Docs** — Self-contained `GET /api/docs` explorer with live GET "Try It" backed by `GET /api/openapi.json` (`3.1.0`).
- **Config Backup / Restore (`REST` + Settings UI)** — `GET /api/config/export` & bearer-guarded `POST /api/config/import` paired with a **Config Backup & Developer API** card in Settings.
- **Bilingual Desktop Tray Menu & Global Shortcuts Modal** — Live `zh`/`en` menu bar tray sync plus `?`, `1–7`, `R`, `Esc` keyboard shortcuts modal.
- **MCP Tool Annotations & Engineering Polish** — Added read-only/idempotent/open-world `annotations` to all 6 MCP tools (plus OCI labels in `Dockerfile.mcp`), split 4 monolithic files into clean modules, added `weather-server` HTTP integration tests, frontend Vitest suites, and an advisory CI security audit job.

## Highlights from v5.1

- **15-Minute Hyperlocal Precipitation Nowcast (`minutely_15`)** — Compact 4-hour rain/snow countdown bar in the Cockpit (`PrecipNowcastBar.tsx`) plus live macOS menu bar countdown badges (`☔30m` / `❄️15m`).
- **Skew-T log-P Sounding, 0–6 km Hodograph & NOAA Aurora Watch** — True meteorological Skew-T diagram (45° isotherms, dry adiabats, parcel ascent, CAPE shading, NH wind barbs), concentric wind-shear Hodograph, and zero-key NOAA SWPC `Kp` / solar wind / aurora visibility probability.
- **Official NWS Alert Polygons on Radar Map** — Severity-colored GeoJSON alert zones overlaid on MapLibre (`Alert Zones` toggle + count badge).
- **True 1-Bit E-Ink PNG Rasterizer & Hardware Blueprints** — Pure-Rust `resvg` Floyd-Steinberg dithered `800×480` PNG (`GET /api/card/{city_id}.png?theme=eink`) with ready-to-flash [`esphome-aethercast-eink.yaml`](integrations/eink/esphome-aethercast-eink.yaml) & [`trmnl-plugin.json`](integrations/eink/trmnl-plugin.json).
- **Best Outdoor Weather Window Optimizer (`CLI` / `REST` / `MCP App`)** — Ranks top-3 consensus-weighted windows over 1–7 days across 8 activities (`aethercast window`, `GET /api/window/{city_id}`, 6th MCP tool `find_best_weather_window` with interactive switcher UI card).
- **Desktop Launch at Login** — Added native `tauri-plugin-autostart` toggle directly in the resident menu bar tray.

## Highlights from v5.0

- **Self-Hosted & Home Assistant Ecosystem** — Zero-config **MQTT Auto-Discovery** (`AETHERCAST_MQTT_URL`), HACS custom component blueprint ([`integrations/homeassistant/`](integrations/homeassistant/)), normalized `GET /api/ha/weather/{city_id}`, **Prometheus `/metrics`** + ready-to-import [`docs/grafana-dashboard.json`](docs/grafana-dashboard.json), and pure-Rust **Dark & 800×480 E-Ink SVG cards** (`GET /api/card/{city_id}.svg?theme=dark|eink`). See [`docs/HOME_ASSISTANT.md`](docs/HOME_ASSISTANT.md).
- **Pro Atmospheric Workbench (`Pro Lab`)** — Vertical sounding profile (`1000–300 hPa`), LCL convective cloud base, `0°C` freezing level + summit temperature lapse projections, CAPE, METAR/model `VFR / MVFR / IFR / LIFR` flight categories, 3-layer stargazing score + lunar illumination, and **Open-Meteo Marine** wave/swell/SST forecasts (`aethercast pro`, MCP `get_pro_atmosphere`, `/api/pro/city/{id}`, and `52 KB` WASM helpers).
- **Mobile Store & Lock-Screen Widget Readiness** — Added Android F-Droid / IzzyOnDroid Fastlane metadata + Obtainium JSON ([`packaging/android/obtainium.json`](packaging/android/obtainium.json)), upgraded iOS [`AetherCastWidget.swift`](apps/desktop/src-tauri/gen/apple/WidgetBlueprint/AetherCastWidget.swift) with Lock Screen `.accessoryCircular` gauge & `metarDeltaC`, and expanded [`docs/IOS_WIDGET_GUIDE.md`](docs/IOS_WIDGET_GUIDE.md) with TestFlight/App Store checklists.
- **Official MCP Registry + Live Showcase Gallery** — Automated GitHub OIDC publishing to `registry.modelcontextprotocol.io` (`io.github.GzyNYU/aethercast`), verified unscoped `aethercast-mcp` npm package, and crisp Retina showcase screenshots embedded above.

## Highlights from v4.2

- **0–6h METAR Nowcast Bias Assimilation** — Shared pure-math residual nudging (`weather-math` + 42 KB `weather-wasm`) with Haversine distance & staleness gating (`<= 45 km`, `<= 95 min`), lapse-rate elevation alignment, `±6°C` outlier clamp, exponential decay (`τ = 3.5h`, zero by `h = 8`), and strict quantile ordering. Transparently surfaced in `MetarTruthCard` with pre-assimilation comparison.
- **Independent Out-of-Sample Airport METAR Verification** — New `aethercast verify-capture` / `verify-score` commands and twice-daily [`.github/workflows/verify-metar.yml`](.github/workflows/verify-metar.yml) scoring `+6h / +12h / +24h / +48h` forecasts against **real airport thermometers** (zero ERA5 dependency) directly inside [`docs/BENCHMARKS.md`](docs/BENCHMARKS.md).
- **Auto-Enabled High-Res Regional NWP (Zero-Key)** — Automatically folds **NOAA HRRR (3 km, CONUS)**, **Météo-France AROME HD (2 km, Western/Central Europe)**, and **UK Met Office (UK/North Sea)** into the Open-Meteo batch request with Day-1 boosted lead-time weights and GFS/HRRR collinearity discounting.
- **Hardened `aethercast-mcp` (`npx`) Launcher** — Added Intel Mac (`darwin/x64`) support and mandatory SHA-256 verification against GitHub Release `SHA256SUMS.txt` before extracting binaries.

## Highlights from v4.1

- **Interactive MCP App (SEP-1865)** — `aethercast-mcp` now serves `ui://aethercast/weather-card.html` (`text/html;profile=mcp-app`) rendering inline SVG spaghetti curves, route corridor risk cards, and backtest leaderboards inside MCP clients.
- **Upper-Air `850 hPa` / `500 hPa` & WebGL GPU Wind Shader** — Switch atmospheric levels on the radar map with geopotential height contours and velocity-colored WebGL wind streamlines.
- **PAV Isotonic Precipitation Calibration & Wind MAE** — Added monotone probability calibration in `weather-math` / `weather-wasm` (41 KB `.wasm`), 5-bin reliability pills, and wind speed MAE verification.
- **Signed Android APK + Native Multi-Arch Docker CI** — CI now signs & verifies `AetherCast_v4.1.0_android_arm64.apk` and builds `amd64`/`arm64` GHCR images natively in parallel.
- **Live `Sat IR` PWA Fix, Persisted CQR Padding & Mobile E2E** — Fixed RainViewer infrared clouds in `docs/demo/`, persisted `cqr_pad_c` in SQLite, extracted modular UI components, and added `390×844` mobile overflow E2E checks.

## Highlights from v4.0

1. **Shared Rust → WebAssembly Math Engine (`weather-math` + `weather-wasm`)** — Zero-I/O pure Rust crate shared identically across Desktop, CLI, MCP, Mobile, and the **33 KB** browser `.wasm` bundle running inside the live PWA.
2. **Lead-Time Aware Fusion & Hybrid CQR Calibration** — Dynamically tilts weights from physical NWP (Day 1) to `ECMWF AIFS` (Day 2–5), pairs sharper causal Hedge (`η=2.6`) with multiplicative + additive CQR interval calibration.
3. **Global Severe Alerts + METAR Model Leaderboard** — Zero-key **NOAA/NWS (US)**, **MeteoAlarm Atom (24 EU countries)**, and **JMA (Japan)** advisories, plus expandable live **Per-Model vs. Airport METAR** ranking in the Cockpit.
4. **RainViewer Infrared Satellite Clouds** — Toggle `Sat IR` cloud layers alongside Live Radar, 2D wind streamlines, pressure isobars (`H`/`L`), and thermal overlays.
5. **Active Weather Sentinel (Webhook / Discord / Telegram / `ntfy.sh`)** — Built into `aethercast watch`, `weather-server` background patrol (`POST /api/alerts/test-webhook`), and Settings UI.
6. **MCP Server v2 (`stdio` + Streamable HTTP) & `npx` Wrapper** — Adds `resources` (`weather://benchmarks/latest`, `weather://methodology`), `prompts` (`daily_weather_briefing`, `commute_hazard_check`, `model_accuracy_audit`), `--http` mode, `aethercast-mcp`, `server.json`, and `smithery.yaml`.
7. **Multi-Arch Docker (GHCR), Subpath-Safe Offline PWA, Android CI & iOS WidgetKit Blueprint** — `ghcr.io/gzynyu/aethercast:latest` (`amd64` + `arm64`), offline Service Worker for `/demo/`, automated Android APK CI job, and SwiftUI [`AetherCastWidget.swift`](apps/desktop/src-tauri/gen/apple/WidgetBlueprint/AetherCastWidget.swift).

---

## Installation & Quick Start

### macOS (Homebrew — Desktop Cask & CLI/MCP Formula)
```bash
# Desktop App
brew install --cask gzynyu/tap/aethercast

# CLI + MCP Server
brew install gzynyu/tap/aethercast
```

### Windows x86_64, Linux x86_64 & Android
Download `.exe` / `.msi` / `.AppImage` / `.deb` / signed `.apk` from [GitHub Releases](https://github.com/GzyNYU/aethercast/releases/latest).
Winget manifests live in [`packaging/winget/`](packaging/winget/) (`winget install GzyNYU.AetherCast` once PR merges).

**Android (Obtainium auto-updates):** Add `https://github.com/GzyNYU/aethercast` as a source app in [Obtainium](https://github.com/ImranR98/Obtainium) — it automatically tracks the signed `AetherCast_v*_android_arm64.apk` release asset.

### Rust (`crates.io` ready)
`weather-math` and `weather-cli` carry full MIT/repository metadata for publishing and local builds (`cargo install --path crates/weather-cli`).

### Docker Self-Hosted (Multi-Arch `amd64` / `arm64`)
```bash
docker run -d -p 8787:8787 \
  -e AETHERCAST_NTFY_TOPIC=my-weather-alerts \
  -v aethercast_data:/data \
  ghcr.io/gzynyu/aethercast:latest
```
Includes a zero-CDN interactive API explorer at `/api/docs`, OpenAPI `3.1.0` schema at `/api/openapi.json`, and JSON backup/restore via `GET /api/config/export` & `POST /api/config/import`.

### CLI & Active Weather Sentinel
```bash
aethercast forecast "London" --days 5
aethercast backtest "Tokyo" --days 7
aethercast route "New York" "Boston" --mode driving --depart-in-hours 3
aethercast watch "London" --ntfy my-alerts --rain-prob 60 --divergence 4.0 --once
aethercast benchmark --days 7 --out docs/BENCHMARKS.md
```

### MCP Server v2 (`stdio` or Streamable HTTP)
```json
{
  "mcpServers": {
    "aethercast": {
      "command": "npx",
      "args": ["-y", "aethercast-mcp"]
    }
  }
}
```
Or run HTTP mode: `aethercast-mcp --http 127.0.0.1:8788`.

Also published on the Official MCP Registry as `io.github.GzyNYU/aethercast`.

### Glama MCP Directory & Online Inspector

Browse AetherCast on the [Glama MCP Server directory](https://glama.ai/mcp/servers/GzyNYU/aethercast) to review all 5 weather tools, inspect its live quality score, and test it interactively in your browser using [Glama MCP Inspector](https://glama.ai/mcp/inspector) before installing.

<a href="https://glama.ai/mcp/servers/GzyNYU/aethercast">
  <img src="https://glama.ai/mcp/servers/GzyNYU/aethercast/badges/score.svg" alt="GzyNYU/aethercast MCP server score" />
</a>

---

## Build & Verify from Source

```bash
bash scripts/build-wasm.sh
npm --prefix apps/web test && npm --prefix apps/web run build
cargo check -p weather-wasm --target wasm32-unknown-unknown
cargo clippy --workspace --all-targets -- -D warnings
AETHERCAST_DISABLE_KEYRING=1 cargo test --workspace
cargo build -p weather-server && node tests/e2e/smoke.mjs
```

## License

MIT — see [LICENSE](LICENSE). Data sources & attribution: [docs/support.html](docs/support.html).
