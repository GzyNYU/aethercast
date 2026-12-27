# Global Multi-Model Weather Benchmark

**Generated:** 2026-12-27 14:06 UTC · **Cities Evaluated:** 12/12 · **Window:** 7 days vs ERA5 Reanalysis Truth

Automatically produced by `aethercast benchmark` (`.github/workflows/benchmark.yml`).

## Global Average Leaderboard

| Rank | Model / Strategy | Mean MAE (°C) | Mean CRPS | Cities |
| :---: | :--- | :---: | :---: | :---: |
| 1 | **v2 Dynamic Huber + 24h Harmonic** | 0.576 | 0.533 | 12 |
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
| Multi-Model Fusion | 0.559 | 0.669 | 0.785 | 0.999 |
| ECMWF IFS | 1.085 | 1.186 | 1.315 | 1.625 |
| ECMWF AIFS (AI) | 1.027 | 1.075 | 1.187 | 1.366 |
| NOAA GFS | 1.160 | 1.303 | 1.432 | 1.715 |
| DWD ICON | 0.993 | 1.101 | 1.199 | 1.508 |

## Per-City Results Across Climate Zones

| City | Climate Zone | Elev. | v2 MAE (°C) | v1 MAE (°C) | Gain vs v1 | Best Single (MAE) | P10–P90 Cov. |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- | :---: |
| London | Oceanic | 11m | 0.296 | 0.341 | +13.2% | ECMWF IFS (0.227) | 76.4% |
| New York | Humid Subtropical | 10m | 0.405 | 0.595 | +32.0% | ECMWF IFS (0.249) | 75.0% |
| Beijing | East Asian Monsoon | 43m | 0.581 | 0.812 | +28.5% | ECMWF IFS (0.708) | 80.6% |
| Tokyo | Humid Subtropical | 40m | 0.451 | 0.690 | +34.6% | ECMWF IFS (0.420) | 76.4% |
| Lhasa | Highland Plateau | 3656m | 1.282 | 1.892 | +32.2% | ECMWF AIFS (AI) (1.720) | 68.1% |
| Zurich | Alpine Continental | 408m | 0.454 | 0.504 | +9.9% | ECMWF IFS (0.575) | 81.9% |
| Singapore | Equatorial | 15m | 0.633 | 0.970 | +34.7% | ECMWF IFS (0.690) | 68.8% |
| Sydney | Temperate Maritime | 20m | 0.500 | 0.476 | -5.1% | ECMWF IFS (0.428) | 75.0% |
| Reykjavik | Subpolar Oceanic | 14m | 0.535 | 0.698 | +23.3% | ECMWF AIFS (AI) (0.492) | 73.6% |
| Denver | Semi-Arid High Plains | 1609m | 0.679 | 1.501 | +54.8% | ECMWF IFS (0.433) | 75.7% |
| Cairo | Hot Desert | 23m | 0.432 | 0.768 | +43.7% | ECMWF IFS (0.401) | 78.5% |
| Sao Paulo | Tropical Highland | 760m | 0.666 | 0.715 | +6.8% | ECMWF IFS (0.569) | 75.0% |
