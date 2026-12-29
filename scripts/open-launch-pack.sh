#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

SETTINGS_URL="https://github.com/GzyNYU/aethercast/settings"
HN_URL="https://news.ycombinator.com/submitlink?u=https%3A%2F%2Fgithub.com%2FGzyNYU%2Faethercast&t=Show%20HN%3A%20AetherCast%20%E2%80%93%20Open-source%20Rust%2FWASM%20weather%20fusion%20with%20Home%20Assistant%2C%20E-Ink%2C%20OpenAPI%203.1%20%26%20MCP%20App"
SELFHOSTED_URL="https://www.reddit.com/r/selfhosted/submit?title=AetherCast%20v5.2%20%E2%80%93%20Self-hosted%20zero-key%20weather%20fusion%20with%20OpenAPI%203.1%2C%20Home%20Assistant%20MQTT%2C%201-bit%20E-Ink%20PNG%20%26%20MCP%20App"
HA_URL="https://www.reddit.com/r/homeassistant/submit?title=AetherCast%20v5.2%20%E2%80%93%20Multi-model%20weather%20fusion%20with%20MQTT%20Auto-Discovery%2C%201-bit%20E-Ink%20PNG%20cards%20%26%20multi-var%20METAR%20assimilation"
X_URL="https://twitter.com/intent/tweet?text=Shipped%20AetherCast%20v5.2%20%E2%80%94%20open-source%20(MIT)%20Rust%2FWASM%20weather%20fusion.%0A%E2%80%A2%200.518%C2%B0C%20MAE%20vs%20ERA5%20(-16.2%25%20vs%20ECMWF%20IFS)%0A%E2%80%A2%20Out-of-sample%20%2B6h%20METAR%20(n%3D95)%3A%201.20%C2%B0C%20(%231%20global)%0A%E2%80%A2%20OpenAPI%203.1%20%2Fapi%2Fdocs%20%2B%201-bit%20E-Ink%20PNG%20%2B%20MCP%20App%0Ahttps%3A%2F%2Fgithub.com%2FGzyNYU%2Faethercast"

open -a Safari "$SETTINGS_URL" "$SELFHOSTED_URL" "$HA_URL" "$HN_URL" "$X_URL"
open -R "$REPO_DIR/docs/assets/social-preview.png"

echo "Opened Safari v5.2 launch pack and Finder at $REPO_DIR/docs/assets/"