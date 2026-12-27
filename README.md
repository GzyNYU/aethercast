<div align="center">

<img src="docs/assets/icon.png" alt="AetherCast Logo" width="96" />

# AetherCast · v2.4

**Open-source, local-first multi-source weather fusion, 51-member ensemble spread, AI vs. physics backtesting & deterministic trip planning.**

![CI](https://github.com/GzyNYU/aethercast/actions/workflows/ci.yml/badge.svg)
![Release](https://img.shields.io/github/v/release/GzyNYU/aethercast?color=10b981)
![License: MIT](https://img.shields.io/badge/License-MIT-38bdf8.svg)
![Stack](https://img.shields.io/badge/Rust%20%2B%20Tauri%20v2-React%2019-8b5cf6.svg)
![Sources](https://img.shields.io/badge/Sources-7%20Zero--Key%20%2B%2051--Member%20ENS-ec4899.svg)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20x64%20%7C%20Linux%20%7C%20iOS%20%7C%20Web-0ea5e9.svg)

[**▶ Try Live Demo**](https://gzynyu.github.io/aethercast/demo/) · [Download Latest](https://github.com/GzyNYU/aethercast/releases/latest) · [Methodology Whitepaper](docs/METHODOLOGY.md) · [Website](https://gzynyu.github.io/aethercast/) · [Changelog](CHANGELOG.md)

</div>

---

<p align="center">
  <img src="docs/assets/aethercast-demo.gif" alt="AetherCast v2.4 Interactive Walkthrough" width="100%" />
</p>

<p align="center">
  <img src="docs/assets/desktop-cockpit.png" alt="AetherCast Desktop Pro Mode — 7 Sources + 51-Member ECMWF ENS Envelope" width="100%" />
</p>

<p align="center">
  <img src="docs/assets/ios-cockpit.png" alt="AetherCast Mobile Simple Mode" width="280" />
</p>

## Why AetherCast?

- **White-box 7-source fusion + 51-member ensemble** — Combines **6 physical NWP models + 1 AI model (`ECMWF AIFS`)** via Open-Meteo **6-in-1 request coalescing** and MET Norway 304 caching, overlaid with the **51-member `ECMWF IFS ENS` chaotic spread** so you can tell *model disagreement* from *intrinsic atmospheric uncertainty*.
- **AI vs. physics backtesting & lead-time decay** — One-click causal walk-forward verification against **ERA5 reanalysis truth** (`MAE / RMSE / CRPS / Brier / 24h diurnal bias heatmap`) **plus Day 1 → Day 5 Lead-Time Skill Decay curves** (via Open-Meteo Previous Runs API). Export full reports as **CSV, JSON, or Markdown**.
- **Outdoor heat-stress & radar forecast timeline** — Computes **WBGT** (Wet-Bulb Globe Temperature) alongside dew point, wet-bulb, and VPD. Radar map toggles smoothly between **Live Radar (Past 2h)** and **Forecast (+48h)** with dynamic wind particles and a floating `T+h` HUD.
- **Simple / Pro dual experience** — Default **Simple** mode surfaces plain-language reliability badges and attire/trip tips; one click into **Pro** reveals `N_eff`, raw v1 median baselines, 7 individual spaghetti curves, `ECMWF ENS (51)`, and METAR airport ground-station deltas.
- **Commercial-grade desktop shell** — Native **Ed25519-signed in-app auto-updater**, live tray forecast summary, one-click **Mini Widget (420×720 always-on-top)** mode, and global summon shortcut (`⌘⇧W` / `Ctrl+Shift+W`).
- **Cross-platform & local-first** — Single Rust + React 19 codebase targeting **macOS (Apple Silicon & Intel)**, **Windows (x86_64)**, **Linux (x86_64)**, **iOS**, and **Web/PWA**. Zero accounts, zero tracking ([Privacy Policy](https://gzynyu.github.io/aethercast/privacy.html)).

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

See the complete mathematical specification in [**`docs/METHODOLOGY.md`**](docs/METHODOLOGY.md).

---

## Architecture

```mermaid
flowchart LR
    A["7 Zero-Key Sources + 51-Member ENS<br/>ECMWF IFS · AIFS (AI) · GFS · ICON · JMA · GEM · MET"] --> B["Open-Meteo 6-in-1 Coalescing<br/>+ Ensemble API + MET 304 Cache"]
    B --> C["Stage 1: Lapse-Rate & PCHIP<br/>Physical Bounds + MAD Outliers"]
    C --> D["Stage 2: 24h Fourier Debiasing<br/>Collinearity Discount + Huber M-Est"]
    D --> E["Stage 3: Vector Wind (u,v)<br/>WBGT · Hazard Preservation · P10–P90"]
    E --> F["Stage 4: ERA5 Causal Backtest<br/>Day 1–5 Lead-Time + Conformal α"]
    F --> G["macOS · Windows · Linux · iOS · Web<br/>SQLite Offline Cache + Auto-Updater"]
```

---

## Installation & Quick Start

### macOS (Homebrew — Apple Silicon & Intel)
```bash
brew install --cask gzynyu/tap/aethercast
```
Or download `.dmg` installers from [GitHub Releases](https://github.com/GzyNYU/aethercast/releases/latest) (`aarch64` for M-series, `x64` for Intel).

> **Unsigned app note:** If macOS Gatekeeper warns on first launch, right-click the app and choose **Open**, or run:
> ```bash
> xattr -dr com.apple.quarantine /Applications/AetherCast.app
> ```

### Windows x86_64
Download `AetherCast_<ver>_x64-setup.exe` (NSIS, recommended) or `AetherCast_<ver>_x64_en-US.msi` from [GitHub Releases](https://github.com/GzyNYU/aethercast/releases/latest).
- Uses the built-in **Microsoft Edge WebView2** runtime on Windows 10/11 (automatically bootstrapped if missing).
- Press **`Ctrl+Shift+W`** globally to summon/hide AetherCast, or **`Ctrl+K`** to search cities.
- Winget manifests are maintained under [`packaging/winget/`](packaging/winget/).

> **Unsigned app note:** If Windows SmartScreen warns on first launch, click **More info → Run anyway**.

### Linux x86_64
Download `AetherCast_<ver>_amd64.AppImage` or `AetherCast_<ver>_amd64.deb` from [GitHub Releases](https://github.com/GzyNYU/aethercast/releases/latest).

### In-App Auto-Updater
All desktop builds include an Ed25519-signed updater (`tauri-plugin-updater`). Open **About & Data Sources → Check for Updates** to pull signed upgrades straight from GitHub Releases (`latest.json`).

### Build from Source
```bash
npm run dev:desktop    # Desktop (Tauri v2)
npm run dev:ios        # iOS Simulator / Device (requires Xcode)
npm run build:web && npm run dev:server  # Web Full-Stack (http://127.0.0.1:8787)
```

### Verification Suite
```bash
npm --prefix apps/web run build
cargo clippy --workspace --all-targets -- -D warnings
AETHERCAST_DISABLE_KEYRING=1 cargo test --workspace
node tests/e2e/smoke.mjs
```

---

## Data Source Attribution

- **Open-Meteo** (CC-BY 4.0, free non-commercial tier): **ECMWF IFS**, **ECMWF AIFS (AI)**, **ECMWF IFS Ensemble (51 members)**, **NOAA GFS**, **DWD ICON**, **JMA GSM/MSM**, **CMC GEM**, Previous Runs API, ERA5 Archive, Air Quality, Pollen, Geocoding & Elevation.
- **MET Norway** Locationforecast 2.0 (CC-BY 4.0) with `If-Modified-Since`/304 caching.
- **RainViewer** public precipitation radar tiles (z=0–7 overzoomed).
- **Esri ArcGIS** & **OpenStreetMap** zero-key global basemaps.
- **NOAA / NWS** official alerts & Aviation Weather **METAR** observations.
- Optional user-key plugins: OpenWeatherMap, WeatherAPI.com, QWeather.

## Contributing & License

Contributions welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Licensed under the [MIT License](LICENSE).
