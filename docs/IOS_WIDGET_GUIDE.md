# iOS WidgetKit Extension Guide

AetherCast writes a compact `widget_snapshot.json` file into the app data directory after every forecast refresh.

## Adding the Widget Extension in Xcode

1. Open `apps/desktop/src-tauri/gen/apple/aethercast-desktop.xcodeproj` in Xcode.
2. Select **File → New → Target → Widget Extension**, name it `AetherCastWidget`.
3. Enable **App Groups** (`group.com.aethercast.weathervisualizer`) on both `aethercast-desktop_iOS` and `AetherCastWidget`.
4. Replace the generated widget Swift file with [AetherCastWidget.swift](../apps/desktop/src-tauri/gen/apple/WidgetBlueprint/AetherCastWidget.swift).
5. Build & run on simulator or device (supports **Small**, **Medium**, **Lock Screen Rectangular**, and **Inline** families).

## Shared Snapshot Schema

```json
{
  "cityName": "London",
  "tempC": 11.4,
  "p10C": 10.1,
  "p90C": 12.8,
  "condition": "Partly Cloudy",
  "consensusPct": 88,
  "precipProbPct": 20,
  "wbgtC": 9.8,
  "updatedAtEpoch": 1798312587
}
```
