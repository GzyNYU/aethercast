import React, { useEffect, useMemo, useState } from 'react';
import type { ECBasicOption } from 'echarts/types/dist/shared';
import { Award, CheckCircle2, Database, Download, FlaskConical, Loader2, Play, RotateCcw, TrendingDown } from 'lucide-react';
import { transport } from '../lib/transport';
import type { BacktestReport, SnapshotVerificationReport } from '../lib/types';
import { cityDisplayName, convertTemp, formatLocalTime, tempUnitLabel } from '../lib/units';
import { useECharts } from '../lib/useECharts';
import { useWeatherStore } from '../store/useWeatherStore';

export const BacktestLabView: React.FC = () => {
  const { cities, activeCityId, unit, lang, theme, selectCity } = useWeatherStore();
  const [cityId, setCityId] = useState(activeCityId);
  const [days, setDays] = useState(7);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [bt, setBt] = useState<BacktestReport | null>(null);
  const [snapReport, setSnapReport] = useState<SnapshotVerificationReport | null>(null);
  const [resetNote, setResetNote] = useState<string | null>(null);
  const [exportNote, setExportNote] = useState<string | null>(null);

  const exportTextFile = async (filename: string, mime: string, content: string) => {
    try {
      const blob = new Blob([content], { type: mime });
      const file = new File([blob], filename, { type: mime });
      if (typeof navigator !== 'undefined' && navigator.canShare?.({ files: [file] })) {
        await navigator.share({ files: [file], title: filename });
        return;
      }
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = filename;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      setExportNote(lang === 'zh' ? `已导出 ${filename}` : `Exported ${filename}`);
    } catch {
      try {
        await navigator.clipboard.writeText(content);
        setExportNote(lang === 'zh' ? `已复制 ${filename} 内容` : `Copied ${filename} to clipboard`);
      } catch {
        setExportNote(lang === 'zh' ? '导出失败' : 'Export failed');
      }
    }
    setTimeout(() => setExportNote(null), 2600);
  };

  const handleExport = (fmt: 'csv' | 'json' | 'md') => {
    if (!bt) return;
    const base = `aethercast-backtest-${bt.city.id}-${bt.start_date}`;
    if (fmt === 'json') {
      exportTextFile(`${base}.json`, 'application/json;charset=utf-8', JSON.stringify(bt, null, 2));
      return;
    }
    if (fmt === 'csv') {
      const header = 'rank,model_id,display_name,is_fusion,samples,mae_c,rmse_c,crps_c,bias_c,brier_precip,skill_vs_v1_pct,learned_weight\n';
      const rows = bt.leaderboard
        .map((r, i) =>
          [
            i + 1,
            r.model_id,
            `"${r.display_name.replace(/"/g, '""')}"`,
            r.is_fusion,
            r.sample_count,
            r.mae_temp_c,
            r.rmse_temp_c,
            r.crps_temp_c,
            r.mean_bias_c,
            r.brier_precip,
            r.skill_vs_median_pct,
            r.learned_weight,
          ].join(',')
        )
        .join('\n');
      exportTextFile(`${base}.csv`, 'text/csv;charset=utf-8', header + rows + '\n');
      return;
    }
    const mdLines = [
      `# AetherCast Backtest Report — ${bt.city.name}`,
      ``,
      `- Window: \`${bt.start_date}\` → \`${bt.end_date}\` (${bt.total_hours}h)`,
      `- Truth: ${bt.truth_source}`,
      `- Summary: ${bt.ablation.summary_en}`,
      ``,
      `## Leaderboard`,
      ``,
      `| # | Model / Strategy | MAE (°C) | RMSE (°C) | CRPS | Bias | Brier | vs v1 | Weight |`,
      `| :-: | :--- | :-: | :-: | :-: | :-: | :-: | :-: | :-: |`,
      ...bt.leaderboard.map(
        (r, i) =>
          `| ${i + 1} | ${r.display_name} | ${r.mae_temp_c.toFixed(3)} | ${r.rmse_temp_c.toFixed(3)} | ${r.crps_temp_c.toFixed(3)} | ${r.mean_bias_c > 0 ? '+' : ''}${r.mean_bias_c.toFixed(2)}° | ${r.brier_precip.toFixed(3)} | ${r.skill_vs_median_pct > 0 ? '+' : ''}${r.skill_vs_median_pct.toFixed(1)}% | ${r.is_fusion ? '—' : r.learned_weight.toFixed(2)} |`
      ),
    ];
    if (bt.lead_time_curves && bt.lead_time_curves.length > 0) {
      mdLines.push('', '## Lead-Time Skill Decay (MAE °C)', '', '| Model | Day 1 | Day 2 | Day 3 | Day 5 |', '| :--- | :-: | :-: | :-: | :-: |');
      for (const c of bt.lead_time_curves) {
        const byD = new Map(c.points.map((p) => [p.lead_days, p.mae_c.toFixed(2)]));
        mdLines.push(`| ${c.display_name} | ${byD.get(1) ?? '—'} | ${byD.get(2) ?? '—'} | ${byD.get(3) ?? '—'} | ${byD.get(5) ?? '—'} |`);
      }
    }
    exportTextFile(`${base}.md`, 'text/markdown;charset=utf-8', mdLines.join('\n') + '\n');
  };

  useEffect(() => {
    setCityId(activeCityId);
  }, [activeCityId]);

  useEffect(() => {
    if (!cityId) return;
    transport
      .verifyCitySnapshots(cityId)
      .then(setSnapReport)
      .catch(() => setSnapReport(null));
  }, [cityId]);

  const handleRun = async () => {
    setLoading(true);
    setError(null);
    setResetNote(null);
    try {
      const [report, snap] = await Promise.all([
        transport.runBacktest(cityId, days),
        transport.verifyCitySnapshots(cityId).catch(() => null),
      ]);
      setBt(report);
      if (snap) setSnapReport(snap);
      if (cityId === activeCityId) {
        selectCity(cityId, false);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  };

  const handleResetPriors = async () => {
    await transport.resetCityPriors(cityId);
    setResetNote(
      lang === 'zh'
        ? '已清除该城市的学习权重与 24h 谐波先验，恢复为全局基础权重。'
        : 'Cleared learned weights & 24h harmonics for this city.'
    );
    if (cityId === activeCityId) selectCity(cityId, false);
  };

  const seriesOption = useMemo<ECBasicOption | null>(() => {
    if (!bt) return null;
    const isLight = theme === 'light';
    const textColor = isLight ? '#334155' : '#94a3b8';
    const splitLine = isLight ? 'rgba(15,23,42,0.08)' : 'rgba(148,163,184,0.12)';
    const tz = bt.city.timezone || 'UTC';
    const xs = bt.hourly_series.map((p) =>
      formatLocalTime(p.timestamp, tz, { month: 'numeric', day: 'numeric', hour: '2-digit' })
    );

    const p10Arr = bt.hourly_series.map((p) => Number(convertTemp(p.fused_p10_c, unit).toFixed(2)));
    const p90Arr = bt.hourly_series.map((p) => Number(convertTemp(p.fused_p90_c, unit).toFixed(2)));
    const bandData = bt.hourly_series.slice(0, -1).map((_, idx) => [
      idx,
      p10Arr[idx],
      p90Arr[idx],
      p10Arr[idx + 1],
      p90Arr[idx + 1],
    ]);

    return {
      tooltip: {
        trigger: 'axis',
        confine: true,
        backgroundColor: isLight ? 'rgba(255,255,255,0.95)' : 'rgba(9,15,28,0.94)',
        borderColor: 'rgba(139,92,246,0.4)',
        textStyle: { color: isLight ? '#0f172a' : '#e2e8f0', fontSize: 12 },
      },
      legend: { top: 0, textStyle: { color: textColor } },
      grid: { left: 48, right: 20, top: 36, bottom: 32 },
      xAxis: { type: 'category', data: xs, axisLabel: { color: textColor, fontSize: 11, hideOverlap: true } },
      yAxis: {
        type: 'value',
        scale: true,
        axisLabel: { color: textColor, fontSize: 11, formatter: `{value}${tempUnitLabel(unit)}` },
        splitLine: { lineStyle: { color: splitLine } },
      },
      series: [
        {
          name: 'P10–P90',
          type: 'custom',
          silent: true,
          z: 1,
          tooltip: { show: false },
          renderItem: (_: unknown, api: { value: (i: number) => number; coord: (pt: [number, number]) => [number, number] }) => {
            const idx = api.value(0);
            return {
              type: 'polygon',
              shape: {
                points: [
                  api.coord([idx, api.value(2)]),
                  api.coord([idx + 1, api.value(4)]),
                  api.coord([idx + 1, api.value(3)]),
                  api.coord([idx, api.value(1)]),
                ],
              },
              style: { fill: 'rgba(56,189,248,0.16)' },
            };
          },
          data: bandData,
        },
        {
          name: lang === 'zh' ? 'ERA5 实况真值' : 'ERA5 Truth',
          type: 'line',
          showSymbol: false,
          z: 8,
          lineStyle: { width: 2.6, color: '#10b981' },
          itemStyle: { color: '#10b981' },
          data: bt.hourly_series.map((p) => Number(convertTemp(p.truth_temp_c, unit).toFixed(2))),
        },
        {
          name: lang === 'zh' ? 'v2 动态 Huber + 谐波' : 'v2 Dynamic Huber + Harmonic',
          type: 'line',
          showSymbol: false,
          z: 10,
          lineStyle: { width: 2.4, color: '#38bdf8' },
          itemStyle: { color: '#38bdf8' },
          data: bt.hourly_series.map((p) => Number(convertTemp(p.fused_v2_temp_c, unit).toFixed(2))),
        },
        {
          name: lang === 'zh' ? 'v1 原始中位数基线' : 'v1 Raw Median',
          type: 'line',
          showSymbol: false,
          z: 6,
          lineStyle: { width: 1.8, type: 'dashed', color: '#f59e0b' },
          itemStyle: { color: '#f59e0b' },
          data: bt.hourly_series.map((p) => Number(convertTemp(p.median_v1_temp_c, unit).toFixed(2))),
        },
      ],
    };
  }, [bt, unit, lang, theme]);

  const heatOption = useMemo<ECBasicOption | null>(() => {
    if (!bt) return null;
    const isLight = theme === 'light';
    const textColor = isLight ? '#334155' : '#94a3b8';
    const hours = Array.from({ length: 24 }, (_, i) => `${String(i).padStart(2, '0')}h`);
    const compact = typeof window !== 'undefined' && window.innerWidth < 640;
    const models = bt.bias_by_hour.map((r) =>
      compact ? r.display_name.replace(/^Open-Meteo\s+/i, '') : r.display_name
    );
    const data: [number, number, number][] = [];
    let maxAbs = 1.5;
    bt.bias_by_hour.forEach((row, y) => {
      row.bias_by_hour.forEach((val, x) => {
        maxAbs = Math.max(maxAbs, Math.abs(val));
        data.push([x, y, Number(val.toFixed(2))]);
      });
    });

    return {
      tooltip: {
        position: 'top',
        confine: true,
        formatter: (p: { value: [number, number, number] }) => {
          const [h, m, v] = p.value;
          return `${models[m]} @ ${hours[h]}<br/>Bias: <b>${v > 0 ? '+' : ''}${v.toFixed(2)}°C</b>`;
        },
      },
      grid: { left: compact ? 68 : 112, right: compact ? 12 : 24, top: 14, bottom: 52 },
      xAxis: { type: 'category', data: hours, axisLabel: { color: textColor, fontSize: 10 } },
      yAxis: { type: 'category', data: models, axisLabel: { color: textColor, fontSize: 11 } },
      visualMap: {
        min: -maxAbs,
        max: maxAbs,
        calculable: false,
        orient: 'horizontal',
        left: 'center',
        bottom: 2,
        inRange: { color: ['#2563eb', '#38bdf8', '#1e293b', '#f59e0b', '#ef4444'] },
        textStyle: { color: textColor, fontSize: 10 },
        text: [lang === 'zh' ? '偏暖 (+°C)' : 'Warm (+°C)', lang === 'zh' ? '偏冷 (-°C)' : 'Cold (-°C)'],
      },
      series: [{ type: 'heatmap', data, label: { show: false } }],
    };
  }, [bt, lang, theme]);

  const leadTimeOption = useMemo<ECBasicOption | null>(() => {
    const curves = bt?.lead_time_curves;
    if (!curves || curves.length === 0) return null;
    const isLight = theme === 'light';
    const textColor = isLight ? '#334155' : '#94a3b8';
    const splitLine = isLight ? 'rgba(15,23,42,0.08)' : 'rgba(148,163,184,0.12)';
    const leads = [1, 2, 3, 5];
    const palette: Record<string, string> = {
      fusion_multi_median: '#38bdf8',
      open_meteo_aifs: '#ec4899',
      open_meteo_ecmwf: '#60a5fa',
      open_meteo_gfs: '#f59e0b',
      open_meteo_icon: '#a78bfa',
    };
    return {
      tooltip: {
        trigger: 'axis',
        confine: true,
        backgroundColor: isLight ? 'rgba(255,255,255,0.95)' : 'rgba(9,15,28,0.94)',
        borderColor: 'rgba(236,72,153,0.35)',
        textStyle: { color: isLight ? '#0f172a' : '#e2e8f0', fontSize: 12 },
      },
      legend: { top: 0, type: 'scroll', textStyle: { color: textColor, fontSize: 11 } },
      grid: { left: 48, right: 20, top: 36, bottom: 30 },
      xAxis: {
        type: 'category',
        data: leads.map((d) => `Day ${d}`),
        axisLabel: { color: textColor, fontSize: 11 },
      },
      yAxis: {
        type: 'value',
        name: 'MAE (°C)',
        nameTextStyle: { color: textColor, fontSize: 10 },
        axisLabel: { color: textColor, fontSize: 11, formatter: '{value}°' },
        splitLine: { lineStyle: { color: splitLine } },
      },
      series: curves.map((c) => {
        const byD = new Map(c.points.map((p) => [p.lead_days, p.mae_c]));
        const color = palette[c.model_id] || '#94a3b8';
        return {
          name: c.display_name,
          type: 'line',
          smooth: 0.25,
          symbolSize: c.is_fusion || c.is_ai ? 7 : 5,
          z: c.is_fusion ? 10 : c.is_ai ? 9 : 4,
          lineStyle: {
            width: c.is_fusion ? 3 : c.is_ai ? 2.5 : 1.7,
            type: c.is_fusion ? 'solid' : c.is_ai ? 'solid' : 'dashed',
            color,
          },
          itemStyle: { color },
          data: leads.map((d) => (byD.has(d) ? Number(byD.get(d)!.toFixed(2)) : null)),
        };
      }),
    };
  }, [bt, theme]);

  const seriesElRef = useECharts(seriesOption);
  const heatElRef = useECharts(heatOption);
  const leadTimeElRef = useECharts(leadTimeOption);

  const isLight = theme === 'light';

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h2 className="text-xl font-bold flex items-center gap-2">
            <FlaskConical className="w-5 h-5 text-violet-400" />
            {lang === 'zh' ? '历史回测实验室 · 24h 谐波校准与保形验证 (v4.0)' : 'Causal Backtest Lab · 24h Harmonics, CRPS & Lead-Time (v4.0)'}
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            {lang === 'zh'
              ? '实时评估多 NWP 历史预报 vs ERA5 实况：输出 MAE / CRPS / 80% 置信带覆盖率，拟合 24h 傅里叶昼夜偏差与保形缩放系数 α'
              : 'Evaluates historical multi-NWP vs ERA5 truth with causal 24h Fourier diurnal debiasing, CRPS & conformal coverage calibration'}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <select
            value={cityId}
            onChange={(e) => setCityId(e.target.value)}
            className={`px-3 py-2 rounded-xl text-xs font-medium border outline-none cursor-pointer ${
              isLight ? 'bg-white border-slate-300 text-slate-800' : 'bg-slate-900 border-slate-700 text-slate-100'
            }`}
          >
            {cities.map((c) => (
              <option key={c.id} value={c.id}>
                {cityDisplayName(c, lang)} ({Math.round(c.elevation_m)}m)
              </option>
            ))}
          </select>

          <select
            value={days}
            onChange={(e) => setDays(Number(e.target.value))}
            className={`px-3 py-2 rounded-xl text-xs font-medium border outline-none cursor-pointer ${
              isLight ? 'bg-white border-slate-300 text-slate-800' : 'bg-slate-900 border-slate-700 text-slate-100'
            }`}
          >
            {[5, 7, 10, 14].map((d) => (
              <option key={d} value={d}>
                {lang === 'zh' ? `回测 ${d} 天` : `${d} Days`}
              </option>
            ))}
          </select>

          <button
            onClick={handleResetPriors}
            title={lang === 'zh' ? '重置该城市学习权重' : 'Reset learned weights for this city'}
            className="px-3 py-2 rounded-xl text-xs glass-card hover:border-amber-400/50 text-slate-300 flex items-center gap-1.5 cursor-pointer"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            {lang === 'zh' ? '重置先验' : 'Reset'}
          </button>

          <button
            onClick={handleRun}
            disabled={loading}
            className="px-4 py-2 rounded-xl text-xs font-semibold bg-gradient-to-r from-violet-500 to-sky-500 hover:brightness-110 text-white shadow-lg shadow-violet-500/20 flex items-center gap-2 cursor-pointer disabled:opacity-50"
          >
            {loading ? <Loader2 className="w-4 h-4 animate-spin" /> : <Play className="w-4 h-4" />}
            {loading
              ? lang === 'zh'
                ? '正在运行因果回测...'
                : 'Running Backtest...'
              : lang === 'zh'
              ? '运行真实历史回测'
              : 'Run Live Backtest'}
          </button>
        </div>
      </div>

      {resetNote && (
        <div className="rounded-xl px-4 py-2.5 bg-amber-500/15 border border-amber-500/35 text-xs text-amber-300">
          {resetNote}
        </div>
      )}

      {error && (
        <div className="rounded-xl p-4 bg-rose-500/15 border border-rose-500/40 text-sm text-rose-300">{error}</div>
      )}

      {/* Longitudinal Collected Forecast Snapshots Panel */}
      {snapReport && (
        <div className="glass-card rounded-2xl p-4 border border-cyan-500/25 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-start gap-2.5">
            <Database className="w-4 h-4 text-cyan-400 shrink-0 mt-0.5" />
            <div>
              <div className="text-xs font-semibold text-cyan-300">
                {lang === 'zh' ? '本地多提前期预报快照闭环追踪 (6h / 24h / 48h / 72h)' : 'Longitudinal Forecast Snapshot Reconciliation'}
              </div>
              <div className="text-xs text-slate-400 mt-0.5">
                {lang === 'zh' ? snapReport.note_zh : snapReport.note_en}
              </div>
            </div>
          </div>
          {snapReport.buckets.length > 0 && (
            <div className="flex flex-wrap gap-2 text-xs tabular-nums">
              {snapReport.buckets.map((b) => (
                <span key={b.lead_hours} className="px-2.5 py-1 rounded-lg bg-slate-900/70 border border-slate-700">
                  T+{b.lead_hours}h: <b>{b.mae_temp_c.toFixed(2)}°C</b> (n={b.sample_count})
                </span>
              ))}
            </div>
          )}
        </div>
      )}

      {!bt && !loading && (
        <div className="glass-panel rounded-3xl p-10 text-center space-y-3 border border-violet-500/20">
          <FlaskConical className="w-12 h-12 text-violet-400 mx-auto opacity-85" />
          <h3 className="text-lg font-semibold">
            {lang === 'zh' ? '启动全球任意城市的 24h 谐波校准与概率回测' : 'Launch Causal 24h Harmonic & Probabilistic Verification'}
          </h3>
          <p className="text-xs sm:text-sm text-slate-400 max-w-2xl mx-auto">
            {lang === 'zh'
              ? '严格无泄漏 Walk-Forward 评估：实时计算 CRPS、MAE、RMSE、24h 傅里叶日变化偏差模型与在线保形置信带覆盖率，并将最优参数写回 SQLite 即刻赋能实时融合。'
              : 'Zero-leakage walk-forward evaluation computing MAE, RMSE, CRPS, 24h Fourier diurnal harmonics, and adaptive conformal interval scaling persisted straight into SQLite.'}
          </p>
          <button
            onClick={handleRun}
            className="mt-2 px-5 py-2.5 rounded-xl text-sm font-semibold bg-violet-500 hover:bg-violet-400 text-white cursor-pointer"
          >
            {lang === 'zh' ? '立即运行当前城市回测' : 'Run Backtest for Active City'}
          </button>
        </div>
      )}

      {bt && (
        <>
          <div className="glass-panel rounded-2xl p-5 border border-violet-500/30 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-sm font-semibold text-violet-300">
                <Award className="w-5 h-5" />
                <span>
                  {lang === 'zh' ? '消融实验与概率校准报告' : 'Ablation & Probabilistic Calibration Proof'} ·{' '}
                  {bt.start_date} ~ {bt.end_date} ({bt.total_hours}h)
                </span>
              </div>
              {bt.weights_updated && (
                <span className="inline-flex items-center gap-1.5 text-xs px-2.5 py-1 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                  <CheckCircle2 className="w-3.5 h-3.5" />
                  {lang === 'zh' ? '动态权重 + 24h 谐波 + α 已落库' : 'Weights, Harmonics & α Saved'}
                </span>
              )}
              <div className="inline-flex items-center gap-1.5">
                {(['csv', 'json', 'md'] as const).map((fmt) => (
                  <button
                    key={fmt}
                    onClick={() => handleExport(fmt)}
                    className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11px] font-medium glass-card hover:border-sky-400/50 text-slate-300 cursor-pointer"
                  >
                    <Download className="w-3 h-3 text-sky-400" />
                    {fmt.toUpperCase()}
                  </button>
                ))}
              </div>
            </div>
            {exportNote && (
              <div className="text-[11px] text-emerald-400">{exportNote}</div>
            )}

            <div className="grid grid-cols-2 sm:grid-cols-5 gap-3">
              <div className="glass-card rounded-xl p-3.5">
                <div className="text-[11px] text-slate-400">v2 MAE / CRPS</div>
                <div className="text-xl font-bold text-sky-400 tabular-nums mt-0.5">
                  {bt.ablation.v2_dynamic_mae.toFixed(2)}°{' '}
                  <span className="text-xs text-cyan-300">/ {bt.ablation.v2_crps.toFixed(2)}</span>
                </div>
              </div>
              <div className="glass-card rounded-xl p-3.5">
                <div className="text-[11px] text-slate-400">v1 {lang === 'zh' ? '中位数 MAE' : 'Median MAE'}</div>
                <div className="text-xl font-bold text-amber-400 tabular-nums mt-0.5">
                  {bt.ablation.v1_median_mae.toFixed(2)}°C
                </div>
              </div>
              <div className="glass-card rounded-xl p-3.5">
                <div className="text-[11px] text-slate-400 truncate">
                  {lang === 'zh' ? `最优单源 (${bt.ablation.best_single_model})` : `Best (${bt.ablation.best_single_model})`}
                </div>
                <div className="text-xl font-bold text-slate-200 tabular-nums mt-0.5">
                  {bt.ablation.best_single_mae.toFixed(2)}°C
                </div>
              </div>
              <div className="glass-card rounded-xl p-3.5">
                <div className="text-[11px] text-slate-400 flex items-center gap-1">
                  <TrendingDown className="w-3.5 h-3.5 text-emerald-400" />
                  {lang === 'zh' ? 'vs v1 降误' : 'vs v1 Gain'}
                </div>
                <div
                  className={`text-xl font-bold tabular-nums mt-0.5 ${
                    bt.ablation.improvement_vs_v1_pct >= 0 ? 'text-emerald-400' : 'text-amber-400'
                  }`}
                >
                  {bt.ablation.improvement_vs_v1_pct >= 0 ? '+' : ''}
                  {bt.ablation.improvement_vs_v1_pct.toFixed(1)}%
                </div>
              </div>
              <div className="glass-card rounded-xl p-3.5 col-span-2 sm:col-span-1">
                <div className="text-[11px] text-slate-400">
                  {lang === 'zh' ? 'P10–P90 覆盖率 / BSS' : 'Coverage / BSS'}
                </div>
                <div className="text-xl font-bold text-violet-300 tabular-nums mt-0.5">
                  {bt.ablation.p10_p90_coverage_pct.toFixed(1)}%{' '}
                  <span className="text-xs text-slate-400">
                    α={bt.ablation.learned_conformal_scale.toFixed(2)}
                    {bt.ablation.brier_skill_score_precip != null
                      ? ` · BSS ${bt.ablation.brier_skill_score_precip >= 0 ? '+' : ''}${bt.ablation.brier_skill_score_precip.toFixed(2)}`
                      : ''}
                  </span>
                </div>
              </div>
            </div>

            <p className="text-xs sm:text-sm text-slate-300 leading-relaxed">
              {lang === 'zh' ? bt.ablation.summary_zh : bt.ablation.summary_en}
            </p>

            {(bt.ablation.v2_wind_mae_ms != null || (bt.ablation.precip_reliability_bins?.length ?? 0) > 0) && (
              <div className="flex flex-wrap items-center gap-2 pt-2 border-t border-slate-700/40 text-[11px] tabular-nums">
                {bt.ablation.v2_wind_mae_ms != null && bt.ablation.v2_wind_mae_ms > 0 && (
                  <span className="px-2.5 py-1 rounded-lg bg-cyan-500/12 border border-cyan-500/30 text-cyan-300">
                    {lang === 'zh' ? '风速 MAE' : 'Wind MAE'}:{' '}
                    <b>{bt.ablation.v2_wind_mae_ms.toFixed(2)}</b> m/s
                    {bt.ablation.v1_wind_mae_ms != null ? ` (v1 ${bt.ablation.v1_wind_mae_ms.toFixed(2)})` : ''}
                  </span>
                )}
                {bt.ablation.calibrated_bss_precip != null && (
                  <span className="px-2.5 py-1 rounded-lg bg-emerald-500/12 border border-emerald-500/30 text-emerald-300">
                    {lang === 'zh' ? 'PAV 校准降水 BSS' : 'PAV Calibrated Precip BSS'}:{' '}
                    <b>{bt.ablation.calibrated_bss_precip >= 0 ? '+' : ''}{bt.ablation.calibrated_bss_precip.toFixed(3)}</b>
                  </span>
                )}
                {(bt.ablation.precip_reliability_bins ?? []).map((b) => (
                  <span
                    key={b.bin_center_pct}
                    className="px-2 py-1 rounded-lg bg-slate-900/70 border border-slate-700/60 text-slate-300"
                  >
                    P {b.forecast_mean_pct.toFixed(0)}% → obs {b.observed_freq_pct.toFixed(0)}% (n={b.count})
                  </span>
                ))}
              </div>
            )}
          </div>

          <div className="glass-card rounded-2xl p-5 overflow-x-auto">
            <h3 className="font-semibold text-base mb-3">
              {lang === 'zh' ? '多模型准度与概率评分榜 (MAE · RMSE · CRPS · 24h 谐波)' : 'Model Accuracy & Probabilistic Leaderboard'}
            </h3>
            <table className="w-full min-w-[640px] text-xs text-left border-collapse">
              <thead>
                <tr className="border-b border-slate-700/50 text-slate-400 whitespace-nowrap">
                  <th className="py-2.5 pr-3">#</th>
                  <th
                    className={`py-2.5 pr-3 sticky left-0 z-10 ${
                      isLight ? 'bg-white/95' : 'bg-slate-900/95'
                    }`}
                  >
                    {lang === 'zh' ? '模型 / 策略' : 'Model / Strategy'}
                  </th>
                  <th className="py-2.5 px-2.5 text-right">MAE (°C)</th>
                  <th className="py-2.5 px-2.5 text-right">RMSE (°C)</th>
                  <th className="py-2.5 px-2.5 text-right">CRPS</th>
                  <th className="py-2.5 px-2.5 text-right">Bias</th>
                  <th className="py-2.5 px-2.5 text-right">Brier</th>
                  <th className="py-2.5 px-2.5 text-right">{lang === 'zh' ? 'vs v1 增益' : 'vs v1'}</th>
                  <th className="py-2.5 pl-2.5 text-right">{lang === 'zh' ? '权重' : 'W'}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60 tabular-nums whitespace-nowrap">
                {bt.leaderboard.map((row, idx) => (
                  <tr
                    key={row.model_id}
                    className={
                      row.model_id === 'fusion_v2_huber'
                        ? 'bg-sky-500/12 font-semibold'
                        : row.model_id === 'baseline_v1_median'
                        ? 'bg-amber-500/8'
                        : ''
                    }
                  >
                    <td className="py-2.5 pr-3 text-slate-400">{idx + 1}</td>
                    <td
                      className={`py-2.5 pr-3 font-sans sticky left-0 z-10 ${
                        isLight ? 'bg-white/95' : 'bg-slate-900/95'
                      }`}
                    >
                      <span className={row.model_id === 'fusion_v2_huber' ? 'text-sky-300 font-semibold' : ''}>
                        {row.model_id === 'fusion_v2_huber'
                          ? lang === 'zh'
                            ? row.display_name
                            : 'v2 Dynamic Huber + 24h Harmonic'
                          : row.model_id === 'baseline_v1_median'
                          ? lang === 'zh'
                            ? row.display_name
                            : 'v1 Static Median Baseline'
                          : row.display_name}
                      </span>
                      {row.model_id === 'open_meteo_aifs' && (
                        <span className="ml-1.5 inline-block text-[9px] px-1.5 py-0.5 rounded bg-pink-500/20 text-pink-300 border border-pink-500/40 font-semibold align-middle">
                          AI
                        </span>
                      )}
                    </td>
                    <td className="py-2.5 px-2.5 text-right font-semibold">{row.mae_temp_c.toFixed(3)}</td>
                    <td className="py-2.5 px-2.5 text-right">{row.rmse_temp_c.toFixed(3)}</td>
                    <td className="py-2.5 px-2.5 text-right text-cyan-300">{row.crps_temp_c.toFixed(3)}</td>
                    <td
                      className={`py-2.5 px-2.5 text-right ${
                        row.mean_bias_c > 0.4 ? 'text-rose-400' : row.mean_bias_c < -0.4 ? 'text-sky-400' : 'text-slate-300'
                      }`}
                    >
                      {row.mean_bias_c > 0 ? '+' : ''}
                      {row.mean_bias_c.toFixed(2)}°
                    </td>
                    <td className="py-2.5 px-2.5 text-right">{row.brier_precip.toFixed(3)}</td>
                    <td
                      className={`py-2.5 px-2.5 text-right font-medium ${
                        row.skill_vs_median_pct > 0 ? 'text-emerald-400' : row.skill_vs_median_pct < 0 ? 'text-rose-400' : 'text-slate-400'
                      }`}
                    >
                      {row.skill_vs_median_pct > 0 ? '+' : ''}
                      {row.skill_vs_median_pct.toFixed(1)}%
                    </td>
                    <td className="py-2.5 pl-2.5 text-right text-violet-300">
                      {row.is_fusion ? '—' : row.learned_weight.toFixed(2)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="grid grid-cols-1 xl:grid-cols-2 gap-5">
            <div className="glass-card rounded-2xl p-5">
              <h3 className="font-semibold text-sm mb-2">
                {lang === 'zh' ? 'ERA5 实况 vs v2 融合（含保形 P10–P90 区间）vs v1 中位数' : 'ERA5 Truth vs v2 Fusion (P10–P90) vs v1 Median'}
              </h3>
              <div ref={seriesElRef} className="w-full h-[300px]" />
            </div>

            <div className="glass-card rounded-2xl p-5">
              <h3 className="font-semibold text-sm mb-2">
                {lang === 'zh' ? '24 小时日变化系统偏差热力图 (谐波去偏拟合对象)' : '24-Hour Diurnal Systematic Bias Heatmap'}
              </h3>
              <div ref={heatElRef} className="w-full h-[300px]" />
            </div>
          </div>

          {bt.lead_time_curves && bt.lead_time_curves.length > 0 && (
            <div className="glass-card rounded-2xl p-5">
              <div className="flex flex-wrap items-center justify-between gap-2 mb-2">
                <h3 className="font-semibold text-sm">
                  {lang === 'zh'
                    ? '多提前期预报衰减曲线（Day 1 → Day 5 · AI 大模型 vs 物理模式）'
                    : 'Lead-Time Skill Decay Curve (Day 1 → Day 5 · AI vs Physics)'}
                </h3>
                <span className="text-[11px] text-slate-400">
                  {lang === 'zh' ? '数据来源：Open-Meteo Previous Runs API' : 'Source: Open-Meteo Previous Runs API'}
                </span>
              </div>
              <div ref={leadTimeElRef} className="w-full h-[290px]" />
            </div>
          )}
        </>
      )}
    </div>
  );
};
export default BacktestLabView;
