# AetherCast v4.0.0 — Community Launch Kit

Ready-to-publish drafts referencing verified **v4.0.0** benchmark results from [`docs/BENCHMARKS.md`](BENCHMARKS.md).

---

## 1. Show HN (Hacker News)

**Title:**
`Show HN: AetherCast – Open-source Rust/WASM weather fusion beating ECMWF IFS by 16% MAE`

**Body:**
> I built AetherCast (MIT, Rust + WASM + Tauri v2 + React 19) to stop guessing which weather app is lying when forecasts disagree.
>
> It pulls 7 zero-key sources concurrently (ECMWF IFS, ECMWF AIFS AI, NOAA GFS, DWD ICON, JMA GSM, CMC GEM, MET Norway) plus the 51-member ECMWF IFS ensemble, runs MAD outlier gating + weighted Huber fusion + causal 24h Fourier diurnal bias correction + lead-time AI/physics weight tilting + hybrid CQR uncertainty calibration.
>
> Automated 12-city 7-day ERA5 benchmark (re-run weekly in GitHub Actions):
> - AetherCast v4.0 Fusion: **0.518°C MAE / 0.527 CRPS** (-37.6% vs static median, -16.2% vs best single model ECMWF IFS at 0.618°C)
> - Beats static median in **12/12** climate zones (Denver +68.7%, Cairo +51.3%, New York +46.0%, Tokyo +43.4%)
> - Interesting finding: `ECMWF AIFS (AI)` beats every physical NWP model on global Day 2–5 decay (Day 5: 1.366°C vs IFS 1.625°C), while physical models dominate Day 1 — so v4.0 tilts weights dynamically with lead time.
>
> Zero install:
> - Live PWA Web App (33 KB Rust/WASM engine running in browser): https://gzynyu.github.io/aethercast/demo/
> - Benchmarks & live METAR checks: https://github.com/GzyNYU/aethercast/blob/main/docs/BENCHMARKS.md
> - Desktop (macOS/Windows/Linux), Docker (`ghcr.io/gzynyu/aethercast`), CLI (`aethercast watch`), and MCP Server v2 (`stdio` + HTTP)
>
> Happy to hear feedback on the fusion math, CQR calibration, or self-hosted alerting!

---

## 2. Reddit (`r/rust` / `r/selfhosted`)

**Title (`r/selfhosted`):**
`AetherCast v4.0 – Self-hosted multi-source weather fusion (Docker multi-arch, ntfy/Discord alerts, MCP server, zero API keys)`

**Title (`r/rust`):**
`AetherCast v4.0: Sharing one Rust meteorological math crate across Tauri desktop, Axum, CLI, MCP v2, and a 33KB browser WASM bundle`

Key highlights to include:
- One-line Docker run: `docker run -d -p 8787:8787 -e AETHERCAST_NTFY_TOPIC=my-alerts ghcr.io/gzynyu/aethercast:latest`
- 0.518°C MAE across 12 global climate zones vs ERA5, 76–89% calibrated P10–P90 CQR coverage
- Built-in `aethercast-mcp` (`stdio` + `--http`) with tools, resources, and prompts
- MIT licensed, local-first, zero cloud account or telemetry

---

## 3. X / Twitter Thread Draft

1/ I open-sourced AetherCast v4.0 — a local-first weather fusion engine written in Rust + 33KB WASM.
Across 12 climate zones (7-day ERA5 backtest), it cuts MAE by 37.6% vs static median and beats ECMWF IFS by 16.2% (0.518°C vs 0.618°C).
Try it live (no install): https://gzynyu.github.io/aethercast/demo/

2/ Coolest finding from our weekly automated benchmark:
Day 1: high-res physical NWP wins (DWD ICON 0.993°C, IFS 1.085°C)
Day 5: AI graph model `ECMWF AIFS` wins (1.366°C vs IFS 1.625°C, GFS 1.716°C)
So v4.0 smoothly tilts weights toward AI with lead time.

3/ Ships with:
- macOS / Windows / Linux / Android CI / iOS WidgetKit blueprint
- Live radar + IR satellite clouds + 2D wind/isobars + OSRM route weather
- Multi-arch Docker + ntfy/Discord/Telegram sentinel alerts
- MCP Server v2 (`stdio` + Streamable HTTP) for AI agents

MIT: https://github.com/GzyNYU/aethercast
