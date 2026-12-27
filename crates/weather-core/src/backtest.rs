use crate::fusion::{empirical_crps, mad_z_scores, median, quantile, weighted_huber};
use crate::providers::open_meteo::{
    fetch_archive_truth_temps, fetch_historical_dataset, fetch_lead_time_decay, HistoricalDataset,
};
use crate::storage::Storage;
use crate::types::{
    AblationSummary, BacktestHourlyPoint, BacktestReport, City, HourlyBiasRow,
    LeadTimeBucketMetric, ModelAccuracyEntry, SnapshotVerificationReport,
};
use anyhow::{anyhow, Result};
use chrono::{Duration, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use reqwest::Client;
use std::collections::{BTreeMap, HashMap};

/// Fit a 1st-order 24-hour Fourier harmonic diurnal bias model via ridge-regularized normal equations:
/// b(h) = b0 + b1 * cos(2*pi*h/24) + b2 * sin(2*pi*h/24)
/// Takes `samples` of `(local_hour_0_to_23, residual = forecast - truth)`.
pub fn fit_diurnal_harmonic(samples: &[(f64, f64)]) -> (f64, f64, f64) {
    if samples.len() < 12 {
        let mean = if samples.is_empty() {
            0.0
        } else {
            samples.iter().map(|(_, r)| *r).sum::<f64>() / samples.len() as f64
        };
        return (mean.clamp(-3.5, 3.5), 0.0, 0.0);
    }
    // 3x3 ridge-regularized normal equations (X^T X + lambda I) beta = X^T y
    let mut a = [[0.0_f64; 3]; 3];
    let mut b = [0.0_f64; 3];
    for &(h, y) in samples {
        let th = 2.0 * std::f64::consts::PI * h / 24.0;
        let x = [1.0, th.cos(), th.sin()];
        for i in 0..3 {
            b[i] += x[i] * y;
            for j in 0..3 {
                a[i][j] += x[i] * x[j];
            }
        }
    }
    // Gentle L2 regularization prevents overfitting on short windows
    a[0][0] += 1.0;
    a[1][1] += 4.0;
    a[2][2] += 4.0;

    if let Some(beta) = solve_3x3(a, b) {
        (
            beta[0].clamp(-3.5, 3.5),
            beta[1].clamp(-2.5, 2.5),
            beta[2].clamp(-2.5, 2.5),
        )
    } else {
        let mean = samples.iter().map(|(_, r)| *r).sum::<f64>() / samples.len() as f64;
        (mean.clamp(-3.5, 3.5), 0.0, 0.0)
    }
}

fn solve_3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut pivot = col;
        for row in (col + 1)..3 {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        if a[pivot][col].abs() < 1e-10 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let diag = a[col][col];
        for row in (col + 1)..3 {
            let f = a[row][col] / diag;
            for k in col..3 {
                a[row][k] -= f * a[col][k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0_f64; 3];
    for i in (0..3).rev() {
        let mut sum = b[i];
        for j in (i + 1)..3 {
            sum -= a[i][j] * x[j];
        }
        x[i] = sum / a[i][i];
    }
    Some(x)
}

fn eval_harmonic(coeffs: (f64, f64, f64), local_hour: f64) -> f64 {
    let th = 2.0 * std::f64::consts::PI * local_hour / 24.0;
    (coeffs.0 + coeffs.1 * th.cos() + coeffs.2 * th.sin()).clamp(-3.5, 3.5)
}

pub async fn run_historical_backtest(
    client: &Client,
    storage: &Storage,
    city: &City,
    days: u8,
) -> Result<BacktestReport> {
    let lookback_days = days.clamp(4, 14) as i64;
    let end_dt = Utc::now() - Duration::days(6);
    let start_dt = end_dt - Duration::days(lookback_days);
    let start_date = start_dt.format("%Y-%m-%d").to_string();
    let end_date = end_dt.format("%Y-%m-%d").to_string();

    let (ds_res, lt_res) = tokio::join!(
        fetch_historical_dataset(client, city.lat, city.lon, &start_date, &end_date),
        tokio::time::timeout(
            std::time::Duration::from_secs(7),
            fetch_lead_time_decay(client, city.lat, city.lon, days.clamp(5, 14)),
        )
    );
    let dataset = ds_res?;
    let mut report = evaluate_dataset(city, &start_date, &end_date, &dataset)?;
    report.lead_time_curves = lt_res.ok().and_then(|r| r.ok()).unwrap_or_default();

    let conformal_scale = report.ablation.learned_conformal_scale;
    for entry in &report.leaderboard {
        if !entry.is_fusion && entry.sample_count >= 12 {
            let _ = storage.upsert_source_prior(
                &city.id,
                &entry.model_id,
                entry.learned_weight,
                entry.mean_bias_c,
                entry.mae_temp_c,
                entry.sample_count,
                (entry.harmonic_b0, entry.harmonic_b1_cos, entry.harmonic_b2_sin),
                conformal_scale,
            );
        }
    }

    Ok(BacktestReport {
        weights_updated: true,
        ..report
    })
}

/// Strictly causal walk-forward evaluation:
/// - Fits causal 24h Fourier diurnal harmonic bias strictly from hours < t
/// - Computes CRPS, MAE, RMSE, Bias, Brier Score
/// - Learns Online Conformal Interval Scale targeting 80% empirical coverage on P10–P90
pub fn evaluate_dataset(
    city: &City,
    start_date: &str,
    end_date: &str,
    ds: &HistoricalDataset,
) -> Result<BacktestReport> {
    let n_models = ds.model_series.len();
    if n_models < 2 || ds.timestamps.is_empty() {
        return Err(anyhow!(
            "Insufficient historical model data for backtest (models={})",
            n_models
        ));
    }

    let tz: Tz = city.timezone.parse().unwrap_or(chrono_tz::UTC);
    let n_steps = ds.timestamps.len();
    let warmup = (n_steps / 4).clamp(16, 48);

    // Causal online running stats per model
    let mut online_mae = vec![1.0_f64; n_models];
    let mut online_residuals: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n_models];
    let mut online_harmonics: Vec<(f64, f64, f64)> = vec![(0.0, 0.0, 0.0); n_models];

    // Online Conformalized Quantile Regression (targeting 80% coverage on P10–P90)
    let mut conformal_scale = 1.05_f64;
    let target_coverage = 0.80_f64;
    let conformal_lr = 0.04_f64;
    let mut covered_count = 0usize;
    let mut rain_truth_sum = 0.0_f64;

    #[derive(Default)]
    struct EvalAcc {
        n: usize,
        abs_err_sum: f64,
        sq_err_sum: f64,
        bias_sum: f64,
        crps_sum: f64,
        wind_abs_sum: f64,
        wind_n: usize,
        brier_sum: f64,
        brier_n: usize,
    }

    let mut model_acc: Vec<EvalAcc> = (0..n_models).map(|_| EvalAcc::default()).collect();
    let mut v1_acc = EvalAcc::default();
    let mut v2_acc = EvalAcc::default();

    let mut diurnal: Vec<[(f64, usize); 24]> = vec![[(0.0, 0); 24]; n_models];
    let mut hourly_series = Vec::new();
    let mut evaluated_hours = 0usize;

    let alpha_ema = 0.07;
    let eta_hedge = 1.15;
    let shrinkage = 0.78;

    for t in 0..n_steps {
        let Some(truth_t) = ds.truth_temp.get(t).copied().flatten() else {
            continue;
        };
        let truth_p = ds.truth_precip.get(t).copied().flatten().unwrap_or(0.0);
        let truth_w = ds.truth_wind.get(t).copied().flatten();
        let ts = ds.timestamps[t];

        let local_hour = Utc
            .timestamp_opt(ts, 0)
            .single()
            .unwrap_or_else(Utc::now)
            .with_timezone(&tz)
            .hour() as usize;

        // Re-fit causal harmonic bias periodically (every 6 hours) from strictly past residuals
        if t >= 12 && t % 6 == 0 {
            for m in 0..n_models {
                online_harmonics[m] = fit_diurnal_harmonic(&online_residuals[m]);
            }
        }

        // Compute causal Hedge weights strictly from past errors (< t)
        let mut weights_now = vec![1.0 / n_models as f64; n_models];
        if t >= warmup {
            let mut raw_w = vec![0.0; n_models];
            for m in 0..n_models {
                raw_w[m] = (-eta_hedge * online_mae[m]).exp();
            }
            let sum_r: f64 = raw_w.iter().sum::<f64>().max(1e-9);
            for m in 0..n_models {
                let hedge_p = raw_w[m] / sum_r;
                weights_now[m] = (1.0 - shrinkage) * (1.0 / n_models as f64) + shrinkage * hedge_p;
            }
        }

        let mut raw_vals = Vec::new();
        let mut adj_vals = Vec::new();
        let mut adj_weights = Vec::new();
        let mut precip_vals = Vec::new();
        let mut wind_vals = Vec::new();
        let mut wind_ws = Vec::new();
        let mut model_temp_map = HashMap::new();

        for m in 0..n_models {
            let ms = &ds.model_series[m];
            if let Some(mt) = ms.temp_c.get(t).copied().flatten() {
                raw_vals.push(mt);
                let bias_corr = if online_residuals[m].len() >= 12 {
                    eval_harmonic(online_harmonics[m], local_hour as f64) * 0.80
                } else {
                    0.0
                };
                adj_vals.push(mt - bias_corr);
                adj_weights.push(weights_now[m] * n_models as f64);
                model_temp_map.insert(ms.model_id.clone(), round2(mt));
            }
            if let Some(mp) = ms.precip_mm.get(t).copied().flatten() {
                precip_vals.push((mp, weights_now[m]));
            }
            if let Some(mw) = ms.wind_ms.get(t).copied().flatten() {
                wind_vals.push(mw);
                wind_ws.push(weights_now[m]);
            }
        }

        if raw_vals.len() < 2 {
            continue;
        }

        let v1_temp = median(&raw_vals);

        let zs = mad_z_scores(&adj_vals, 0.35);
        for (k, &z) in zs.iter().enumerate() {
            if z.abs() > 3.5 {
                adj_weights[k] *= 0.1;
            }
        }
        let (v2_temp, _) = weighted_huber(&adj_vals, &adj_weights, 1.5);

        let raw_p10 = quantile(&adj_vals, 0.10);
        let raw_p90 = quantile(&adj_vals, 0.90);
        let v2_p10 = v2_temp - (v2_temp - raw_p10).max(0.25) * conformal_scale;
        let v2_p90 = v2_temp + (raw_p90 - v2_temp).max(0.25) * conformal_scale;

        let v1_crps = empirical_crps(&raw_vals, truth_t);
        let v2_crps = empirical_crps(&adj_vals, truth_t);

        let v2_precip = if precip_vals.is_empty() {
            0.0
        } else {
            let num: f64 = precip_vals.iter().map(|(p, w)| p * w).sum();
            let den: f64 = precip_vals.iter().map(|(_, w)| *w).sum::<f64>().max(1e-9);
            num / den
        };
        let v1_precip_prob = if precip_vals.is_empty() {
            0.0
        } else {
            precip_vals.iter().filter(|(p, _)| *p >= 0.1).count() as f64 / precip_vals.len() as f64
        };
        let v2_precip_prob = if precip_vals.is_empty() {
            0.0
        } else {
            let w_wet: f64 = precip_vals.iter().filter(|(p, _)| *p >= 0.1).map(|(_, w)| *w).sum();
            let w_all: f64 = precip_vals.iter().map(|(_, w)| *w).sum::<f64>().max(1e-9);
            (w_wet / w_all).clamp(0.0, 1.0)
        };
        let v1_wind = if wind_vals.is_empty() { None } else { Some(median(&wind_vals)) };
        let v2_wind = if wind_vals.is_empty() {
            None
        } else {
            Some(weighted_huber(&wind_vals, &wind_ws, 2.0).0)
        };

        let rain_truth = if truth_p >= 0.1 { 1.0 } else { 0.0 };

        if t >= warmup {
            evaluated_hours += 1;
            rain_truth_sum += rain_truth;
            let in_band = truth_t >= v2_p10 && truth_t <= v2_p90;
            if in_band {
                covered_count += 1;
            }
            // Adaptive Conformal Inference (ACI) update on conformal_scale
            let err_ind = if in_band { 0.0 } else { 1.0 };
            conformal_scale = (conformal_scale + conformal_lr * (err_ind - (1.0 - target_coverage)))
                .clamp(0.75, 2.20);

            let e1 = v1_temp - truth_t;
            v1_acc.n += 1;
            v1_acc.abs_err_sum += e1.abs();
            v1_acc.sq_err_sum += e1 * e1;
            v1_acc.bias_sum += e1;
            v1_acc.crps_sum += v1_crps;
            v1_acc.brier_sum += (v1_precip_prob - rain_truth).powi(2);
            v1_acc.brier_n += 1;
            if let (Some(w), Some(tw)) = (v1_wind, truth_w) {
                v1_acc.wind_abs_sum += (w - tw).abs();
                v1_acc.wind_n += 1;
            }

            let e2 = v2_temp - truth_t;
            v2_acc.n += 1;
            v2_acc.abs_err_sum += e2.abs();
            v2_acc.sq_err_sum += e2 * e2;
            v2_acc.bias_sum += e2;
            v2_acc.crps_sum += v2_crps;
            v2_acc.brier_sum += (v2_precip_prob - rain_truth).powi(2);
            v2_acc.brier_n += 1;
            if let (Some(w), Some(tw)) = (v2_wind, truth_w) {
                v2_acc.wind_abs_sum += (w - tw).abs();
                v2_acc.wind_n += 1;
            }

            for m in 0..n_models {
                let ms = &ds.model_series[m];
                if let Some(mt) = ms.temp_c.get(t).copied().flatten() {
                    let err = mt - truth_t;
                    let acc = &mut model_acc[m];
                    acc.n += 1;
                    acc.abs_err_sum += err.abs();
                    acc.sq_err_sum += err * err;
                    acc.bias_sum += err;
                    acc.crps_sum += err.abs(); // Deterministic single-model CRPS equals MAE
                    diurnal[m][local_hour].0 += err;
                    diurnal[m][local_hour].1 += 1;
                }
                if let Some(mp) = ms.precip_mm.get(t).copied().flatten() {
                    let p_hat = if mp >= 0.1 { 0.85 } else { 0.10 };
                    model_acc[m].brier_sum += (p_hat - rain_truth).powi(2);
                    model_acc[m].brier_n += 1;
                }
                if let (Some(mw), Some(tw)) = (ms.wind_ms.get(t).copied().flatten(), truth_w) {
                    model_acc[m].wind_abs_sum += (mw - tw).abs();
                    model_acc[m].wind_n += 1;
                }
            }

            hourly_series.push(BacktestHourlyPoint {
                timestamp: ts,
                truth_temp_c: round2(truth_t),
                fused_v2_temp_c: round2(v2_temp),
                fused_p10_c: round2(v2_p10),
                fused_p90_c: round2(v2_p90),
                median_v1_temp_c: round2(v1_temp),
                model_temps: model_temp_map,
                truth_precip_mm: round2(truth_p),
                fused_precip_mm: round2(v2_precip),
            });
        }

        // Causal update strictly AFTER observing truth_t
        for m in 0..n_models {
            if let Some(mt) = ds.model_series[m].temp_c.get(t).copied().flatten() {
                let err = mt - truth_t;
                if online_residuals[m].is_empty() {
                    online_mae[m] = err.abs();
                } else {
                    online_mae[m] = (1.0 - alpha_ema) * online_mae[m] + alpha_ema * err.abs();
                }
                online_residuals[m].push((local_hour as f64, err));
            }
        }
    }

    if evaluated_hours == 0 {
        return Err(anyhow!("No overlapping forecast/truth timestamps to evaluate"));
    }

    let v1_mae = v1_acc.abs_err_sum / v1_acc.n.max(1) as f64;
    let v2_mae = v2_acc.abs_err_sum / v2_acc.n.max(1) as f64;
    let v1_crps_avg = v1_acc.crps_sum / v1_acc.n.max(1) as f64;
    let v2_crps_avg = v2_acc.crps_sum / v2_acc.n.max(1) as f64;
    let coverage_pct = (covered_count as f64 / evaluated_hours as f64) * 100.0;

    // Fit final 24h harmonics on full collected window for persistence
    let final_harmonics: Vec<(f64, f64, f64)> = (0..n_models)
        .map(|m| fit_diurnal_harmonic(&online_residuals[m]))
        .collect();

    let raw_final: Vec<f64> = (0..n_models)
        .map(|m| {
            let mae = if model_acc[m].n > 0 {
                model_acc[m].abs_err_sum / model_acc[m].n as f64
            } else {
                2.0
            };
            (-eta_hedge * mae).exp()
        })
        .collect();
    let sum_final: f64 = raw_final.iter().sum::<f64>().max(1e-9);
    let final_weights: Vec<f64> = raw_final
        .iter()
        .map(|w| {
            let p = (1.0 - shrinkage) * (1.0 / n_models as f64) + shrinkage * (w / sum_final);
            (p * n_models as f64).clamp(0.25, 2.2)
        })
        .collect();

    let make_entry = |id: &str,
                      name: &str,
                      is_fusion: bool,
                      acc: &EvalAcc,
                      learned_w: f64,
                      harm: (f64, f64, f64)|
     -> ModelAccuracyEntry {
        let n = acc.n.max(1) as f64;
        let mae = acc.abs_err_sum / n;
        let rmse = (acc.sq_err_sum / n).sqrt();
        let bias = acc.bias_sum / n;
        let crps = acc.crps_sum / n;
        let wind_mae = if acc.wind_n > 0 {
            acc.wind_abs_sum / acc.wind_n as f64
        } else {
            0.0
        };
        let brier = if acc.brier_n > 0 {
            acc.brier_sum / acc.brier_n as f64
        } else {
            0.0
        };
        let skill = if v1_mae > 1e-6 {
            ((v1_mae - mae) / v1_mae) * 100.0
        } else {
            0.0
        };
        ModelAccuracyEntry {
            model_id: id.to_string(),
            display_name: name.to_string(),
            is_fusion,
            sample_count: acc.n,
            mae_temp_c: round3(mae),
            rmse_temp_c: round3(rmse),
            mean_bias_c: round3(bias),
            mae_wind_ms: round3(wind_mae),
            brier_precip: round3(brier),
            crps_temp_c: round3(crps),
            skill_vs_median_pct: round1(skill),
            learned_weight: round2(learned_w),
            harmonic_b0: round3(harm.0),
            harmonic_b1_cos: round3(harm.1),
            harmonic_b2_sin: round3(harm.2),
        }
    };

    let mut leaderboard = Vec::new();
    leaderboard.push(make_entry(
        "fusion_v2_huber",
        "v2 动态加权 Huber + 24h 谐波校准",
        true,
        &v2_acc,
        1.0,
        (0.0, 0.0, 0.0),
    ));
    leaderboard.push(make_entry(
        "baseline_v1_median",
        "v1 原版静态中位数基线 (Median)",
        true,
        &v1_acc,
        1.0,
        (0.0, 0.0, 0.0),
    ));

    let mut best_single_name = String::new();
    let mut best_single_mae = f64::INFINITY;

    for m in 0..n_models {
        let ms = &ds.model_series[m];
        let entry = make_entry(
            &ms.model_id,
            &ms.display_name,
            false,
            &model_acc[m],
            final_weights[m],
            final_harmonics[m],
        );
        if entry.sample_count > 0 && entry.mae_temp_c < best_single_mae {
            best_single_mae = entry.mae_temp_c;
            best_single_name = entry.display_name.clone();
        }
        leaderboard.push(entry);
    }

    leaderboard.sort_by(|a, b| {
        a.mae_temp_c
            .partial_cmp(&b.mae_temp_c)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let bias_by_hour: Vec<HourlyBiasRow> = (0..n_models)
        .map(|m| {
            let ms = &ds.model_series[m];
            let vals: Vec<f64> = (0..24)
                .map(|h| {
                    let (sum, cnt) = diurnal[m][h];
                    if cnt > 0 { round2(sum / cnt as f64) } else { 0.0 }
                })
                .collect();
            HourlyBiasRow {
                model_id: ms.model_id.clone(),
                display_name: ms.display_name.clone(),
                bias_by_hour: vals,
            }
        })
        .collect();

    let imp_v1 = if v1_mae > 1e-6 { ((v1_mae - v2_mae) / v1_mae) * 100.0 } else { 0.0 };
    let imp_single = if best_single_mae.is_finite() && best_single_mae > 1e-6 {
        ((best_single_mae - v2_mae) / best_single_mae) * 100.0
    } else {
        0.0
    };
    let p_clim = rain_truth_sum / evaluated_hours.max(1) as f64;
    let brier_clim = p_clim * (1.0 - p_clim);
    let v2_brier = if v2_acc.brier_n > 0 {
        v2_acc.brier_sum / v2_acc.brier_n as f64
    } else {
        0.0
    };
    let brier_skill_score_precip = if brier_clim > 1e-4 {
        (1.0 - v2_brier / brier_clim).clamp(-1.0, 1.0)
    } else {
        0.0
    };

    let ablation = AblationSummary {
        best_single_model: best_single_name.clone(),
        best_single_mae: round3(best_single_mae),
        v1_median_mae: round3(v1_mae),
        v2_dynamic_mae: round3(v2_mae),
        v2_crps: round3(v2_crps_avg),
        v1_crps: round3(v1_crps_avg),
        p10_p90_coverage_pct: round1(coverage_pct),
        learned_conformal_scale: round2(conformal_scale),
        improvement_vs_v1_pct: round1(imp_v1),
        improvement_vs_best_single_pct: round1(imp_single),
        brier_skill_score_precip: round3(brier_skill_score_precip),
        summary_zh: format!(
            "在 {} 过去 {} 小时严格因果回测中，v2（动态 Huber + 24h 谐波日变化校准）MAE 为 {:.2}°C（CRPS {:.2}°C），相比原版 v1 中位数（{:.2}°C）误差{} {:.1}%，对比最优单模型 {}（{:.2}°C）{} {:.1}%；保形校准后 P10–P90 置信带实测覆盖率 {:.1}%（缩放系数 α={:.2}），已写回本地 SQLite。",
            city.local_name.as_deref().unwrap_or(&city.name),
            evaluated_hours,
            v2_mae,
            v2_crps_avg,
            v1_mae,
            if imp_v1 >= 0.0 { "降低" } else { "变化" },
            imp_v1.abs(),
            best_single_name,
            best_single_mae,
            if imp_single >= 0.0 { "降低" } else { "相差" },
            imp_single.abs(),
            coverage_pct,
            conformal_scale
        ),
        summary_en: format!(
            "Over {} strictly causal hours in {}, v2 (Dynamic Huber + 24h Fourier diurnal calibration) reached {:.2}°C MAE / {:.2}°C CRPS ({:+.1}% vs v1 Median {:.2}°C; {:+.1}% vs best single {} at {:.2}°C). Conformalized P10–P90 achieved {:.1}% empirical coverage (α={:.2}).",
            evaluated_hours,
            city.name,
            v2_mae,
            v2_crps_avg,
            imp_v1,
            v1_mae,
            imp_single,
            best_single_name,
            best_single_mae,
            coverage_pct,
            conformal_scale
        ),
    };

    Ok(BacktestReport {
        city: city.clone(),
        start_date: start_date.to_string(),
        end_date: end_date.to_string(),
        total_hours: evaluated_hours,
        truth_source: "ERA5 Reanalysis Archive (Open-Meteo)".to_string(),
        leaderboard,
        hourly_series,
        bias_by_hour,
        ablation,
        weights_updated: false,
        lead_time_curves: vec![],
    })
}

/// Reconcile locally collected `forecast_snapshots` (lead 6h / 24h / 48h / 72h) against matured ERA5 archive truth.
pub async fn reconcile_city_snapshots(
    client: &Client,
    storage: &Storage,
    city: &City,
) -> Result<SnapshotVerificationReport> {
    let rows = storage.list_snapshots_for_city(&city.id);
    let total = rows.len();
    let era5_cutoff = Utc::now().timestamp() - 5 * 86400; // ERA5 truth available ~5 days back
    let matured: Vec<_> = rows
        .iter()
        .filter(|r| r.target_time_utc <= era5_cutoff && r.temp_c.is_some())
        .collect();

    if matured.is_empty() {
        return Ok(SnapshotVerificationReport {
            city_id: city.id.clone(),
            total_snapshots_stored: total,
            reconciled_samples: 0,
            buckets: vec![],
            note_zh: format!(
                "已为 {} 采集并落库 {} 条多提前期（6h/24h/48h/72h）预报快照。待快照目标时刻成熟（满足实况滞后期）后将自动与 ERA5 实况对账生成提前期误差衰减曲线。",
                city.local_name.as_deref().unwrap_or(&city.name),
                total
            ),
            note_en: format!(
                "Stored {} longitudinal forecast snapshots (6h/24h/48h/72h) for {}. Snapshots reconcile automatically against ERA5 truth once matured.",
                total, city.name
            ),
        });
    }

    let min_t = matured.iter().map(|r| r.target_time_utc).min().unwrap();
    let max_t = matured.iter().map(|r| r.target_time_utc).max().unwrap();
    let start_date = Utc.timestamp_opt(min_t, 0).single().unwrap().format("%Y-%m-%d").to_string();
    let end_date = Utc.timestamp_opt(max_t, 0).single().unwrap().format("%Y-%m-%d").to_string();

    let truth_map = fetch_archive_truth_temps(client, city.lat, city.lon, &start_date, &end_date)
        .await
        .unwrap_or_default();

    let mut by_lead: BTreeMap<i64, (usize, f64, f64)> = BTreeMap::new();
    let mut reconciled = 0usize;
    for r in matured {
        if let (Some(pred), Some(&truth)) = (r.temp_c, truth_map.get(&r.target_time_utc)) {
            let err = pred - truth;
            let entry = by_lead.entry(r.lead_hours).or_insert((0, 0.0, 0.0));
            entry.0 += 1;
            entry.1 += err.abs();
            entry.2 += err;
            reconciled += 1;
        }
    }

    let buckets = by_lead
        .into_iter()
        .map(|(lead, (n, abs_sum, bias_sum))| LeadTimeBucketMetric {
            lead_hours: lead,
            sample_count: n,
            mae_temp_c: round3(abs_sum / n.max(1) as f64),
            mean_bias_c: round3(bias_sum / n.max(1) as f64),
        })
        .collect();

    Ok(SnapshotVerificationReport {
        city_id: city.id.clone(),
        total_snapshots_stored: total,
        reconciled_samples: reconciled,
        buckets,
        note_zh: format!("已完成 {} 条本地采集快照与 ERA5 实况对账。", reconciled),
        note_en: format!("Reconciled {} collected snapshots against ERA5 ground truth.", reconciled),
    })
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
