import React from 'react';
import type { ProAtmosphereReport } from '../../lib/types';

export const HodographSvg: React.FC<{ report: ProAtmosphereReport; lang: 'zh' | 'en' }> = ({ report, lang }) => {
  const levels = [...report.sounding].sort((a, b) => b.pressure_hpa - a.pressure_hpa);
  if (levels.length < 2) return null;

  const size = 260;
  const cx = size / 2;
  const cy = size / 2;
  const maxMs = Math.max(25, Math.ceil(Math.max(...levels.map((l) => l.wind_speed_ms)) / 10) * 10);
  const scale = (size * 0.41) / maxMs;

  const toUV = (ws: number, wd: number) => {
    // Meteorological wind vector (blowing TOWARD)
    const rad = (wd * Math.PI) / 180;
    return { u: -ws * Math.sin(rad), v: -ws * Math.cos(rad) };
  };
  const pt = (u: number, v: number) => ({ x: cx + u * scale, y: cy - v * scale });

  const sfc = toUV(levels[0].wind_speed_ms, levels[0].wind_dir_deg);
  const midLvl = levels.find((l) => l.pressure_hpa === 500) ?? levels[levels.length - 1];
  const top = toUV(midLvl.wind_speed_ms, midLvl.wind_dir_deg);
  const shearMs = Math.hypot(top.u - sfc.u, top.v - sfc.v);

  const colorForP = (p: number) =>
    p >= 850 ? '#34d399' : p >= 700 ? '#38bdf8' : p >= 500 ? '#a78bfa' : '#fb7185';

  return (
    <div className="flex flex-col items-center">
      <svg data-testid="hodograph-svg" viewBox={`0 0 ${size} ${size}`} className="w-full max-w-[260px] h-auto">
        <rect x="0" y="0" width={size} height={size} rx="14" fill="rgba(2,6,23,0.45)" stroke="rgba(148,163,184,0.18)" />
        {[10, 20, 30, 40].filter((r) => r <= maxMs).map((r) => (
          <g key={r}>
            <circle cx={cx} cy={cy} r={r * scale} fill="none" stroke="rgba(148,163,184,0.16)" strokeDasharray="3,3" />
            <text x={cx + r * scale + 2} y={cy - 3} fill="#64748b" fontSize="8.5" fontFamily="ui-monospace,monospace">
              {r}
            </text>
          </g>
        ))}
        <line x1={12} y1={cy} x2={size - 12} y2={cy} stroke="rgba(148,163,184,0.15)" />
        <line x1={cx} y1={12} x2={cx} y2={size - 12} stroke="rgba(148,163,184,0.15)" />

        {/* 0-6 km bulk shear vector */}
        <line
          x1={pt(sfc.u, sfc.v).x}
          y1={pt(sfc.u, sfc.v).y}
          x2={pt(top.u, top.v).x}
          y2={pt(top.u, top.v).y}
          stroke="#fbbf24"
          strokeWidth="1.8"
          strokeDasharray="4,3"
        />

        {/* Altitude-colored hodograph trace */}
        {levels.slice(0, -1).map((l, i) => {
          const a = toUV(l.wind_speed_ms, l.wind_dir_deg);
          const next = levels[i + 1];
          const b = toUV(next.wind_speed_ms, next.wind_dir_deg);
          const pa = pt(a.u, a.v);
          const pb = pt(b.u, b.v);
          return (
            <line
              key={l.pressure_hpa}
              x1={pa.x}
              y1={pa.y}
              x2={pb.x}
              y2={pb.y}
              stroke={colorForP(l.pressure_hpa)}
              strokeWidth="2.6"
              strokeLinecap="round"
            />
          );
        })}

        {levels.map((l) => {
          const uv = toUV(l.wind_speed_ms, l.wind_dir_deg);
          const pxy = pt(uv.u, uv.v);
          const showLabel = l.pressure_hpa === 1000 || l.pressure_hpa === 700 || l.pressure_hpa === 500 || l.pressure_hpa === 300;
          const dx = l.pressure_hpa === 1000 ? -24 : l.pressure_hpa === 700 ? -22 : 6;
          const dy = l.pressure_hpa === 1000 ? -6 : l.pressure_hpa === 700 ? 11 : -4;
          return (
            <g key={`hd-${l.pressure_hpa}`}>
              <circle cx={pxy.x} cy={pxy.y} r="3.5" fill={colorForP(l.pressure_hpa)} />
              {showLabel && (
                <text x={pxy.x + dx} y={pxy.y + dy} fill="#cbd5e1" fontSize="8.5" fontFamily="ui-monospace,monospace">
                  {l.pressure_hpa}
                </text>
              )}
            </g>
          );
        })}

        <text x={cx} y={14} textAnchor="middle" fill="#64748b" fontSize="9">N</text>
        <text x={size - 10} y={cy + 3} textAnchor="end" fill="#64748b" fontSize="9">E</text>
      </svg>
      <div className="mt-2.5 text-center text-xs space-y-0.5 tabular-nums">
        <div className="font-semibold text-amber-300">
          {lang === 'zh' ? '0–6km 风切变' : '0–6 km Bulk Shear'}: {shearMs.toFixed(1)} m/s ({(shearMs * 1.94384).toFixed(0)} kt)
        </div>
        <div className="text-[11px] text-slate-400">
          {lang === 'zh' ? '绿 1000–850 · 蓝 700 · 紫 500 · 红 300 hPa' : 'Green 1000–850 · Sky 700 · Violet 500 · Rose 300'}
        </div>
      </div>
    </div>
  );
};
