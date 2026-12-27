<div align="center">

<img src="docs/assets/icon.png" alt="AetherCast Logo" width="96" />

# AetherCast · v2.3

**Open-source, local-first multi-source weather fusion, AI vs. physics backtesting & deterministic trip planning.**  
**开源、本地优先、白盒可审计的多源气象融合、AI 气象大模型同台回测与出行决策平台。**

![CI](https://github.com/GzyNYU/aethercast/actions/workflows/ci.yml/badge.svg)
![Release](https://img.shields.io/github/v/release/GzyNYU/aethercast?color=10b981)
![License: MIT](https://img.shields.io/badge/License-MIT-38bdf8.svg)
![Stack](https://img.shields.io/badge/Rust%20%2B%20Tauri%20v2-React%2019-8b5cf6.svg)
![Zero-Key](https://img.shields.io/badge/Sources-7%20Zero--Key%20(incl.%20AI)-ec4899.svg)

[下载 macOS (.dmg) / Download](https://github.com/GzyNYU/aethercast/releases/latest) · [官网 / Pages](https://gzynyu.github.io/aethercast/) · [隐私政策 / Privacy](https://gzynyu.github.io/aethercast/privacy.html) · [支持与致谢 / Support](https://gzynyu.github.io/aethercast/support.html)

</div>

---

<p align="center">
  <img src="docs/assets/ios-cockpit.png" alt="AetherCast iOS Simple Mode" width="290" />
</p>

## Why AetherCast? / 核心亮点

- **White-box 7-source fusion (7 源白盒可审计融合)** — Combines **6 physical NWP models + 1 AI model (`ECMWF AIFS`)** via Open-Meteo **6-in-1 request coalescing** and MET Norway 304 caching, producing **P10–P90 conformal confidence bands**, consensus scores, and per-hour source audit drawers.
- **AI vs. Physics Backtesting (AI 大模型 vs 物理模式同台 PK)** — One-click causal walk-forward verification against **ERA5 reanalysis truth** (`MAE / RMSE / CRPS / Brier / 24h diurnal bias heatmap`), automatically updating local weights and 24h Fourier debiasing priors in SQLite.
- **Simple / Pro Dual Experience (简洁 / 专业双视角)** — Default **Simple** mode surfaces plain-language reliability badges and attire/trip tips; one click to **Pro** reveals `N_eff`, raw v1 median baselines, 7 individual spaghetti curves, and METAR airport ground-station deltas.
- **Deterministic Trip & Activity Planner (零幻觉出行决策台)** — Search any global place ad-hoc (no need to save it first), evaluate the next 7 days across 6 activity profiles, and share/copy a crisp trip brief.
- **Cross-Platform & Local-First (纯端侧 · 零追踪)** — Single Rust + React 19 codebase targeting **macOS (Apple Silicon)**, **iOS**, **Web/PWA (Axum + SSE)**, and future **Android**. Strict privacy (`PrivacyInfo.xcprivacy`), zero accounts, zero tracking.

---

## Live Benchmark / 实测回测成绩（北京 · 5 天 ERA5 真值）

| Rank | Model / Strategy | MAE (°C) | CRPS | Learned Weight |
| :---: | :--- | :---: | :---: | :---: |
| 1 | **v2 Dynamic Huber + 24h Harmonic Fusion** | **0.614** | **0.535** | Fusion (**-31.6% vs v1**) |
| 2 | ECMWF IFS | 0.755 | 0.755 | 2.11 |
| 3 | v1 Static Median Baseline | 0.898 | 0.760 | Baseline |
| 4 | **ECMWF AIFS (`AI`)** | 1.219 | 1.219 | 1.33 |
| 5 | NOAA GFS | 1.406 | 1.406 | 1.11 |
| 6 | DWD ICON | 2.076 | 2.076 | 0.63 |
| 7 | JMA GSM/MSM | 2.423 | 2.423 | 0.50 |
| 8 | CMC GEM | 3.322 | 3.322 | 0.32 |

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

### macOS Apple Silicon (Desktop)
```bash
npm run dev:desktop
# Build .app and .dmg installer
npm run build:desktop
```

### iOS Simulator / Device (requires Xcode)
```bash
npm run dev:ios
# Release archive / build
npm run build:ios
```

### Web Full-Stack (Axum + SSE + React 19)
```bash
npm run build:web
npm run dev:server
# Open http://127.0.0.1:8787
```

### Automated Release (GitHub Actions)
Push a version tag to automatically build `AetherCast_<ver>_aarch64.dmg` + `SHA256SUMS.txt` and publish a GitHub Release via [`.github/workflows/release.yml`](.github/workflows/release.yml):
```bash
git tag v2.3.0 && git push origin v2.3.0
```

### Verification Suite
```bash
cargo clippy --workspace --all-targets -- -D warnings
AETHERCAST_DISABLE_KEYRING=1 cargo test --workspace
npm --prefix apps/web run build
```

---

## Data Source Attribution / 数据源版权致谢

- **Open-Meteo** (CC-BY 4.0, free non-commercial tier): **ECMWF IFS**, **ECMWF AIFS (AI)**, **NOAA GFS**, **DWD ICON**, **JMA GSM/MSM**, **CMC GEM**, ERA5 Archive, Air Quality, Pollen, Geocoding & Elevation.
- **MET Norway** Locationforecast 2.0 (CC-BY 4.0) with `If-Modified-Since`/304 caching.
- **RainViewer** public precipitation radar tiles (z=0–7 overzoomed).
- **Esri ArcGIS** & **OpenStreetMap** zero-key global basemaps.
- **NOAA / NWS** official alerts & Aviation Weather **METAR** observations.
- Optional user-key plugins: OpenWeatherMap, WeatherAPI.com, QWeather.

## License

Licensed under the [MIT License](LICENSE).
