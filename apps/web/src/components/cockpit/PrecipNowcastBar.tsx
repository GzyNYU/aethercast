import React from 'react';
import { CloudDrizzle, Snowflake, Sun } from 'lucide-react';
import type { PrecipNowcastSummary } from '../../lib/types';

interface PrecipNowcastBarProps {
  nowcast?: PrecipNowcastSummary | null;
  tz: string;
  lang: 'zh' | 'en';
  isLight: boolean;
}

export const PrecipNowcastBar: React.FC<PrecipNowcastBarProps> = ({
  nowcast,
  tz,
  lang,
  isLight,
}) => {
  if (!nowcast || !nowcast.points.length) return null;

  const isDry = nowcast.status === 'dry';
  const maxRate = Math.max(2.0, ...nowcast.points.map((p) => Math.max(p.precip_mm, p.snowfall_cm * 10) * 4));

  const formatSlotTime = (epoch: number) => {
    try {
      return new Intl.DateTimeFormat(lang === 'zh' ? 'zh-CN' : 'en-GB', {
        hour: '2-digit',
        minute: '2-digit',
        hour12: false,
        timeZone: tz,
      }).format(new Date(epoch * 1000));
    } catch {
      const d = new Date(epoch * 1000);
      return `${String(d.getUTCHours()).padStart(2, '0')}:${String(d.getUTCMinutes()).padStart(2, '0')}`;
    }
  };

  const accentBadge = isDry
    ? 'bg-emerald-500/15 text-emerald-300 border-emerald-400/35'
    : nowcast.is_snow
    ? 'bg-indigo-500/20 text-indigo-200 border-indigo-400/40'
    : 'bg-sky-500/20 text-sky-300 border-sky-400/40';

  return (
    <section
      data-testid="precip-nowcast-bar"
      className={`glass-card rounded-2xl p-4 border ${
        isLight ? 'border-slate-200/80' : 'border-slate-800/70'
      }`}
    >
      <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
        <div className="flex items-center gap-2 min-w-0">
          {isDry ? (
            <Sun className="w-4 h-4 text-emerald-400 shrink-0" />
          ) : nowcast.is_snow ? (
            <Snowflake className="w-4 h-4 text-indigo-300 shrink-0" />
          ) : (
            <CloudDrizzle className="w-4 h-4 text-sky-400 shrink-0" />
          )}
          <span className="text-xs sm:text-sm font-semibold truncate">
            {lang === 'zh' ? nowcast.headline_zh : nowcast.headline_en}
          </span>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          <span className={`text-[11px] font-semibold px-2 py-0.5 rounded-full border tabular-nums ${accentBadge}`}>
            {isDry
              ? lang === 'zh'
                ? '15分钟级 · 无降水'
                : '15-min · Dry'
              : `${lang === 'zh' ? '峰值' : 'Peak'} ${nowcast.peak_mm_h.toFixed(1)} mm/h`}
          </span>
        </div>
      </div>

      <div className="flex items-end gap-1 h-12">
        {nowcast.points.slice(0, 16).map((pt) => {
          const rateMmH = Math.max(pt.precip_mm, pt.snowfall_cm * 10) * 4;
          const pct = rateMmH <= 0.01 ? 6 : Math.max(18, Math.min(100, (rateMmH / maxRate) * 100));
          const barColor =
            rateMmH <= 0.05
              ? isLight
                ? 'bg-slate-200'
                : 'bg-slate-800/90'
              : pt.snowfall_cm >= 0.02
              ? 'bg-indigo-400'
              : rateMmH >= 4
              ? 'bg-blue-400'
              : 'bg-sky-400';
          return (
            <div
              key={pt.timestamp}
              title={`${formatSlotTime(pt.timestamp)} · ${rateMmH.toFixed(1)} mm/h`}
              className="flex-1 h-full flex items-end"
            >
              <div
                className={`w-full rounded-t-sm transition-all ${barColor}`}
                style={{ height: `${pct}%` }}
              />
            </div>
          );
        })}
      </div>

      <div className="flex items-center justify-between text-[10px] text-slate-400 mt-1.5 tabular-nums">
        <span>{lang === 'zh' ? '现在' : 'Now'}</span>
        <span>+1h</span>
        <span>+2h</span>
        <span>+3h</span>
        <span>+4h</span>
      </div>
    </section>
  );
};
