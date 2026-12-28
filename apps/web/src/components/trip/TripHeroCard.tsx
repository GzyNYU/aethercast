import React from 'react';
import {
  Droplets,
  Loader2,
  MapPin,
  ShieldCheck,
  Sparkles,
  Sunrise,
  Sunset,
  Thermometer,
  Wind,
} from 'lucide-react';
import type { TripPlanReport } from '../../lib/types';
import { cityDisplayName, formatLocalTime } from '../../lib/units';
import { scorePalette } from './tripPlannerConfig';

interface TripHeroCardProps {
  plan: TripPlanReport;
  lang: 'zh' | 'en';
  loading: boolean;
}

export const TripHeroCard: React.FC<TripHeroCardProps> = ({ plan, lang, loading }) => {
  const palette = scorePalette(plan.overall_score);
  return (
          <div className="glass-panel rounded-3xl p-5 sm:p-6 grid grid-cols-1 lg:grid-cols-12 gap-6 border border-slate-700/40">
            {/* Left: Score Badge + Verdict + Best Window */}
            <div className="lg:col-span-7 space-y-4">
              <div className="flex flex-wrap items-center gap-4">
                <div
                  className={`w-24 h-24 rounded-2xl border-2 flex flex-col items-center justify-center shrink-0 tabular-nums ${palette.ring}`}
                >
                  <span className={`text-3xl font-bold leading-none ${palette.text}`}>
                    {Math.round(plan.overall_score)}
                  </span>
                  <span className="text-[11px] text-slate-400 mt-1">/ 100</span>
                </div>

                <div className="flex-1 min-w-[200px] space-y-1.5">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className={`text-xs px-2.5 py-0.5 rounded-full border font-semibold ${palette.badge}`}>
                      {lang === 'zh' ? plan.verdict_zh : plan.verdict_en}
                    </span>
                    <span className="text-xs text-slate-400 tabular-nums">
                      {plan.target_date} · {plan.city.timezone}
                    </span>
                    {loading && <Loader2 className="w-3.5 h-3.5 text-sky-400 animate-spin" />}
                  </div>

                  <h3 className="text-lg sm:text-xl font-bold leading-snug">
                    {lang === 'zh' ? plan.headline_zh : plan.headline_en}
                  </h3>

                  <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-400 tabular-nums">
                    <span className="flex items-center gap-1">
                      <MapPin className="w-3.5 h-3.5 text-sky-400" />
                      {cityDisplayName(plan.city, lang)} ({Math.round(plan.city.elevation_m)}m)
                    </span>
                    {plan.sunrise_utc && (
                      <span className="flex items-center gap-1">
                        <Sunrise className="w-3.5 h-3.5 text-amber-400" />
                        {formatLocalTime(plan.sunrise_utc, plan.city.timezone)}
                      </span>
                    )}
                    {plan.sunset_utc && (
                      <span className="flex items-center gap-1">
                        <Sunset className="w-3.5 h-3.5 text-orange-400" />
                        {formatLocalTime(plan.sunset_utc, plan.city.timezone)}
                      </span>
                    )}
                  </div>
                </div>
              </div>

              {plan.best_window && (
                <div className="rounded-2xl p-3.5 bg-sky-500/10 border border-sky-500/30 flex items-start gap-3">
                  <Sparkles className="w-4 h-4 text-sky-400 mt-0.5 shrink-0" />
                  <div className="text-xs space-y-1">
                    <div className="font-semibold text-sky-300 flex items-center gap-2 flex-wrap">
                      <span>{lang === 'zh' ? plan.best_window.title_zh : plan.best_window.title_en}</span>
                      <span className="px-2 py-0.5 rounded-full bg-sky-500/20 text-sky-200 tabular-nums">
                        {plan.best_window.score.toFixed(0)}/100
                      </span>
                    </div>
                    <p className="text-slate-300 leading-relaxed">
                      {lang === 'zh' ? plan.best_window.reason_zh : plan.best_window.reason_en}
                    </p>
                  </div>
                </div>
              )}
            </div>

            {/* Right: 4 Quantitative Sub-Score Gauges */}
            <div className="lg:col-span-5 flex flex-col justify-center space-y-3 bg-slate-950/30 rounded-2xl p-4 border border-slate-800/60">
              <div className="text-xs font-semibold text-slate-300 flex items-center justify-between">
                <span>{lang === 'zh' ? '四维物理评分拆解' : '4-Factor Physical Score Breakdown'}</span>
                <span className="text-[11px] text-slate-500">0 – 100</span>
              </div>

              {(
                [
                  {
                    key: 'thermal',
                    zh: '体感热舒适度 (36%)',
                    en: 'Thermal Comfort (36%)',
                    val: plan.sub_scores.thermal_comfort,
                    icon: Thermometer,
                  },
                  {
                    key: 'precip',
                    zh: '降水与灾害安全 (34%)',
                    en: 'Precip & Hazard Safety (34%)',
                    val: plan.sub_scores.precip_safety,
                    icon: Droplets,
                  },
                  {
                    key: 'wind',
                    zh: '风速与风寒舒适 (16%)',
                    en: 'Wind Comfort (16%)',
                    val: plan.sub_scores.wind_comfort,
                    icon: Wind,
                  },
                  {
                    key: 'certainty',
                    zh: '多源预报确定性 (14%)',
                    en: 'Ensemble Certainty (14%)',
                    val: plan.sub_scores.forecast_certainty,
                    icon: ShieldCheck,
                  },
                ] as const
              ).map((item) => {
                const Icon = item.icon;
                const sp = scorePalette(item.val);
                return (
                  <div key={item.key} className="space-y-1">
                    <div className="flex items-center justify-between text-xs">
                      <span className="flex items-center gap-1.5 text-slate-300">
                        <Icon className={`w-3.5 h-3.5 ${sp.text}`} />
                        {lang === 'zh' ? item.zh : item.en}
                      </span>
                      <span className={`font-semibold tabular-nums ${sp.text}`}>{item.val.toFixed(0)}</span>
                    </div>
                    <div className="h-2 rounded-full bg-slate-800/90 overflow-hidden">
                      <div
                        className={`h-full rounded-full transition-all duration-500 ${sp.bar}`}
                        style={{ width: `${Math.min(100, Math.max(4, item.val))}%` }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

  );
};
