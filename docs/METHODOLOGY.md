# AetherCast Fusion & Verification Methodology

**Version:** 2.4.0 · **Engine:** `crates/weather-core` (Rust)

AetherCast is an open-source, local-first, white-box multi-source weather fusion platform combining **6 physical Numerical Weather Prediction (NWP) models**, **1 operational deep-learning model (`ECMWF AIFS`)**, and the **51-member `ECMWF IFS` ensemble** — verified causally against **ERA5 reanalysis truth** and **Open-Meteo Previous Runs**.

---

## 1. Data Ingestion & Request Coalescing

| Source | Provider ID | Type | Resolution / Notes |
| :--- | :--- | :--- | :--- |
| ECMWF IFS | `open_meteo_ecmwf` | Physical NWP | Global 0.25°, gold-standard medium-range baseline |
| **ECMWF AIFS** | `open_meteo_aifs` | **AI / GNN** | `ecmwf_aifs025_single`, graph neural network global forecast |
| NOAA GFS | `open_meteo_gfs` | Physical NWP | Seamless US global model |
| DWD ICON | `open_meteo_icon` | Physical NWP | Non-hydrostatic icosahedral model |
| JMA GSM/MSM | `open_meteo_jma` | Physical NWP | East Asia & western Pacific specialist |
| CMC GEM | `open_meteo_gem` | Physical NWP | Canadian multiscale global model |
| MET Norway | `met_norway` | Physical NWP | Locationforecast 2.0 (`If-Modified-Since` / 304 conditional cache) |
| **ECMWF ENS** | `ensemble-api` | **51-member Ensemble** | Captures chaotic atmospheric uncertainty (P10 / P50 / P90 / σ) |

The 6 Open-Meteo deterministic models are coalesced into a **single HTTP request** (`6-in-1 batching`), cutting upstream quota consumption by ~83%. Responses pass through a two-tier **Moka L1 (in-memory)** + **SQLite L2 (offline SWR)** cache protected by per-provider circuit breakers, daily quota counters, and `singleflight` deduplication.

---

## 2. Four-Stage White-Box Fusion Pipeline

### Stage 1 — Terrain Adjustment, Interpolation & Physical Gating
1. **Elevation Lapse-Rate Correction:** For sources without a learned local bias prior, temperatures are adjusted from the model grid elevation \(z_{\text{grid}}\) to target elevation \(z_{\text{target}}\) whenever \(100\text{ m} < |z_{\text{target}} - z_{\text{grid}}| < 4000\text{ m}\):
   $$T_{\text{elev}} = T_{\text{raw}} - 0.0065 \cdot (z_{\text{target}} - z_{\text{grid}})$$
2. **Monotone PCHIP Alignment:** Sparse 3h/6h provider feeds are aligned onto a uniform hourly grid using **Fritsch–Carlson Piecewise Cubic Hermite Interpolation (PCHIP)** to prevent cubic-spline overshoot.
3. **Physical Bounds & Temporal Spike Rejection:** Readings outside physically plausible bounds (e.g., \(T \notin [-90, 60]^\circ\text{C}\), \(RH \notin [0, 100]\%\), \(P \notin [870, 1085]\text{ hPa}\)) or isolated single-hour spikes exceeding \(15^\circ\text{C}\) against both neighbors are discarded.

### Stage 2 — Diurnal Harmonic Debiasing, Collinearity Discount & Robust Estimation
1. **24-Hour Fourier Diurnal Bias Model:** Each source maintains a ridge-regularized first-order harmonic bias curve learned causally from local backtests:
   $$b_m(h) = \beta_0 + \beta_1 \cos\!\left(\frac{2\pi h}{24}\right) + \beta_2 \sin\!\left(\frac{2\pi h}{24}\right)$$
   Applied with conservative damping: \(T_{\text{adj}} = T_{\text{elev}} - 0.80\,b_m(h)\).
2. **Inter-Model Collinearity Discount (\(N_{\text{eff}}\)):** Outside the Nordic domain, MET Norway derives heavily from ECMWF IFS. When both are active, MET Norway receives a \(0.78\) collinearity discount to prevent double-counting and artificially narrow spreads. Effective independent sample size is reported as the Kish statistic:
   $$N_{\text{eff}} = \frac{\left(\sum_m w_m\right)^2}{\sum_m w_m^2}$$
3. **MAD Outlier Gating & Huber M-Estimation:** Modified z-scores are computed against the ensemble median and Median Absolute Deviation (MAD, floored at \(0.35^\circ\text{C}\)). Sources with \(|z_m| > 3.5\) are flagged as outliers and down-weighted before iteratively reweighted **Huber M-estimation** (\(\delta = 1.5^\circ\text{C}\)) produces the fused temperature \(\hat{T}\).
4. **Honest Baseline Preservation:** Every fused hourly point stores the strictly uncalibrated raw median `temp_baseline_median` (v1 baseline) alongside `temp_c` (v2 fusion) for transparent ablation inspection.

### Stage 3 — Vector Wind Fusion, Hazard Preservation & Thermodynamics
- **Circular Vector Wind Fusion:** Speed and direction are decomposed into \((u, v)\) Cartesian components, fused robustly, and recombined. Mean resultant vector length \(R \in [0, 1]\) quantifies directional consensus.
- **Severe Weather Hazard Preservation:** If \(\ge 2\) models agree on a level-3 hazard (Thunderstorm or Freezing Rain), the hazard is preserved instead of being washed out by majority clear/cloudy votes.
- **Thermodynamic & Heat-Stress Indices:**
  - **Dew Point** via Magnus–Tetens approximation (bounded \(T_d \le T\)).
  - **Wet-Bulb Temperature (\(T_w\))** via Stull (2011).
  - **Apparent / Feels-Like Temperature** switching between Wind Chill, NOAA Rothfusz Heat Index, and Steadman formula.
  - **Vapor Pressure Deficit (VPD)** in kPa.
  - **Outdoor WBGT (Wet-Bulb Globe Temperature):**
    $$T_g \approx T + \frac{0.75 \cdot \mathrm{UV}}{1 + 0.15\,v}, \qquad \mathrm{WBGT} = 0.7\,T_w + 0.2\,T_g + 0.1\,T$$

### Stage 4 — Adaptive Conformal Uncertainty & Dual Spread Visualization
- **Inter-Model Conformal Band (`P10–P90`):** Empirical weighted quantiles are scaled around \(\hat{T}\) by the learned conformal factor \(\alpha \in [0.75, 2.20]\), updated online via **Adaptive Conformal Inference (ACI)** targeting 80% empirical coverage against ERA5 reanalysis truth.
- **Intrinsic Atmospheric Chaos (`ECMWF ENS`):** Overlaid independently as a 51-member perturbation envelope so users can distinguish *model disagreement* from *intrinsic atmospheric unpredictability*.

---

## 3. Causal Backtesting & Multi-Lead-Time Skill Decay

### Walk-Forward ERA5 Verification
- Zero-leakage evaluation over a 4–14 day window against **ERA5 reanalysis truth** (`archive-api.open-meteo.com`).
- At every timestamp \(t\), harmonic bias coefficients and **Hedge exponential weights** \(w_m \propto \exp(-\eta \cdot \mathrm{MAE}_m)\) are computed strictly from hours \(< t\), preventing look-ahead leakage.
- Reports **MAE**, **RMSE**, **Bias**, **CRPS** (continuous ranked probability score), **Brier Score** (precipitation \(\ge 0.1\text{ mm/h}\)), and **P10–P90 empirical coverage**.

### Multi-Lead-Time Skill Decay (Day 1 → Day 5)
Using Open-Meteo's **Previous Runs API**, AetherCast compares `temperature_2m_previous_day{1,2,3,5}` against Day-0 analysis across `ECMWF IFS`, `ECMWF AIFS (AI)`, `NOAA GFS`, `DWD ICON`, and the multi-model fusion median — revealing the exact forecast horizon where AI neural models tie or overtake classical physics NWP.

### Reference Benchmark (Beijing · 5-Day ERA5 Window)

| Rank | Model / Strategy | MAE (°C) | CRPS | Learned Weight |
| :---: | :--- | :---: | :---: | :---: |
| 1 | **v2 Dynamic Huber + 24h Harmonic Fusion** | **0.614** | **0.535** | Fusion (**-31.6% vs v1**) |
| 2 | ECMWF IFS | 0.755 | 0.755 | 2.11 |
| 3 | v1 Static Median Baseline | 0.898 | 0.760 | Baseline |
| 4 | **ECMWF AIFS (`AI`)** | 1.219 | 1.219 | 1.33 |
| 5 | NOAA GFS | 1.406 | 1.406 | 1.11 |
| 6 | DWD ICON | 2.076 | 2.076 | 0.63 |
| 7 | JMA GSM/MSM | 2.423 | 2.423 | 0.50 |
| 8 | CMC GEM | 3.322 | 3.322 | 0.32 |
