import React, { useEffect, useState } from 'react';
import {
  Compass,
  Loader2,
  Moon,
  Mountain,
  Plane,
  RefreshCw,
  Waves,
} from 'lucide-react';
import { transport } from '../lib/transport';
import type { ProAtmosphereReport } from '../lib/types';
import { formatTemp } from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';

type ProTab = 'aviation' | 'alpine' | 'stargazing' | 'marine';

const FLT_BADGE: Record<string, string> = {
  VFR: 'bg-emerald-500/20 text-emerald-300 border-emerald-400/40',
  MVFR: 'bg-sky-500/20 text-sky-300 border-sky-400/40',
  IFR: 'bg-amber-500/20 text-amber-300 border-amber-400/40',
  LIFR: 'bg-rose-500/20 text-rose-300 border-rose-400/40',
};

const WindBarb: React.FC<{ cx: number; cy: number; speedMs: number; dirDeg: number }> = ({
  cx,
  cy,
  speedMs,
  dirDeg,
}) => {
  const kt = Math.max(0, Math.round(speedMs * 1.94384));
  const rad = ((dirDeg - 90) * Math.PI) / 180;
  const staffLen = 22;
  const ex = cx + Math.cos(rad) * staffLen;
  const ey = cy + Math.sin(rad) * staffLen;
  // Perpendicular tick vector pointing counter-clockwise (NH convention)
  const px = -Math.sin(rad);
  const py = Math.cos(rad);
  const elements: React.ReactNode[] = [];
  let rem = kt;
  let pos = 0;
  if (kt < 3) {
    return (
      <g>
        <circle cx={cx} cy={cy} r="3.5" fill="none" stroke="#94a3b8" strokeWidth="1.2" />
        <circle cx={cx} cy={cy} r="1.2" fill="#94a3b8" />
      </g>
    );
  }
  while (rem >= 50 && pos < 3) {
    const f = 1 - pos * 0.24;
    const bx1 = cx + Math.cos(rad) * (staffLen * f);
    const by1 = cy + Math.sin(rad) * (staffLen * f);
    const bx2 = cx + Math.cos(rad) * (staffLen * (f - 0.2));
    const by2 = cy + Math.sin(rad) * (staffLen * (f - 0.2));
    const tipX = bx1 + px * 8;
    const tipY = by1 + py * 8;
    elements.push(
      <polygon
        key={`p-${pos}`}
        points={`${bx1.toFixed(1)},${by1.toFixed(1)} ${bx2.toFixed(1)},${by2.toFixed(1)} ${tipX.toFixed(1)},${tipY.toFixed(1)}`}
        fill="#cbd5e1"
      />
    );
    rem -= 50;
    pos += 1;
  }
  while (rem >= 8 && pos < 5) {
    const f = 1 - pos * 0.16;
    const bx = cx + Math.cos(rad) * (staffLen * f);
    const by = cy + Math.sin(rad) * (staffLen * f);
    elements.push(
      <line
        key={`f-${pos}`}
        x1={bx.toFixed(1)}
        y1={by.toFixed(1)}
        x2={(bx + px * 8).toFixed(1)}
        y2={(by + py * 8).toFixed(1)}
        stroke="#cbd5e1"
        strokeWidth="1.3"
      />
    );
    rem -= 10;
    pos += 1;
  }
  if (rem >= 3 && pos < 6) {
    const f = Math.max(0.2, 1 - pos * 0.16);
    const bx = cx + Math.cos(rad) * (staffLen * f);
    const by = cy + Math.sin(rad) * (staffLen * f);
    elements.push(
      <line
        key="h"
        x1={bx.toFixed(1)}
        y1={by.toFixed(1)}
        x2={(bx + px * 4.5).toFixed(1)}
        y2={(by + py * 4.5).toFixed(1)}
        stroke="#cbd5e1"
        strokeWidth="1.2"
      />
    );
  }
  return (
    <g>
      <circle cx={cx} cy={cy} r="2" fill="#e2e8f0" />
      <line x1={cx} y1={cy} x2={ex} y2={ey} stroke="#cbd5e1" strokeWidth="1.3" />
      {elements}
    </g>
  );
};

const SkewTSoundingSvg: React.FC<{ report: ProAtmosphereReport; lang: 'zh' | 'en' }> = ({
  report,
  lang,
}) => {
  const levels = report.sounding;
  if (levels.length < 2) {
    return (
      <div className="h-72 flex items-center justify-center text-sm text-slate-400">
        {lang === 'zh' ? '暂无垂直探空廓线数据' : 'Vertical sounding unavailable'}
      </div>
    );
  }

  const w = 640;
  const h = 350;
  const padL = 56;
  const padR = 74;
  const padT = 22;
  const padB = 34;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;
  const minP = 300;
  const maxP = 1000;
  const minT = -32;
  const maxT = 22;
  const skewFactor = 0.52; // keeps 1000–300 hPa curves cleanly framed inside clip box

  const py = (p: number) =>
    padT + ((Math.log(maxP) - Math.log(Math.max(minP, Math.min(maxP, p)))) / (Math.log(maxP) - Math.log(minP))) * plotH;
  const tx = (t: number, p: number) => {
    const yNorm = (padT + plotH - py(p)) / plotH; // 0 at 1000 hPa, 1 at 300 hPa
    return padL + ((t - minT) / (maxT - minT)) * plotW + (yNorm - 0.12) * plotW * 0.52 * skewFactor;
  };

  const tPath = levels
    .map((l, i) => `${i === 0 ? 'M' : 'L'} ${tx(l.temp_c, l.pressure_hpa).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`)
    .join(' ');
  const tdPath = levels
    .map((l, i) => `${i === 0 ? 'M' : 'L'} ${tx(l.dew_point_c, l.pressure_hpa).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`)
    .join(' ');

  // Dry adiabats: θ = T_K * (1000 / p)^0.286
  const pSamples = [1000, 925, 850, 775, 700, 600, 500, 400, 300];
  const dryAdiabats = [-10, 10, 30, 50, 70].map((thetaC) => {
    const thetaK = thetaC + 273.15;
    return pSamples
      .map((p, i) => {
        const tC = thetaK / Math.pow(1000 / p, 0.286) - 273.15;
        return `${i === 0 ? 'M' : 'L'} ${tx(tC, p).toFixed(1)},${py(p).toFixed(1)}`;
      })
      .join(' ');
  });

  // Approximate lifted surface parcel path (dry adiabat to LCL, ~6.0°C/km moist above)
  const lclP = Math.max(400, Math.min(1000, 1000 * Math.pow(1 - (0.0065 * Math.max(0, report.lcl_cloud_base_m)) / 288.15, 5.255)));
  const sfcThetaK = (report.surface_temp_c + 273.15) * Math.pow(1000 / Math.max(700, levels[0].pressure_hpa), 0.286);
  const tAtLcl = sfcThetaK / Math.pow(1000 / lclP, 0.286) - 273.15;
  const parcelAt = (p: number) => {
    if (p >= lclP) {
      return sfcThetaK / Math.pow(1000 / p, 0.286) - 273.15;
    }
    const dzKm = (8.0 * Math.log(lclP / p));
    return tAtLcl - 5.9 * dzKm;
  };
  const parcelPath = levels
    .map((l, i) => `${i === 0 ? 'M' : 'L'} ${tx(parcelAt(l.pressure_hpa), l.pressure_hpa).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`)
    .join(' ');

  // Subtle CAPE polygon where lifted parcel exceeds environmental T
  const capeLevels = levels.filter((l) => parcelAt(l.pressure_hpa) > l.temp_c);
  const capePoly =
    capeLevels.length >= 2
      ? `M ${capeLevels.map((l) => `${tx(parcelAt(l.pressure_hpa), l.pressure_hpa).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`).join(' L ')} L ${[...capeLevels]
          .reverse()
          .map((l) => `${tx(l.temp_c, l.pressure_hpa).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`)
          .join(' L ')} Z`
      : '';

  return (
    <svg data-testid="skewt-svg" viewBox={`0 0 ${w} ${h}`} className="w-full h-auto">
      <defs>
        <clipPath id="skewt-clip">
          <rect x={padL} y={padT} width={plotW} height={plotH} rx="6" />
        </clipPath>
      </defs>
      <rect x={padL} y={padT} width={plotW} height={plotH} rx="6" fill="rgba(2,6,23,0.45)" stroke="rgba(148,163,184,0.22)" />

      {/* Horizontal log-P isobars */}
      {[1000, 925, 850, 700, 500, 300].map((p) => {
        const y = py(p);
        return (
          <g key={p}>
            <line x1={padL} y1={y} x2={padL + plotW} y2={y} stroke="rgba(148,163,184,0.18)" />
            <text x={padL - 8} y={y + 4} textAnchor="end" fill="#94a3b8" fontSize="10.5" fontFamily="ui-monospace,monospace">
              {p}
            </text>
          </g>
        );
      })}

      <g clipPath="url(#skewt-clip)">
        {/* Dry adiabats */}
        {dryAdiabats.map((d, i) => (
          <path key={`da-${i}`} d={d} fill="none" stroke="rgba(251,191,36,0.16)" strokeWidth="1" strokeDasharray="4,4" />
        ))}

        {/* Skewed isotherms */}
        {[-60, -50, -40, -30, -20, -10, 0, 10, 20, 30, 40].map((t) => {
          const isZero = t === 0;
          return (
            <line
              key={`iso-${t}`}
              x1={tx(t, 1000)}
              y1={py(1000)}
              x2={tx(t, 300)}
              y2={py(300)}
              stroke={isZero ? 'rgba(56,189,248,0.68)' : 'rgba(148,163,184,0.15)'}
              strokeWidth={isZero ? '1.8' : '1'}
              strokeDasharray={isZero ? '6,4' : undefined}
            />
          );
        })}

        {/* CAPE shading */}
        {capePoly && <path d={capePoly} fill="rgba(245,158,11,0.18)" />}

        {/* Surface parcel curve */}
        <path d={parcelPath} fill="none" stroke="#f59e0b" strokeWidth="1.5" strokeDasharray="3,3" opacity="0.85" />

        {/* Dew point & environmental T curves */}
        <path d={tdPath} fill="none" stroke="#34d399" strokeWidth="2.4" strokeDasharray="6,4" />
        <path d={tPath} fill="none" stroke="#fb7185" strokeWidth="2.8" />

        {levels.map((l) => (
          <g key={`pt-${l.pressure_hpa}`}>
            <circle cx={tx(l.temp_c, l.pressure_hpa)} cy={py(l.pressure_hpa)} r="3.2" fill="#fb7185" />
            <circle cx={tx(l.dew_point_c, l.pressure_hpa)} cy={py(l.pressure_hpa)} r="2.8" fill="#34d399" />
          </g>
        ))}

        {/* 0°C isotherm label */}
        <text
          x={Math.max(padL + 10, Math.min(padL + plotW - 60, tx(0, 760) + 6))}
          y={py(760)}
          fill="#7dd3fc"
          fontSize="10"
          fontWeight="700"
        >
          0°C
        </text>
      </g>

      {/* Bottom temperature labels at 1000 hPa */}
      {[-30, -20, -10, 0, 10, 20, 30].map((t) => {
        const x = tx(t, 1000);
        if (x < padL + 8 || x > padL + plotW - 8) return null;
        return (
          <text key={`tx-${t}`} x={x} y={h - 12} textAnchor="middle" fill="#64748b" fontSize="10.5" fontFamily="ui-monospace,monospace">
            {t}°C
          </text>
        );
      })}

      {/* Right-side wind barb staff */}
      <line x1={padL + plotW + 36} y1={padT} x2={padL + plotW + 36} y2={padT + plotH} stroke="rgba(148,163,184,0.2)" />
      {levels.map((l) => (
        <g key={`wb-${l.pressure_hpa}`}>
          <WindBarb cx={padL + plotW + 36} cy={py(l.pressure_hpa)} speedMs={l.wind_speed_ms} dirDeg={l.wind_dir_deg} />
          <text x={w - 4} y={py(l.pressure_hpa) + 3} textAnchor="end" fill="#64748b" fontSize="8.5" fontFamily="ui-monospace,monospace">
            {Math.round(l.wind_speed_ms)}m/s
          </text>
        </g>
      ))}
      <text x={padL - 8} y={padT - 8} textAnchor="end" fill="#64748b" fontSize="9.5">
        hPa
      </text>
      <text x={padL + plotW + 36} y={padT - 8} textAnchor="middle" fill="#64748b" fontSize="9.5">
        Wind
      </text>
    </svg>
  );
};

const HodographSvg: React.FC<{ report: ProAtmosphereReport; lang: 'zh' | 'en' }> = ({ report, lang }) => {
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

export const ProWorkbenchView: React.FC = () => {
  const { activeCityId, cities, lang, unit, theme } = useWeatherStore();
  const isLight = theme === 'light';
  const activeCity = cities.find((c) => c.id === activeCityId);

  const [tab, setTab] = useState<ProTab>('aviation');
  const [pro, setPro] = useState<ProAtmosphereReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = async () => {
    if (!activeCityId) return;
    setLoading(true);
    setError(null);
    try {
      const data = await transport.getProAtmosphere(activeCityId);
      setPro(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeCityId]);

  const tabs: { id: ProTab; zh: string; en: string; icon: React.FC<{ className?: string }> }[] = [
    { id: 'aviation', zh: '航空探空', en: 'Aviation & Sounding', icon: Plane },
    { id: 'alpine', zh: '户外高海拔', en: 'Alpine & Outdoor', icon: Mountain },
    { id: 'stargazing', zh: '观星与摄影', en: 'Stargazing & Photo', icon: Moon },
    { id: 'marine', zh: '航海与冲浪', en: 'Marine & Surf', icon: Waves },
  ];

  const cardCls = `glass-card rounded-2xl p-5 border ${isLight ? 'border-slate-200/80' : 'border-slate-800/70'}`;

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold flex items-center gap-2">
            <Compass className="w-5 h-5 text-cyan-400" />
            {lang === 'zh' ? '专业大气工作台' : 'Pro Atmospheric Workbench'}
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            {lang === 'zh'
              ? `${activeCity?.name ?? ''} · 垂直探空 (1000–300 hPa)、0°C 冻层、LCL 云底高、观星分层云量与海洋涌浪`
              : `${activeCity?.name ?? ''} · Vertical sounding (1000–300 hPa), 0°C freezing level, LCL ceiling, stargazing & marine swell`}
          </p>
        </div>
        <button
          onClick={load}
          disabled={loading}
          className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-semibold bg-cyan-500/15 text-cyan-300 border border-cyan-400/35 hover:bg-cyan-500/25 transition-colors cursor-pointer"
        >
          {loading ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <RefreshCw className="w-3.5 h-3.5" />}
          {lang === 'zh' ? '刷新廓线' : 'Refresh'}
        </button>
      </div>

      <div className="flex flex-wrap gap-2">
        {tabs.map((t) => {
          const Icon = t.icon;
          const active = tab === t.id;
          return (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className={`flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-semibold border transition-colors cursor-pointer ${
                active
                  ? 'bg-sky-500/20 text-sky-300 border-sky-400/45'
                  : isLight
                  ? 'bg-white/70 text-slate-600 border-slate-200 hover:bg-white'
                  : 'bg-slate-900/60 text-slate-300 border-slate-800 hover:border-slate-700'
              }`}
            >
              <Icon className="w-3.5 h-3.5" />
              {lang === 'zh' ? t.zh : t.en}
            </button>
          );
        })}
      </div>

      {error && (
        <div className="glass-card rounded-2xl p-4 border border-rose-500/35 text-rose-300 text-sm">
          {error}
        </div>
      )}

      {loading && !pro && (
        <div className={`${cardCls} h-56 flex items-center justify-center gap-2 text-slate-400 text-sm`}>
          <Loader2 className="w-4 h-4 animate-spin" />
          {lang === 'zh' ? '正在拉取高空探空与海洋数据…' : 'Fetching atmospheric sounding & marine feed…'}
        </div>
      )}

      {pro && (
        <>
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
            <div className={cardCls}>
              <div className="text-[11px] text-slate-400 uppercase tracking-wide">
                {lang === 'zh' ? '飞行条件等级' : 'Flight Category'}
              </div>
              <div className="mt-2 flex items-center gap-2">
                <span className={`px-2.5 py-1 rounded-lg text-sm font-bold border ${FLT_BADGE[pro.flight_category] ?? FLT_BADGE.VFR}`}>
                  {pro.flight_category}
                </span>
                <span className="text-xs text-slate-400 tabular-nums">
                  {(pro.visibility_m / 1000).toFixed(1)} km vis
                </span>
              </div>
            </div>
            <div className={cardCls}>
              <div className="text-[11px] text-slate-400 uppercase tracking-wide">
                {lang === 'zh' ? 'LCL 估算云底高' : 'LCL Cloud Base'}
              </div>
              <div className="mt-1 text-2xl font-bold tabular-nums">
                {Math.round(pro.lcl_cloud_base_m)} <span className="text-sm font-medium text-slate-400">m AGL</span>
              </div>
            </div>
            <div className={cardCls}>
              <div className="text-[11px] text-slate-400 uppercase tracking-wide">
                {lang === 'zh' ? '0°C 冻层海拔' : '0°C Freezing Level'}
              </div>
              <div className="mt-1 text-2xl font-bold tabular-nums text-sky-300">
                {Math.round(pro.freezing_level_m)} <span className="text-sm font-medium text-slate-400">m MSL</span>
              </div>
            </div>
            <div className={cardCls}>
              <div className="text-[11px] text-slate-400 uppercase tracking-wide">
                {lang === 'zh' ? '观星适宜指数' : 'Stargazing Score'}
              </div>
              <div className="mt-1 text-2xl font-bold tabular-nums text-emerald-300">
                {pro.stargazing_score.toFixed(0)}<span className="text-sm font-medium text-slate-400">/100</span>
              </div>
            </div>
          </div>

          {tab === 'aviation' && (
            <div className="grid grid-cols-1 xl:grid-cols-3 gap-4">
              <div className={`${cardCls} xl:col-span-2`}>
                <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
                  <div>
                    <h3 className="text-sm font-bold">
                      {lang === 'zh' ? '标准 Skew-T log-P 探空图（1000–300 hPa）' : 'Skew-T log-P Sounding (1000–300 hPa)'}
                    </h3>
                    <p className="text-[11px] text-slate-400">
                      {lang === 'zh'
                        ? '红线 = 气温 T · 绿虚线 = 露点 Td · 橙虚线 = 气块绝热上升 · 阴影 = CAPE · 右侧 = 风羽'
                        : 'Red T · Green dashed Td · Amber parcel ascent · CAPE shading · Wind barbs (NH)'}
                    </p>
                  </div>
                  <span className="px-2.5 py-1 rounded-lg text-xs font-semibold bg-amber-500/15 text-amber-300 border border-amber-400/30 tabular-nums">
                    CAPE {Math.round(pro.cape_j_kg)} J/kg
                  </span>
                </div>
                <SkewTSoundingSvg report={pro} lang={lang} />
              </div>
              <div className={cardCls}>
                <div className="mb-3">
                  <h3 className="text-sm font-bold">
                    {lang === 'zh' ? '0–6 km Hodograph 风矢端图' : '0–6 km Hodograph'}
                  </h3>
                  <p className="text-[11px] text-slate-400">
                    {lang === 'zh' ? '评估风切变强度与风暴组织化潜力' : 'Bulk wind shear & storm organization'}
                  </p>
                </div>
                <HodographSvg report={pro} lang={lang} />
              </div>
            </div>
          )}

          {tab === 'alpine' && (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div className={cardCls}>
                <h3 className="text-sm font-bold mb-3">
                  {lang === 'zh' ? '海拔递减温度估算（-6.5°C / 1000m）' : 'Summit Temperature Lapse Projections'}
                </h3>
                <div className="space-y-2.5 text-sm tabular-nums">
                  {[0, 500, 1000, 1500, 2000].map((gain) => {
                    const estElev = pro.elevation_m + gain;
                    const estTemp = pro.surface_temp_c - 0.0065 * gain;
                    const isBelow = estTemp <= 0;
                    return (
                      <div key={gain} className="flex items-center justify-between py-1.5 border-b border-slate-800/60">
                        <span className="text-slate-300">
                          {Math.round(estElev)} m MSL {gain > 0 ? `(+${gain}m)` : '(Base)'}
                        </span>
                        <span className={`font-bold ${isBelow ? 'text-sky-300' : 'text-amber-300'}`}>
                          {formatTemp(estTemp, unit, 1)} {isBelow ? '❄️' : ''}
                        </span>
                      </div>
                    );
                  })}
                </div>
              </div>
              <div className={cardCls}>
                <h3 className="text-sm font-bold mb-3">
                  {lang === 'zh' ? '对流与能见度评估' : 'Convection & Visibility Assessment'}
                </h3>
                <div className="space-y-3 text-sm">
                  <div className="flex justify-between">
                    <span className="text-slate-400">CAPE</span>
                    <span className="font-semibold tabular-nums">{Math.round(pro.cape_j_kg)} J/kg</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-slate-400">{lang === 'zh' ? '地表能见度' : 'Surface Visibility'}</span>
                    <span className="font-semibold tabular-nums">{(pro.visibility_m / 1000).toFixed(1)} km</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-slate-400">{lang === 'zh' ? '地表露点' : 'Surface Dew Point'}</span>
                    <span className="font-semibold tabular-nums">{formatTemp(pro.surface_dew_point_c, unit, 1)}</span>
                  </div>
                </div>
              </div>
            </div>
          )}

          {tab === 'stargazing' && (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div className={cardCls}>
                <h3 className="text-sm font-bold mb-4">
                  {lang === 'zh' ? '低 / 中 / 高三层云量分离' : 'Layered Cloud Cover Breakdown'}
                </h3>
                <div className="space-y-4">
                  {[
                    { label: lang === 'zh' ? '低云 (0–2 km)' : 'Low Clouds (0–2 km)', val: pro.cloud_low_pct, color: 'bg-rose-400' },
                    { label: lang === 'zh' ? '中云 (2–6 km)' : 'Mid Clouds (2–6 km)', val: pro.cloud_mid_pct, color: 'bg-amber-400' },
                    { label: lang === 'zh' ? '高云 (> 6 km)' : 'High Clouds (> 6 km)', val: pro.cloud_high_pct, color: 'bg-sky-400' },
                  ].map((c) => (
                    <div key={c.label}>
                      <div className="flex justify-between text-xs mb-1">
                        <span className="text-slate-300">{c.label}</span>
                        <span className="tabular-nums font-semibold">{Math.round(c.val)}%</span>
                      </div>
                      <div className="h-2.5 rounded-full bg-slate-800/80 overflow-hidden">
                        <div className={`h-full rounded-full ${c.color}`} style={{ width: `${Math.min(100, c.val)}%` }} />
                      </div>
                    </div>
                  ))}
                </div>
              </div>
              <div className={cardCls}>
                <h3 className="text-sm font-bold mb-3">
                  {lang === 'zh' ? '月相与光害窗口' : 'Lunar Illumination & Darkness Window'}
                </h3>
                <div className="text-4xl font-bold tabular-nums text-indigo-300 mt-4">
                  {pro.moon_illumination_pct.toFixed(0)}%
                </div>
                <p className="text-xs text-slate-400 mt-2">
                  {pro.moon_illumination_pct < 25
                    ? lang === 'zh'
                      ? '暗夜窗口极佳，非常适合银河/深空拍摄'
                      : 'Excellent dark-sky window for Milky Way & deep-sky imaging.'
                    : lang === 'zh'
                    ? '月光较亮，建议避开月升方向或拍摄月面/广角地景'
                    : 'Elevated moonlight — favor wide-field landscapes or lunar targets.'}
                </p>
              </div>
              <div className={`${cardCls} md:col-span-2`}>
                <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
                  <div>
                    <h3 className="text-sm font-bold">
                      {lang === 'zh' ? '空间天气与极光观测（NOAA SWPC 零密钥实况）' : 'Space Weather & Aurora Watch (NOAA SWPC)'}
                    </h3>
                    <p className="text-[11px] text-slate-400">
                      {pro.space_weather?.observed_at
                        ? `${lang === 'zh' ? '观测时间' : 'Observed'}: ${pro.space_weather.observed_at} UTC`
                        : lang === 'zh'
                        ? '实时行星 Kp 指数、太阳风速与当地纬度极光概率估算'
                        : 'Live planetary Kp index, solar wind & aurora probability'}
                    </p>
                  </div>
                  {pro.space_weather && (
                    <span
                      className={`px-2.5 py-1 rounded-lg text-xs font-bold border ${
                        pro.space_weather.kp_index >= 5
                          ? 'bg-emerald-500/20 text-emerald-300 border-emerald-400/40'
                          : 'bg-slate-800/80 text-slate-300 border-slate-700'
                      }`}
                    >
                      {pro.space_weather.geomagnetic_scale} · Kp {pro.space_weather.kp_index.toFixed(2)}
                    </span>
                  )}
                </div>
                {pro.space_weather ? (
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-4 text-sm tabular-nums">
                    <div>
                      <div className="text-xs text-slate-400">{lang === 'zh' ? 'Kp 指数 (0–9)' : 'Planetary Kp'}</div>
                      <div className="text-2xl font-bold text-emerald-300 mt-1">{pro.space_weather.kp_index.toFixed(2)}</div>
                      <div className="h-2 rounded-full bg-slate-800/80 overflow-hidden mt-1.5">
                        <div
                          className="h-full rounded-full bg-gradient-to-r from-emerald-400 via-amber-400 to-rose-500"
                          style={{ width: `${Math.min(100, (pro.space_weather.kp_index / 9) * 100)}%` }}
                        />
                      </div>
                    </div>
                    <div>
                      <div className="text-xs text-slate-400">{lang === 'zh' ? '太阳风速' : 'Solar Wind'}</div>
                      <div className="text-2xl font-bold text-sky-300 mt-1">
                        {pro.space_weather.solar_wind_kms != null ? `${Math.round(pro.space_weather.solar_wind_kms)} km/s` : '—'}
                      </div>
                    </div>
                    <div>
                      <div className="text-xs text-slate-400">{lang === 'zh' ? '本地极光概率' : 'Aurora Probability'}</div>
                      <div className="text-2xl font-bold text-violet-300 mt-1">{pro.space_weather.aurora_probability_pct.toFixed(1)}%</div>
                    </div>
                    <div>
                      <div className="text-xs text-slate-400">{lang === 'zh' ? '最低可见纬度' : 'Min Visible Lat'}</div>
                      <div className="text-2xl font-bold text-slate-200 mt-1">{pro.space_weather.min_aurora_lat_deg.toFixed(1)}°</div>
                    </div>
                  </div>
                ) : (
                  <div className="text-xs text-slate-400">
                    {lang === 'zh' ? '暂未获取 NOAA SWPC 空间天气数据' : 'NOAA SWPC space weather feed temporarily unavailable.'}
                  </div>
                )}
              </div>
            </div>
          )}

          {tab === 'marine' && (
            <div className={cardCls}>
              {pro.marine ? (
                <div className="grid grid-cols-2 md:grid-cols-4 gap-4 text-sm tabular-nums">
                  <div>
                    <div className="text-xs text-slate-400">{lang === 'zh' ? '有效浪高' : 'Significant Wave'}</div>
                    <div className="text-2xl font-bold text-cyan-300 mt-1">{pro.marine.wave_height_m.toFixed(2)} m</div>
                    <div className="text-xs text-slate-400">{pro.marine.wave_period_s.toFixed(1)}s · {Math.round(pro.marine.wave_direction_deg)}°</div>
                  </div>
                  <div>
                    <div className="text-xs text-slate-400">{lang === 'zh' ? '涌浪高度' : 'Swell Wave'}</div>
                    <div className="text-2xl font-bold text-sky-300 mt-1">{pro.marine.swell_height_m.toFixed(2)} m</div>
                    <div className="text-xs text-slate-400">{pro.marine.swell_period_s.toFixed(1)}s · {Math.round(pro.marine.swell_direction_deg)}°</div>
                  </div>
                  <div>
                    <div className="text-xs text-slate-400">{lang === 'zh' ? '海表温度' : 'Sea Surface Temp'}</div>
                    <div className="text-2xl font-bold text-emerald-300 mt-1">
                      {pro.marine.sea_surface_temp_c != null ? formatTemp(pro.marine.sea_surface_temp_c, unit, 1) : '—'}
                    </div>
                  </div>
                  <div>
                    <div className="text-xs text-slate-400">{lang === 'zh' ? '数据源' : 'Source'}</div>
                    <div className="text-sm font-semibold mt-2 text-slate-200">Open-Meteo Marine</div>
                    <div className="text-[11px] text-slate-400">Zero-key API</div>
                  </div>
                </div>
              ) : (
                <div className="py-10 text-center text-sm text-slate-400">
                  {lang === 'zh'
                    ? '当前坐标为内陆地区，无海浪/涌浪数据。搜索沿海城市（如伦敦、纽约、东京、悉尼）即可查看海洋预报。'
                    : 'No marine grid data at this inland coordinate. Switch to a coastal city (e.g. London, New York, Tokyo, Sydney) for wave & swell forecasts.'}
                </div>
              )}
            </div>
          )}
        </>
      )}
    </div>
  );
};
