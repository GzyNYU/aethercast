<div align="center">

<img src="docs/assets/icon.png" alt="AetherCast Logo" width="96" />

# AetherCast · v3.0

**Open-source multi-source weather fusion, 51-member ensemble spread, 2D spatial wind & isobars, AI vs. physics benchmarks, CLI & MCP server.**

![CI](https://github.com/GzyNYU/aethercast/actions/workflows/ci.yml/badge.svg)
![Release](https://img.shields.io/github/v/release/GzyNYU/aethercast?color=10b981)
![License: MIT](https://img.shields.io/badge/License-MIT-38bdf8.svg)
![Stack](https://img.shields.io/badge/Rust%20%2B%20Tauri%20v2-React%2019-8b5cf6.svg)
![MCP](https://img.shields.io/badge/AI%20Agents-MCP%20Server-f59e0b.svg)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Windows%20%7C%20Linux%20%7C%20iOS%20%7C%20Web%20%7C%20CLI-0ea5e9.svg)

[**▶ Open Live Web App**](https://gzynyu.github.io/aethercast/demo/) · [Global 12-City Benchmarks](docs/BENCHMARKS.md) · [Download Latest](https://github.com/GzyNYU/aethercast/releases/latest) · [Methodology Whitepaper](docs/METHODOLOGY.md) · [Changelog](CHANGELOG.md)

</div>

---

<p align="center">
  <img src="docs/assets/aethercast-demo.gif" alt="AetherCast v3.0 Interactive Walkthrough" width="100%" />
</p>

<p align="center">
  <img src="docs/assets/desktop-cockpit.png" alt="AetherCast Desktop Pro Mode — 7 Sources + 51-Member ECMWF ENS Envelope" width="100%" />
</p>

## Global 12-City Benchmark (7-Day ERA5 Reanalysis · Live Result)

Updated automatically every Sunday via [`.github/workflows/benchmark.yml`](.github/workflows/benchmark.yml) — see full per-city breakdown in [**`docs/BENCHMARKS.md`**](docs/BENCHMARKS.md).

| Rank | Model / Strategy | Mean MAE (°C) | Mean CRPS | Cities |
| :---: | :--- | :---: | :---: | :---: |
| 1 | **v2 Dynamic Huber + 24h Harmonic** | **0.576** | **0.533** | 12 |
| 2 | ECMWF IFS | 0.618 | 0.618 | 12 |
| 3 | v1 Static Median Baseline | 0.830 | 0.645 | 12 |
| 4 | **ECMWF AIFS (`AI`)** | 1.050 | 1.050 | 12 |
| 5 | DWD ICON | 1.353 | 1.353 | 12 |
| 6 | NOAA GFS | 1.560 | 1.560 | 12 |
| 7 | JMA GSM/MSM | 1.604 | 1.604 | 12 |
| 8 | CMC GEM | 1.882 | 1.882 | 12 |

**Day 1 → Day 5 Lead-Time Skill Decay (Global Mean MAE °C):**

| Model | Day 1 | Day 2 | Day 3 | Day 5 |
| :--- | :---: | :---: | :---: | :---: |
| **Multi-Model Fusion** | **0.559** | **0.669** | **0.785** | **0.999** |
| **ECMWF AIFS (`AI`)** | 1.027 | 1.075 | 1.187 | **1.366** |
| DWD ICON | 0.993 | 1.101 | 1.199 | 1.508 |
| ECMWF IFS | 1.085 | 1.186 | 1.315 | 1.625 |
| NOAA GFS | 1.160 | 1.303 | 1.432 | 1.715 |

---

## What's New in v3.0

- **Zero-Backend Live Global Web App** — [gzynyu.github.io/aethercast/demo/](https://gzynyu.github.io/aethercast/demo/) now runs a browser-native CORS multi-source engine (`liveWebEngine.ts`): search any city on Earth, fuse 6 models + 51-member `ECMWF ENS`, inspect 2D wind/isobars, and check route weather with zero server required.
- **`aethercast` CLI + `aethercast-mcp` Server** — Reuse the exact Rust `weather-core` engine from your terminal or connect it to **Claude Desktop, Cursor, or Antigravity** via standard Model Context Protocol (MCP).
- **2D Spatial Meteorological Fields** — `5×5` batched Open-Meteo viewport grid powering bilinear-interpolated **2D wind streamlines**, pressure **Isobars (`H`/`L`)**, and **Thermal** overlays.
- **OSRM Route Corridor Weather (`A → B`)** — Evaluate driving or cycling routes across 6 ETA-aligned waypoints with rain, crosswind, and black-ice risk scoring (`0–100`) and shareable route briefs.
- **White-Box Quality & Local Sync** — JSON Export/Import config backups, precipitation **Brier Skill Score (BSS)**, Moka L1 caching for `ECMWF ENS` & spatial grids, Rust **`proptest`** invariant fuzzing, **Vitest** unit tests, and Headless Chrome **E2E** CI.

---

## Installation & Quick Start

### macOS (Homebrew — Apple Silicon & Intel)
```bash
brew install --cask gzynyu/tap/aethercast
```
Or download `.dmg` installers from [GitHub Releases](https://github.com/GzyNYU/aethercast/releases/latest) (`aarch64` for M-series, `x64` for Intel).

### Windows x86_64
Download `AetherCast_<ver>_x64-setup.exe` (NSIS) or `AetherCast_<ver>_x64_en-US.msi` from [GitHub Releases](https://github.com/GzyNYU/aethercast/releases/latest).
- Press **`Ctrl+Shift+W`** globally to summon/hide AetherCast, or **`Ctrl+K`** to search cities.
- Winget manifests live in [`packaging/winget/`](packaging/winget/).

### Linux x86_64
Download `AetherCast_<ver>_amd64.AppImage` or `AetherCast_<ver>_amd64.deb` from [GitHub Releases](https://github.com/GzyNYU/aethercast/releases/latest).

### CLI (`aethercast`)
```bash
aethercast forecast "London" --days 5
aethercast backtest "Tokyo" --days 7
aethercast route "New York" "Boston" --mode driving --depart-in-hours 3
aethercast benchmark --days 7 --out docs/BENCHMARKS.md
```

### MCP Server (`aethercast-mcp` for Claude Desktop / Cursor / Antigravity)
Add to your MCP config (`claude_desktop_config.json`, etc.):
```json
{
  "mcpServers": {
    "aethercast": {
      "command": "/path/to/aethercast-mcp"
    }
  }
}
```
Exposes 4 tools: `get_weather_forecast`, `run_model_backtest`, `plan_trip_weather`, and `get_route_weather`.

### Build & Verify from Source
```bash
npm --prefix apps/web test && npm --prefix apps/web run build
cargo clippy --workspace --all-targets -- -D warnings
AETHERCAST_DISABLE_KEYRING=1 cargo test --workspace
cargo build -p weather-server && node tests/e2e/smoke.mjs
```

---

## Architecture

```mermaid
flowchart LR
    A["7 Zero-Key Sources + 51-Member ENS<br/>ECMWF IFS · AIFS (AI) · GFS · ICON · JMA · GEM · MET"] --> B["Open-Meteo 6-in-1 + Spatial Grid<br/>+ OSRM Router + MET 304 Cache"]
    B --> C["crates/weather-core (Rust)<br/>PCHIP · 24h Fourier · Huber · WBGT · Conformal α"]
    C --> D["macOS · Windows · Linux · iOS<br/>Tauri v2 + Signed Auto-Updater"]
    C --> E["Live Web App<br/>Browser CORS Engine"]
    C --> F["aethercast CLI & MCP<br/>Terminal & AI Agents"]
```

## Contributing & License

Contributions welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Technical specification in [docs/METHODOLOGY.md](docs/METHODOLOGY.md). Licensed under the [MIT License](LICENSE).
