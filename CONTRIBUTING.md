# Contributing to AetherCast

Thank you for your interest in contributing! AetherCast is an open-source, MIT-licensed weather fusion platform built with **Rust + Tauri v2 + React 19**.

## Local Development Setup

### Prerequisites
- **Node.js 22+** and `npm`
- **Rust (stable)** with `clippy`
- **Platform extras:**
  - macOS: Xcode Command Line Tools (full Xcode for iOS builds)
  - Windows: Visual Studio Build Tools (C++) + WebView2 (pre-installed on Win 10/11)
  - Linux: `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf pkg-config libssl-dev`

### Common Commands
```bash
# Install frontend deps
npm --prefix apps/web ci
npm --prefix apps/desktop ci

# Web full-stack dev
npm run build:web
npm run dev:server

# Desktop dev (Tauri v2)
npm run dev:desktop

# iOS simulator dev (macOS + Xcode)
npm run dev:ios
```

## Verification Before Opening a PR

Please make sure all checks pass cleanly:

```bash
npm --prefix apps/web run build
cargo clippy --workspace --all-targets -- -D warnings
AETHERCAST_DISABLE_KEYRING=1 cargo test --workspace
node tests/e2e/smoke.mjs
```

## Architectural Guidelines
- Keep **all meteorological math & provider logic** inside `crates/weather-core` so desktop, mobile, and Web/Axum share one engine.
- Gate desktop-only crates/APIs (tray, global shortcut, updater, keyring) with `#[cfg(desktop)]` / `#[cfg(not(any(target_os = "ios", target_os = "android")))]`.
- Do not commit secrets, API keys, or updater private keys.
- Prefer zero-key open data sources with proper attribution in `README.md`, `AboutModal.tsx`, and `docs/support.html`.

## License
By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
