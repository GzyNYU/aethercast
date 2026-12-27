import React from 'react';
import type { Lang, ProviderRunStatus } from '../../lib/types';
import { MODEL_COLORS } from '../../lib/units';

interface ProvidersTelemetryStripProps {
  statuses: ProviderRunStatus[];
  activeSourceCount: number;
  loading: boolean;
  isPro: boolean;
  isLight: boolean;
  lang: Lang;
  onSwitchToPro: () => void;
}

export const ProvidersTelemetryStrip: React.FC<ProvidersTelemetryStripProps> = ({
  statuses,
  activeSourceCount,
  loading,
  isPro,
  isLight,
  lang,
  onSwitchToPro,
}) => {
  if (!isPro) {
    return (
      <section className="glass-card rounded-2xl px-4 py-3 flex flex-wrap items-center justify-between gap-2 text-xs">
        <div className="flex items-center gap-2 text-slate-300">
          <span className="w-2 h-2 rounded-full bg-emerald-400 shrink-0" />
          <span>
            {lang === 'zh'
              ? `已实时融合 ${activeSourceCount} 个全球气象源（含 ECMWF AIFS AI 模式）`
              : `Live fusion of ${activeSourceCount} global sources (incl. ECMWF AIFS AI)`}
          </span>
        </div>
        <button
          onClick={onSwitchToPro}
          className="text-violet-300 hover:text-violet-200 font-medium cursor-pointer shrink-0"
        >
          {lang === 'zh' ? '切换 Pro 查看明细 →' : 'Switch to Pro for details →'}
        </button>
      </section>
    );
  }

  return (
    <section className="glass-card rounded-2xl p-4">
      <div className="flex items-center justify-between mb-3">
        <div className="text-xs font-semibold uppercase tracking-wider text-slate-400">
          {lang === 'zh'
            ? '本次聚合参与源（6合1合单 · 含 AI 模式 · 权重 · 谐波校准 · 响应耗时）'
            : 'Participating Providers (6-in-1 Batch · incl. AI Model · Weights & Latency)'}
        </div>
        {loading && (
          <span className="text-xs text-sky-400 animate-pulse">
            {lang === 'zh' ? '刷新中...' : 'Refreshing...'}
          </span>
        )}
      </div>
      <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-7 gap-2.5">
        {statuses.map((st) => {
          const color = MODEL_COLORS[st.provider_id] || '#94a3b8';
          const isAi = st.provider_id === 'open_meteo_aifs';
          return (
            <div
              key={st.provider_id}
              className={`rounded-xl p-2.5 border text-xs ${
                st.ok
                  ? isLight
                    ? 'bg-white/60 border-slate-200'
                    : 'bg-slate-900/50 border-slate-800/80'
                  : 'bg-rose-500/10 border-rose-500/35'
              }`}
            >
              <div className="flex items-center justify-between gap-1">
                <span className="flex items-center gap-1.5 font-medium truncate">
                  <span
                    className="w-2 h-2 rounded-full shrink-0"
                    style={{ backgroundColor: st.ok ? color : '#f43f5e' }}
                  />
                  <span className="truncate">{st.provider_name}</span>
                </span>
                {isAi ? (
                  <span className="text-[9px] px-1 rounded bg-pink-500/20 text-pink-300 border border-pink-500/40 shrink-0 font-semibold">
                    AI
                  </span>
                ) : st.batched ? (
                  <span className="text-[9px] px-1 rounded bg-cyan-500/15 text-cyan-300 shrink-0">
                    6in1
                  </span>
                ) : null}
              </div>
              <div className="mt-1.5 flex items-center justify-between text-[11px] text-slate-400 tabular-nums">
                <span>w={st.weight_used.toFixed(2)}</span>
                <span>
                  {st.ok
                    ? st.stale
                      ? 'STALE'
                      : st.from_cache
                      ? 'CACHE'
                      : `${st.latency_ms}ms`
                    : 'ERR'}
                </span>
              </div>
              {(st.bias_correction_c !== 0 || st.has_diurnal_harmonic) && (
                <div className="text-[10px] text-violet-400 tabular-nums mt-0.5">
                  {st.has_diurnal_harmonic ? '24h~ ' : 'bias '}
                  {st.bias_correction_c > 0 ? '+' : ''}
                  {st.bias_correction_c.toFixed(2)}°C
                </div>
              )}
            </div>
          );
        })}
      </div>
    </section>
  );
};
