# Global Multi-Model Weather Benchmark

**Generated:** 2026-12-27 19:22 UTC · **Cities Evaluated:** 12/12 · **Window:** 7 days vs ERA5 Reanalysis Truth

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
| Multi-Model Fusion | 0.565 | 0.674 | 0.791 | 1.003 |
| ECMWF IFS | 1.087 | 1.188 | 1.319 | 1.628 |
| ECMWF AIFS (AI) | 1.025 | 1.073 | 1.184 | 1.363 |
| NOAA GFS | 1.162 | 1.304 | 1.434 | 1.718 |
| DWD ICON | 1.000 | 1.108 | 1.205 | 1.512 |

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

| City | ICAO Station | Observed METAR | Pre-Assim Fused | Assimilated Fused | Δ After Assim | Wind |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| London | `EGLC` | 11.0°C | 10.2°C | 10.6°C | -0.4°C | 7.2 m/s |
| New York | `KJRB` | 8.9°C | 6.8°C | 8.4°C | -0.5°C | 1.5 m/s |
| Beijing | `ZBAA` | -5.0°C | -3.6°C | -4.1°C | +0.9°C | 4.1 m/s |
| Tokyo | `RJTT` | 2.0°C | -1.0°C | 0.5°C | -1.5°C | 2.6 m/s |
| Zurich | `LSMD` | 6.0°C | 4.8°C | 5.5°C | -0.5°C | 1.5 m/s |
| Singapore | `WSSL` | 25.0°C | 23.7°C | 24.5°C | -0.5°C | 2.6 m/s |
| Sydney | `YSSY` | 21.0°C | 19.9°C | 20.6°C | -0.4°C | 3.6 m/s |
| Reykjavik | `BIRK` | 3.0°C | 3.2°C | 3.0°C | +0.0°C | 9.3 m/s |
| Denver | `KBKF` | 11.9°C | 8.1°C | 9.9°C | -2.0°C | 3.6 m/s |
| Cairo | `HECA` | 17.0°C | 15.7°C | 16.7°C | -0.3°C | 8.7 m/s |
| Sao Paulo | `SBMT` | 26.0°C | 27.5°C | 26.4°C | +0.4°C | 6.2 m/s |

## Independent Out-of-Sample Airport METAR Verification

Strictly out-of-sample verification against **real physical airport METAR thermometers** (zero ERA5 dependency), automatically updated by `.github/workflows/verify-metar.yml`.

**Updated:** 2027-01-01 19:54 UTC · **Scored Forecast Pairs:** 436 · **Queued Pending:** 164

| Model / Strategy | +6h MAE (°C) | +12h MAE (°C) | +24h MAE (°C) | +48h MAE (°C) | Samples |
| :--- | :---: | :---: | :---: | :---: | :---: |
| UK Met Office | 0.96 | 1.12 | 0.99 | 0.69 | 82 |
| Météo-France AROME (2km) | 0.70 | 1.18 | 1.22 | 1.33 | 70 |
| ECMWF AIFS (AI) | 1.28 | 1.28 | 1.61 | 1.76 | 436 |
| **AetherCast Fused (Assimilated)** | 1.26 | 1.49 | 1.54 | 1.74 | 436 |
| DWD ICON | 1.24 | 1.53 | 1.54 | 1.76 | 436 |
| AetherCast Fused (Pre-Assim) | 1.31 | 1.49 | 1.54 | 1.74 | 436 |
| NOAA GFS | 1.44 | 1.55 | 1.60 | 1.84 | 436 |
| JMA GSM/MSM | 1.29 | 1.66 | 1.79 | 2.06 | 436 |
| MET Norway | 1.78 | 1.90 | 1.96 | 2.17 | 424 |
| ECMWF IFS | 1.85 | 2.06 | 2.22 | 2.28 | 436 |
| NOAA HRRR (3km) | 2.35 | 2.10 | 2.19 | — | 66 |
| CMC GEM | 2.28 | 2.37 | 2.62 | 3.01 | 436 |

### Multi-Variable METAR Verification (AetherCast Fused)

| Temp MAE | Dew Point MAE | Wind Speed MAE | Pressure MAE |
| :---: | :---: | :---: | :---: |
| 1.49°C | 1.45°C (n=169) | 1.78 m/s (n=170) | 14.32 hPa (n=170) |
