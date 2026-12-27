# Global Multi-Model Weather Benchmark

**Generated:** 2026-12-27 17:27 UTC · **Cities Evaluated:** 12/12 · **Window:** 7 days vs ERA5 Reanalysis Truth

Automatically produced by `aethercast benchmark` (`.github/workflows/benchmark.yml`).

## Global Average Leaderboard

| Rank | Model / Strategy | Mean MAE (°C) | Mean CRPS | Cities |
| :---: | :--- | :---: | :---: | :---: |
| 1 | **v2 Dynamic Huber + 24h Harmonic** | 0.518 | 0.527 | 12 |
| 2 | ECMWF IFS | 0.618 | 0.618 | 12 |
| 3 | v1 Static Median Baseline | 0.830 | 0.645 | 12 |
| 4 | ECMWF AIFS (AI) | 1.050 | 1.050 | 12 |
| 5 | DWD ICON | 1.353 | 1.353 | 12 |
| 6 | NOAA GFS | 1.560 | 1.560 | 12 |
| 7 | JMA GSM/MSM | 1.604 | 1.604 | 12 |
| 8 | CMC GEM | 1.882 | 1.882 | 12 |

## Lead-Time Skill Decay (Global Mean MAE °C · AI vs. Physics)

| Model | Day 1 | Day 2 | Day 3 | Day 5 |
| :--- | :---: | :---: | :---: | :---: |
| Multi-Model Fusion | 0.562 | 0.671 | 0.786 | 1.001 |
| ECMWF IFS | 1.087 | 1.188 | 1.317 | 1.627 |
| ECMWF AIFS (AI) | 1.024 | 1.073 | 1.183 | 1.363 |
| NOAA GFS | 1.163 | 1.303 | 1.431 | 1.715 |
| DWD ICON | 0.996 | 1.104 | 1.201 | 1.510 |

## Per-City Results Across Climate Zones

| City | Climate Zone | Elev. | v2 MAE (°C) | v1 MAE (°C) | Gain vs v1 | Best Single (MAE) | P10–P90 Cov. |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- | :---: |
| London | Oceanic | 11m | 0.262 | 0.341 | +23.0% | ECMWF IFS (0.227) | 86.1% |
| New York | Humid Subtropical | 10m | 0.321 | 0.595 | +46.0% | ECMWF IFS (0.249) | 84.7% |
| Beijing | East Asian Monsoon | 43m | 0.582 | 0.812 | +28.3% | ECMWF IFS (0.708) | 86.1% |
| Tokyo | Humid Subtropical | 40m | 0.390 | 0.690 | +43.4% | ECMWF IFS (0.420) | 88.2% |
| Lhasa | Highland Plateau | 3656m | 1.263 | 1.892 | +33.2% | ECMWF AIFS (AI) (1.720) | 76.4% |
| Zurich | Alpine Continental | 408m | 0.431 | 0.504 | +14.4% | ECMWF IFS (0.575) | 88.9% |
| Singapore | Equatorial | 15m | 0.553 | 0.970 | +43.0% | ECMWF IFS (0.690) | 80.6% |
| Sydney | Temperate Maritime | 20m | 0.473 | 0.476 | +0.7% | ECMWF IFS (0.428) | 83.3% |
| Reykjavik | Subpolar Oceanic | 14m | 0.491 | 0.698 | +29.6% | ECMWF AIFS (AI) (0.492) | 84.0% |
| Denver | Semi-Arid High Plains | 1609m | 0.470 | 1.501 | +68.7% | ECMWF IFS (0.433) | 82.6% |
| Cairo | Hot Desert | 23m | 0.374 | 0.768 | +51.3% | ECMWF IFS (0.401) | 86.8% |
| Sao Paulo | Tropical Highland | 760m | 0.601 | 0.715 | +16.0% | ECMWF IFS (0.569) | 82.6% |

## Live METAR Airport Ground-Truth Spot Check

| City | ICAO Station | Observed METAR | AetherCast Fused | Δ vs METAR | Wind |
| :--- | :---: | :---: | :---: | :---: | :---: |
| New York | `KJRB` | 7.8°C | 5.6°C | -2.2°C | 2.1 m/s |
| Tokyo | `RJTT` | 4.0°C | -0.4°C | -4.4°C | 5.1 m/s |
| Zurich | `LSZH` | 5.0°C | 4.6°C | -0.4°C | 1.5 m/s |
| Singapore | `WSSL` | 26.0°C | 23.7°C | -2.3°C | 0.5 m/s |
| Sydney | `YSSY` | 22.0°C | 19.8°C | -2.2°C | 2.6 m/s |
| Reykjavik | `BIRK` | 3.0°C | 3.5°C | +0.5°C | 8.2 m/s |
