# AetherCast · Weather Visualizer v2.0

**多源气象数据智能融合、可信度回测与全端可视化平台**（原 Java Swing 三源天气系统的全面强化重构版）。

## 核心特性

- **全端统一架构**：一套 Rust 核心引擎（`weather-core`）+ 一套 React 19 / TypeScript UI，支持：
  - **原生桌面端（Tauri v2）**：直接静态内嵌核心引擎（零外部服务端进程），支持 macOS 菜单栏 / 系统托盘实时融合温度、原生通知、离线 SQLite 缓存。
  - **Web / PWA 全栈端（Axum + SSE）**：支持渐进式流式融合推送与一键 Docker Compose 部署。
  - **移动端适配**：响应式底部导航 + PWA 离线安装 + Tauri v2 Mobile 工程就绪。
- **免 Key 开箱即用 + 插件化扩展**：
  - 默认内置 6 大独立免 Key 源：**ECMWF IFS、NOAA GFS、DWD ICON、JMA GSM/MSM、CMC GEM、MET Norway** + Open-Meteo AQI/Geocoding/Elevation + **RainViewer 全球实时降水雷达** + **NOAA/NWS 官方预警** + **METAR 机场地面站实况**。
  - 热插拔支持 **OpenWeatherMap**、**WeatherAPI.com**、**和风天气 QWeather**（可在设置页随时填写 Key 启用）。
- **四阶段稳健融合引擎**：
  1. 海拔气温递减率修正（$-6.5\,^\circ\text{C/km}$）、PCHIP 保形单调插值、物理边界 + MAD 离群检测。
  2. 动态加权 Huber M-估计、风向风速 $(u, v)$ 矢量融合（消除 $359^\circ/1^\circ$ 环绕陷阱）、零膨胀双阶段降水建模、灾害保全离散天气投票。
  3. 实时 P10–P90 置信带、共识度评分（0–100%）、多源分歧预警，以及 **v1 原版中位数 vs v2 动态融合实时对比开关**。
  4. **严格因果在线历史回测实验室**：拉取真实多模型历史预报 vs ERA5 实况真值，量化对比 MAE / RMSE / Bias / Brier Score，输出 24 小时系统偏差热力图，并通过 Hedge 乘性权重更新自动写回 SQLite。
- **出行与活动气象决策台（零幻觉确定性引擎）**：直连 6 源融合逐小时预报，支持全球任意地点临时查询（无需先收藏）、未来 7 天任意日期与时段筛选、6 类户外/通勤活动四维量化评分、早/午/晚三时段拆解、穿衣装备与风险分歧清单，以及未来 72 小时最佳窗口推荐。

## 快速运行

### 1. 原生桌面端（Tauri v2，推荐首选）
```bash
npm run dev:desktop
# 打包原生 macOS .app / .dmg 安装包
npm run build:desktop
```

### 2. Web 全栈模式（Axum + React）
```bash
# 先构建前端静态包，再启动一体化 Web 服务（访问 http://127.0.0.1:8787）
npm run build:web
npm run dev:server
```

### 3. Docker 一键部署
```bash
docker compose up -d --build
```

### 4. 运行核心算法与工程测试
```bash
npm run test:all
```
