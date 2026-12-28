# Multi-stage production Dockerfile: Web PWA + REST/SSE Server + CLI + MCP Server
FROM node:22-alpine AS web-builder
WORKDIR /app/apps/web
COPY apps/web/package*.json ./
RUN npm ci
COPY apps/web ./
RUN npm run build

FROM rust:latest AS rust-builder
WORKDIR /app
RUN apt-get update && apt-get install -y pkg-config libssl-dev libdbus-1-dev && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY docs/BENCHMARKS.md docs/METHODOLOGY.md ./docs/
# Exclude desktop & wasm crates inside headless Linux container
RUN sed -i '/apps\/desktop\/src-tauri/d; /crates\/weather-wasm/d' Cargo.toml && \
    cargo build --release -p weather-server -p weather-cli -p weather-mcp

FROM debian:bookworm-slim AS runtime
WORKDIR /app
RUN apt-get update && apt-get install -y ca-certificates fonts-dejavu-core && rm -rf /var/lib/apt/lists/*
COPY --from=rust-builder /app/target/release/weather-server /usr/local/bin/weather-server
COPY --from=rust-builder /app/target/release/aethercast /usr/local/bin/aethercast
COPY --from=rust-builder /app/target/release/aethercast-mcp /usr/local/bin/aethercast-mcp
COPY --from=web-builder /app/apps/web/dist /app/static
ENV BIND_HOST=0.0.0.0
ENV PORT=8787
ENV AETHERCAST_STATIC_DIR=/app/static
ENV AETHERCAST_DB_PATH=/data/weather_v2.db
ENV AETHERCAST_DISABLE_KEYRING=1
VOLUME ["/data"]
EXPOSE 8787
CMD ["weather-server"]
