<div align="center">

<img src="docs/assets/icon.png" alt="AetherCast Logo" width="96" />

# AetherCast · v2.3

**Open-source, local-first multi-source weather fusion, AI vs. physics backtesting & deterministic trip planning.**

![CI](https://github.com/GzyNYU/aethercast/actions/workflows/ci.yml/badge.svg)
![Release](https://img.shields.io/github/v/release/GzyNYU/aethercast?color=10b981)
![License: MIT](https://img.shields.io/badge/License-MIT-38bdf8.svg)
![Stack](https://img.shields.io/badge/Rust%20%2B%20Tauri%20v2-React%2019-8b5cf6.svg)
![Zero-Key](https://img.shields.io/badge/Sources-7%20Zero--Key%20(incl.%20AI)-ec4899.svg)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20x64%20%7C%20iOS%20%7C%20Web-0ea5e9.svg)

[Download (macOS & Windows)](https://github.com/GzyNYU/aethercast/releases/latest) · [Website](https://gzynyu.github.io/aethercast/) · [Privacy Policy](https://gzynyu.github.io/aethercast/privacy.html) · [Support & Attributions](https://gzynyu.github.io/aethercast/support.html)

</div>

---

<p align="center">
  <img src="docs/assets/desktop-cockpit.png" alt="AetherCast Desktop Pro Mode — Multi-Source Spaghetti & Confidence Ribbon" width="100%" />
</p>

<p align="center">
  <img src="docs/assets/ios-cockpit.png" alt="AetherCast Mobile Simple Mode" width="280" />
</p>

## Why AetherCast?

- **White-box 7-source fusion** — Combines **6 physical NWP models + 1 AI model (`ECMWF AIFS`)** via Open-Meteo **6-in-1 request coalescing** and MET Norway 304 caching, producing **P10–P90 conformal confidence bands**, consensus scores, and per-hour source audit drawers.
- **AI vs. physics backtesting** — One-click causal walk-forward verification against **ERA5 reanalysis truth** (`MAE / RMSE / CRPS / Brier / 24h diurnal bias heatmap`), automatically updating local weights and 24h Fourier debiasing priors in SQLite.
- **Simple / Pro dual experience** — Default **Simple** mode surfaces plain-language reliability badges and attire/trip tips; one click into **Pro** reveals `N_eff`, raw v1 median baselines, 7 individual spaghetti curves, and METAR airport ground-station deltas.
- **Deterministic trip & activity planner** — Search any global place ad-hoc (no need to save it first), evaluate the next 7 days across 6 activity profiles, and share/copy a crisp trip brief.
- **Cross-platform & local-first** — Single Rust + React 19 codebase targeting **macOS (Apple Silicon)**, **Windows (x86_64)**, **iOS**, **Web/PWA (Axum + SSE)**, and future **Android**. Strict privacy (`PrivacyInfo.xcprivacy`), zero accounts, zero tracking.

---

## Live Benchmark (Beijing · 5-Day ERA5 Reanalysis Truth)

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

## Architecture

```mermaid
flowchart LR
    A["7 Zero-Key Sources<br/>ECMWF IFS · ECMWF AIFS (AI)<br/>GFS · ICON · JMA · GEM · MET Norway"] --> B["Open-Meteo 6-in-1 Coalescing<br/>+ MET 304 Conditional Cache"]
    B --> C["Stage 1: Lapse-Rate & PCHIP<br/>Physical Bounds + MAD Outliers"]
    C --> D["Stage 2: 24h Fourier Debiasing<br/>Collinearity Discount + Huber M-Est"]
    D --> E["Stage 3: Vector Wind (u,v)<br/>Hazard Preservation + P10–P90"]
    E --> F["Stage 4: ERA5 Causal Backtest<br/>Hedge Weights + Conformal α"]
    F --> G["macOS · Windows x64 · iOS · Android · Web<br/>SQLite Offline Cache"]
```

---

## Quick Start

### Windows x86_64 (Desktop)
Download either `AetherCast_<ver>_x64-setup.exe` (NSIS, recommended) or `AetherCast_<ver>_x64_en-US.msi` from [GitHub Releases](https://github.com/GzyNYU/aethercast/releases/latest).
- Uses the built-in **Microsoft Edge WebView2** runtime on Windows 10/11 (automatically bootstrapped if missing).
- Press **`Ctrl+Shift+W`** globally to summon/hide AetherCast, or **`Ctrl+K`** to search cities.

> **Unsigned app note:** If Windows SmartScreen warns on first launch, click **More info → Run anyway**.

### macOS Apple Silicon (Desktop)
Download the latest prebuilt `.dmg` from [GitHub Releases](https://github.com/GzyNYU/aethercast/releases/latest), or build from source:
```bash
npm run dev:desktop
# Build .app and .dmg installer
npm run build:desktop
```

> **Unsigned app note:** If macOS Gatekeeper warns on first launch, right-click the app and choose **Open**, or run:
> ```bash
> xattr -dr com.apple.quarantine /Applications/AetherCast.app
> ```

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
Push a version tag to build **Windows x64** (`*-setup.exe` + `*.msi`) and **macOS Apple Silicon** (`*.dmg`) installers plus `SHA256SUMS.txt` via [`.github/workflows/release.yml`](.github/workflows/release.yml):
```bash
git tag v2.3.1 && git push origin v2.3.1
```

### Verification Suite
```bash
cargo clippy --workspace --all-targets -- -D warnings
AETHERCAST_DISABLE_KEYRING=1 cargo test --workspace
npm --prefix apps/web run build
```

---

## Data Source Attribution

- **Open-Meteo** (CC-BY 4.0, free non-commercial tier): **ECMWF IFS**, **ECMWF AIFS (AI)**, **NOAA GFS**, **DWD ICON**, **JMA GSM/MSM**, **CMC GEM**, ERA5 Archive, Air Quality, Pollen, Geocoding & Elevation.
- **MET Norway** Locationforecast 2.0 (CC-BY 4.0) with `If-Modified-Since`/304 caching.
- **RainViewer** public precipitation radar tiles (z=0–7 overzoomed).
- **Esri ArcGIS** & **OpenStreetMap** zero-key global basemaps.
- **NOAA / NWS** official alerts & Aviation Weather **METAR** observations.
- Optional user-key plugins: OpenWeatherMap, WeatherAPI.com, QWeather.

## License

Licensed under the [MIT License](LICENSE).
