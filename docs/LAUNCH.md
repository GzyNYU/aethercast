# AetherCast v4.2.0 — Community Launch Kit

Ready-to-publish drafts referencing verified **v4.2.0** benchmark and live METAR assimilation results from [`docs/BENCHMARKS.md`](BENCHMARKS.md).

---

## 1. Show HN (Hacker News)

**Title:**
`Show HN: AetherCast – Open-source Rust/WASM weather fusion beating ECMWF IFS by 16% MAE`

**Body:**
> I built AetherCast (MIT, Rust + WASM + Tauri v2 + React 19) to stop guessing which weather app is lying when forecasts disagree.
>
> It batches global zero-key models (ECMWF IFS, ECMWF AIFS AI, NOAA GFS, DWD ICON, JMA GSM, CMC GEM, MET Norway), auto-enables high-res regional NWP (**NOAA HRRR 3 km**, **Météo-France AROME 2 km**, **UK Met Office**) by bounding box, fetches the **51-member ECMWF IFS ensemble**, and applies:
> - MAD outlier gating + weighted Huber fusion + collinearity discounting
> - Causal 24h Fourier diurnal bias correction + lead-time AI/physics weight tilting
> - Hybrid CQR temperature intervals + PAV isotonic precipitation calibration
> - **0–6h METAR nowcast bias assimilation** (distance/staleness gated, lapse-rate aligned, `τ = 3.5h` exponential decay)
>
> Automated 12-city 7-day ERA5 benchmark (weekly in GitHub Actions):
> - AetherCast Fusion: **0.518°C MAE / 0.527 CRPS** (-37.6% vs static median `0.830°C`, -16.2% vs best single model ECMWF IFS `0.618°C`, **12/12** climate zones improved, P10–P90 coverage `76.4%–88.9%`)
> - Live 11-airport METAR assimilation check: mean `|Δ vs METAR|` dropped **`1.61°C → 0.67°C` (-58%, 11/11 airports improved)**
> - To avoid "ERA5 = ECMWF" self-grading bias, **v4.2** also runs a twice-daily out-of-sample airport METAR verification workflow (`verify-capture` / `verify-score`) scoring `+6h / +12h / +24h / +48h` forecasts against real physical thermometers.
>
> Zero install:
> - Live PWA Web App (42 KB Rust/WASM engine running in browser): https://gzynyu.github.io/aethercast/demo/
> - Benchmarks & live METAR checks: https://github.com/GzyNYU/aethercast/blob/main/docs/BENCHMARKS.md
> - Desktop (macOS/Windows/Linux), signed Android APK, multi-arch Docker (`ghcr.io/gzynyu/aethercast`), CLI (`aethercast watch`), and interactive **SEP-1865 MCP App** (`npx -y @gzynyu/aethercast-mcp`, SHA-256 verified)
>
> Would love feedback on the assimilation math, independent METAR scoring, or regional model selection!

---

## 2. Reddit (`r/selfhosted`)

**Title:**
`AetherCast v4.2 – Self-hosted weather fusion (multi-arch Docker, ntfy/Discord alerts, METAR assimilation, interactive MCP App, zero API keys)`

Key highlights:
- One-line multi-arch Docker (`amd64` + `arm64`, built natively in ~5.5 min):
  `docker run -d -p 8787:8787 -e AETHERCAST_NTFY_TOPIC=my-alerts -v aethercast_data:/data ghcr.io/gzynyu/aethercast:latest`
- 0.518°C MAE vs ERA5 across 12 global climate zones + 0–6h METAR nowcast assimilation cutting live airport error by **58%** (`1.61°C → 0.67°C`)
- Auto-enabled regional high-res feeds (HRRR 3 km US, AROME 2 km EU, UKMO) with zero API keys
- Active Weather Sentinel (`ntfy.sh` / Discord / Telegram / generic webhook)
- MIT licensed, local-first, zero telemetry, zero cloud account

---

## 3. Reddit (`r/rust`)

**Title:**
`AetherCast v4.2: Sharing one pure Rust meteorological math crate (Huber, CQR, PAV, METAR assimilation) across Desktop, Axum, CLI, MCP App, and a 42KB WASM bundle`

Key highlights:
- `crates/weather-math` compiles identically to native Rust and `wasm32-unknown-unknown` (`weather-wasm`, 42 KB gzip ~18 KB)
- Drives Tauri v2 desktop/mobile, Axum server, `aethercast` CLI (`forecast` / `backtest` / `route` / `watch` / `benchmark` / `verify-capture` / `verify-score`), and `aethercast-mcp` (`stdio` + `--http`)
- Live interactive SEP-1865 MCP App embedded as a single self-contained HTML asset (`ui://aethercast/weather-card.html`)
- `proptest` invariants, Clippy `-D warnings`, 4-platform releases + signed Android APK + weekly ERA5 & twice-daily METAR CI verification

---

## 4. MCP / AI Agent Community (`r/LocalLLaMA` / Discord / Glama / Smithery)

**Title:**
`AetherCast MCP v4.2 – Zero-key weather fusion MCP server with interactive SEP-1865 UI cards (SVG spaghetti curves + 51-member ENS + route hazards)`

Snippet:
```json
{
  "mcpServers": {
    "aethercast": {
      "command": "npx",
      "args": ["-y", "@gzynyu/aethercast-mcp"]
    }
  }
}
```
Highlights:
- Zero API keys required; SHA-256 verified binary download across macOS (`arm64` + `x64`), Linux `x64`, and Windows `x64`
- Returns both structured JSON and an interactive `ui://aethercast/weather-card.html` widget (model spaghetti + P10–P90 CQR envelope + city switcher + OSRM route corridor risks)
- Supports `stdio` and Streamable HTTP (`--http 127.0.0.1:8788`)

---

## 5. X / Twitter Thread Draft

1/ I shipped AetherCast v4.2 — open-source (MIT) weather fusion powered by Rust + 42 KB WASM.
- 0.518°C MAE across 12 climate zones (-37.6% vs median, -16.2% vs ECMWF IFS)
- Live airport METAR nowcast assimilation cut error 1.61°C → 0.67°C (-58%, 11/11 airports)
Try zero-install: https://gzynyu.github.io/aethercast/demo/

2/ What's new in v4.2:
• Auto-enabled high-res regional NWP (NOAA HRRR 3km, AROME 2km, UKMO) — still zero API keys
• Twice-daily out-of-sample airport METAR verification (`verify-capture` / `verify-score`) so we aren't just grading against ERA5
• SHA-256 verified `npx @gzynyu/aethercast-mcp` launcher with Intel Mac support

3/ Runs everywhere:
• macOS / Windows / Linux + signed Android APK (Obtainium ready)
• WebGL 850/500 hPa wind streamlines + Sat IR clouds
• Multi-arch Docker + `ntfy`/Discord sentinel alerts
• Interactive SEP-1865 MCP App for AI agents
GitHub: https://github.com/GzyNYU/aethercast
