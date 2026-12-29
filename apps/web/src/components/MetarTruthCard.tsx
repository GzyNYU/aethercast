import React, { useState } from 'react';
import { ChevronDown, ChevronUp, Plane, Sparkles } from 'lucide-react';
import type {
  FusedHourlyPoint,
  MetarObservation,
  NowcastAssimilationMeta,
  UnitSystem,
} from '../lib/types';
import { formatLocalTime, formatTemp, formatTempDelta } from '../lib/units';

interface MetarTruthCardProps {
  metar: MetarObservation;
  current: FusedHourlyPoint;
  assimilation?: NowcastAssimilationMeta | null;
  unit: UnitSystem;
  lang: 'zh' | 'en';
  tz: string;
}

export const MetarTruthCard: React.FC<MetarTruthCardProps> = ({
  metar,
  current,
  assimilation,
  unit,
  lang,
  tz,
}) => {
  const [expanded, setExpanded] = useState(false);

  if (metar.temp_c == null) return null;
  const obsTemp = metar.temp_c;
  const isAssimilated = Boolean(assimilation?.applied);
  const isPws = metar.icao_id.startsWith('PWS:');
  const pwsName = isPws ? metar.icao_id.slice(4) || 'Home' : '';

  const modelRows = [
    {
      id: 'fused',
      name: isAssimilated
        ? lang === 'zh'
          ? 'AetherCast 同化融合'
          : 'AetherCast Assimilated'
        : lang === 'zh'
        ? 'AetherCast 融合值'
        : 'AetherCast Fused',
      temp: current.temp_c,
      isFused: true,
    },
    ...(isAssimilated && assimilation
      ? [
          {
            id: 'pre_assim',
            name: lang === 'zh' ? '同化前融合值' : 'Pre-Assim Fused',
            temp: assimilation.pre_assimilation_temp_c,
            isFused: false,
          },
        ]
      : []),
    ...current.contributions
      .filter((c) => c.raw_temp_c != null)
      .map((c) => ({
        id: c.provider_id,
        name: c.provider_name,
        temp: c.bias_adjusted_temp_c ?? c.raw_temp_c!,
        isFused: false,
      })),
  ]
    .map((r) => ({ ...r, delta: r.temp - obsTemp, absDelta: Math.abs(r.temp - obsTemp) }))
    .sort((a, b) => a.absDelta - b.absDelta);

  return (
    <div className="glass-card rounded-2xl px-4 py-3 border border-emerald-500/25 min-w-[260px]">
      <div className="flex items-center justify-between gap-2 text-[11px] font-semibold">
        {isPws ? (
          <span
            data-testid="pws-microclimate-badge"
            className="flex items-center gap-1.5 text-teal-300"
          >
            <Sparkles className="w-3.5 h-3.5" />
            {lang === 'zh'
              ? `PWS 0 km 个人气象站微气候 (${pwsName})`
              : `PWS 0 km Microclimate (${pwsName})`}
          </span>
        ) : (
          <span className="flex items-center gap-1.5 text-emerald-400">
            <Plane className="w-3.5 h-3.5" />
            METAR {lang === 'zh' ? '地面站实测' : 'Airport Truth'} ({metar.icao_id})
          </span>
        )}
        <span className="tabular-nums text-slate-400">
          {formatLocalTime(metar.observed_at_utc, tz)}
        </span>
      </div>
      <div className="flex items-baseline justify-between mt-1.5">
        <span className="text-lg font-bold tabular-nums">{formatTemp(obsTemp, unit, 1)}</span>
        <span className="text-xs text-slate-400 tabular-nums">
          Δ {formatTempDelta(current.temp_c - obsTemp, unit, 1)}{' '}
          {lang === 'zh' ? 'vs 融合值' : 'vs Fused'}
        </span>
      </div>
      {isAssimilated && assimilation && (
        <div className="mt-1.5 space-y-1">
          <div className="flex items-center justify-between gap-2 px-2 py-1 rounded-lg bg-emerald-500/12 border border-emerald-400/25 text-[10px] text-emerald-300 tabular-nums">
            <span className="flex items-center gap-1 font-medium">
              <Sparkles className="w-3 h-3" />
              {lang === 'zh' ? '实况同化修正' : 'Nowcast Assimilated'}{' '}
              {formatTempDelta(assimilation.applied_t0_delta_c, unit, 1)}
            </span>
            <span className="text-emerald-200/75">
              τ={assimilation.decay_tau_hours.toFixed(1)}h · {assimilation.distance_km.toFixed(0)}km
            </span>
          </div>
          {((assimilation.applied_dew_point_delta_c != null &&
            Math.abs(assimilation.applied_dew_point_delta_c) >= 0.1) ||
            (assimilation.applied_wind_delta_ms != null &&
              Math.abs(assimilation.applied_wind_delta_ms) >= 0.1) ||
            (assimilation.applied_pressure_delta_hpa != null &&
              Math.abs(assimilation.applied_pressure_delta_hpa) >= 0.1)) && (
            <div className="flex flex-wrap gap-1 text-[9px] tabular-nums">
              {assimilation.applied_dew_point_delta_c != null &&
                Math.abs(assimilation.applied_dew_point_delta_c) >= 0.1 && (
                  <span className="px-1.5 py-0.5 rounded bg-cyan-500/12 border border-cyan-400/25 text-cyan-300">
                    Td {assimilation.applied_dew_point_delta_c >= 0 ? '+' : ''}
                    {formatTempDelta(assimilation.applied_dew_point_delta_c, unit, 1)}
                  </span>
                )}
              {assimilation.applied_wind_delta_ms != null &&
                Math.abs(assimilation.applied_wind_delta_ms) >= 0.1 && (
                  <span className="px-1.5 py-0.5 rounded bg-sky-500/12 border border-sky-400/25 text-sky-300">
                    Wind {assimilation.applied_wind_delta_ms >= 0 ? '+' : ''}
                    {assimilation.applied_wind_delta_ms.toFixed(1)} m/s
                  </span>
                )}
              {assimilation.applied_pressure_delta_hpa != null &&
                Math.abs(assimilation.applied_pressure_delta_hpa) >= 0.1 && (
                  <span className="px-1.5 py-0.5 rounded bg-violet-500/12 border border-violet-400/25 text-violet-300">
                    P {assimilation.applied_pressure_delta_hpa >= 0 ? '+' : ''}
                    {assimilation.applied_pressure_delta_hpa.toFixed(1)} hPa
                  </span>
                )}
            </div>
          )}
        </div>
      )}
      {modelRows.length > 1 && (
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          className="mt-2 w-full flex items-center justify-between text-[10px] text-emerald-300/90 hover:text-emerald-200 cursor-pointer pt-1.5 border-t border-slate-700/40"
        >
          <span>
            {lang === 'zh'
              ? `各模型实测误差排行 (${modelRows.length})`
              : `Live Model vs METAR Ranking (${modelRows.length})`}
          </span>
          {expanded ? <ChevronUp className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />}
        </button>
      )}
      {expanded && (
        <div className="mt-2 space-y-1 text-[10px] tabular-nums max-h-40 overflow-y-auto pr-1">
          {modelRows.map((row, idx) => (
            <div
              key={row.id}
              className={`flex items-center justify-between gap-2 px-1.5 py-0.5 rounded ${
                row.isFused ? 'bg-sky-500/15 text-sky-300 font-semibold' : 'text-slate-300'
              }`}
            >
              <span className="truncate">
                #{idx + 1} {row.name}
              </span>
              <span
                className={
                  row.absDelta <= 1.0
                    ? 'text-emerald-400'
                    : row.absDelta <= 2.5
                    ? 'text-amber-400'
                    : 'text-rose-400'
                }
              >
                {formatTemp(row.temp, unit, 1)} ({row.delta >= 0 ? '+' : ''}
                {row.delta.toFixed(1)}°)
              </span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
