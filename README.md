# AetherCast · Multi-Source Weather Intelligence (v2.3)

**Open-source, privacy-first, white-box multi-model weather fusion, AI vs. physics backtesting & trip planning platform** — built with **Rust + Tauri v2 + React 19**.

**开源、本地优先、白盒可审计的多源气象融合、AI 气象大模型同台回测与确定性出行决策平台**（原 Java Swing 三源天气项目的全面重构版）。

---

## Why AetherCast? / 为什么做 AetherCast？

- **White-box ensemble fusion (白盒可审计融合)** — Unlike black-box blended forecasts, AetherCast combines **7 zero-key global sources** (**6 physical NWP models + 1 AI model: ECMWF AIFS**) into a single robust forecast with **P10–P90 conformal confidence bands**, consensus scores, and per-hour source audit drawers.
- **AI vs. Physics Backtesting (AI 大模型 vs 传统物理模式同台 PK)** — One-click causal walk-forward verification against **ERA5 reanalysis truth**, computing **MAE / RMSE / CRPS / Brier / 24h diurnal bias heatmaps**, featuring **ECMWF AIFS (AI)** head-to-head against **ECMWF IFS, NOAA GFS, DWD ICON, JMA GSM/MSM, and CMC GEM**.
- **Simple / Pro Dual Experience (简洁 / 专业双视角)** — Default **Simple** mode gives everyday travelers plain-language reliability badges and attire/trip tips; one-click **Pro** mode unlocks `N_eff`, raw v1 median baselines, 24h Fourier diurnal calibration, collinearity discounting, and METAR ground-station deltas.
- **Deterministic Trip & Activity Planner (零幻觉出行决策台)** — Search any global place ad-hoc (no need to save it first), evaluate the next 7 days across 6 activity profiles, inspect morning/afternoon/evening breakdowns, packing checklists, and share/copy a crisp trip brief.
- **Local-first & Zero-key (纯端侧离线 · 免 Key 开箱即用)** — SQLite WAL caching, OS Keychain secret vault on desktop, strict privacy (`PrivacyInfo.xcprivacy`), zero tracking, zero accounts.

---

## Architecture / 四阶段稳健融合架构

```mermaid
flowchart LR
    A["7 Zero-Key Sources<br/>ECMWF IFS · ECMWF AIFS (AI)<br/>GFS · ICON · JMA · GEM · MET Norway"] --> B["Open-Meteo 6-in-1 Coalescing<br/>+ MET 304 Conditional Cache"]
    B --> C["Stage 1: Lapse-Rate & PCHIP<br/>Physical Bounds + MAD Outliers"]
    C --> D["Stage 2: 24h Fourier Debiasing<br/>Collinearity Discount + Huber M-Est"]
    D --> E["Stage 3: Vector Wind (u,v)<br/>Hazard Preservation + P10–P90"]
    E --> F["Stage 4: ERA5 Causal Backtest<br/>Hedge Weights + Conformal α"]
    F --> G["macOS · iOS · Android · Web/PWA<br/>SQLite Offline Cache"]
```

---

## Quick Start / 快速开始

### 1. macOS Native Desktop (Apple Silicon)
```bash
npm run dev:desktop
# Build .app and .dmg installer
npm run build:desktop
```

### 2. iOS Simulator / Device (requires Xcode)
```bash
npm run dev:ios
# Release archive / build
npm run build:ios
```

### 3. Web Full-Stack (Axum + SSE + React 19)
```bash
npm run build:web
npm run dev:server
# Open http://127.0.0.1:8787
```

### 4. Docker One-Click Deploy
```bash
docker compose up -d --build
```

### 5. Run Verification Suite
```bash
cargo clippy --workspace --all-targets -- -D warnings
AETHERCAST_DISABLE_KEYRING=1 cargo test --workspace
npm --prefix apps/web run build
```

---

## Data Source Attribution / 数据源版权致谢

AetherCast is free and open-source (**MIT License**). Live meteorological data is provided by:
- **Open-Meteo** (CC-BY 4.0, non-commercial free tier): **ECMWF IFS**, **ECMWF AIFS (AI)**, **NOAA GFS**, **DWD ICON**, **JMA GSM/MSM**, **CMC GEM**, ERA5 archive, Air Quality, Pollen, Geocoding & Elevation.
- **MET Norway** Locationforecast 2.0 (CC-BY 4.0) with `If-Modified-Since`/304 conditional caching.
- **RainViewer** public precipitation radar tiles (up to z=7 with linear overzoom).
- **Esri ArcGIS** Dark/Light/Satellite & **OpenStreetMap** basemap tiles.
- **NOAA / NWS** official weather alerts & Aviation Weather **METAR** observations.
- Optional user-key plugins: OpenWeatherMap, WeatherAPI.com, QWeather.

## License

Licensed under the [MIT License](LICENSE).
