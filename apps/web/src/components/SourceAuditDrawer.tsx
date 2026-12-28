import React, { useEffect } from 'react';
import { AlertTriangle, CheckCircle2, ShieldAlert, X } from 'lucide-react';
import { useSwipeToDismiss } from '../lib/gestures';
import type { FusedHourlyPoint, Lang, UnitSystem } from '../lib/types';
import { formatLocalTime, formatTemp, formatWind, formatWindDir, MODEL_COLORS } from '../lib/units';

interface Props {
  hour: FusedHourlyPoint | null;
  timezone: string;
  unit: UnitSystem;
  lang: Lang;
  theme: 'dark' | 'light';
  onClose: () => void;
}

export const SourceAuditDrawer: React.FC<Props> = ({ hour, timezone, unit, lang, theme, onClose }) => {
  const { handlers, style } = useSwipeToDismiss(onClose);

  useEffect(() => {
    if (!hour) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [hour, onClose]);

  if (!hour) return null;
  const isLight = theme === 'light';
  const timeLabel = formatLocalTime(hour.timestamp, timezone, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });

  return (
    <div
      className="fixed inset-0 z-50 flex items-end justify-center lg:items-stretch lg:justify-end bg-black/55 backdrop-blur-xs"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
    >
      <div
        className={`w-full lg:max-w-2xl max-h-[90vh] lg:max-h-none lg:h-full overflow-y-auto glass-panel rounded-t-3xl lg:rounded-none border-t lg:border-t-0 lg:border-l p-5 sm:p-6 pb-[max(1.25rem,env(safe-area-inset-bottom))] shadow-2xl ${
          isLight ? 'border-slate-300 text-slate-900' : 'border-slate-700/80 text-slate-100'
        }`}
        style={style}
        onClick={(e) => e.stopPropagation()}
        {...handlers}
      >
        <div className="lg:hidden flex justify-center pb-3 -mt-2">
          <div className="w-10 h-1 rounded-full bg-slate-500/50" />
        </div>
        <div className="flex items-start justify-between gap-4 pb-4 border-b border-slate-700/40">
          <div>
            <div className="text-xs uppercase tracking-wider text-sky-400 font-semibold">
              {lang === 'zh' ? '四阶段融合透明审计 · v5.1' : '4-Stage Fusion Audit Trail · v5.1'}
            </div>
            <h3 className="text-xl font-bold mt-0.5 tabular-nums">{timeLabel}</h3>
          </div>
          <button
            onClick={onClose}
            aria-label="Close"
            className="p-2 rounded-xl hover:bg-slate-700/40 text-slate-400 cursor-pointer"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 my-4">
          <div className="glass-card rounded-xl p-3">
            <div className="text-[11px] text-slate-400">{lang === 'zh' ? 'v2 动态 Huber 融合' : 'v2 Dynamic Huber'}</div>
            <div className="text-lg font-bold text-sky-400 tabular-nums mt-0.5">{formatTemp(hour.temp_c, unit)}</div>
          </div>
          <div className="glass-card rounded-xl p-3">
            <div className="text-[11px] text-slate-400">{lang === 'zh' ? 'v1 原始中位数' : 'v1 Raw Median'}</div>
            <div className="text-lg font-bold text-amber-400 tabular-nums mt-0.5">
              {formatTemp(hour.temp_baseline_median, unit)}
            </div>
          </div>
          <div className="glass-card rounded-xl p-3">
            <div className="text-[11px] text-slate-400">
              P10–P90 (α={hour.conformal_scale_applied.toFixed(2)})
            </div>
            <div className="text-sm font-semibold tabular-nums mt-1">
              {formatTemp(hour.temp_p10, unit)} ~ {formatTemp(hour.temp_p90, unit)}
            </div>
          </div>
          <div className="glass-card rounded-xl p-3">
            <div className="text-[11px] text-slate-400">{lang === 'zh' ? '共识度 / N_eff' : 'Consensus / N_eff'}</div>
            <div className="text-lg font-bold text-emerald-400 tabular-nums mt-0.5">
              {hour.consensus_score.toFixed(0)}%{' '}
              <span className="text-xs text-slate-400">/ {hour.effective_independent_sources.toFixed(1)}</span>
            </div>
          </div>
        </div>

        {hour.hazard_preserved && (
          <div className="mb-4 px-3.5 py-2.5 rounded-xl bg-amber-500/15 border border-amber-500/35 text-amber-300 text-xs flex items-center gap-2">
            <ShieldAlert className="w-4 h-4 shrink-0" />
            {lang === 'zh'
              ? '灾害保全规则已触发：高危天气信号未被普通多数投票平滑掩盖。'
              : 'Hazard-Preservation rule activated: severe weather signal preserved against benign majority.'}
          </div>
        )}

        <div className="space-y-2.5">
          <div className="text-xs font-semibold uppercase tracking-wider text-slate-400">
            {lang === 'zh' ? '各数据源逐项读数、谐波去偏、共线性折扣与 Huber 权重' : 'Per-Source Readings, Diurnal Debiasing & Huber Weights'}
          </div>
          {hour.contributions.map((c) => {
            const color = MODEL_COLORS[c.provider_id] || '#94a3b8';
            const effPct = Math.round(c.effective_weight * 100);
            return (
              <div
                key={c.provider_id}
                className={`glass-card rounded-xl p-3.5 border ${
                  c.is_outlier ? 'border-rose-500/50 bg-rose-500/5' : 'border-slate-700/40'
                }`}
              >
                <div className="flex items-center justify-between gap-2 mb-2">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="w-2.5 h-2.5 rounded-full" style={{ backgroundColor: color }} />
                    <span className="font-semibold text-sm">{c.provider_name}</span>
                    {c.is_outlier ? (
                      <span className="inline-flex items-center gap-1 text-[10px] px-2 py-0.5 rounded-full bg-rose-500/20 text-rose-300 border border-rose-500/40">
                        <AlertTriangle className="w-3 h-3" />
                        {lang === 'zh' ? 'MAD 离群降权' : 'MAD Outlier'}
                      </span>
                    ) : (
                      <span className="inline-flex items-center gap-1 text-[10px] px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-400">
                        <CheckCircle2 className="w-3 h-3" />
                        {lang === 'zh' ? '正常' : 'Valid'}
                      </span>
                    )}
                    {c.collinearity_discount < 0.99 && (
                      <span className="text-[10px] px-2 py-0.5 rounded-full bg-violet-500/15 text-violet-300 border border-violet-500/30 tabular-nums">
                        {lang === 'zh' ? '共线性折扣' : 'Collinearity'} ×{c.collinearity_discount.toFixed(2)}
                      </span>
                    )}
                  </div>
                  <div className="text-xs text-slate-400 tabular-nums">
                    {c.from_cache ? 'CACHE' : `${c.latency_ms}ms`}
                  </div>
                </div>

                <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-xs">
                  <div>
                    <span className="text-slate-400">{lang === 'zh' ? '原始 → 校正温' : 'Raw → Adj Temp'}: </span>
                    <div className="font-semibold tabular-nums mt-0.5">
                      {c.raw_temp_c != null ? formatTemp(c.raw_temp_c, unit) : '--'} →{' '}
                      <span className="text-sky-400">
                        {c.bias_adjusted_temp_c != null ? formatTemp(c.bias_adjusted_temp_c, unit) : '--'}
                      </span>
                    </div>
                  </div>
                  <div>
                    <span className="text-slate-400">{lang === 'zh' ? '时变去偏 / Z' : 'Bias / MAD Z'}: </span>
                    <div
                      className={`font-semibold tabular-nums mt-0.5 ${
                        c.mad_z_score != null && Math.abs(c.mad_z_score) > 3.5 ? 'text-rose-400' : ''
                      }`}
                    >
                      {c.diurnal_bias_applied_c !== 0
                        ? `${c.diurnal_bias_applied_c > 0 ? '-' : '+'}${Math.abs(c.diurnal_bias_applied_c).toFixed(2)}°`
                        : '0°'}{' '}
                      / {c.mad_z_score != null ? c.mad_z_score.toFixed(2) : '--'}
                    </div>
                  </div>
                  <div>
                    <span className="text-slate-400">{lang === 'zh' ? '风速风向' : 'Wind'}: </span>
                    <div className="font-semibold tabular-nums mt-0.5">
                      {c.wind_speed_ms != null ? formatWind(c.wind_speed_ms, unit) : '--'}{' '}
                      {c.wind_dir_deg != null ? formatWindDir(c.wind_dir_deg, lang) : ''}
                    </div>
                  </div>
                  <div>
                    <span className="text-slate-400">{lang === 'zh' ? '降水 / 湿度' : 'Precip / RH'}: </span>
                    <div className="font-semibold tabular-nums mt-0.5">
                      {c.precip_mm != null ? `${c.precip_mm.toFixed(1)}mm` : '--'} /{' '}
                      {c.humidity_pct != null ? `${Math.round(c.humidity_pct)}%` : '--'}
                    </div>
                  </div>
                </div>

                <div className="mt-2.5 flex items-center gap-3 text-[11px]">
                  <span className="text-slate-400 shrink-0 tabular-nums">
                    {lang === 'zh' ? '先验权' : 'Prior'} {c.weight.toFixed(2)} → {lang === 'zh' ? '生效权' : 'Eff'} {effPct}%
                  </span>
                  <div className="flex-1 h-1.5 rounded-full bg-slate-800 overflow-hidden">
                    <div
                      className="h-full rounded-full transition-all"
                      style={{ width: `${Math.min(100, effPct * 2)}%`, backgroundColor: color }}
                    />
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
};
