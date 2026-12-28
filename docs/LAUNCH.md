# AetherCast v5.1.0 — Community Launch Kit

Ready-to-publish drafts referencing verified **v5.1.0** benchmark, live METAR assimilation, and **independent `+6h` out-of-sample airport METAR verification** results from [`docs/BENCHMARKS.md`](BENCHMARKS.md).

## Quick One-Click Submit Links

- **GitHub Social Preview Settings** (upload `docs/assets/social-preview.png`): [Open Settings](https://github.com/GzyNYU/aethercast/settings)
- **Show HN**: [Submit Pre-filled](https://news.ycombinator.com/submitlink?u=https%3A%2F%2Fgithub.com%2FGzyNYU%2Faethercast&t=Show%20HN%3A%20AetherCast%20%E2%80%93%20Open-source%20Rust%2FWASM%20weather%20fusion%20with%20Home%20Assistant%2C%20E-Ink%20%26%20MCP%20App)
- **Reddit `r/selfhosted`**: [Submit Pre-filled](https://www.reddit.com/r/selfhosted/submit?title=AetherCast%20v5.0%20%E2%80%93%20Self-hosted%20zero-key%20weather%20fusion%20with%20Home%20Assistant%20MQTT%2C%20E-Ink%20SVG%20cards%2C%20Prometheus%20%26%20MCP%20App)
- **Reddit `r/homeassistant`**: [Submit Pre-filled](https://www.reddit.com/r/homeassistant/submit?title=AetherCast%20v5.0%20%E2%80%93%20Open-source%20multi-model%20weather%20fusion%20with%20MQTT%20Auto-Discovery%20%26%20800x480%20E-Ink%20SVG%20cards)
- **Reddit `r/rust`**: [Submit Pre-filled](https://www.reddit.com/r/rust/submit?title=AetherCast%20v5.0%3A%20Sharing%20one%20Rust%20meteorological%20math%20crate%20across%20Desktop%2C%20Axum%2FMQTT%2FSVG%2C%20CLI%2C%20MCP%20App%20%26%2052KB%20WASM)
- **X / Twitter**: [Post Pre-filled](https://twitter.com/intent/tweet?text=Shipped%20AetherCast%20v5.0%20%E2%80%94%20open-source%20(MIT)%20Rust%2FWASM%20weather%20fusion.%0A%E2%80%A2%200.518%C2%B0C%20MAE%20vs%20ERA5%20(-16.2%25%20vs%20ECMWF%20IFS)%0A%E2%80%A2%20METAR%20assimilation%3A%201.61%C2%B0C%20%E2%86%92%200.67%C2%B0C%20(-58%25)%0A%E2%80%A2%20Home%20Assistant%20MQTT%20%2B%20E-Ink%20SVG%20%2B%20Official%20MCP%20App%0Ahttps%3A%2F%2Fgithub.com%2FGzyNYU%2Faethercast)
- **One-Command Launcher (macOS)**: `bash scripts/open-launch-pack.sh`

Attach screenshots from [`docs/assets/`](assets/):
- `social-preview.png` — 1280×640 v5.0 benchmark & feature card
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
> I built AetherCast v5.1 (MIT, Rust + 54 KB WASM + Tauri v2 + React 19) to stop guessing which weather app is lying when forecasts disagree — and to give self-hosters, AI agents, and pilots/hikers a zero-key local alternative.
>
> What's inside:
> - Global + auto-enabled regional NWP (ECMWF IFS, ECMWF AIFS AI, GFS, ICON, JMA, GEM, MET Norway + HRRR 3 km, AROME 2 km, UKMO) + 51-member ECMWF IFS ensemble + **15-min precipitation nowcast (`minutely_15`)**
> - MAD gating + Huber fusion + 24h Fourier diurnal bias + lead-time AI/physics tilt + hybrid CQR & PAV isotonic calibration + **0–6h METAR nowcast assimilation**
> - **Self-Hosted & E-Ink Hardware**: MQTT Auto-Discovery, HACS blueprint, Prometheus `/metrics` + Grafana dashboard, pure-Rust **Dark & 800×480 E-Ink SVG + true 1-bit Floyd-Steinberg PNG** (`/api/card/:city.png?theme=eink`), ESPHome & TRMNL templates
> - **Pro Atmospheric Workbench**: **Skew-T log-P sounding + 0–6 km Hodograph**, LCL cloud base, 0°C freezing level, VFR/MVFR/IFR/LIFR, **NOAA SWPC aurora Kp & solar wind**, NWS GeoJSON alert polygons & Open-Meteo Marine swell
> - **MCP Window Optimizer**: 6th tool `find_best_weather_window` ranking optimal outdoor windows across 8 activities with interactive SEP-1865 cards
>
> Verified accuracy:
> - 12-city 7-day ERA5 benchmark: **0.518°C MAE / 0.527 CRPS** (-37.6% vs static median, -16.2% vs ECMWF IFS `0.618°C`, **12/12** cities improved)
> - Live 11-airport METAR assimilation: mean `|Δ vs METAR|` **`1.61°C → 0.67°C`** (-58%, 11/11 improved)
> - Out-of-sample real airport `+6h` verification (zero ERA5): **`1.07°C` assimilated** (`1.16°C` pre-assim) vs `ECMWF IFS` `1.58°C`, `DWD ICON` `1.35°C`, `MET Norway` `1.59°C`
>
> Try zero-install:
> - Live PWA Web App (Rust/WASM in browser): https://gzynyu.github.io/aethercast/demo/
> - Official MCP Registry: `io.github.GzyNYU/aethercast` · [Glama listing](https://glama.ai/mcp/servers/GzyNYU/aethercast) · `npx -y aethercast-mcp` (SHA-256 verified)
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
• Official MCP Registry (`io.github.GzyNYU/aethercast`, `npx -y aethercast-mcp`, [Glama](https://glama.ai/mcp/servers/GzyNYU/aethercast))
• macOS / Windows / Linux + signed Android APK (F-Droid & Obtainium ready) + iOS WidgetKit Lock Screen gauge
• Multi-arch Docker (`ghcr.io/gzynyu/aethercast`)
GitHub: https://github.com/GzyNYU/aethercast

---

## 5. F-Droid GitLab Merge Request Snippet

1. Fork `https://gitlab.com/fdroid/fdroiddata` and create branch `add-aethercast`.
2. Copy [`packaging/fdroid/com.aethercast.weathervisualizer.yml`](../packaging/fdroid/com.aethercast.weathervisualizer.yml) to `metadata/com.aethercast.weathervisualizer.yml`.
3. Validate locally with `fdroid lint com.aethercast.weathervisualizer && fdroid readmeta`.
4. Commit & open an MR titled: `New App: AetherCast (com.aethercast.weathervisualizer)` citing MIT license, `fastlane/metadata/android/en-US/`, and reproducible `v5.0.0` tag build (`versionCode: 50000`).

---

## 6. Deferred Awesome-List Eligibility Tracker

- `awesome-mcp-servers`: Submitted in [punkpeye/awesome-mcp-servers#25220](https://github.com/punkpeye/awesome-mcp-servers/pull/25220).
- `awesome-selfhosted/awesome-selfhosted-data`: Deferred — policy forbids AI-submitted PRs and requires first release **> 4 months** old.
- `frenck/awesome-home-assistant`: Deferred — requires repository age **≥ 6 months**.
- `rust-unofficial/awesome-rust`: Deferred — requires **> 50 GitHub stars** or **> 2,000 crates.io downloads**.
