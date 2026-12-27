import React, { useState } from 'react';
import {
  AlertTriangle,
  ArrowRight,
  Bike,
  Car,
  CheckCircle2,
  Loader2,
  Navigation,
  Share2,
  ShieldAlert,
  Wind,
} from 'lucide-react';
import { WeatherIcon } from '../components/WeatherIcon';
import { transport } from '../lib/transport';
import type { RouteWeatherReport } from '../lib/types';
import { formatLocalTime, formatTemp, formatWind } from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';

const PRESETS = [
  { o: 'New York', d: 'Boston' },
  { o: 'London', d: 'Edinburgh' },
  { o: 'Tokyo', d: 'Hakone' },
  { o: 'Beijing', d: 'Chengde' },
];

export const RouteWeatherPanel: React.FC = () => {
  const { unit, lang, theme } = useWeatherStore();
  const [origin, setOrigin] = useState('New York');
  const [destination, setDestination] = useState('Boston');
  const [departOffset, setDepartOffset] = useState(0);
  const [mode, setMode] = useState<'driving' | 'cycling'>('driving');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [report, setReport] = useState<RouteWeatherReport | null>(null);
  const [shareNote, setShareNote] = useState<string | null>(null);

  const isLight = theme === 'light';

  const runRoute = async (o = origin, d = destination, dep = departOffset, m = mode) => {
    if (!o.trim() || !d.trim()) return;
    setLoading(true);
    setError(null);
    try {
      const res = await transport.planRouteWeather({
        origin_query: o.trim(),
        destination_query: d.trim(),
        depart_in_hours: dep,
        mode: m,
      });
      setReport(res);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  };

  const shareBrief = async () => {
    if (!report) return;
    const lines = [
      `AetherCast Route Weather: ${report.origin_name} → ${report.destination_name} (${report.mode})`,
      `Distance: ${report.total_distance_km.toFixed(1)} km · Duration: ${Math.round(report.total_duration_min)} min · Safety: ${report.safety_score}/100`,
      report.verdict_en,
      ...report.waypoints.map(
        (w) =>
          `  ${w.progress_pct}% (${w.distance_km.toFixed(0)}km): ${formatTemp(w.temp_c, unit, 1)}, ${w.precip_mm.toFixed(1)}mm (${w.precip_prob_pct}%), ${formatWind(w.wind_speed_ms, unit)} — ${w.risk_note_en}`
      ),
    ].join('\n');
    try {
      if (navigator.share) {
        await navigator.share({ title: `${report.origin_name} → ${report.destination_name}`, text: lines });
      } else {
        await navigator.clipboard.writeText(lines);
        setShareNote(lang === 'zh' ? '已复制路线气象简报' : 'Route brief copied');
        setTimeout(() => setShareNote(null), 2400);
      }
    } catch {}
  };

  return (
    <div className="space-y-4">
      <div className="glass-panel rounded-2xl p-4 sm:p-5 space-y-3 border border-cyan-500/25">
        <div className="flex flex-wrap items-center gap-2">
          <input
            value={origin}
            onChange={(e) => setOrigin(e.target.value)}
            placeholder={lang === 'zh' ? '起点城市' : 'Origin city'}
            className={`flex-1 min-w-[140px] px-3 py-2 rounded-xl text-xs border outline-none ${
              isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-900/80 border-slate-700 text-slate-100'
            }`}
          />
          <ArrowRight className="w-4 h-4 text-sky-400 shrink-0" />
          <input
            value={destination}
            onChange={(e) => setDestination(e.target.value)}
            placeholder={lang === 'zh' ? '终点城市' : 'Destination city'}
            className={`flex-1 min-w-[140px] px-3 py-2 rounded-xl text-xs border outline-none ${
              isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-900/80 border-slate-700 text-slate-100'
            }`}
          />
          <div className="inline-flex rounded-xl p-0.5 bg-slate-900/70 border border-slate-800 text-xs">
            <button
              onClick={() => setMode('driving')}
              className={`px-2.5 py-1.5 rounded-lg flex items-center gap-1 cursor-pointer ${
                mode === 'driving' ? 'bg-sky-500 text-white' : 'text-slate-400'
              }`}
            >
              <Car className="w-3.5 h-3.5" /> {lang === 'zh' ? '驾车' : 'Drive'}
            </button>
            <button
              onClick={() => setMode('cycling')}
              className={`px-2.5 py-1.5 rounded-lg flex items-center gap-1 cursor-pointer ${
                mode === 'cycling' ? 'bg-emerald-500 text-white' : 'text-slate-400'
              }`}
            >
              <Bike className="w-3.5 h-3.5" /> {lang === 'zh' ? '骑行' : 'Cycle'}
            </button>
          </div>
          <select
            value={departOffset}
            onChange={(e) => setDepartOffset(Number(e.target.value))}
            className={`px-2.5 py-2 rounded-xl text-xs border outline-none cursor-pointer ${
              isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-900/80 border-slate-700 text-slate-100'
            }`}
          >
            {[0, 3, 6, 12, 24].map((h) => (
              <option key={h} value={h}>
                {h === 0 ? (lang === 'zh' ? '现在出发' : 'Depart Now') : `+${h}h`}
              </option>
            ))}
          </select>
          <button
            onClick={() => runRoute()}
            disabled={loading}
            className="px-4 py-2 rounded-xl text-xs font-semibold bg-gradient-to-r from-sky-500 to-cyan-500 text-white flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
          >
            {loading ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Navigation className="w-3.5 h-3.5" />}
            {lang === 'zh' ? '分析沿途天气' : 'Analyze Route'}
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          <span className="text-slate-400 mr-1">{lang === 'zh' ? '热门线路:' : 'Presets:'}</span>
          {PRESETS.map((p) => (
            <button
              key={`${p.o}-${p.d}`}
              onClick={() => {
                setOrigin(p.o);
                setDestination(p.d);
                runRoute(p.o, p.d);
              }}
              className="px-2.5 py-1 rounded-full glass-card hover:border-sky-400/50 text-slate-300 cursor-pointer"
            >
              {p.o} → {p.d}
            </button>
          ))}
        </div>
      </div>

      {error && (
        <div className="rounded-xl p-3 bg-rose-500/15 border border-rose-500/40 text-xs text-rose-300">{error}</div>
      )}

      {!report && !loading && (
        <div className="glass-card rounded-2xl p-8 text-center text-sm text-slate-400 space-y-2">
          <Navigation className="w-10 h-10 text-cyan-400 mx-auto opacity-80" />
          <p>
            {lang === 'zh'
              ? '输入起终点并点击“分析沿途天气” — 通过 OSRM 真实道路规划 + 6 个 ETA 时刻点批量气象采样，评估全程降水、横风与结冰风险。'
              : 'Enter an origin and destination to evaluate real OSRM road-corridor weather across 6 ETA-aligned waypoints (rain, crosswind & ice risk).'}
          </p>
        </div>
      )}

      {report && (
        <div className="space-y-4">
          <div className="glass-panel rounded-2xl p-5 border border-sky-400/30 flex flex-wrap items-center justify-between gap-4">
            <div className="space-y-1">
              <div className="text-base font-bold flex items-center gap-2">
                {report.origin_name} <ArrowRight className="w-4 h-4 text-sky-400" /> {report.destination_name}
                <span className="text-[11px] font-medium px-2 py-0.5 rounded-full bg-slate-800 text-slate-300 uppercase">
                  {report.mode}
                </span>
              </div>
              <div className="text-xs text-slate-400 tabular-nums">
                {report.total_distance_km.toFixed(1)} km · {Math.round(report.total_duration_min)} min
              </div>
              <p className="text-xs text-slate-300">{lang === 'zh' ? report.verdict_zh : report.verdict_en}</p>
            </div>
            <div className="flex items-center gap-3">
              <div className="text-right">
                <div className="text-[11px] text-slate-400">{lang === 'zh' ? '安全指数' : 'Safety Score'}</div>
                <div
                  className={`text-3xl font-bold tabular-nums ${
                    report.safety_score >= 82
                      ? 'text-emerald-400'
                      : report.safety_score >= 60
                      ? 'text-amber-300'
                      : 'text-rose-400'
                  }`}
                >
                  {report.safety_score}
                  <span className="text-xs text-slate-500">/100</span>
                </div>
              </div>
              <button
                onClick={shareBrief}
                className="px-3 py-2 rounded-xl glass-card hover:border-sky-400/50 text-xs flex items-center gap-1.5 cursor-pointer"
              >
                <Share2 className="w-3.5 h-3.5 text-sky-400" />
                {lang === 'zh' ? '分享' : 'Share'}
              </button>
            </div>
          </div>
          {shareNote && <div className="text-xs text-emerald-400">{shareNote}</div>}

          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
            {report.waypoints.map((w) => {
              const badgeCls =
                w.risk_level === 'high'
                  ? 'bg-rose-500/20 text-rose-300 border-rose-500/40'
                  : w.risk_level === 'moderate'
                  ? 'bg-amber-500/20 text-amber-300 border-amber-500/40'
                  : 'bg-emerald-500/15 text-emerald-300 border-emerald-500/35';
              const Icon = w.risk_level === 'high' ? ShieldAlert : w.risk_level === 'moderate' ? AlertTriangle : CheckCircle2;
              return (
                <div key={w.index} className="glass-card rounded-2xl p-4 space-y-2.5">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-semibold text-sky-300 tabular-nums">
                      {w.progress_pct}% · {w.distance_km.toFixed(0)} km
                    </span>
                    <span className="text-slate-400 tabular-nums">
                      ETA {formatLocalTime(w.eta_utc, 'UTC', { hour: '2-digit', minute: '2-digit' })}
                    </span>
                  </div>
                  <div className="flex items-center justify-between">
                    <div className="flex items-center gap-2.5">
                      <WeatherIcon condition={w.condition} className="w-9 h-9" />
                      <div>
                        <div className="text-xl font-bold tabular-nums">{formatTemp(w.temp_c, unit, 1)}</div>
                        <div className="text-[11px] text-slate-400">
                          {lang === 'zh' ? w.condition.label_zh : w.condition.label_en}
                        </div>
                      </div>
                    </div>
                    <div className="text-right text-[11px] text-slate-400 tabular-nums space-y-0.5">
                      <div>{w.precip_mm.toFixed(1)}mm ({w.precip_prob_pct}%)</div>
                      <div className="flex items-center justify-end gap-1">
                        <Wind className="w-3 h-3" /> {formatWind(w.wind_speed_ms, unit)}
                      </div>
                    </div>
                  </div>
                  <div className={`inline-flex items-center gap-1.5 text-[11px] px-2.5 py-1 rounded-full border ${badgeCls}`}>
                    <Icon className="w-3 h-3 shrink-0" />
                    <span>{lang === 'zh' ? w.risk_note_zh : w.risk_note_en}</span>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
};
