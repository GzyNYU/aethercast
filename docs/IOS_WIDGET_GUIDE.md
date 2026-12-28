# iOS WidgetKit, TestFlight & App Store Guide

AetherCast writes a compact `widget_snapshot.json` file into the app data directory after every forecast refresh (including `metarDeltaC` when METAR nowcast assimilation is active).

## 1. Adding the Widget Extension in Xcode

1. Open `apps/desktop/src-tauri/gen/apple/aethercast-desktop.xcodeproj` in Xcode.
2. Select **File → New → Target → Widget Extension**, name it `AetherCastWidget`.
3. Enable **App Groups** (`group.com.aethercast.weathervisualizer`) on both `aethercast-desktop_iOS` and `AetherCastWidget`.
4. Replace the generated widget Swift file with [AetherCastWidget.swift](../apps/desktop/src-tauri/gen/apple/WidgetBlueprint/AetherCastWidget.swift) — supports **Small**, **Medium**, **Lock Screen Rectangular**, **Lock Screen Circular Gauge**, and **Inline** families.

## 2. Shared Snapshot Schema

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
  "metarDeltaC": -0.4,
  "updatedAtEpoch": 1798312587
}
```

## 3. TestFlight & App Store Connect Checklist

1. Enroll in the Apple Developer Program (\$99/year) and configure Team signing in Xcode.
2. Bump marketing version (`5.0.0`) & build number, then archive:
   ```bash
   npm --prefix apps/desktop run tauri ios build -- --export-method app-store-connect
   ```
3. Upload the `.ipa` via **Xcode Organizer** or **Apple Transporter**.
4. In App Store Connect:
   - Privacy Policy URL: `https://gzynyu.github.io/aethercast/privacy.html`
   - Support URL: `https://gzynyu.github.io/aethercast/support.html`
   - App Privacy declaration: **Data Not Collected** (optional foreground location only for on-device weather lookups; zero accounts, ads, or analytics SDKs).
   - Add a `PrivacyInfo.xcprivacy` declaring `NSPrivacyTracking: false` and standard UserDefaults/FileTimestamp reasons if prompted.
