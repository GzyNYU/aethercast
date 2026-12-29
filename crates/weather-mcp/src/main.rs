use anyhow::Result;
use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    routing::{get, post},
    Extension, Json, Router,
};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use weather_core::types::{RouteWeatherRequest, TripPlanRequest};
use weather_core::WeatherEngine;

const BENCHMARKS_MD: &str = include_str!("../../../docs/BENCHMARKS.md");
const METHODOLOGY_MD: &str = include_str!("../../../docs/METHODOLOGY.md");
const WEATHER_CARD_HTML: &str = include_str!("../assets/weather-card.html");
const UI_CARD_URI: &str = "ui://aethercast/weather-card.html";

fn resources_schema() -> Value {
    json!({
        "resources": [
            {
                "uri": UI_CARD_URI,
                "name": "AetherCast Interactive Weather Card",
                "description": "Self-contained SEP-1865 MCP App rendering multi-model spaghetti curves, P10–P90 CQR uncertainty bands, route corridor risks, and ERA5 backtest charts.",
                "mimeType": "text/html;profile=mcp-app",
                "_meta": { "ui": { "prefersBorder": false } }
            },
            {
                "uri": "weather://benchmarks/latest",
                "name": "Global 12-City ERA5 Benchmark",
                "description": "Latest automated 12-city comparison of AetherCast fusion vs ECMWF IFS, ECMWF AIFS (AI), NOAA GFS, DWD ICON, JMA GSM & CMC GEM.",
                "mimeType": "text/markdown"
            },
            {
                "uri": "weather://methodology",
                "name": "AetherCast Fusion Methodology",
                "description": "Detailed math specification of MAD outlier gating, Huber fusion, 24h Fourier diurnal bias, lead-time AI/physics tilt & CQR calibration.",
                "mimeType": "text/markdown"
            }
        ]
    })
}

fn prompts_schema() -> Value {
    json!({
        "prompts": [
            {
                "name": "daily_weather_briefing",
                "description": "Generate an executive daily briefing with model agreement, ensemble spread, and outdoor comfort guidance.",
                "arguments": [{ "name": "city", "description": "City name", "required": true }]
            },
            {
                "name": "commute_hazard_check",
                "description": "Evaluate driving or cycling route weather hazards between two locations.",
                "arguments": [
                    { "name": "origin", "description": "Starting location", "required": true },
                    { "name": "destination", "description": "Destination location", "required": true }
                ]
            },
            {
                "name": "model_accuracy_audit",
                "description": "Compare AI (ECMWF AIFS) vs physics NWP accuracy over ERA5 truth for a city.",
                "arguments": [{ "name": "city", "description": "City name", "required": true }]
            }
        ]
    })
}

fn tools_schema() -> Value {
    json!({
        "tools": [
            {
                "name": "get_weather_forecast",
                "description": "Fetch AetherCast 7-source fused forecast (6 NWP + ECMWF AIFS AI + MET Norway) plus 51-member ECMWF IFS ensemble spread and WBGT heat-stress index for any global location.",
                "annotations": {
                    "title": "Get Fused Weather Forecast",
                    "readOnlyHint": true,
                    "destructiveHint": false,
                    "idempotentHint": true,
                    "openWorldHint": true
                },
                "_meta": {
                    "ui": { "resourceUri": UI_CARD_URI },
                    "ui/resourceUri": UI_CARD_URI
                },
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "City or place name (e.g. 'London', 'Tokyo', 'Manhattan, New York')" },
                        "days": { "type": "integer", "minimum": 1, "maximum": 7, "default": 5 }
                    },
                    "required": ["query"]
                }
            },
            {
                "name": "run_model_backtest",
                "description": "Run strictly causal ERA5 backtesting comparing v2 Huber+harmonic fusion, v1 median baseline, ECMWF AIFS (AI), and physical NWP models, including Day 1-5 lead-time skill decay curves.",
                "annotations": {
                    "title": "Run ERA5 Model Backtest",
                    "readOnlyHint": true,
                    "destructiveHint": false,
                    "idempotentHint": true,
                    "openWorldHint": true
                },
                "_meta": {
                    "ui": { "resourceUri": UI_CARD_URI },
                    "ui/resourceUri": UI_CARD_URI
                },
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "City name to backtest" },
                        "days": { "type": "integer", "minimum": 4, "maximum": 14, "default": 7 }
                    },
                    "required": ["query"]
                }
            },
            {
                "name": "plan_trip_weather",
                "description": "Deterministic zero-hallucination trip & activity weather scoring (0-100) with best time windows, risk flags, and packing checklist.",
                "annotations": {
                    "title": "Plan Trip Weather",
                    "readOnlyHint": true,
                    "destructiveHint": false,
                    "idempotentHint": true,
                    "openWorldHint": true
                },
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Destination city or place" },
                        "target_date": { "type": "string", "description": "YYYY-MM-DD (empty for today)", "default": "" },
                        "activity": {
                            "type": "string",
                            "enum": ["city_walk", "running_cycling", "camping_hiking", "photography", "commute_drive", "outdoor_dining"],
                            "default": "city_walk"
                        },
                        "time_window": {
                            "type": "string",
                            "enum": ["daytime", "morning", "afternoon", "evening", "all_24h"],
                            "default": "daytime"
                        }
                    },
                    "required": ["query"]
                }
            },
            {
                "name": "get_route_weather",
                "description": "Evaluate corridor weather hazards along a driving or cycling route (OSRM geometry + 6 ETA-aligned Open-Meteo waypoints).",
                "annotations": {
                    "title": "Get Route Corridor Weather",
                    "readOnlyHint": true,
                    "destructiveHint": false,
                    "idempotentHint": true,
                    "openWorldHint": true
                },
                "_meta": {
                    "ui": { "resourceUri": UI_CARD_URI },
                    "ui/resourceUri": UI_CARD_URI
                },
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "origin": { "type": "string" },
                        "destination": { "type": "string" },
                        "depart_in_hours": { "type": "integer", "minimum": 0, "maximum": 48, "default": 0 },
                        "mode": { "type": "string", "enum": ["driving", "cycling"], "default": "driving" }
                    },
                    "required": ["origin", "destination"]
                }
            },
            {
                "name": "get_pro_atmosphere",
                "description": "Vertical atmospheric sounding (1000-300 hPa), 0C freezing level, LCL cloud base, CAPE, aviation flight category (VFR/MVFR/IFR/LIFR), stargazing score, NOAA SWPC aurora Kp & marine swell/waves.",
                "annotations": {
                    "title": "Get Pro Atmospheric Sounding & Aurora",
                    "readOnlyHint": true,
                    "destructiveHint": false,
                    "idempotentHint": true,
                    "openWorldHint": true
                },
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "City or coastal location" }
                    },
                    "required": ["query"]
                }
            },
            {
                "name": "find_best_weather_window",
                "description": "Scan up to 7 days of multi-model consensus forecasts to rank the top 3 optimal non-overlapping outdoor weather windows for hiking, cycling, running, stargazing, photography, sailing, drone_flight, or outdoor_dining.",
                "annotations": {
                    "title": "Find Best Outdoor Weather Windows",
                    "readOnlyHint": true,
                    "destructiveHint": false,
                    "idempotentHint": true,
                    "openWorldHint": true
                },
                "_meta": {
                    "ui": { "resourceUri": UI_CARD_URI },
                    "ui/resourceUri": UI_CARD_URI
                },
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "City or place name" },
                        "activity": {
                            "type": "string",
                            "enum": ["hiking", "cycling", "running", "stargazing", "photography", "sailing", "drone_flight", "outdoor_dining"],
                            "default": "hiking"
                        },
                        "duration_hours": { "type": "integer", "minimum": 1, "maximum": 8, "default": 3 },
                        "days": { "type": "integer", "minimum": 1, "maximum": 7, "default": 5 }
                    },
                    "required": ["query"]
                }
            },
            {
                "name": "compare_cities_weather",
                "description": "Compare 2 to 5 global cities side-by-side with fused temperatures, P10–P90 uncertainty ranges, precipitation probabilities, wind speeds, model consensus scores, and multi-day outlooks.",
                "annotations": {
                    "title": "Compare Cities Weather",
                    "readOnlyHint": true,
                    "destructiveHint": false,
                    "idempotentHint": true,
                    "openWorldHint": true
                },
                "_meta": {
                    "ui": { "resourceUri": UI_CARD_URI },
                    "ui/resourceUri": UI_CARD_URI
                },
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "cities": {
                            "type": "array",
                            "items": { "type": "string" },
                            "minItems": 2,
                            "maxItems": 5,
                            "description": "2 to 5 city or place names to compare"
                        },
                        "days": { "type": "integer", "minimum": 1, "maximum": 7, "default": 5 }
                    },
                    "required": ["cities"]
                }
            }
        ]
    })
}

async fn handle_request(engine: &WeatherEngine, req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id = req.get("id").cloned();

    // Notifications have no id and require no reply
    if id.is_none() || method == "notifications/initialized" {
        return None;
    }
    let id = id.unwrap();

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": {},
                    "resources": {},
                    "prompts": {}
                },
                "serverInfo": {
                    "name": "aethercast-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        })),
        "ping" => Some(json!({ "jsonrpc": "2.0", "id": id, "result": {} })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": tools_schema()
        })),
        "resources/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": resources_schema()
        })),
        "resources/read" => {
            let uri = req
                .get("params")
                .and_then(|p| p.get("uri"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            match uri {
                UI_CARD_URI => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "contents": [{
                            "uri": uri,
                            "mimeType": "text/html;profile=mcp-app",
                            "text": WEATHER_CARD_HTML,
                            "_meta": { "ui": { "prefersBorder": false } }
                        }]
                    }
                })),
                "weather://benchmarks/latest" => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": BENCHMARKS_MD }]
                    }
                })),
                "weather://methodology" => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": METHODOLOGY_MD }]
                    }
                })),
                _ => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32002, "message": format!("Resource not found: {uri}") }
                })),
            }
        }
        "prompts/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": prompts_schema()
        })),
        "prompts/get" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let pname = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let text = match pname {
                "daily_weather_briefing" => {
                    let city = args.get("city").and_then(|v| v.as_str()).unwrap_or("London");
                    format!("Call get_weather_forecast for '{city}' (days=3). Summarize temperature, P10–P90 spread, WBGT comfort, 51-member ensemble uncertainty, and any divergence alerts.")
                }
                "commute_hazard_check" => {
                    let orig = args.get("origin").and_then(|v| v.as_str()).unwrap_or("Boston");
                    let dest = args.get("destination").and_then(|v| v.as_str()).unwrap_or("New York");
                    format!("Call get_route_weather from '{orig}' to '{dest}'. Highlight the highest-risk waypoint, precipitation, crosswinds, and recommend whether to delay departure.")
                }
                "model_accuracy_audit" => {
                    let city = args.get("city").and_then(|v| v.as_str()).unwrap_or("Lhasa");
                    format!("Call run_model_backtest for '{city}' (days=7) and read weather://benchmarks/latest. Compare ECMWF AIFS (AI) vs physical NWP models and report v2 fusion skill gain.")
                }
                _ => {
                    return Some(json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": { "code": -32602, "message": format!("Unknown prompt: {pname}") }
                    }));
                }
            };
            Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "description": pname,
                    "messages": [{ "role": "user", "content": { "type": "text", "text": text } }]
                }
            }))
        }
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let tool = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let call_res = dispatch_tool(engine, tool, &args).await;
            match call_res {
                Ok(structured) => {
                    let text = serde_json::to_string_pretty(&structured).unwrap_or_default();
                    Some(json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": structured
                        }
                    }))
                }
                Err(err) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "isError": true,
                        "content": [{ "type": "text", "text": err.to_string() }]
                    }
                })),
            }
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {method}") }
        })),
    }
}

async fn dispatch_tool(engine: &WeatherEngine, name: &str, args: &Value) -> Result<Value> {
    match name {
        "get_weather_forecast" => {
            let query = args
                .get("query")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing required argument: query"))?;
            let days = args.get("days").and_then(|v| v.as_u64()).unwrap_or(5) as u8;
            let city = engine
                .search_cities(query, "en")
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| anyhow::anyhow!("City not found: {query}"))?;
            let rep = engine
                .fetch_fused_weather(&city, days.clamp(1, 7), false, None::<fn(_)>)
                .await?;
            let hourly_preview: Vec<Value> = rep
                .hourly
                .iter()
                .take(48)
                .map(|h| {
                    let models: Vec<f64> = h
                        .contributions
                        .iter()
                        .filter_map(|c| c.bias_adjusted_temp_c.or(c.raw_temp_c))
                        .collect();
                    json!({
                        "timestamp": h.timestamp,
                        "temp_c": h.temp_c,
                        "p10_c": h.temp_p10,
                        "p90_c": h.temp_p90,
                        "models": models,
                    })
                })
                .collect();
            Ok(json!({
                "kind": "forecast",
                "city": rep.city.name,
                "country": rep.city.country,
                "elevation_m": rep.city.elevation_m,
                "active_sources": rep.active_source_count,
                "current": {
                    "temp_c": rep.current.temp_c,
                    "p10_c": rep.current.temp_p10,
                    "p90_c": rep.current.temp_p90,
                    "feels_like_c": rep.current.feels_like_c,
                    "wbgt_c": rep.current.wbgt_c,
                    "humidity_pct": rep.current.humidity_pct,
                    "wind_speed_ms": rep.current.wind_speed_ms,
                    "precip_mm": rep.current.precip_mm,
                    "precip_prob_pct": rep.current.precip_prob_pct,
                    "condition": rep.current.condition.label_en,
                    "consensus_score": rep.current.consensus_score,
                    "n_eff": rep.current.effective_independent_sources,
                },
                "hourly_preview": hourly_preview,
                "metar": rep.metar_observation.as_ref().map(|m| json!({
                    "icao_id": m.icao_id,
                    "temp_c": m.temp_c,
                    "distance_km": m.distance_km,
                })),
                "nowcast_assimilation": rep.nowcast_assimilation,
                "ensemble": rep.ensemble.as_ref().map(|e| json!({
                    "model": e.model,
                    "members": e.member_count,
                    "now": e.hourly.first(),
                })),
                "daily": rep.daily,
                "divergence_alerts": rep.divergence_alerts,
            }))
        }
        "run_model_backtest" => {
            let query = args
                .get("query")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing required argument: query"))?;
            let days = args.get("days").and_then(|v| v.as_u64()).unwrap_or(7) as u8;
            let city = engine
                .search_cities(query, "en")
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| anyhow::anyhow!("City not found: {query}"))?;
            let _ = engine.add_city(city.clone())?;
            let bt = engine.run_backtest(&city.id, days.clamp(4, 14)).await?;
            Ok(json!({
                "kind": "backtest",
                "city": bt.city.name,
                "window": format!("{} -> {}", bt.start_date, bt.end_date),
                "ablation": bt.ablation,
                "leaderboard": bt.leaderboard,
                "lead_time_curves": bt.lead_time_curves,
            }))
        }
        "plan_trip_weather" => {
            let query = args
                .get("query")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing required argument: query"))?;
            let city = engine
                .search_cities(query, "en")
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| anyhow::anyhow!("Destination not found: {query}"))?;
            let plan = engine
                .plan_trip(TripPlanRequest {
                    city_id: None,
                    custom_city: Some(city),
                    target_date: args.get("target_date").and_then(|v| v.as_str()).unwrap_or("").into(),
                    activity: args.get("activity").and_then(|v| v.as_str()).unwrap_or("city_walk").into(),
                    time_window: args.get("time_window").and_then(|v| v.as_str()).unwrap_or("daytime").into(),
                })
                .await?;
            Ok(serde_json::to_value(plan)?)
        }
        "get_route_weather" => {
            let origin = args
                .get("origin")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing required argument: origin"))?;
            let destination = args
                .get("destination")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing required argument: destination"))?;
            let depart_in_hours = args.get("depart_in_hours").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
            let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("driving");
            let report = engine
                .plan_route_weather(RouteWeatherRequest {
                    origin_query: origin.into(),
                    destination_query: destination.into(),
                    depart_in_hours,
                    mode: mode.into(),
                })
                .await?;
            let mut val = serde_json::to_value(report)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert("kind".into(), json!("route"));
            }
            Ok(val)
        }
        "get_pro_atmosphere" => {
            let query = args
                .get("query")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing required argument: query"))?;
            let city = engine
                .search_cities(query, "en")
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| anyhow::anyhow!("Location not found: {query}"))?;
            let pro = engine.get_pro_atmosphere_for_city(&city).await?;
            Ok(serde_json::to_value(pro)?)
        }
        "find_best_weather_window" => {
            let query = args
                .get("query")
                .and_then(|v| v.as_str())
                .ok_or_else(|| anyhow::anyhow!("Missing required argument: query"))?;
            let activity = args
                .get("activity")
                .and_then(|v| v.as_str())
                .unwrap_or("hiking");
            let duration_hours = args
                .get("duration_hours")
                .and_then(|v| v.as_u64())
                .unwrap_or(3) as u8;
            let days = args.get("days").and_then(|v| v.as_u64()).unwrap_or(5) as u8;
            let city = engine
                .search_cities(query, "en")
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| anyhow::anyhow!("Location not found: {query}"))?;
            let report = engine
                .find_best_weather_windows_for_city(&city, activity, duration_hours, days)
                .await?;
            let mut val = serde_json::to_value(report)?;
            if let Some(obj) = val.as_object_mut() {
                obj.insert("kind".into(), json!("best_window"));
            }
            Ok(val)
        }
        "compare_cities_weather" => {
            let cities_raw = args
                .get("cities")
                .and_then(|v| v.as_array())
                .ok_or_else(|| anyhow::anyhow!("Missing required argument: cities (array of 2-5 names)"))?;
            let queries: Vec<&str> = cities_raw
                .iter()
                .filter_map(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .take(5)
                .collect();
            if queries.len() < 2 {
                return Err(anyhow::anyhow!("compare_cities_weather requires between 2 and 5 cities"));
            }
            let days = args.get("days").and_then(|v| v.as_u64()).unwrap_or(5).clamp(1, 7) as u8;
            let mut entries = Vec::with_capacity(queries.len());
            for q in queries {
                let city = engine
                    .search_cities(q, "en")
                    .await?
                    .into_iter()
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("City not found: {q}"))?;
                let rep = engine
                    .fetch_fused_weather(&city, days, false, None::<fn(_)>)
                    .await?;
                entries.push(json!({
                    "name": rep.city.name,
                    "country": rep.city.country,
                    "temp_c": rep.current.temp_c,
                    "p10_c": rep.current.temp_p10,
                    "p90_c": rep.current.temp_p90,
                    "feels_like_c": rep.current.feels_like_c,
                    "wind_speed_ms": rep.current.wind_speed_ms,
                    "precip_prob_pct": rep.current.precip_prob_pct,
                    "consensus_score": rep.current.consensus_score,
                    "condition": rep.current.condition.label_en,
                    "daily": rep.daily.iter().take(5).collect::<Vec<_>>(),
                }));
            }
            let warmest_city = entries
                .iter()
                .max_by(|a, b| {
                    a["temp_c"]
                        .as_f64()
                        .unwrap_or(f64::NEG_INFINITY)
                        .total_cmp(&b["temp_c"].as_f64().unwrap_or(f64::NEG_INFINITY))
                })
                .and_then(|v| v["name"].as_str())
                .unwrap_or("");
            let driest_city = entries
                .iter()
                .min_by(|a, b| {
                    a["precip_prob_pct"]
                        .as_f64()
                        .unwrap_or(f64::INFINITY)
                        .total_cmp(&b["precip_prob_pct"].as_f64().unwrap_or(f64::INFINITY))
                })
                .and_then(|v| v["name"].as_str())
                .unwrap_or("");
            Ok(json!({
                "kind": "compare_cities",
                "days": days,
                "warmest_city": warmest_city,
                "driest_city": driest_city,
                "cities": entries,
            }))
        }
        other => Err(anyhow::anyhow!("Unknown tool: {other}")),
    }
}

#[derive(Clone)]
struct McpHttpConfig {
    bearer_token: Option<String>,
    allowed_origins: Vec<String>,
}

fn is_origin_allowed(origin: &str, extra_allowed: &[String]) -> bool {
    let trimmed = origin.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lowered = trimmed.to_ascii_lowercase();
    if extra_allowed.iter().any(|a| a.eq_ignore_ascii_case(trimmed)) {
        return true;
    }
    for prefix in [
        "http://localhost",
        "https://localhost",
        "http://127.0.0.1",
        "https://127.0.0.1",
        "http://[::1]",
        "https://[::1]",
    ] {
        if lowered == prefix || lowered.starts_with(&format!("{prefix}:")) {
            return true;
        }
    }
    false
}

fn validate_mcp_http_headers(
    headers: &HeaderMap,
    cfg: &McpHttpConfig,
) -> std::result::Result<(), (StatusCode, &'static str)> {
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        if !is_origin_allowed(origin, &cfg.allowed_origins) {
            return Err((StatusCode::FORBIDDEN, "Forbidden Origin for MCP HTTP endpoint"));
        }
    }
    if let Some(ref token) = cfg.bearer_token {
        let ok = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|h| h == format!("Bearer {token}"));
        if !ok {
            return Err((StatusCode::UNAUTHORIZED, "Unauthorized: invalid or missing Bearer token"));
        }
    }
    Ok(())
}

async fn http_mcp_handler(
    State(engine): State<Arc<WeatherEngine>>,
    Extension(cfg): Extension<McpHttpConfig>,
    headers: HeaderMap,
    Json(req): Json<Value>,
) -> (StatusCode, Json<Value>) {
    if let Err((status, msg)) = validate_mcp_http_headers(&headers, &cfg) {
        return (status, Json(json!({ "error": msg })));
    }
    match handle_request(&engine, &req).await {
        Some(resp) => (StatusCode::OK, Json(resp)),
        None => (StatusCode::ACCEPTED, Json(json!({ "ok": true }))),
    }
}

fn build_mcp_router(engine: Arc<WeatherEngine>, bearer_token: Option<String>) -> Router {
    let allowed_origins = std::env::var("AETHERCAST_MCP_ALLOWED_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    let cfg = McpHttpConfig {
        bearer_token: bearer_token.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        allowed_origins,
    };
    Router::new()
        .route("/health", get(|| async { Json(json!({ "ok": true, "server": "aethercast-mcp", "version": env!("CARGO_PKG_VERSION") })) }))
        .route("/mcp", post(http_mcp_handler))
        .layer(Extension(cfg))
        .with_state(engine)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let engine = Arc::new(WeatherEngine::new_in_memory()?);

    // Optional Streamable HTTP mode: `aethercast-mcp --http 127.0.0.1:8788`
    if let Some(pos) = args.iter().position(|a| a == "--http") {
        let addr_str = args.get(pos + 1).map(String::as_str).unwrap_or("127.0.0.1:8788");
        let addr: SocketAddr = addr_str.parse()?;
        let token = std::env::var("AETHERCAST_MCP_TOKEN").ok();
        let app = build_mcp_router(engine, token);
        let listener = tokio::net::TcpListener::bind(addr).await?;
        eprintln!("aethercast-mcp Streamable HTTP listening on http://{addr}/mcp");
        axum::serve(listener, app).await?;
        return Ok(());
    }

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            let err = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": "Parse error" }
            });
            writeln!(stdout, "{}", err)?;
            stdout.flush()?;
            continue;
        };
        if let Some(resp) = handle_request(&engine, &req).await {
            writeln!(stdout, "{}", resp)?;
            stdout.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mcp_initialize_resources_prompts_and_tools() {
        let engine = WeatherEngine::new_in_memory().unwrap();
        let init = handle_request(&engine, &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }))
            .await
            .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "aethercast-mcp");
        assert!(init["result"]["capabilities"].get("resources").is_some());
        assert!(init["result"]["capabilities"].get("prompts").is_some());

        let notif = handle_request(&engine, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await;
        assert!(notif.is_none());

        let list = handle_request(&engine, &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
            .await
            .unwrap();
        let tools = list["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 7);
        assert_eq!(tools[0]["_meta"]["ui"]["resourceUri"], UI_CARD_URI);
        assert!(tools.iter().any(|t| t["name"] == "find_best_weather_window"));
        let cmp_tool = tools
            .iter()
            .find(|t| t["name"] == "compare_cities_weather")
            .expect("compare_cities_weather tool missing");
        assert_eq!(cmp_tool["_meta"]["ui"]["resourceUri"], UI_CARD_URI);
        for tool in tools {
            assert_eq!(tool["annotations"]["readOnlyHint"], true);
            assert_eq!(tool["annotations"]["destructiveHint"], false);
        }

        let rlist = handle_request(&engine, &json!({ "jsonrpc": "2.0", "id": 3, "method": "resources/list" }))
            .await
            .unwrap();
        assert_eq!(rlist["result"]["resources"].as_array().unwrap().len(), 3);

        let uiread = handle_request(
            &engine,
            &json!({ "jsonrpc": "2.0", "id": 33, "method": "resources/read", "params": { "uri": UI_CARD_URI } }),
        )
        .await
        .unwrap();
        assert_eq!(uiread["result"]["contents"][0]["mimeType"], "text/html;profile=mcp-app");
        assert!(uiread["result"]["contents"][0]["text"].as_str().unwrap().contains("AetherCast Weather Card"));

        let rread = handle_request(
            &engine,
            &json!({ "jsonrpc": "2.0", "id": 4, "method": "resources/read", "params": { "uri": "weather://benchmarks/latest" } }),
        )
        .await
        .unwrap();
        assert!(rread["result"]["contents"][0]["text"].as_str().unwrap().contains("Benchmark"));

        let plist = handle_request(&engine, &json!({ "jsonrpc": "2.0", "id": 5, "method": "prompts/list" }))
            .await
            .unwrap();
        assert_eq!(plist["result"]["prompts"].as_array().unwrap().len(), 3);

        let pget = handle_request(
            &engine,
            &json!({ "jsonrpc": "2.0", "id": 6, "method": "prompts/get", "params": { "name": "daily_weather_briefing", "arguments": { "city": "Tokyo" } } }),
        )
        .await
        .unwrap();
        assert!(pget["result"]["messages"][0]["content"]["text"].as_str().unwrap().contains("Tokyo"));

        let bad = handle_request(
            &engine,
            &json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "nonexistent", "arguments": {} } }),
        )
        .await
        .unwrap();
        assert_eq!(bad["result"]["isError"], true);
    }

    #[test]
    fn test_mcp_http_origin_and_bearer_guard() {
        let cfg = McpHttpConfig {
            bearer_token: Some("topsecret".into()),
            allowed_origins: vec!["https://trusted.example".into()],
        };

        // Disallowed Origin -> 403
        let mut h_evil = HeaderMap::new();
        h_evil.insert(header::ORIGIN, "https://evil.example".parse().unwrap());
        h_evil.insert(header::AUTHORIZATION, "Bearer topsecret".parse().unwrap());
        assert_eq!(validate_mcp_http_headers(&h_evil, &cfg).unwrap_err().0, StatusCode::FORBIDDEN);

        // Allowed localhost Origin but missing Bearer -> 401
        let mut h_unauth = HeaderMap::new();
        h_unauth.insert(header::ORIGIN, "http://127.0.0.1:5173".parse().unwrap());
        assert_eq!(
            validate_mcp_http_headers(&h_unauth, &cfg).unwrap_err().0,
            StatusCode::UNAUTHORIZED
        );

        // Allowed localhost Origin + valid Bearer -> Ok
        let mut h_ok = HeaderMap::new();
        h_ok.insert(header::ORIGIN, "http://localhost:3000".parse().unwrap());
        h_ok.insert(header::AUTHORIZATION, "Bearer topsecret".parse().unwrap());
        assert!(validate_mcp_http_headers(&h_ok, &cfg).is_ok());

        // Explicitly allowlisted origin + valid Bearer -> Ok
        let mut h_allow = HeaderMap::new();
        h_allow.insert(header::ORIGIN, "https://trusted.example".parse().unwrap());
        h_allow.insert(header::AUTHORIZATION, "Bearer topsecret".parse().unwrap());
        assert!(validate_mcp_http_headers(&h_allow, &cfg).is_ok());
    }
}
