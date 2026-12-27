import React, { useEffect, useMemo, useState } from 'react';
import { Eye, GitCompare, Info } from 'lucide-react';
import type { ECBasicOption } from 'echarts/types/dist/shared';
import type { FusedHourlyPoint, FusedWeatherReport, Lang, UnitSystem } from '../lib/types';
import { convertTemp, formatLocalTime, MODEL_COLORS, tempUnitLabel } from '../lib/units';
import { useECharts } from '../lib/useECharts';
import { useWeatherStore } from '../store/useWeatherStore';

type MetricTab = 'temp' | 'precip' | 'wind' | 'humidity';
type Horizon = 24 | 48 | 72 | 168;

interface Props {
  report: FusedWeatherReport;
  unit: UnitSystem;
  lang: Lang;
  theme: 'dark' | 'light';
  onSelectHour: (pt: FusedHourlyPoint) => void;
}

export const SpaghettiChart: React.FC<Props> = ({ report, unit, lang, theme, onSelectHour }) => {
  const experienceMode = useWeatherStore((s) => s.experienceMode);
  const [metric, setMetric] = useState<MetricTab>('temp');
  const [horizon, setHorizon] = useState<Horizon>(72);
  const [showV1Baseline, setShowV1Baseline] = useState(true);
  const [showConfidenceBand, setShowConfidenceBand] = useState(true);
  const [showEnsemble, setShowEnsemble] = useState(true);
  const [expandedInSimple, setExpandedInSimple] = useState(false);

  const ensembleMap = useMemo(() => {
    const m = new Map<number, { p10: number; p50: number; p90: number; std: number }>();
    for (const h of report.ensemble?.hourly ?? []) {
      m.set(h.timestamp, { p10: h.p10_c, p50: h.p50_c, p90: h.p90_c, std: h.std_c });
    }
    return m;
  }, [report.ensemble]);
  const hasEnsemble = ensembleMap.size > 2;

  const showDetailedModels = experienceMode === 'pro' || expandedInSimple;

  const providerList = useMemo(() => {
    const map = new Map<string, string>();
    for (const h of report.hourly.slice(0, 24)) {
      for (const c of h.contributions) {
        map.set(c.provider_id, c.provider_name);
      }
    }
    return Array.from(map.entries()).map(([id, name]) => ({ id, name }));
  }, [report]);

  const [visibleModels, setVisibleModels] = useState<Record<string, boolean>>({});

  useEffect(() => {
    const init: Record<string, boolean> = {};
    for (const p of providerList) init[p.id] = true;
    setVisibleModels((prev) => ({ ...init, ...prev }));
  }, [providerList]);

  const slice = useMemo(() => report.hourly.slice(0, horizon), [report.hourly, horizon]);

  const option = useMemo<ECBasicOption>(() => {
    const isLight = theme === 'light';
    const textColor = isLight ? '#334155' : '#94a3b8';
    const splitLine = isLight ? 'rgba(15,23,42,0.08)' : 'rgba(148,163,184,0.12)';
    const tz = report.city.timezone || 'UTC';

    const labels = slice.map((pt) =>
      formatLocalTime(pt.timestamp, tz, { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })
    );

    const series: Record<string, unknown>[] = [];

    if (metric === 'temp') {
      const tUnit = tempUnitLabel(unit);

      // P0 FIX: Exact custom polygon confidence ribbon — works flawlessly for negative & zero-crossing temps!
      if (showConfidenceBand && slice.length > 1) {
        const p10Arr = slice.map((p) => Number(convertTemp(p.temp_p10, unit).toFixed(2)));
        const p90Arr = slice.map((p) => Number(convertTemp(p.temp_p90, unit).toFixed(2)));
        const spreads = slice.map((p) => p.temp_max - p.temp_min);

        // Segment-by-segment trapezoid polygons so high-divergence intervals tint subtly amber!
        const bandData = slice.slice(0, -1).map((_, idx) => [
          idx,
          p10Arr[idx],
          p90Arr[idx],
          p10Arr[idx + 1],
          p90Arr[idx + 1],
          spreads[idx],
        ]);

        series.push({
          name: lang === 'zh' ? 'P10–P90 保形置信带' : 'P10–P90 Conformal Band',
          type: 'custom',
          silent: true,
          z: 1,
          tooltip: { show: false },
          renderItem: (_params: unknown, api: { value: (i: number) => number; coord: (pt: [number, number]) => [number, number] }) => {
            const idx = api.value(0);
            const y10a = api.value(1);
            const y90a = api.value(2);
            const y10b = api.value(3);
            const y90b = api.value(4);
            const spread = api.value(5);

            const pTopL = api.coord([idx, y90a]);
            const pTopR = api.coord([idx + 1, y90b]);
            const pBotR = api.coord([idx + 1, y10b]);
            const pBotL = api.coord([idx, y10a]);

            const isDivergent = spread >= 3.8;
            const fill = isDivergent
              ? isLight
                ? 'rgba(245, 158, 11, 0.24)'
                : 'rgba(245, 158, 11, 0.22)'
              : isLight
              ? 'rgba(14, 165, 233, 0.18)'
              : 'rgba(56, 189, 248, 0.17)';

            return {
              type: 'polygon',
              shape: { points: [pTopL, pTopR, pBotR, pBotL] },
              style: { fill },
            };
          },
          data: bandData,
        });
      }

      // Individual NWP & AI model spaghetti curves (shown in Pro mode or when expanded)
      if (showDetailedModels) {
        for (const p of providerList) {
          if (!visibleModels[p.id]) continue;
          const color = MODEL_COLORS[p.id] || '#94a3b8';
          series.push({
            name: p.name,
            type: 'line',
            smooth: 0.25,
            showSymbol: false,
            z: 3,
            data: slice.map((pt) => {
              const c = pt.contributions.find((x) => x.provider_id === p.id);
              return c?.bias_adjusted_temp_c != null
                ? Number(convertTemp(c.bias_adjusted_temp_c, unit).toFixed(2))
                : null;
            }),
            lineStyle: { width: 1.35, opacity: 0.62, color },
            itemStyle: { color },
          });
        }
      }

      // Honest uncalibrated v1 Baseline Median dashed line (Pro / expanded only)
      if (showDetailedModels && showV1Baseline) {
        series.push({
          name: lang === 'zh' ? 'v1 原始中位数基线' : 'v1 Raw Median Baseline',
          type: 'line',
          smooth: 0.25,
          showSymbol: false,
          z: 6,
          data: slice.map((p) => Number(convertTemp(p.temp_baseline_median, unit).toFixed(2))),
          lineStyle: { width: 1.8, type: 'dashed', color: '#f59e0b' },
          itemStyle: { color: '#f59e0b' },
        });
      }

      // 51-member ECMWF IFS Ensemble P10–P90 chaotic envelope (violet)
      if (showDetailedModels && showEnsemble && hasEnsemble && slice.length > 1) {
        const ensData = slice
          .slice(0, -1)
          .map((p, idx) => {
            const a = ensembleMap.get(p.timestamp);
            const b = ensembleMap.get(slice[idx + 1].timestamp);
            if (!a || !b) return null;
            return [
              idx,
              Number(convertTemp(a.p10, unit).toFixed(2)),
              Number(convertTemp(a.p90, unit).toFixed(2)),
              Number(convertTemp(b.p10, unit).toFixed(2)),
              Number(convertTemp(b.p90, unit).toFixed(2)),
            ];
          })
          .filter((x): x is number[] => x !== null);

        if (ensData.length > 0) {
          series.push({
            name: `ECMWF ENS (${report.ensemble?.member_count ?? 51})`,
            type: 'custom',
            silent: true,
            z: 2,
            tooltip: { show: false },
            renderItem: (
              _params: unknown,
              api: { value: (i: number) => number; coord: (pt: [number, number]) => [number, number] }
            ) => {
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
                style: {
                  fill: isLight ? 'rgba(168, 85, 247, 0.11)' : 'rgba(168, 85, 247, 0.14)',
                  stroke: 'rgba(192, 132, 252, 0.35)',
                  lineWidth: 0.7,
                },
              };
            },
            data: ensData,
          });
          series.push({
            name: lang === 'zh' ? 'ECMWF ENS 中位' : 'ECMWF ENS P50',
            type: 'line',
            smooth: 0.25,
            showSymbol: false,
            z: 4,
            data: slice.map((p) => {
              const e = ensembleMap.get(p.timestamp);
              return e ? Number(convertTemp(e.p50, unit).toFixed(2)) : null;
            }),
            lineStyle: { width: 1.4, type: 'dotted', color: '#c084fc' },
            itemStyle: { color: '#c084fc' },
          });
        }
      }

      // v2 Fused Dynamic Huber + Diurnal Calibration bold line
      series.push({
        name: lang === 'zh' ? `v2 动态融合 (${tUnit})` : `v2 Dynamic Fusion (${tUnit})`,
        type: 'line',
        smooth: 0.25,
        showSymbol: false,
        symbolSize: 7,
        z: 10,
        data: slice.map((p) => Number(convertTemp(p.temp_c, unit).toFixed(2))),
        lineStyle: {
          width: 3.2,
          color: '#38bdf8',
          shadowColor: 'rgba(56,189,248,0.45)',
          shadowBlur: 10,
        },
        itemStyle: { color: '#38bdf8' },
      });
    } else if (metric === 'precip') {
      series.push(
        {
          name: lang === 'zh' ? '融合降水量 (mm/h)' : 'Fused Precip (mm/h)',
          type: 'bar',
          yAxisIndex: 0,
          barMaxWidth: 14,
          data: slice.map((p) => p.precip_mm),
          itemStyle: { color: '#38bdf8', borderRadius: [4, 4, 0, 0] },
        },
        {
          name: lang === 'zh' ? 'P90 极端降水上限' : 'P90 Upper Bound',
          type: 'line',
          yAxisIndex: 0,
          showSymbol: false,
          data: slice.map((p) => p.precip_p90),
          lineStyle: { width: 1.4, type: 'dotted', color: '#818cf8' },
          itemStyle: { color: '#818cf8' },
        },
        {
          name: lang === 'zh' ? '降水概率 (%)' : 'Precip Prob (%)',
          type: 'line',
          yAxisIndex: 1,
          smooth: 0.3,
          showSymbol: false,
          data: slice.map((p) => p.precip_prob_pct),
          lineStyle: { width: 2.5, color: '#2dd4bf' },
          itemStyle: { color: '#2dd4bf' },
        }
      );
    } else if (metric === 'wind') {
      series.push(
        {
          name: lang === 'zh' ? '矢量融合风速 (m/s)' : 'Vector Fused Wind (m/s)',
          type: 'line',
          yAxisIndex: 0,
          smooth: 0.25,
          showSymbol: false,
          data: slice.map((p) => p.wind_speed_ms),
          lineStyle: { width: 2.8, color: '#38bdf8' },
          areaStyle: { color: 'rgba(56,189,248,0.12)' },
          itemStyle: { color: '#38bdf8' },
        },
        {
          name: lang === 'zh' ? '风向一致度 R (%)' : 'Wind Dir Consensus R (%)',
          type: 'line',
          yAxisIndex: 1,
          smooth: 0.25,
          showSymbol: false,
          data: slice.map((p) => Math.round(p.wind_dir_consensus * 100)),
          lineStyle: { width: 2, type: 'dashed', color: '#34d399' },
          itemStyle: { color: '#34d399' },
        }
      );
    } else {
      series.push(
        {
          name: lang === 'zh' ? '相对湿度 (%)' : 'Humidity (%)',
          type: 'line',
          yAxisIndex: 0,
          smooth: 0.25,
          showSymbol: false,
          data: slice.map((p) => p.humidity_pct),
          lineStyle: { width: 2.6, color: '#22d3ee' },
          areaStyle: { color: 'rgba(34,211,238,0.12)' },
          itemStyle: { color: '#22d3ee' },
        },
        {
          name: lang === 'zh' ? '海平面气压 (hPa)' : 'Pressure (hPa)',
          type: 'line',
          yAxisIndex: 1,
          smooth: 0.25,
          showSymbol: false,
          data: slice.map((p) => p.pressure_hpa),
          lineStyle: { width: 2.2, color: '#a78bfa' },
          itemStyle: { color: '#a78bfa' },
        }
      );
    }

    const dualAxis = metric !== 'temp';
    const compact = typeof window !== 'undefined' && window.innerWidth < 640;

    return {
      animationDuration: 320,
      grid: {
        left: compact ? 36 : 52,
        right: compact ? (dualAxis ? 34 : 10) : dualAxis ? 52 : 20,
        top: 24,
        bottom: 38,
      },
      tooltip: {
        trigger: 'axis',
        confine: true,
        backgroundColor: isLight ? 'rgba(255,255,255,0.96)' : 'rgba(9,15,28,0.94)',
        borderColor: isLight ? '#cbd5e1' : 'rgba(56,189,248,0.35)',
        textStyle: { color: isLight ? '#0f172a' : '#e2e8f0', fontSize: 12 },
        formatter: (params: unknown) => {
          const list = Array.isArray(params) ? params : [];
          if (!list.length) return '';
          const idx = list[0].dataIndex as number;
          const pt = slice[idx];
          if (!pt) return '';
          const header = `<div style="font-weight:600;margin-bottom:4px">${labels[idx]} · ${
            lang === 'zh' ? '共识度' : 'Consensus'
          } ${pt.consensus_score.toFixed(0)}% (N_eff=${pt.effective_independent_sources.toFixed(1)})</div>`;
          const rows = list
            .filter((p) => p.seriesType !== 'custom' && p.value != null)
            .map(
              (p) =>
                `<div style="display:flex;justify-content:space-between;gap:14px"><span>${p.marker}${p.seriesName}</span><b style="font-family:monospace">${p.value}</b></div>`
            )
            .join('');
          const extra =
            metric === 'temp'
              ? `<div style="margin-top:5px;padding-top:4px;border-top:1px solid rgba(148,163,184,0.2);font-size:11px;color:#94a3b8">${
                  lang === 'zh' ? '点击此点打开逐源审计抽屉' : 'Click point to open Source Audit'
                } · P10–P90 (α=${pt.conformal_scale_applied.toFixed(2)}): ${convertTemp(pt.temp_p10, unit).toFixed(1)}~${convertTemp(pt.temp_p90, unit).toFixed(1)}${tempUnitLabel(unit)}</div>`
              : '';
          return header + rows + extra;
        },
      },
      xAxis: {
        type: 'category',
        data: labels,
        boundaryGap: metric === 'precip',
        axisLabel: { color: textColor, fontSize: 11, hideOverlap: true },
        axisLine: { lineStyle: { color: splitLine } },
      },
      yAxis: dualAxis
        ? [
            {
              type: 'value',
              axisLabel: { color: textColor, fontSize: 11 },
              splitLine: { lineStyle: { color: splitLine } },
              min: metric === 'precip' ? 0 : undefined,
            },
            {
              type: 'value',
              min: metric === 'humidity' ? undefined : 0,
              max: metric === 'humidity' ? undefined : 100,
              scale: metric === 'humidity',
              axisLabel: { color: textColor, fontSize: 11 },
              splitLine: { show: false },
            },
          ]
        : {
            type: 'value',
            scale: true,
            axisLabel: { color: textColor, fontSize: 11, formatter: `{value}${tempUnitLabel(unit)}` },
            splitLine: { lineStyle: { color: splitLine } },
          },
      series,
    };
  }, [slice, metric, unit, lang, theme, showV1Baseline, showConfidenceBand, showDetailedModels, visibleModels, providerList, report.city.timezone]);

  const containerRef = useECharts(option, (params) => {
    if (typeof params.dataIndex === 'number' && slice[params.dataIndex]) {
      onSelectHour(slice[params.dataIndex]);
    }
  });

  const isLight = theme === 'light';

  return (
    <div className="glass-card rounded-2xl p-4 sm:p-5">
      <div className="flex flex-wrap items-center justify-between gap-3 mb-3">
        <div>
          <h3 className="font-semibold text-base flex items-center gap-2">
            <span>{lang === 'zh' ? '多源预报融合与保形置信带曲线 (Spaghetti + Conformal Ribbon)' : 'Multi-Source Spaghetti & Conformal Confidence Ribbon'}</span>
          </h3>
          <p className={`text-xs mt-0.5 flex items-center gap-1.5 ${isLight ? 'text-slate-500' : 'text-slate-400'}`}>
            <Info className="w-3.5 h-3.5 text-sky-400" />
            {lang === 'zh'
              ? '高分歧时段置信带自动琥珀色高亮；点击任意时刻打开 24h 谐波校准、共线性折扣与 MAD 审计抽屉'
              : 'High-divergence spans tint amber; click any timestamp to inspect diurnal bias, collinearity & MAD weights'}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className={`inline-flex rounded-xl p-0.5 border ${isLight ? 'bg-slate-100 border-slate-200' : 'bg-slate-900/70 border-slate-800'}`}>
            {(
              [
                ['temp', '气温', 'Temp'],
                ['precip', '降水', 'Precip'],
                ['wind', '风场', 'Wind'],
                ['humidity', '温湿压', 'RH/hPa'],
              ] as const
            ).map(([k, zh, en]) => (
              <button
                key={k}
                onClick={() => setMetric(k)}
                className={`px-2.5 py-1 rounded-lg text-xs font-medium transition-colors cursor-pointer ${
                  metric === k
                    ? 'bg-sky-500 text-white shadow'
                    : isLight
                    ? 'text-slate-600 hover:text-slate-900'
                    : 'text-slate-400 hover:text-slate-100'
                }`}
              >
                {lang === 'zh' ? zh : en}
              </button>
            ))}
          </div>

          <div className={`inline-flex rounded-xl p-0.5 border ${isLight ? 'bg-slate-100 border-slate-200' : 'bg-slate-900/70 border-slate-800'}`}>
            {([24, 48, 72, 168] as Horizon[]).map((h) => (
              <button
                key={h}
                onClick={() => setHorizon(h)}
                className={`px-2 py-1 rounded-lg text-xs font-medium tabular-nums cursor-pointer ${
                  horizon === h
                    ? 'bg-cyan-500/25 text-cyan-300 border border-cyan-500/40'
                    : 'text-slate-400 hover:text-slate-200 border border-transparent'
                }`}
              >
                {h === 168 ? '7d' : `${h}h`}
              </button>
            ))}
          </div>
        </div>
      </div>

      {metric === 'temp' && (
        <div className="flex flex-nowrap sm:flex-wrap items-center gap-1.5 mb-3 overflow-x-auto pb-1">
          {!showDetailedModels ? (
            <>
              <button
                onClick={() => setShowConfidenceBand((v) => !v)}
                className={`shrink-0 inline-flex items-center gap-1.5 text-xs px-2.5 py-1 rounded-full border transition-all cursor-pointer ${
                  showConfidenceBand
                    ? 'bg-sky-500/15 text-sky-300 border-sky-500/40'
                    : 'bg-slate-800/40 text-slate-500 border-slate-700/50'
                }`}
              >
                <Eye className="w-3 h-3" />
                {lang === 'zh' ? '可能温度范围 (P10–P90)' : 'Range (P10–P90)'}
              </button>
              <button
                onClick={() => setExpandedInSimple(true)}
                className="shrink-0 inline-flex items-center gap-1.5 text-xs px-3 py-1 rounded-full border border-violet-400/40 bg-violet-500/12 text-violet-300 hover:bg-violet-500/20 transition-all cursor-pointer"
              >
                <GitCompare className="w-3 h-3" />
                {lang === 'zh'
                  ? `展开 ${providerList.length} 源明细曲线（含 AI）`
                  : `Show ${providerList.length} Source Curves (incl. AI)`}
              </button>
            </>
          ) : (
            <>
              {experienceMode === 'simple' && (
                <button
                  onClick={() => setExpandedInSimple(false)}
                  className="shrink-0 inline-flex items-center gap-1 text-xs px-2.5 py-1 rounded-full border border-slate-600 text-slate-300 cursor-pointer"
                >
                  {lang === 'zh' ? '收起明细' : 'Collapse'}
                </button>
              )}
              <button
                onClick={() => setShowV1Baseline((v) => !v)}
                className={`shrink-0 inline-flex items-center gap-1.5 text-xs px-2.5 py-1 rounded-full border transition-all cursor-pointer ${
                  showV1Baseline
                    ? 'bg-amber-500/15 text-amber-300 border-amber-500/40'
                    : 'bg-slate-800/40 text-slate-500 border-slate-700/50'
                }`}
              >
                <GitCompare className="w-3 h-3" />
                {lang === 'zh' ? '对比原版 v1 原始中位数' : 'Compare v1 Raw Median'}
              </button>

              <button
                onClick={() => setShowConfidenceBand((v) => !v)}
                className={`shrink-0 inline-flex items-center gap-1.5 text-xs px-2.5 py-1 rounded-full border transition-all cursor-pointer ${
                  showConfidenceBand
                    ? 'bg-sky-500/15 text-sky-300 border-sky-500/40'
                    : 'bg-slate-800/40 text-slate-500 border-slate-700/50'
                }`}
              >
                <Eye className="w-3 h-3" />
                P10–P90
              </button>

              {hasEnsemble && (
                <button
                  onClick={() => setShowEnsemble((v) => !v)}
                  className={`shrink-0 inline-flex items-center gap-1.5 text-xs px-2.5 py-1 rounded-full border transition-all cursor-pointer ${
                    showEnsemble
                      ? 'bg-purple-500/18 text-purple-300 border-purple-400/50'
                      : 'bg-slate-800/40 text-slate-500 border-slate-700/50'
                  }`}
                >
                  <span className="w-2 h-2 rounded-full bg-purple-400" />
                  {`ECMWF ENS (${report.ensemble?.member_count ?? 51})`}
                </button>
              )}

              <span className="shrink-0 h-3.5 w-px bg-slate-700/60 mx-0.5" />

              {providerList.map((p) => {
                const on = visibleModels[p.id] ?? true;
                const color = MODEL_COLORS[p.id] || '#94a3b8';
                return (
                  <button
                    key={p.id}
                    onClick={() => setVisibleModels((prev) => ({ ...prev, [p.id]: !on }))}
                    className={`shrink-0 inline-flex items-center gap-1.5 text-[11px] px-2.5 py-1 rounded-full border transition-all cursor-pointer ${
                      on
                        ? isLight
                          ? 'bg-white border-slate-300 text-slate-700'
                          : 'bg-slate-800/70 border-slate-700 text-slate-200'
                        : 'opacity-40 border-slate-800 text-slate-500'
                    }`}
                  >
                    <span className="w-2 h-2 rounded-full" style={{ backgroundColor: color }} />
                    {p.name}
                  </button>
                );
              })}
            </>
          )}
        </div>
      )}

      <div ref={containerRef} className="w-full h-[330px] sm:h-[370px]" />
    </div>
  );
};
