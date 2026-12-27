# @gzynyu/aethercast-mcp

Zero-install Node launcher for the **AetherCast v4.0.0 MCP Server**.

## Usage (stdio)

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

## Streamable HTTP Mode

```bash
npx -y @gzynyu/aethercast-mcp --http 127.0.0.1:8788
```

Provides **4 tools** (`get_weather_forecast`, `run_model_backtest`, `plan_trip_weather`, `get_route_weather`), **2 resources** (`weather://benchmarks/latest`, `weather://methodology`), and **3 prompts** (`daily_weather_briefing`, `commute_hazard_check`, `model_accuracy_audit`).
