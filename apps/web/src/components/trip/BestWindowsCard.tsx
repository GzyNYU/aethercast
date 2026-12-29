import React, { useEffect, useState } from 'react';
import { CalendarPlus, Clock, Loader2, Sparkles } from 'lucide-react';
import { transport } from '../../lib/transport';
import type { BestWindowReport, Lang, RankedWeatherWindow, UnitSystem } from '../../lib/types';
import { formatTemp, formatWind } from '../../lib/units';

const WINDOW_ACTIVITIES: Array<{ id: string; en: string; zh: string }> = [
  { id: 'hiking', en: 'Hiking', zh: '徒步' },
  { id: 'cycling', en: 'Cycling', zh: '骑行' },
  { id: 'running', en: 'Running', zh: '跑步' },
  { id: 'stargazing', en: 'Stargazing', zh: '观星' },
  { id: 'photography', en: 'Photography', zh: '摄影' },
  { id: 'sailing', en: 'Sailing', zh: '帆船' },
  { id: 'drone_flight', en: 'Drone', zh: '无人机' },
  { id: 'outdoor_dining', en: 'Dining', zh: '露天餐饮' },
];

const DURATIONS = [2, 3, 4, 6];

function toIcsUtc(epochSec: number): string {
  return new Date(epochSec * 1000).toISOString().replace(/[-:]/g, '').replace(/\.\d{3}Z$/, 'Z');
}

function escapeIcsText(s: string): string {
  return s.replace(/\\/g, '\\\\').replace(/;/g, '\\;').replace(/,/g, '\\,').replace(/\n/g, '\\n');
}

function downloadWindowIcs(report: BestWindowReport, win: RankedWeatherWindow) {
  const actLabel = report.activity.replace(/_/g, ' ');
  const summary = `Best ${actLabel} window · ${report.city_name} (Score ${Math.round(win.score)}/100)`;
  const lines = [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//AetherCast//Best Outdoor Window//EN',
    'CALSCALE:GREGORIAN',
    'BEGIN:VEVENT',
    `UID:aethercast-window-${report.city_id}-${report.activity}-${win.start_utc}@local`,
    `DTSTAMP:${toIcsUtc(Math.floor(Date.now() / 1000))}`,
    `DTSTART:${toIcsUtc(win.start_utc)}`,
    `DTEND:${toIcsUtc(win.end_utc)}`,
    `SUMMARY:${escapeIcsText(summary)}`,
    `DESCRIPTION:${escapeIcsText(win.reason_en)}`,
    'END:VEVENT',
    'END:VCALENDAR',
  ];
  const blob = new Blob([`${lines.join('\r\n')}\r\n`], { type: 'text/calendar;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `aethercast-${report.city_id}-${report.activity}-${win.rank}.ics`;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

interface BestWindowsCardProps {
  cityId: string;
  unit: UnitSystem;
  lang: Lang;
}

export const BestWindowsCard: React.FC<BestWindowsCardProps> = ({ cityId, unit, lang }) => {
  const [activity, setActivity] = useState('hiking');
  const [hours, setHours] = useState(3);
  const [report, setReport] = useState<BestWindowReport | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!cityId) return;
    let cancelled = false;
    setLoading(true);
    transport
      .findBestWindows(cityId, activity, hours, 5)
      .then((res) => {
        if (!cancelled) setReport(res);
      })
      .catch(() => {
        if (!cancelled) setReport(null);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [cityId, activity, hours]);

  const badgeTone = (score: number) => {
    if (score >= 80) return 'bg-emerald-500/15 text-emerald-300 border-emerald-400/40';
    if (score >= 60) return 'bg-amber-500/15 text-amber-300 border-amber-400/40';
    return 'bg-rose-500/15 text-rose-300 border-rose-400/40';
  };

  return (
    <div
      data-testid="best-windows-card"
      className="glass-panel rounded-2xl p-5 space-y-4 border border-emerald-500/25"
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <Sparkles className="w-4 h-4 text-emerald-400" />
          <h3 className="text-sm font-semibold">
            {lang === 'zh'
              ? '最佳户外时间窗口优化器（未来 5 天 Top 3）'
              : 'Best Outdoor Window Optimizer (Top 3 · Next 5 Days)'}
          </h3>
        </div>
        <div className="flex items-center gap-1.5 text-xs">
          <Clock className="w-3.5 h-3.5 text-slate-400" />
          {DURATIONS.map((d) => (
            <button
              key={d}
              type="button"
              onClick={() => setHours(d)}
              className={`px-2 py-0.5 rounded-lg border cursor-pointer tabular-nums ${
                hours === d
                  ? 'bg-emerald-500/20 text-emerald-300 border-emerald-400/50 font-semibold'
                  : 'glass-card border-slate-700/40 text-slate-400 hover:text-slate-200'
              }`}
            >
              {d}h
            </button>
          ))}
        </div>
      </div>

      <div className="flex flex-wrap gap-1.5">
        {WINDOW_ACTIVITIES.map((act) => (
          <button
            key={act.id}
            type="button"
            onClick={() => setActivity(act.id)}
            className={`px-2.5 py-1 rounded-full text-xs border transition-colors cursor-pointer ${
              activity === act.id
                ? 'bg-sky-500/20 text-sky-300 border-sky-400/50 font-semibold'
                : 'glass-card border-slate-700/40 text-slate-300 hover:border-slate-500/60'
            }`}
          >
            {lang === 'zh' ? act.zh : act.en}
          </button>
        ))}
      </div>

      {loading ? (
        <div className="flex items-center gap-2 text-xs text-slate-400 py-4">
          <Loader2 className="w-4 h-4 animate-spin text-emerald-400" />
          {lang === 'zh' ? '正在扫描多模型共识时间窗...' : 'Scanning multi-model consensus windows...'}
        </div>
      ) : report && report.windows.length > 0 ? (
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
          {report.windows.map((w) => (
            <div
              key={`${w.rank}-${w.start_utc}`}
              className="glass-card rounded-2xl p-3.5 border border-slate-700/45 flex flex-col justify-between gap-2.5"
            >
              <div className="space-y-1.5">
                <div className="flex items-center justify-between gap-2">
                  <span
                    className={`px-2 py-0.5 rounded-full text-[11px] font-bold border tabular-nums ${badgeTone(w.score)}`}
                  >
                    #{w.rank} · {Math.round(w.score)}/100
                  </span>
                  <button
                    type="button"
                    onClick={() => downloadWindowIcs(report, w)}
                    title={lang === 'zh' ? '导出到日历 (.ics)' : 'Add to Calendar (.ics)'}
                    className="px-2 py-0.5 rounded-lg bg-sky-500/15 hover:bg-sky-500/25 border border-sky-400/35 text-sky-300 text-[10px] font-medium flex items-center gap-1 cursor-pointer"
                  >
                    <CalendarPlus className="w-3 h-3" />
                    .ics
                  </button>
                </div>
                <div className="text-xs font-semibold tabular-nums">
                  {w.start_local} – {w.end_local}
                </div>
                <div className="flex flex-wrap gap-x-3 gap-y-0.5 text-[11px] text-slate-400 tabular-nums">
                  <span>{formatTemp(w.avg_temp_c, unit, 1)}</span>
                  <span className="text-cyan-300">
                    {lang === 'zh' ? '降水' : 'Rain'} {Math.round(w.max_precip_prob_pct)}%
                  </span>
                  <span>{formatWind(w.max_wind_ms, unit)}</span>
                  <span>
                    {lang === 'zh' ? '共识' : 'Cons.'} {Math.round(w.avg_consensus_pct)}%
                  </span>
                </div>
                <p className="text-[11px] text-slate-400 leading-relaxed">
                  {lang === 'zh' ? w.reason_zh : w.reason_en}
                </p>
              </div>
            </div>
          ))}
        </div>
      ) : (
        <div className="text-xs text-slate-400 py-3">
          {lang === 'zh' ? '暂无可用时间窗口数据。' : 'No candidate windows available.'}
        </div>
      )}
    </div>
  );
};
