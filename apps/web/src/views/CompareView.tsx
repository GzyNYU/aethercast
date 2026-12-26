import React, { useEffect, useMemo, useState } from 'react';
import type { ECBasicOption } from 'echarts/types/dist/shared';
import { Check, Download, Layers, Loader2, RefreshCw } from 'lucide-react';
import { WeatherIcon } from '../components/WeatherIcon';
import { isNativeMobile } from '../lib/platform';
import { transport } from '../lib/transport';
import type { FusedWeatherReport } from '../lib/types';
import { cityDisplayName, convertTemp, formatLocalTime, formatTemp, formatWind, tempUnitLabel } from '../lib/units';
import { useECharts } from '../lib/useECharts';
import { useWeatherStore } from '../store/useWeatherStore';

const PALETTE = ['#38bdf8', '#f59e0b', '#34d399', '#a78bfa', '#fb7185', '#2dd4bf', '#fb923c', '#818cf8'];

export const CompareView: React.FC = () => {
  const { cities, unit, lang, theme } = useWeatherStore();
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [reports, setReports] = useState<FusedWeatherReport[]>([]);
  const [loading, setLoading] = useState(false);
  const [metric, setMetric] = useState<'temp' | 'precip' | 'consensus'>('temp');
  const [exportToast, setExportToast] = useState<string | null>(null);

  useEffect(() => {
    if (cities.length > 0 && selectedIds.length === 0) {
      setSelectedIds(cities.slice(0, Math.min(4, cities.length)).map((c) => c.id));
    }
  }, [cities, selectedIds.length]);

  const loadComparison = async (ids: string[]) => {
    if (ids.length === 0) {
      setReports([]);
      return;
    }
    setLoading(true);
    try {
      const res = await transport.compareCities(ids, 5);
      setReports(res);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (selectedIds.length > 0) loadComparison(selectedIds);
  }, [selectedIds]);

  const option = useMemo<ECBasicOption | null>(() => {
    if (reports.length === 0) return null;
    const isLight = theme === 'light';
    const textColor = isLight ? '#334155' : '#94a3b8';
    const splitLine = isLight ? 'rgba(15,23,42,0.08)' : 'rgba(148,163,184,0.12)';
    const baseHours = reports[0].hourly.slice(0, 72);
    const xLabels = baseHours.map((h) =>
      formatLocalTime(h.timestamp, Intl.DateTimeFormat().resolvedOptions().timeZone, {
        month: 'numeric',
        day: 'numeric',
        hour: '2-digit',
      })
    );

    return {
      tooltip: {
        trigger: 'axis',
        confine: true,
        backgroundColor: isLight ? 'rgba(255,255,255,0.95)' : 'rgba(9,15,28,0.94)',
        borderColor: 'rgba(56,189,248,0.35)',
        textStyle: { color: isLight ? '#0f172a' : '#e2e8f0', fontSize: 12 },
      },
      legend: {
        type: 'scroll',
        top: 0,
        textStyle: { color: textColor },
        pageTextStyle: { color: textColor },
      },
      grid: { left: 48, right: 20, top: 38, bottom: 32 },
      xAxis: {
        type: 'category',
        data: xLabels,
        axisLabel: { color: textColor, fontSize: 11, hideOverlap: true },
      },
      yAxis: {
        type: 'value',
        scale: metric === 'temp',
        axisLabel: {
          color: textColor,
          fontSize: 11,
          formatter: metric === 'temp' ? `{value}${tempUnitLabel(unit)}` : '{value}%',
        },
        splitLine: { lineStyle: { color: splitLine } },
      },
      series: reports.map((r, idx) => ({
        name: cityDisplayName(r.city, lang),
        type: 'line',
        smooth: 0.25,
        showSymbol: false,
        lineStyle: { width: 2.6, color: PALETTE[idx % PALETTE.length] },
        itemStyle: { color: PALETTE[idx % PALETTE.length] },
        data: r.hourly.slice(0, 72).map((h) => {
          if (metric === 'temp') return Number(convertTemp(h.temp_c, unit).toFixed(1));
          if (metric === 'precip') return Number(h.precip_prob_pct.toFixed(0));
          return Number(h.consensus_score.toFixed(0));
        }),
      })),
    };
  }, [reports, metric, unit, lang, theme]);

  const chartElRef = useECharts(option);

  const toggleCity = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : prev.length < 8 ? [...prev, id] : prev
    );
  };

  const showExportToast = (msg: string) => {
    setExportToast(msg);
    setTimeout(() => setExportToast(null), 2500);
  };

  const exportFile = async (format: 'json' | 'csv') => {
    let content = '';
    let mime = 'application/json';
    if (format === 'json') {
      content = JSON.stringify(reports, null, 2);
    } else {
      mime = 'text/csv;charset=utf-8';
      const header =
        'City,Country,Elevation_m,Temp_C,FeelsLike_C,P10_C,P90_C,Wind_ms,PrecipProb_pct,Consensus_pct,ActiveSources\n';
      const rows = reports
        .map(
          (r) =>
            `"${r.city.name}","${r.city.country}",${r.city.elevation_m},${r.current.temp_c},${r.current.feels_like_c},${r.current.temp_p10},${r.current.temp_p90},${r.current.wind_speed_ms},${r.current.precip_prob_pct},${r.current.consensus_score},${r.active_source_count}`
        )
        .join('\n');
      content = header + rows;
    }

    if (isNativeMobile()) {
      if (typeof navigator !== 'undefined' && typeof navigator.share === 'function') {
        try {
          await navigator.share({ title: `aethercast-compare.${format}`, text: content });
          return;
        } catch {
          // Fall back to clipboard if user cancels or WebView rejects share payload
        }
      }
      try {
        await navigator.clipboard.writeText(content);
        showExportToast(
          lang === 'zh'
            ? `已复制 ${format.toUpperCase()} 到剪贴板`
            : `Copied ${format.toUpperCase()} to clipboard`
        );
      } catch {
        showExportToast(lang === 'zh' ? '复制失败，请稍后重试' : 'Copy failed');
      }
      return;
    }

    const blob = new Blob([content], { type: mime });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `aethercast-compare.${format}`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const computeComfort = (r: FusedWeatherReport) => {
    const maxPop = r.hourly.slice(0, 48).reduce((m, h) => Math.max(m, h.precip_prob_pct), 0);
    const tempScore = Math.max(15, 100 - Math.abs(r.current.feels_like_c - 20) * 2.4);
    const rainScore = Math.max(10, 100 - maxPop * 0.75);
    return Math.round(0.45 * tempScore + 0.35 * rainScore + 0.2 * r.current.consensus_score);
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold flex items-center gap-2">
            <Layers className="w-5 h-5 text-sky-400" />
            {lang === 'zh' ? '多城市横向对比与出行决策矩阵' : 'Multi-City Synchronized Comparison Matrix'}
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            {lang === 'zh'
              ? 'Open-Meteo 五合一合单高效并行对比 2–8 城，支持舒适度排行与 JSON / CSV 导出'
              : 'Batched 5-in-1 parallel comparison across 2–8 cities with comfort ranking & JSON / CSV export'}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => loadComparison(selectedIds)}
            className="px-3 py-1.5 rounded-xl text-xs glass-card hover:border-sky-400/50 flex items-center gap-1.5 cursor-pointer"
          >
            {loading ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <RefreshCw className="w-3.5 h-3.5" />}
            {lang === 'zh' ? '刷新对比' : 'Refresh'}
          </button>
          <button
            onClick={() => exportFile('csv')}
            disabled={reports.length === 0}
            className="px-3 py-1.5 rounded-xl text-xs bg-sky-500/18 text-sky-300 border border-sky-400/35 flex items-center gap-1.5 cursor-pointer disabled:opacity-40"
          >
            <Download className="w-3.5 h-3.5" /> CSV
          </button>
          <button
            onClick={() => exportFile('json')}
            disabled={reports.length === 0}
            className="px-3 py-1.5 rounded-xl text-xs bg-violet-500/18 text-violet-300 border border-violet-400/35 flex items-center gap-1.5 cursor-pointer disabled:opacity-40"
          >
            <Download className="w-3.5 h-3.5" /> JSON
          </button>
        </div>
      </div>

      {exportToast && (
        <div className="fixed bottom-24 lg:bottom-6 right-4 lg:right-6 z-50 px-3.5 py-2 rounded-xl bg-emerald-500 text-slate-950 text-xs font-semibold shadow-xl flex items-center gap-1.5">
          <Check className="w-3.5 h-3.5" /> {exportToast}
        </div>
      )}

      <div className="flex flex-nowrap sm:flex-wrap gap-2 overflow-x-auto pb-1">
        {cities.map((c) => {
          const active = selectedIds.includes(c.id);
          return (
            <button
              key={c.id}
              onClick={() => toggleCity(c.id)}
              className={`shrink-0 px-3 py-1.5 rounded-xl text-xs font-medium border transition-all cursor-pointer ${
                active ? 'bg-sky-500/20 text-sky-300 border-sky-400/45' : 'glass-card text-slate-400 hover:text-slate-200'
              }`}
            >
              {cityDisplayName(c, lang)}
            </button>
          );
        })}
      </div>

      <div className="glass-card rounded-2xl p-5">
        <div className="flex items-center justify-between mb-3">
          <h3 className="font-semibold text-sm">
            {lang === 'zh' ? '未来 72 小时多城同步叠加曲线' : '72-Hour Multi-City Overlay'}
          </h3>
          <div className="inline-flex rounded-xl p-0.5 bg-slate-900/60 border border-slate-800">
            {(
              [
                ['temp', '融合气温', 'Temperature'],
                ['precip', '降水概率', 'Precip Prob'],
                ['consensus', '多源共识度', 'Consensus'],
              ] as const
            ).map(([k, zh, en]) => (
              <button
                key={k}
                onClick={() => setMetric(k)}
                className={`px-2.5 py-1 rounded-lg text-xs font-medium cursor-pointer ${
                  metric === k ? 'bg-sky-500 text-white' : 'text-slate-400'
                }`}
              >
                {lang === 'zh' ? zh : en}
              </button>
            ))}
          </div>
        </div>
        <div ref={chartElRef} className="w-full h-[330px]" />
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-4">
        {[...reports]
          .sort((a, b) => computeComfort(b) - computeComfort(a))
          .map((r, rank) => {
            const comfort = computeComfort(r);
            const d0 = r.daily[0];
            return (
              <div key={r.city.id} className="glass-card rounded-2xl p-4 flex flex-col justify-between space-y-3">
                <div className="flex items-start justify-between">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="text-[10px] font-bold px-1.5 py-0.5 rounded bg-sky-500/20 text-sky-300 tabular-nums">
                        #{rank + 1}
                      </span>
                      <span className="font-semibold text-base">{cityDisplayName(r.city, lang)}</span>
                    </div>
                    <div className="text-[11px] text-slate-400 mt-0.5 tabular-nums">
                      {formatLocalTime(r.fetched_at_utc, r.city.timezone)} · {Math.round(r.city.elevation_m)}m
                    </div>
                  </div>
                  <WeatherIcon condition={r.current.condition} className="w-8 h-8" />
                </div>

                <div className="flex items-baseline justify-between">
                  <div className="text-3xl font-bold tabular-nums">{formatTemp(r.current.temp_c, unit, 1)}</div>
                  <div className="text-right">
                    <div className="text-xs font-semibold text-emerald-400 tabular-nums">
                      {lang === 'zh' ? '舒适分' : 'Comfort'} {comfort}/100
                    </div>
                    <div className="text-[11px] text-slate-400">
                      {lang === 'zh' ? r.current.condition.label_zh : r.current.condition.label_en}
                    </div>
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-2 pt-2.5 border-t border-slate-700/40 text-[11px] tabular-nums">
                  <div>
                    <span className="text-slate-400">{lang === 'zh' ? '今日高/低' : 'Today H/L'}:</span>
                    <div className="font-medium">
                      {d0 ? `${formatTemp(d0.temp_max, unit, 0)} / ${formatTemp(d0.temp_min, unit, 0)}` : '--'}
                    </div>
                  </div>
                  <div>
                    <span className="text-slate-400">{lang === 'zh' ? '共识度' : 'Consensus'}:</span>
                    <div className="font-medium text-emerald-400">{r.current.consensus_score.toFixed(0)}%</div>
                  </div>
                  <div>
                    <span className="text-slate-400">{lang === 'zh' ? '风速' : 'Wind'}:</span>
                    <div className="font-medium">{formatWind(r.current.wind_speed_ms, unit)}</div>
                  </div>
                  <div>
                    <span className="text-slate-400">AQI:</span>
                    <div className="font-medium">{r.aqi?.us_aqi != null ? Math.round(r.aqi.us_aqi) : '--'}</div>
                  </div>
                </div>
              </div>
            );
          })}
      </div>
    </div>
  );
};
export default CompareView;
