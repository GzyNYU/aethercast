# AetherCast v5.0.0 — Community Launch Kit

Ready-to-publish drafts referencing verified **v5.0.0** benchmark, live METAR assimilation, and **independent `+6h` out-of-sample airport METAR verification** results from [`docs/BENCHMARKS.md`](BENCHMARKS.md).

Attach screenshots from [`docs/assets/`](assets/):
- `cockpit-metar.png` — Cockpit + METAR Truth + 51-member ENS
- `webgl-upper-air.png` — 850 hPa upper-air contours & WebGL wind
- `mcp-app-card.png` — Interactive SEP-1865 MCP App card
- `eink-card.png` — 800×480 monochrome E-Ink SVG card
- `pro-workbench.png` — Vertical sounding, freezing level, stargazing & marine swell

---

## 1. Show HN (Hacker News)

**Title:**
`Show HN: AetherCast – Open-source Rust/WASM weather fusion with Home Assistant, E-Ink & MCP App`

**Body:**
> I built AetherCast v5.0 (MIT, Rust + 52 KB WASM + Tauri v2 + React 19) to stop guessing which weather app is lying when forecasts disagree — and to give self-hosters, AI agents, and pilots/hikers a zero-key local alternative.
>
> What's inside:
> - Global + auto-enabled regional NWP (ECMWF IFS, ECMWF AIFS AI, GFS, ICON, JMA, GEM, MET Norway + HRRR 3 km, AROME 2 km, UKMO) + 51-member ECMWF IFS ensemble
> - MAD gating + Huber fusion + 24h Fourier diurnal bias + lead-time AI/physics tilt + hybrid CQR & PAV isotonic calibration + **0–6h METAR nowcast assimilation**
> - **v5.0 Self-Hosted & Home Assistant**: MQTT Auto-Discovery, HACS blueprint, Prometheus `/metrics` + Grafana dashboard, and pure-Rust **Dark & 800×480 E-Ink SVG cards** (`/api/card/:city.svg?theme=eink`)
> - **v5.0 Pro Atmospheric Workbench**: 1000–300 hPa vertical sounding, LCL cloud base, 0°C freezing level, VFR/MVFR/IFR/LIFR flight category, 3-layer stargazing score & Open-Meteo Marine swell/waves
>
> Verified accuracy:
> - 12-city 7-day ERA5 benchmark: **0.518°C MAE / 0.527 CRPS** (-37.6% vs static median, -16.2% vs ECMWF IFS `0.618°C`, **12/12** cities improved)
> - Live 11-airport METAR assimilation: mean `|Δ vs METAR|` **`1.61°C → 0.67°C`** (-58%, 11/11 improved)
> - Out-of-sample real airport `+6h` verification (zero ERA5): **`1.07°C` assimilated** (`1.16°C` pre-assim) vs `ECMWF IFS` `1.58°C`, `DWD ICON` `1.35°C`, `MET Norway` `1.59°C`
>
> Try zero-install:
> - Live PWA Web App (Rust/WASM in browser): https://gzynyu.github.io/aethercast/demo/
> - Official MCP Registry: `io.github.GzyNYU/aethercast` · `npx -y aethercast-mcp` (SHA-256 verified)
> - Docker: `ghcr.io/gzynyu/aethercast:latest` (`amd64` + `arm64`)
> - Repo & Benchmarks: https://github.com/GzyNYU/aethercast

---

## 2. Reddit (`r/selfhosted` / `r/homeassistant`)

**Title:**
`AetherCast v5.0 – Self-hosted zero-key weather fusion with Home Assistant MQTT discovery, E-Ink SVG cards, Prometheus & MCP App`

Key highlights:
- One-line Docker run with Home Assistant MQTT Auto-Discovery:
  `docker run -d -p 8787:8787 -e AETHERCAST_MQTT_URL="mqtt://user:pass@ha.local:1883" -v aethercast_data:/data ghcr.io/gzynyu/aethercast:latest`
- Dynamic 800×480 E-Ink SVG card for TRMNL / Kindle / ESP32: `GET /api/card/city-london.svg?theme=eink`
- Built-in Prometheus `/metrics` + ready Grafana dashboard (`docs/grafana-dashboard.json`)
- Active Weather Sentinel (`ntfy.sh` / Discord / Telegram / generic webhook)
- MIT licensed, local-first, zero API keys, zero telemetry

---

## 3. Reddit (`r/rust`)

**Title:**
`AetherCast v5.0: Sharing one Rust meteorological math crate (Huber, CQR, PAV, METAR assimilation, sounding) across Desktop, Axum/MQTT/SVG, CLI, MCP App & 52KB WASM`

---

## 4. X / Twitter Thread Draft

1/ Shipped AetherCast v5.0 — open-source (MIT) weather fusion in Rust + 52 KB WASM.
• 0.518°C MAE vs ERA5 (-16.2% vs ECMWF IFS)
• Live METAR assimilation cut error 1.61°C → 0.67°C (-58%)
• Out-of-sample +6h real airport MAE: 1.07°C (vs IFS 1.58°C)
Live PWA: https://gzynyu.github.io/aethercast/demo/

2/ New in v5.0:
• Home Assistant MQTT Auto-Discovery + HACS component
• Dynamic Dark & 800×480 E-Ink SVG cards (`/api/card/:city.svg?theme=eink`)
• Prometheus `/metrics` + Grafana dashboard
• Pro Atmospheric Workbench: 1000–300 hPa sounding, 0°C freezing level, VFR/IFR, stargazing & Marine swell

3/ Live everywhere:
• Official MCP Registry (`npx -y aethercast-mcp`, interactive UI card)
• macOS / Windows / Linux + signed Android APK (F-Droid & Obtainium ready) + iOS WidgetKit Lock Screen gauge
• Multi-arch Docker (`ghcr.io/gzynyu/aethercast`)
GitHub: https://github.com/GzyNYU/aethercast
