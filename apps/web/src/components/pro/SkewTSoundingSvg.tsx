import React from 'react';
import { moistAdiabatDtDlnp, satMixingRatioGKg } from '../../lib/wasmMath';
import type { ProAtmosphereReport } from '../../lib/types';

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

export const SkewTSoundingSvg: React.FC<{ report: ProAtmosphereReport; lang: 'zh' | 'en' }> = ({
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

  // Moist adiabats integrated upward using shared Rust/WASM pseudo-adiabatic lapse rate
  const moistAdiabats = [8, 14, 20, 26].map((tStart) => {
    let tCur = tStart;
    const pts: string[] = [];
    for (let i = 0; i < pSamples.length; i++) {
      const p = pSamples[i];
      if (i > 0) {
        const pPrev = pSamples[i - 1];
        const dlnp = Math.log(p / pPrev);
        const k1 = moistAdiabatDtDlnp(tCur, pPrev);
        tCur = tCur + dlnp * moistAdiabatDtDlnp(tCur + 0.5 * dlnp * k1, 0.5 * (p + pPrev));
      }
      pts.push(`${i === 0 ? 'M' : 'L'} ${tx(tCur, p).toFixed(1)},${py(p).toFixed(1)}`);
    }
    return pts.join(' ');
  });

  // Subtle saturation mixing ratio lines (g/kg)
  const mixingLines = [2, 5, 10, 16].map((wsTarget) => {
    const pts: string[] = [];
    pSamples.forEach((p, i) => {
      // Solve ws(T, p) = wsTarget via quick bisection on [-45, 35]
      let lo = -45;
      let hi = 35;
      for (let k = 0; k < 12; k++) {
        const mid = 0.5 * (lo + hi);
        if (satMixingRatioGKg(mid, p) < wsTarget) lo = mid;
        else hi = mid;
      }
      pts.push(`${i === 0 ? 'M' : 'L'} ${tx(0.5 * (lo + hi), p).toFixed(1)},${py(p).toFixed(1)}`);
    });
    return { ws: wsTarget, d: pts.join(' ') };
  });

  // Subtle CAPE & CIN polygons where lifted parcel exceeds/lags environmental T
  const capeLevels = levels.filter((l) => parcelAt(l.pressure_hpa) > l.temp_c);
  const capePoly =
    capeLevels.length >= 2
      ? `M ${capeLevels.map((l) => `${tx(parcelAt(l.pressure_hpa), l.pressure_hpa).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`).join(' L ')} L ${[...capeLevels]
          .reverse()
          .map((l) => `${tx(l.temp_c, l.pressure_hpa).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`)
          .join(' L ')} Z`
      : '';
  const cinLevels = levels.filter((l) => l.pressure_hpa >= 450 && parcelAt(l.pressure_hpa) < l.temp_c);
  const cinPoly =
    cinLevels.length >= 2
      ? `M ${cinLevels.map((l) => `${tx(parcelAt(l.pressure_hpa), l.pressure_hpa).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`).join(' L ')} L ${[...cinLevels]
          .reverse()
          .map((l) => `${tx(l.temp_c, l.pressure_hpa).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`)
          .join(' L ')} Z`
      : '';
  const lfcP = report.sounding_indices?.lfc_hpa ?? null;
  const elP = report.sounding_indices?.el_hpa ?? null;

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

        {/* Moist adiabats (pseudo-adiabatic) */}
        {moistAdiabats.map((d, i) => (
          <path key={`ma-${i}`} d={d} fill="none" stroke="rgba(45,212,191,0.22)" strokeWidth="1" strokeDasharray="5,5" />
        ))}

        {/* Saturation mixing ratio lines */}
        {mixingLines.map((m) => (
          <path key={`ws-${m.ws}`} d={m.d} fill="none" stroke="rgba(244,114,182,0.18)" strokeWidth="0.9" strokeDasharray="2,4" />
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

        {/* CIN & CAPE shading */}
        {cinPoly && <path d={cinPoly} fill="rgba(56,189,248,0.12)" />}
        {capePoly && <path d={capePoly} fill="rgba(245,158,11,0.20)" />}

        {/* LFC & EL reference markers */}
        {lfcP !== null && lfcP >= minP && lfcP <= maxP && (
          <g>
            <line x1={padL} y1={py(lfcP)} x2={padL + plotW} y2={py(lfcP)} stroke="rgba(52,211,153,0.55)" strokeWidth="1" strokeDasharray="3,3" />
            <text x={padL + 6} y={py(lfcP) - 3} fill="#6ee7b7" fontSize="9" fontFamily="ui-monospace,monospace">LFC {Math.round(lfcP)}</text>
          </g>
        )}
        {elP !== null && elP >= minP && elP <= maxP && (
          <g>
            <line x1={padL} y1={py(elP)} x2={padL + plotW} y2={py(elP)} stroke="rgba(251,146,60,0.55)" strokeWidth="1" strokeDasharray="3,3" />
            <text x={padL + 6} y={py(elP) - 3} fill="#fdba74" fontSize="9" fontFamily="ui-monospace,monospace">EL {Math.round(elP)}</text>
          </g>
        )}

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
