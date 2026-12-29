use serde_json::{json, Value};

/// Returns the OpenAPI 3.1.0 specification for AetherCast HTTP Server.
pub fn openapi_spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "AetherCast Weather Fusion API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Self-hosted multi-source weather fusion server powered by a shared Rust engine (10+ zero-key NWP/AI models, 0–6h METAR nowcast assimilation, Skew-T soundings, 1-bit E-Ink cards, Prometheus metrics, and Home Assistant integration).",
            "license": {
                "name": "MIT",
                "url": "https://github.com/GzyNYU/aethercast/blob/main/LICENSE"
            }
        },
        "servers": [
            { "url": "/", "description": "Current AetherCast instance" }
        ],
        "components": {
            "securitySchemes": {
                "bearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "description": "Required on mutating endpoints only when AETHERCAST_ADMIN_TOKEN is set."
                }
            }
        },
        "paths": {
            "/api/health": {
                "get": {
                    "tags": ["System"],
                    "summary": "Service health check",
                    "responses": { "200": { "description": "Server status and version" } }
                }
            },
            "/healthz": {
                "get": {
                    "tags": ["System"],
                    "summary": "Kubernetes/Docker liveness probe",
                    "responses": { "200": { "description": "Process alive" } }
                }
            },
            "/readyz": {
                "get": {
                    "tags": ["System"],
                    "summary": "Kubernetes/Docker readiness probe (SQLite check)",
                    "responses": { "200": { "description": "Ready to serve" }, "503": { "description": "Storage unavailable" } }
                }
            },
            "/api/openapi.json": {
                "get": {
                    "tags": ["System"],
                    "summary": "OpenAPI 3.1.0 specification JSON",
                    "responses": { "200": { "description": "OpenAPI schema" } }
                }
            },
            "/api/docs": {
                "get": {
                    "tags": ["System"],
                    "summary": "Zero-CDN interactive API explorer",
                    "responses": { "200": { "description": "HTML documentation page" } }
                }
            },
            "/api/cities": {
                "get": {
                    "tags": ["Cities"],
                    "summary": "List pinned cities",
                    "responses": { "200": { "description": "Array of pinned City objects" } }
                },
                "post": {
                    "tags": ["Cities"],
                    "summary": "Add a pinned city",
                    "security": [{ "bearerAuth": [] }],
                    "responses": { "200": { "description": "Updated city list" }, "401": { "description": "Unauthorized" } }
                }
            },
            "/api/cities/search": {
                "get": {
                    "tags": ["Cities"],
                    "summary": "Search global cities (English or Chinese)",
                    "parameters": [
                        { "name": "q", "in": "query", "required": true, "schema": { "type": "string" } },
                        { "name": "lang", "in": "query", "schema": { "type": "string", "default": "en" } }
                    ],
                    "responses": { "200": { "description": "Matching cities" } }
                }
            },
            "/api/cities/reorder": {
                "post": {
                    "tags": ["Cities"],
                    "summary": "Reorder pinned cities",
                    "security": [{ "bearerAuth": [] }],
                    "responses": { "200": { "description": "Reordered city list" } }
                }
            },
            "/api/cities/{id}": {
                "delete": {
                    "tags": ["Cities"],
                    "summary": "Remove a pinned city",
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Updated city list" } }
                }
            },
            "/api/weather/city/{id}": {
                "get": {
                    "tags": ["Weather"],
                    "summary": "Fetch multi-source fused weather report for a pinned city",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "days", "in": "query", "schema": { "type": "integer", "default": 7 } },
                        { "name": "refresh", "in": "query", "schema": { "type": "boolean", "default": false } }
                    ],
                    "responses": { "200": { "description": "FusedWeatherReport JSON" } }
                }
            },
            "/api/weather/city/{id}/stream": {
                "get": {
                    "tags": ["Weather"],
                    "summary": "Stream progressive multi-source fusion updates via SSE",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "days", "in": "query", "schema": { "type": "integer", "default": 7 } }
                    ],
                    "responses": { "200": { "description": "text/event-stream" } }
                }
            },
            "/api/weather/point": {
                "get": {
                    "tags": ["Weather"],
                    "summary": "Fetch fused weather for arbitrary lat/lon coordinates",
                    "parameters": [
                        { "name": "lat", "in": "query", "required": true, "schema": { "type": "number" } },
                        { "name": "lon", "in": "query", "required": true, "schema": { "type": "number" } },
                        { "name": "name", "in": "query", "schema": { "type": "string" } },
                        { "name": "days", "in": "query", "schema": { "type": "integer", "default": 7 } }
                    ],
                    "responses": { "200": { "description": "FusedWeatherReport JSON" } }
                }
            },
            "/api/weather/compare": {
                "post": {
                    "tags": ["Weather"],
                    "summary": "Compare multiple pinned cities side-by-side",
                    "responses": { "200": { "description": "Array of FusedWeatherReport" } }
                }
            },
            "/api/pro/city/{id}": {
                "get": {
                    "tags": ["Pro Atmospheric Lab"],
                    "summary": "Vertical sounding (1000–300 hPa), LCL, CAPE, marine & NOAA SWPC aurora watch",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "ProAtmosphereReport JSON" } }
                }
            },
            "/api/window/{city_id}": {
                "get": {
                    "tags": ["Planning"],
                    "summary": "Rank best outdoor weather windows over 1–7 days",
                    "parameters": [
                        { "name": "city_id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "activity", "in": "query", "schema": { "type": "string", "default": "hiking" } },
                        { "name": "hours", "in": "query", "schema": { "type": "integer", "default": 3 } },
                        { "name": "days", "in": "query", "schema": { "type": "integer", "default": 5 } }
                    ],
                    "responses": { "200": { "description": "Ranked weather windows" } }
                }
            },
            "/api/planner/trip": {
                "post": {
                    "tags": ["Planning"],
                    "summary": "Activity-weighted trip planner scoring",
                    "responses": { "200": { "description": "TripPlanReport JSON" } }
                }
            },
            "/api/planner/route": {
                "post": {
                    "tags": ["Planning"],
                    "summary": "Route weather corridor analysis",
                    "responses": { "200": { "description": "RouteWeatherReport JSON" } }
                }
            },
            "/api/radar/frames": {
                "get": {
                    "tags": ["Radar & Maps"],
                    "summary": "RainViewer radar & infrared satellite frame timestamps",
                    "responses": { "200": { "description": "RadarFrames JSON" } }
                }
            },
            "/api/map/field": {
                "get": {
                    "tags": ["Radar & Maps"],
                    "summary": "Gridded surface / 850 hPa / 500 hPa weather field",
                    "parameters": [
                        { "name": "south", "in": "query", "required": true, "schema": { "type": "number" } },
                        { "name": "west", "in": "query", "required": true, "schema": { "type": "number" } },
                        { "name": "north", "in": "query", "required": true, "schema": { "type": "number" } },
                        { "name": "east", "in": "query", "required": true, "schema": { "type": "number" } },
                        { "name": "hour", "in": "query", "schema": { "type": "integer", "default": 0 } },
                        { "name": "level", "in": "query", "schema": { "type": "string", "default": "surface" } }
                    ],
                    "responses": { "200": { "description": "SpatialWeatherGrid JSON" } }
                }
            },
            "/api/backtest/{city_id}": {
                "post": {
                    "tags": ["Backtest"],
                    "summary": "Run causal ERA5 backtest and update model priors",
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [
                        { "name": "city_id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "days", "in": "query", "schema": { "type": "integer", "default": 7 } }
                    ],
                    "responses": { "200": { "description": "BacktestReport JSON" } }
                }
            },
            "/api/backtest/{city_id}/reset-priors": {
                "post": {
                    "tags": ["Backtest"],
                    "summary": "Reset learned priors for a city",
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [{ "name": "city_id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Reset confirmation" } }
                }
            },
            "/api/backtest/{city_id}/snapshots": {
                "get": {
                    "tags": ["Backtest"],
                    "summary": "Verify archived forecast snapshots against realized weather",
                    "parameters": [{ "name": "city_id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "SnapshotVerificationReport JSON" } }
                }
            },
            "/api/pws/observe": {
                "post": {
                    "tags": ["Integrations"],
                    "summary": "Ingest local PWS microclimate reading (native metric or Ecowitt/WU imperial)",
                    "security": [{ "bearerAuth": [] }],
                    "responses": { "200": { "description": "Normalized observation stored" }, "400": { "description": "Invalid payload" } }
                }
            },
            "/api/pws/{city_id}": {
                "get": {
                    "tags": ["Integrations"],
                    "summary": "Fetch latest local PWS observation for a city",
                    "parameters": [{ "name": "city_id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Latest PwsObservation or null" } }
                }
            },
            "/api/calendar/{city_id}": {
                "get": {
                    "tags": ["Integrations"],
                    "summary": "7-day RFC 5545 iCalendar (.ics) forecast subscription feed",
                    "parameters": [{ "name": "city_id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "text/calendar RFC 5545 feed" } }
                }
            },
            "/api/alerts/{city_id}": {
                "get": {
                    "tags": ["Alerts"],
                    "summary": "Atom 1.0 (.xml) feed of official, custom, and model divergence alerts",
                    "parameters": [{ "name": "city_id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "application/atom+xml feed" } }
                }
            },
            "/api/ha/weather/{city_id}": {
                "get": {
                    "tags": ["Integrations"],
                    "summary": "Normalized Home Assistant weather payload",
                    "parameters": [{ "name": "city_id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Home Assistant compatible JSON" } }
                }
            },
            "/api/card/{city_id}": {
                "get": {
                    "tags": ["Integrations"],
                    "summary": "Render SVG or true 1-bit Floyd-Steinberg E-Ink PNG card (.svg / .png)",
                    "parameters": [
                        { "name": "city_id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "theme", "in": "query", "schema": { "type": "string", "default": "dark" } },
                        { "name": "units", "in": "query", "schema": { "type": "string", "default": "metric" } },
                        { "name": "format", "in": "query", "schema": { "type": "string" } },
                        { "name": "dither", "in": "query", "schema": { "type": "string" } }
                    ],
                    "responses": { "200": { "description": "image/svg+xml or image/png" } }
                }
            },
            "/api/metrics": {
                "get": {
                    "tags": ["Telemetry & Config"],
                    "summary": "Prometheus text exposition metrics (also at /metrics)",
                    "responses": { "200": { "description": "text/plain Prometheus metrics" } }
                }
            },
            "/api/telemetry": {
                "get": {
                    "tags": ["Telemetry & Config"],
                    "summary": "Provider health, cache/batch savings, circuit breakers & quotas",
                    "responses": { "200": { "description": "ProviderTelemetry array" } }
                }
            },
            "/api/providers/config": {
                "post": {
                    "tags": ["Telemetry & Config"],
                    "summary": "Update provider enable flag, base weight, or API key",
                    "security": [{ "bearerAuth": [] }],
                    "responses": { "200": { "description": "Updated ProviderTelemetry array" } }
                }
            },
            "/api/cache/clear": {
                "post": {
                    "tags": ["Telemetry & Config"],
                    "summary": "Flush L1 Moka and L2 SQLite weather caches",
                    "security": [{ "bearerAuth": [] }],
                    "responses": { "200": { "description": "Clear confirmation" } }
                }
            },
            "/api/config/export": {
                "get": {
                    "tags": ["Telemetry & Config"],
                    "summary": "Export pinned cities and custom alert rules as JSON backup",
                    "responses": { "200": { "description": "Config backup JSON (schema_version: 1)" } }
                }
            },
            "/api/config/import": {
                "post": {
                    "tags": ["Telemetry & Config"],
                    "summary": "Restore pinned cities and custom alert rules from JSON backup",
                    "security": [{ "bearerAuth": [] }],
                    "responses": { "200": { "description": "Import summary counts" }, "401": { "description": "Unauthorized" } }
                }
            },
            "/api/alerts/rules": {
                "get": {
                    "tags": ["Alerts"],
                    "summary": "List custom weather alert rules",
                    "parameters": [{ "name": "city_id", "in": "query", "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "CustomAlertRule array" } }
                },
                "post": {
                    "tags": ["Alerts"],
                    "summary": "Create or update a custom alert rule",
                    "security": [{ "bearerAuth": [] }],
                    "responses": { "200": { "description": "Updated rules list" } }
                }
            },
            "/api/alerts/rules/{id}": {
                "delete": {
                    "tags": ["Alerts"],
                    "summary": "Delete a custom alert rule",
                    "security": [{ "bearerAuth": [] }],
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": { "200": { "description": "Updated rules list" } }
                }
            },
            "/api/alerts/test-webhook": {
                "post": {
                    "tags": ["Alerts"],
                    "summary": "Send a test Webhook / Discord / Telegram / ntfy alert",
                    "security": [{ "bearerAuth": [] }],
                    "responses": { "200": { "description": "Delivery result" } }
                }
            }
        }
    })
}

/// Zero-CDN self-contained HTML interactive explorer backed by `/api/openapi.json`.
pub fn interactive_docs_html() -> &'static str {
    r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>AetherCast API Docs (OpenAPI 3.1)</title>
<style>
  :root { color-scheme: dark; --bg:#0b1120; --card:#111a2e; --border:#1e293b; --text:#e2e8f0; --muted:#94a3b8; --sky:#38bdf8; --em:#10b981; --am:#f59e0b; --ro:#f43f5e; }
  * { box-sizing:border-box; }
  body { margin:0; font-family:ui-sans-serif,system-ui,-apple-system,sans-serif; background:var(--bg); color:var(--text); line-height:1.5; }
  header { padding:24px 32px; border-bottom:1px solid var(--border); display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:12px; background:#0d1526; }
  h1 { margin:0; font-size:20px; }
  .sub { color:var(--muted); font-size:13px; margin-top:4px; }
  .badge { display:inline-block; padding:3px 9px; border-radius:999px; font-size:11px; font-weight:700; background:rgba(56,189,248,.14); color:var(--sky); border:1px solid rgba(56,189,248,.35); }
  a.btn { color:#0b1120; background:var(--sky); padding:7px 14px; border-radius:10px; font-size:12px; font-weight:700; text-decoration:none; }
  main { max-width:1040px; margin:0 auto; padding:24px; }
  .search { width:100%; padding:10px 14px; border-radius:12px; border:1px solid var(--border); background:var(--card); color:var(--text); font-size:13px; margin-bottom:20px; outline:none; }
  .tag { font-size:12px; text-transform:uppercase; letter-spacing:.08em; color:var(--muted); margin:24px 0 10px; font-weight:700; }
  .ep { background:var(--card); border:1px solid var(--border); border-radius:14px; margin-bottom:10px; overflow:hidden; }
  .ep-head { display:flex; flex-wrap:wrap; align-items:center; gap:10px; padding:12px 16px; }
  .m { font-family:ui-monospace,monospace; font-size:11px; font-weight:800; padding:3px 8px; border-radius:6px; min-width:58px; text-align:center; }
  .GET { background:rgba(16,185,129,.16); color:var(--em); }
  .POST { background:rgba(245,158,11,.16); color:var(--am); }
  .DELETE { background:rgba(244,63,94,.16); color:var(--ro); }
  .path { font-family:ui-monospace,monospace; font-size:13px; font-weight:600; color:#f8fafc; }
  .sum { color:var(--muted); font-size:12.5px; flex:1; min-width:180px; }
  .lock { font-size:11px; color:var(--am); border:1px solid rgba(245,158,11,.35); padding:2px 7px; border-radius:999px; }
  .try-btn { background:rgba(56,189,248,.16); color:var(--sky); border:1px solid rgba(56,189,248,.35); border-radius:8px; padding:4px 10px; font-size:11.5px; font-weight:600; cursor:pointer; }
  .try-btn:hover { background:rgba(56,189,248,.28); }
  pre { margin:0; padding:12px 16px; background:#070c17; border-top:1px solid var(--border); font-size:11.5px; color:#a5f3fc; overflow-x:auto; max-height:280px; }
</style>
</head>
<body>
<header>
  <div>
    <h1>AetherCast API Explorer <span class="badge" id="ver">OpenAPI 3.1.0</span></h1>
    <div class="sub">Zero-CDN interactive documentation served directly from your self-hosted Rust binary.</div>
  </div>
  <a class="btn" href="/api/openapi.json" target="_blank" rel="noopener">Download openapi.json</a>
</header>
<main>
  <input class="search" id="filter" placeholder="Filter endpoints (e.g. weather, card, config, ha, metrics)..." />
  <div id="list">Loading /api/openapi.json...</div>
</main>
<script>
(async () => {
  const res = await fetch('/api/openapi.json');
  const spec = await res.json();
  document.getElementById('ver').textContent = 'v' + (spec.info?.version || '') + ' · OpenAPI ' + spec.openapi;
  const listEl = document.getElementById('list');
  const groups = {};
  for (const [path, ops] of Object.entries(spec.paths || {})) {
    for (const [method, meta] of Object.entries(ops)) {
      const tag = (meta.tags && meta.tags[0]) || 'General';
      (groups[tag] ||= []).push({ path, method: method.toUpperCase(), meta });
    }
  }
  function render(q) {
    listEl.innerHTML = '';
    const needle = (q || '').toLowerCase().trim();
    for (const [tag, items] of Object.entries(groups)) {
      const filtered = items.filter(i => !needle || i.path.toLowerCase().includes(needle) || (i.meta.summary || '').toLowerCase().includes(needle) || tag.toLowerCase().includes(needle));
      if (!filtered.length) continue;
      const h = document.createElement('div');
      h.className = 'tag';
      h.textContent = tag;
      listEl.appendChild(h);
      for (const item of filtered) {
        const card = document.createElement('div');
        card.className = 'ep';
        const head = document.createElement('div');
        head.className = 'ep-head';
        const m = document.createElement('span');
        m.className = 'm ' + item.method;
        m.textContent = item.method;
        const p = document.createElement('span');
        p.className = 'path';
        p.textContent = item.path;
        const s = document.createElement('span');
        s.className = 'sum';
        s.textContent = item.meta.summary || '';
        head.append(m, p, s);
        if (item.meta.security && item.meta.security.length) {
          const lk = document.createElement('span');
          lk.className = 'lock';
          lk.textContent = 'Bearer (optional)';
          head.append(lk);
        }
        if (item.method === 'GET' && !item.path.includes('{') && !item.path.endsWith('/docs')) {
          const btn = document.createElement('button');
          btn.className = 'try-btn';
          btn.textContent = 'Try It';
          let pre = null;
          btn.onclick = async () => {
            if (!pre) { pre = document.createElement('pre'); card.appendChild(pre); }
            pre.textContent = 'GET ' + item.path + ' ...';
            try {
              const r = await fetch(item.path);
              const txt = await r.text();
              try { pre.textContent = 'HTTP ' + r.status + '\n' + JSON.stringify(JSON.parse(txt), null, 2); }
              catch { pre.textContent = 'HTTP ' + r.status + '\n' + txt.slice(0, 4000); }
            } catch (err) { pre.textContent = String(err); }
          };
          head.append(btn);
        }
        card.appendChild(head);
        listEl.appendChild(card);
      }
    }
  }
  render('');
  document.getElementById('filter').addEventListener('input', e => render(e.target.value));
})();
</script>
</body>
</html>
"##
}
