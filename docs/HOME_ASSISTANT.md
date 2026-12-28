# Home Assistant, Prometheus & E-Ink Cards Guide

AetherCast v5.0 ships with first-class self-hosted observability and smart-home endpoints — **zero API keys, zero cloud dependency**.

## 1. Zero-Config MQTT Auto-Discovery (Recommended for Home Assistant)

Start the Docker container with `AETHERCAST_MQTT_URL`:

```bash
docker run -d --name aethercast -p 8787:8787 \
  -e AETHERCAST_MQTT_URL="mqtt://user:pass@homeassistant.local:1883" \
  -e AETHERCAST_MQTT_PREFIX="homeassistant" \
  -e AETHERCAST_MQTT_INTERVAL_MIN="15" \
  -v aethercast_data:/data \
  ghcr.io/gzynyu/aethercast:latest
```

AetherCast automatically publishes retained Home Assistant discovery configs for each monitored city:
- `Temperature`, `Feels Like`, `Model Spread` (`P90–P10`), `Model Consensus %`, `Precipitation Probability`, `Wind Speed`, `Condition`, `METAR Assimilation Delta`, and `Active Alerts`.

## 2. REST API / HACS Custom Component

- Normalized HA endpoint: `GET /api/ha/weather/{city_id}`
- HACS-compatible integration blueprint: [`integrations/homeassistant/`](../integrations/homeassistant/)

## 3. Dynamic SVG & 1-Bit E-Ink PNG Weather Cards (GitHub README, TRMNL & ESPHome)

- **Dark Obsidian card (680×240 SVG)**: `GET /api/card/city-london.svg?theme=dark&units=metric`
- **Monochrome E-Ink card (800×480 SVG)**: `GET /api/card/city-london.svg?theme=eink&units=metric`
- **True 1-Bit Floyd-Steinberg Dithered PNG (800×480, pure-Rust `resvg`)**:
  - `GET /api/card/city-london.png?theme=eink&units=metric` (defaults to `dither=1bit` for `theme=eink`)
  - Or `GET /api/card/city-london?format=png&theme=dark&dither=none` for full-color PNG
- Switch to Fahrenheit/mph with `&units=imperial`.
- Ready-to-flash hardware templates live in [`integrations/eink/`](../integrations/eink/):
  - [`esphome-aethercast-eink.yaml`](../integrations/eink/esphome-aethercast-eink.yaml) (Waveshare 7.5" 800×480)
  - [`trmnl-plugin.json`](../integrations/eink/trmnl-plugin.json) (TRMNL polling plugin)

## 3b. Best Outdoor Weather Window API

- `GET /api/window/{city_id}?activity=hiking&hours=3&days=5`
- Supported activities: `hiking`, `cycling`, `running`, `stargazing`, `photography`, `sailing`, `drone_flight`, `outdoor_dining`.

## 4. Prometheus & Grafana

Add this scrape job to `prometheus.yml`:

```yaml
scrape_configs:
  - job_name: aethercast
    scrape_interval: 5m
    static_configs:
      - targets: ["aethercast:8787"]
```

Import [`docs/grafana-dashboard.json`](grafana-dashboard.json) into Grafana to visualize fused temperatures, P10–P90 CQR uncertainty bands, inter-model divergence, METAR assimilation deltas, and provider latency.
