# AetherCast v5.2.0 — Community Launch Kit

Ready-to-publish drafts referencing verified **v5.2.0** benchmark, multi-variable METAR assimilation, and **independent out-of-sample airport METAR verification** (`95` scored pairs, `2026-12-29 04:34 UTC`) from [`docs/BENCHMARKS.md`](BENCHMARKS.md).

## Quick One-Click Submit Links

- **GitHub Social Preview Settings** (upload `docs/assets/social-preview.png`): [Open Settings](https://github.com/GzyNYU/aethercast/settings)
- **Show HN**: [Submit Pre-filled](https://news.ycombinator.com/submitlink?u=https%3A%2F%2Fgithub.com%2FGzyNYU%2Faethercast&t=Show%20HN%3A%20AetherCast%20%E2%80%93%20Open-source%20Rust%2FWASM%20weather%20fusion%20with%20Home%20Assistant%2C%20E-Ink%2C%20OpenAPI%203.1%20%26%20MCP%20App)
- **Reddit `r/selfhosted`**: [Submit Pre-filled](https://www.reddit.com/r/selfhosted/submit?title=AetherCast%20v5.2%20%E2%80%93%20Self-hosted%20zero-key%20weather%20fusion%20with%20OpenAPI%203.1%2C%20Home%20Assistant%20MQTT%2C%201-bit%20E-Ink%20PNG%20%26%20MCP%20App)
- **Reddit `r/homeassistant`**: [Submit Pre-filled](https://www.reddit.com/r/homeassistant/submit?title=AetherCast%20v5.2%20%E2%80%93%20Multi-model%20weather%20fusion%20with%20MQTT%20Auto-Discovery%2C%201-bit%20E-Ink%20PNG%20cards%20%26%20multi-var%20METAR%20assimilation)
- **Reddit `r/rust`**: [Submit Pre-filled](https://www.reddit.com/r/rust/submit?title=AetherCast%20v5.2%3A%20Sharing%20one%20Rust%20weather%20math%20crate%20across%20Desktop%2C%20Axum%2FOpenAPI%203.1%2FMQTT%2C%201-bit%20PNG%2C%20MCP%20App%20%26%2054KB%20WASM)
- **X / Twitter**: [Post Pre-filled](https://twitter.com/intent/tweet?text=Shipped%20AetherCast%20v5.2%20%E2%80%94%20open-source%20(MIT)%20Rust%2FWASM%20weather%20fusion.%0A%E2%80%A2%200.518%C2%B0C%20MAE%20vs%20ERA5%20(-16.2%25%20vs%20ECMWF%20IFS)%0A%E2%80%A2%20Out-of-sample%20%2B6h%20METAR%20(n%3D95)%3A%201.20%C2%B0C%20(%231%20global)%0A%E2%80%A2%20OpenAPI%203.1%20%2Fapi%2Fdocs%20%2B%201-bit%20E-Ink%20PNG%20%2B%20MCP%20App%0Ahttps%3A%2F%2Fgithub.com%2FGzyNYU%2Faethercast)
- **One-Command Launcher (macOS)**: `bash scripts/open-launch-pack.sh`

Attach screenshots from [`docs/assets/`](assets/):
- `social-preview.png` — 1280×640 v5.2 benchmark & feature card
- `metar-benchmark.svg` — Live auto-updated airport METAR leaderboard (6h CI cadence)
- `cockpit-metar.png` — Cockpit + METAR Truth + 51-member ENS
- `webgl-upper-air.png` — 850 hPa upper-air contours & WebGL wind
- `mcp-app-card.png` — Interactive SEP-1865 MCP App card
- `eink-card.png` — 800×480 monochrome E-Ink card
- `pro-workbench.png` — Skew-T log-P sounding, Hodograph, aurora & marine swell

---

## 1. Show HN (Hacker News)

**Title:**
`Show HN: AetherCast – Open-source Rust/WASM weather fusion with Home Assistant, E-Ink, OpenAPI 3.1 & MCP App`

**Body:**
> I built AetherCast v5.2 (MIT, Rust + 54 KB WASM + Tauri v2 + React 19) to stop guessing which weather app is lying when forecasts disagree — and to give self-hosters, AI agents, and pilots/hikers a zero-key local alternative.
>
> What's inside:
> - Global + auto-enabled regional NWP (ECMWF IFS, ECMWF AIFS AI, GFS, ICON, JMA, GEM, MET Norway + HRRR 3 km, AROME 2 km, UKMO) + 51-member ECMWF IFS ensemble + 15-min precipitation nowcast (`minutely_15`)
> - MAD gating + Huber fusion + 24h Fourier diurnal bias + lead-time AI/physics tilt + hybrid CQR & PAV isotonic calibration + **multi-variable 0–6h METAR assimilation** (temp, dew point + Magnus RH, wind, pressure)
> - **Self-Hosted & E-Ink Hardware**: MQTT Auto-Discovery, HACS blueprint, **OpenAPI 3.1 (`/api/openapi.json`) + zero-CDN interactive `/api/docs`**, JSON config export/import, Prometheus `/metrics` + Grafana dashboard, pure-Rust **800×480 SVG + true 1-bit Floyd-Steinberg PNG** (`/api/card/:city.png?theme=eink`), ESPHome & TRMNL templates
> - **Pro Atmospheric Workbench**: Skew-T log-P sounding + 0–6 km Hodograph, LCL cloud base, 0°C freezing level, VFR/MVFR/IFR/LIFR, NOAA SWPC aurora Kp & solar wind, NWS GeoJSON alert polygons & Open-Meteo Marine swell
> - **MCP App (SEP-1865)**: 6 annotated read-only tools (incl. `find_best_weather_window`), interactive SVG cards, Official MCP Registry (`io.github.GzyNYU/aethercast`) & SHA-256 verified `npx -y aethercast-mcp`
>
> Verified accuracy:
> - 12-city 7-day ERA5 benchmark: **0.518°C MAE / 0.527 CRPS** (-37.6% vs static median, -16.2% vs ECMWF IFS `0.618°C`, **12/12** cities improved)
> - Live 11-airport METAR assimilation: mean `|Δ vs METAR|` **`1.61°C → 0.67°C`** (-58%, 11/11 improved)
> - Out-of-sample real airport verification (zero ERA5, **95 scored pairs** updated every 6h): **`+6h: 1.20°C` (#1 global model)** beating GFS `1.21°C`, ICON `1.23°C`, Pre-Assim `1.24°C`, AIFS `1.26°C`, JMA `1.27°C`, MET Norway `1.54°C`, IFS `1.63°C`, GEM `1.98°C`
>
> Try zero-install:
> - Live PWA Web App (Rust/WASM in browser): https://gzynyu.github.io/aethercast/demo/
> - Official MCP Registry: `io.github.GzyNYU/aethercast` · [Glama listing](https://glama.ai/mcp/servers/GzyNYU/aethercast) · `npx -y aethercast-mcp`
> - Docker: `ghcr.io/gzynyu/aethercast:latest` (`amd64` + `arm64`)
> - Repo & Live METAR Chart: https://github.com/GzyNYU/aethercast

---

## 2. Reddit (`r/selfhosted` / `r/homeassistant`)

**Title:**
`AetherCast v5.2 – Self-hosted zero-key weather fusion with OpenAPI 3.1, Home Assistant MQTT discovery, 1-bit E-Ink PNG & MCP App`

Key highlights:
- One-line Docker run with Home Assistant MQTT Auto-Discovery:
  `docker run -d -p 8787:8787 -e AETHERCAST_MQTT_URL="mqtt://user:pass@ha.local:1883" -v aethercast_data:/data ghcr.io/gzynyu/aethercast:latest`
- Built-in **zero-CDN interactive API explorer** at `/api/docs` + OpenAPI `3.1.0` schema (`/api/openapi.json`) + JSON backup/restore (`/api/config/export` & `POST /api/config/import`)
- Dynamic 800×480 true 1-bit Floyd-Steinberg E-Ink PNG for TRMNL / ESPHome / Kindle / ESP32: `GET /api/card/city-london.png?theme=eink`
- Built-in Prometheus `/metrics` + ready Grafana dashboard (`docs/grafana-dashboard.json`)
- Active Weather Sentinel (`ntfy.sh` / Discord / Telegram / generic webhook)
- MIT licensed, local-first, zero API keys, zero telemetry

---

## 3. Reddit (`r/rust`)

**Title:**
`AetherCast v5.2: Sharing one Rust weather math crate (Huber, CQR, PAV, multi-var METAR assimilation, Skew-T) across Desktop, Axum/OpenAPI 3.1/MQTT, 1-bit PNG, MCP App & 54KB WASM`

---

## 4. X / Twitter Thread Draft

1/ Shipped AetherCast v5.2 — open-source (MIT) weather fusion in Rust + 54 KB WASM.
• 0.518°C MAE vs ERA5 (-16.2% vs ECMWF IFS)
• Out-of-sample +6h real airport METAR (n=95): 1.20°C (#1 global model, beats GFS/ICON/AIFS/IFS!)
• Live PWA: https://gzynyu.github.io/aethercast/demo/

2/ New in v5.2:
• Multi-var 0–6h METAR assimilation (temp, dew point, wind, pressure)
• Automated 6h METAR benchmark SVG leaderboard
• OpenAPI 3.1 + zero-CDN /api/docs + config export/import
• Bilingual tray menu, `?` shortcuts modal & MCP tool annotations

3/ Live everywhere:
• Official MCP Registry (`io.github.GzyNYU/aethercast`, `npx -y aethercast-mcp`, [Glama](https://glama.ai/mcp/servers/GzyNYU/aethercast))
• macOS / Windows / Linux + signed Android APK + iOS WidgetKit blueprint
• Multi-arch Docker (`ghcr.io/gzynyu/aethercast`)
GitHub: https://github.com/GzyNYU/aethercast

---

## 5. 中文社区发布稿（V2EX / 少数派 / 掘金）

**标题：**
`开源了 AetherCast v5.2：Rust + 54KB WASM 多源气象融合（零 API Key、机场实测同化、OpenAPI 3.1、1-bit 墨水屏、Home Assistant & MCP App）`

**正文要点：**
- **为什么做**：不同天气 App 预报经常打架，想做一个透明的白盒气象融合工具，同时打通桌面端、自托管、墨水屏硬件和 AI Agent（MCP）。
- **核心能力（零 Key 开箱即用）**：
  - 融合全球与区域模型（ECMWF IFS、AIFS AI、GFS、ICON、JMA、GEM、MET Norway + 自动启用 HRRR 3km、AROME 2km、UKMO）+ 51 成员集合预报 + 15 分钟级降水短临预报。
  - 0–6h **多变量机场 METAR 实况同化**（温度 + 露点 + 风速 + 气压，指数衰减回到中长期预报）。
  - 自托管生态：Docker 多架构镜像、Home Assistant MQTT 自动发现、**OpenAPI 3.1 (`/api/openapi.json`) + 零 CDN 交互式 `/api/docs`**、配置导入导出、Prometheus `/metrics`、纯 Rust **800×480 1-bit Floyd-Steinberg 墨水屏 PNG**。
  - 专业大气实验室：Skew-T log-P 探空图、0–6 km 矢端图、NOAA 极光 `Kp` 与太阳风、海浪涌浪与 NWS 预警多边形。
  - AI 生态：已上架 Official MCP Registry（`npx -y aethercast-mcp`），支持交互式 SEP-1865 卡片及全部 6 个带 `annotations` 的只读工具。
- **真实实测数据**：
  - 12 城 7 天 ERA5 回测：**`0.518°C` MAE**（比静态中位数降 `37.6%`，比 ECMWF IFS 降 `16.2%`，12/12 城市全胜）。
  - 独立机场实测外样本验证（每 6 小时自动抓取，零 ERA5 依赖，**`95` 组样本**）：`+6h` **`1.20°C`**（所有全球模型第 1，优于 GFS `1.21°C`、ICON `1.23°C`、AIFS `1.26°C`、IFS `1.63°C`）。
- **零安装体验**：
  - 在线 PWA：https://gzynyu.github.io/aethercast/demo/
  - GitHub 仓库：https://github.com/GzyNYU/aethercast
  - macOS Homebrew：`brew install --cask gzynyu/tap/aethercast`

---

## 6. F-Droid GitLab Merge Request Snippet

1. Fork `https://gitlab.com/fdroid/fdroiddata` and create branch `add-aethercast`.
2. Copy [`packaging/fdroid/com.aethercast.weathervisualizer.yml`](../packaging/fdroid/com.aethercast.weathervisualizer.yml) to `metadata/com.aethercast.weathervisualizer.yml`.
3. Validate locally with `fdroid lint com.aethercast.weathervisualizer && fdroid readmeta`.
4. Commit & open an MR titled: `New App: AetherCast (com.aethercast.weathervisualizer)` citing MIT license, `fastlane/metadata/android/en-US/`, and reproducible `v5.2.0` tag build (`versionCode: 50200`).

---

## 7. Deferred Awesome-List Eligibility Tracker

- `awesome-mcp-servers`: Submitted in [punkpeye/awesome-mcp-servers#25220](https://github.com/punkpeye/awesome-mcp-servers/pull/25220).
- `awesome-selfhosted/awesome-selfhosted-data`: Deferred — policy forbids AI-submitted PRs and requires first release **> 4 months** old.
- `frenck/awesome-home-assistant`: Deferred — requires repository age **≥ 6 months**.
- `rust-unofficial/awesome-rust`: Deferred — requires **> 50 GitHub stars** or **> 2,000 crates.io downloads**.
