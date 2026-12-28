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

## 3. Dynamic SVG Weather Cards (GitHub README & E-Ink Displays)

- **Dark Obsidian card (680×240)**: `GET /api/card/city-london.svg?theme=dark&units=metric`
- **Monochrome E-Ink card (800×480 for TRMNL / Kindle / ESP32)**: `GET /api/card/city-london.svg?theme=eink&units=metric`
- Switch to Fahrenheit/mph with `&units=imperial`.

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
