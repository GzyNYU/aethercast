import initWasm, {
  wasm_aurora_visibility_pct,
  wasm_compute_sounding_indices,
  wasm_cqr_interval_p10,
  wasm_cqr_interval_p90,
  wasm_dew_point_c,
  wasm_empirical_crps,
  wasm_feels_like_c,
  wasm_isotonic_calibrate,
  wasm_lcl_cloud_base_m,
  wasm_lead_time_factor,
  wasm_mad_z_scores,
  wasm_median,
  wasm_minutely15_peak_mm_h,
  wasm_moist_adiabat_dt_dlnp,
  wasm_moon_illumination_pct,
  wasm_multi_var_nowcast_deltas,
  wasm_nowcast_nudge_delta,
  wasm_quantile,
  wasm_rh_from_temp_dewpoint,
  wasm_sat_mixing_ratio_g_kg,
  wasm_stargazing_score,
  wasm_wbgt_c,
  wasm_weighted_huber,
  wasm_wet_bulb_c,
} from '../wasm/weather_wasm';

let wasmReady = false;
let initPromise: Promise<boolean> | null = null;

/**
 * Lazily initialize AetherCast's Rust/WASM math engine (`weather-wasm`).
 * Safe to call multiple times; falls back cleanly to exact JS math in SSR/Vitest.
 */
export function initWasmMath(): Promise<boolean> {
  if (wasmReady) return Promise.resolve(true);
  if (initPromise) return initPromise;
  if (typeof window === 'undefined' || typeof WebAssembly === 'undefined') {
    return Promise.resolve(false);
  }
  initPromise = initWasm()
    .then(() => {
      wasmReady = true;
      return true;
    })
    .catch(() => false);
  return initPromise;
}

export function isWasmActive(): boolean {
  return wasmReady;
}

export function median(vals: number[]): number {
  if (!vals.length) return 0;
  if (wasmReady) return wasm_median(new Float64Array(vals));
  const s = [...vals].sort((a, b) => a - b);
  const mid = Math.floor(s.length / 2);
  return s.length % 2 ? s[mid] : (s[mid - 1] + s[mid]) / 2;
}

export function quantile(vals: number[], q: number): number {
  if (!vals.length) return 0;
  if (wasmReady) return wasm_quantile(new Float64Array(vals), q);
  const s = [...vals].sort((a, b) => a - b);
  if (s.length === 1) return s[0];
  const pos = Math.max(0, Math.min(1, q)) * (s.length - 1);
  const lo = Math.floor(pos);
  const hi = Math.ceil(pos);
  const frac = pos - lo;
  return s[lo] * (1 - frac) + s[hi] * frac;
}

export function madZScores(vals: number[], minScale = 0.35): number[] {
  if (vals.length < 3) return vals.map(() => 0);
  if (wasmReady) return Array.from(wasm_mad_z_scores(new Float64Array(vals), minScale));
  const med = median(vals);
  const absDevs = vals.map((v) => Math.abs(v - med));
  const mad = Math.max(median(absDevs), minScale);
  return vals.map((v) => (0.6745 * (v - med)) / mad);
}

export function weightedHuber(vals: number[], weights: number[], delta = 1.5): number {
  if (!vals.length) return 0;
  if (wasmReady) {
    return wasm_weighted_huber(new Float64Array(vals), new Float64Array(weights), delta);
  }
  const n = Math.min(vals.length, weights.length);
  if (n === 1) return vals[0];
  let mu = median(vals.slice(0, n));
  for (let iter = 0; iter < 12; iter++) {
    let num = 0;
    let den = 0;
    for (let i = 0; i < n; i++) {
      const r = Math.abs(vals[i] - mu);
      const psi = r <= delta || r < 1e-9 ? 1 : delta / r;
      const w = Math.max(weights[i] ?? 1, 1e-4) * psi;
      num += w * vals[i];
      den += w;
    }
    if (den <= 1e-12) break;
    const next = num / den;
    if (Math.abs(next - mu) < 1e-6) {
      mu = next;
      break;
    }
    mu = next;
  }
  return mu;
}

export function empiricalCrps(members: number[], y: number): number {
  if (!members.length) return 0;
  if (wasmReady) return wasm_empirical_crps(new Float64Array(members), y);
  const m = members.length;
  const term1 = members.reduce((acc, x) => acc + Math.abs(x - y), 0) / m;
  if (m === 1) return term1;
  let pair = 0;
  for (let i = 0; i < m; i++) {
    for (let j = 0; j < m; j++) {
      pair += Math.abs(members[i] - members[j]);
    }
  }
  return Math.max(0, term1 - pair / (2 * m * m));
}

export function wetBulbC(tempC: number, rhPct: number): number {
  if (wasmReady) return wasm_wet_bulb_c(tempC, rhPct);
  const rh = Math.max(1, Math.min(100, rhPct));
  const tw =
    tempC * Math.atan(0.151977 * Math.sqrt(rh + 8.313659)) +
    Math.atan(tempC + rh) -
    Math.atan(rh - 1.676331) +
    0.00391838 * Math.pow(rh, 1.5) * Math.atan(0.023101 * rh) -
    4.686035;
  return Math.min(tw, tempC);
}

export function wbgtC(tempC: number, rhPct: number, windMs: number, uvIndex: number): number {
  if (wasmReady) return wasm_wbgt_c(tempC, rhPct, windMs, uvIndex);
  const tw = wetBulbC(tempC, rhPct);
  const tg = tempC + (Math.max(0, Math.min(12, uvIndex)) * 0.75) / (1 + 0.15 * Math.max(0, windMs));
  return Math.max(-50, Math.min(55, 0.7 * tw + 0.2 * tg + 0.1 * tempC));
}

export function dewPointC(tempC: number, rhPct: number): number {
  if (wasmReady) return wasm_dew_point_c(tempC, rhPct);
  const rh = Math.max(1, Math.min(100, rhPct));
  const g = Math.log(rh / 100) + (17.625 * tempC) / (243.04 + tempC);
  return Math.min(tempC, (243.04 * g) / (17.625 - g));
}

export function feelsLikeC(tempC: number, rhPct: number, windMs: number): number {
  if (wasmReady) return wasm_feels_like_c(tempC, rhPct, windMs);
  const rh = Math.max(0, Math.min(100, rhPct));
  const vKmh = Math.max(0, windMs) * 3.6;
  if (tempC <= 10 && vKmh > 4.8) {
    const vp = Math.pow(vKmh, 0.16);
    return 13.12 + 0.6215 * tempC - 11.37 * vp + 0.3965 * tempC * vp;
  }
  const eHpa = (rh / 100) * 6.105 * Math.exp((17.27 * tempC) / (237.7 + tempC));
  return tempC + 0.33 * eHpa - 0.7 * Math.max(0, windMs) - 4.0;
}

export function leadTimeWeightFactor(providerId: string, leadHours: number): number {
  if (wasmReady) return wasm_lead_time_factor(providerId, leadHours);
  if (leadHours <= 24) {
    if (providerId === 'open_meteo_hrrr' || providerId === 'open_meteo_arome') return 1.18;
    if (providerId === 'open_meteo_ukmo') return 1.12;
    if (providerId === 'open_meteo_icon') return 1.08;
    if (providerId === 'open_meteo_ecmwf' || providerId === 'met_norway') return 1.06;
    if (providerId === 'open_meteo_aifs') return 0.98;
    return 1.0;
  }
  const t = Math.max(0, Math.min(1, (leadHours - 24) / 96));
  switch (providerId) {
    case 'open_meteo_aifs':
      return 0.98 + 0.34 * t;
    case 'open_meteo_ecmwf':
      return 1.06 + 0.06 * t;
    case 'open_meteo_hrrr':
    case 'open_meteo_arome':
      return 1.18 - 0.38 * t;
    case 'open_meteo_ukmo':
      return 1.12 - 0.16 * t;
    case 'open_meteo_icon':
      return 1.08 - 0.24 * t;
    case 'open_meteo_gfs':
      return 1.0 - 0.12 * t;
    case 'open_meteo_jma':
    case 'open_meteo_gem':
      return 1.0 - 0.2 * t;
    default:
      return 1.0;
  }
}

export function nowcastNudgeDelta(
  obsTempC: number,
  fusedT0C: number,
  obsAgeMin: number,
  stationDistKm: number,
  stationElevM: number | null,
  cityElevM: number,
  leadHours: number,
  tauHours = 3.5
): number {
  if (wasmReady) {
    return wasm_nowcast_nudge_delta(
      obsTempC,
      fusedT0C,
      obsAgeMin,
      stationDistKm,
      stationElevM ?? Number.NaN,
      cityElevM,
      leadHours,
      tauHours
    );
  }
  if (
    !Number.isFinite(obsTempC) ||
    !Number.isFinite(fusedT0C) ||
    !Number.isFinite(obsAgeMin) ||
    !Number.isFinite(stationDistKm) ||
    !Number.isFinite(cityElevM) ||
    !Number.isFinite(leadHours) ||
    !Number.isFinite(tauHours) ||
    tauHours <= 0 ||
    stationDistKm > 45 ||
    obsAgeMin < -15 ||
    obsAgeMin > 95 ||
    leadHours < 0 ||
    leadHours >= 8
  ) {
    return 0;
  }
  let obsAdj = obsTempC;
  if (stationElevM !== null && Number.isFinite(stationElevM)) {
    const dm = cityElevM - stationElevM;
    if (Math.abs(dm) > 100 && Math.abs(dm) < 4000) {
      obsAdj = obsTempC - 0.0065 * dm;
    }
  }
  const rawDelta = Math.max(-6, Math.min(6, obsAdj - fusedT0C));
  const distConf = Math.max(0.15, Math.min(1, 1 - Math.max(0, stationDistKm) / 50));
  const ageConf = Math.max(0.25, Math.min(1, 1 - Math.max(0, obsAgeMin) / 110));
  const conf = Math.max(0.15, Math.min(0.92, distConf * ageConf));
  const taper = Math.max(0, Math.min(1, (8 - leadHours) / 2));
  return rawDelta * conf * Math.exp(-leadHours / tauHours) * taper;
}

export function cqrInterval(
  center: number,
  rawP10: number,
  rawP90: number,
  conformalScale = 1.0,
  cqrPadC = 0.0
): [number, number] {
  if (wasmReady) {
    return [
      wasm_cqr_interval_p10(center, rawP10, rawP90, conformalScale, cqrPadC),
      wasm_cqr_interval_p90(center, rawP10, rawP90, conformalScale, cqrPadC),
    ];
  }
  const s = Math.max(0.75, Math.min(2.5, conformalScale));
  const p = Math.max(0, cqrPadC);
  return [
    center - (Math.max(center - rawP10, 0.25) * s + p),
    center + (Math.max(rawP90 - center, 0.25) * s + p),
  ];
}

export function isotonicCalibrateProbs(probs: number[], labels: number[]): number[] {
  const n = Math.min(probs.length, labels.length);
  if (n === 0) return [];
  if (wasmReady) {
    return Array.from(wasm_isotonic_calibrate(new Float64Array(probs), new Float64Array(labels)));
  }
  const idx = Array.from({ length: n }, (_, i) => i).sort((a, b) => probs[a] - probs[b]);
  const blocks: [number, number][] = [];
  for (const i of idx) {
    const y = Math.max(0, Math.min(1, labels[i]));
    blocks.push([y, 1]);
    while (blocks.length >= 2) {
      const len = blocks.length;
      const prev = blocks[len - 2];
      const curr = blocks[len - 1];
      if (prev[0] / prev[1] > curr[0] / curr[1]) {
        blocks[len - 2] = [prev[0] + curr[0], prev[1] + curr[1]];
        blocks.pop();
      } else {
        break;
      }
    }
  }
  const out = new Array<number>(n);
  let pos = 0;
  for (const [sumY, cnt] of blocks) {
    const v = Math.max(0, Math.min(1, sumY / cnt));
    for (let k = 0; k < cnt; k++) out[idx[pos++]] = v;
  }
  return out;
}

export function lclCloudBaseM(tempC: number, dewPointVal: number): number {
  if (wasmReady) return wasm_lcl_cloud_base_m(tempC, dewPointVal);
  if (!Number.isFinite(tempC) || !Number.isFinite(dewPointVal)) return 0;
  return Math.round(125 * Math.max(0, tempC - dewPointVal));
}

export function stargazingScore(
  lowCloudPct: number,
  midCloudPct: number,
  highCloudPct: number,
  humidityPct: number,
  windMs: number,
  precipProbPct: number
): number {
  if (wasmReady) {
    return wasm_stargazing_score(
      lowCloudPct,
      midCloudPct,
      highCloudPct,
      humidityPct,
      windMs,
      precipProbPct
    );
  }
  const c =
    0.55 * Math.max(0, Math.min(100, lowCloudPct)) +
    0.3 * Math.max(0, Math.min(100, midCloudPct)) +
    0.15 * Math.max(0, Math.min(100, highCloudPct));
  const rh = Math.min(18, Math.max(0, Math.max(0, Math.min(100, humidityPct)) - 65) * 0.45);
  const w = Math.min(18, Math.max(0, Math.max(0, windMs) - 4) * 2.2);
  const r = Math.min(30, Math.max(0, Math.min(100, precipProbPct)) * 0.35);
  return Math.max(0, Math.min(100, 100 - c * 0.85 - rh - w - r));
}

export function moonIlluminationPct(unixTs: number): number {
  if (wasmReady) return wasm_moon_illumination_pct(unixTs);
  const synodic = 29.53058867;
  const ref = 947182440;
  const days = (unixTs - ref) / 86400;
  const phase = (((days % synodic) + synodic) % synodic) / synodic;
  return Math.max(0, Math.min(100, (1 - Math.cos(2 * Math.PI * phase)) * 50));
}

export function auroraVisibilityPct(latDeg: number, kpIndex: number): [number, number] {
  if (wasmReady) {
    const out = wasm_aurora_visibility_pct(latDeg, kpIndex);
    return [out[0] ?? 0, out[1] ?? 66.5];
  }
  const kp = Number.isFinite(kpIndex) ? Math.max(0, Math.min(9, kpIndex)) : 0;
  const minLat = Math.max(42, Math.min(67, 66.5 - 2.3 * kp));
  const delta = Math.abs(latDeg) - minLat;
  const raw = 100 / (1 + Math.exp(-0.45 * (delta + 1.5)));
  const scale = kp < 1 ? Math.max(0.15, kp) : 1;
  const prob = Math.max(0, Math.min(99, raw * scale));
  return [Math.round(prob * 10) / 10, Math.round(minLat * 10) / 10];
}

export function minutely15PeakMmH(precipMm: number[]): number {
  if (!precipMm.length) return 0;
  if (wasmReady) return wasm_minutely15_peak_mm_h(new Float64Array(precipMm));
  return Math.max(0, ...precipMm.filter((v) => Number.isFinite(v) && v >= 0)) * 4;
}

export function satMixingRatioGKg(tempC: number, pressureHpa: number): number {
  if (wasmReady) return wasm_sat_mixing_ratio_g_kg(tempC, pressureHpa);
  if (!Number.isFinite(tempC) || !Number.isFinite(pressureHpa) || pressureHpa <= 50) return 0;
  const es = 6.112 * Math.exp((17.67 * tempC) / (tempC + 243.5));
  return Math.max(0, Math.min(120, (621.97 * es) / Math.max(1, pressureHpa - es)));
}

export function moistAdiabatDtDlnp(tempC: number, pressureHpa: number): number {
  if (wasmReady) return wasm_moist_adiabat_dt_dlnp(tempC, pressureHpa);
  const tk = Math.max(150, tempC + 273.15);
  const p = Math.max(50, Math.min(1100, pressureHpa));
  const rd = 287.05;
  const rv = 461.5;
  const cp = 1004.0;
  const lv = 2.501e6;
  const ws = Math.max(0, satMixingRatioGKg(tempC, p) / 1000);
  const num = (rd * tk / cp) * (1 + (lv * ws) / (rd * tk));
  const den = 1 + (lv * lv * ws) / (cp * rv * tk * tk);
  return Math.max(15, Math.min(90, num / den));
}

export function rhFromTempDewpoint(tempC: number, dewPointVal: number): number {
  if (wasmReady) return wasm_rh_from_temp_dewpoint(tempC, dewPointVal);
  if (!Number.isFinite(tempC) || !Number.isFinite(dewPointVal)) return 50;
  const td = Math.min(tempC, dewPointVal);
  const rh = 100 * Math.exp((17.625 * td) / (243.04 + td) - (17.625 * tempC) / (243.04 + tempC));
  return Math.max(5, Math.min(100, rh));
}

export interface MultiVarNowcastDeltas {
  rawTempDeltaC: number;
  appliedTempDeltaC: number;
  confidence: number;
  appliedTdDeltaC: number | null;
  appliedWindDeltaMs: number | null;
  appliedPressureDeltaHpa: number | null;
}

export function multiVarNowcastDeltas(
  obsTempC: number,
  predTempC: number,
  obsTdC: number | null,
  predTdC: number,
  obsWindMs: number | null,
  predWindMs: number,
  obsPressHpa: number | null,
  predPressHpa: number,
  obsAgeMin: number,
  distKm: number,
  stationElevM: number | null,
  cityElevM: number
): MultiVarNowcastDeltas | null {
  if (wasmReady) {
    const out = wasm_multi_var_nowcast_deltas(
      obsTempC,
      predTempC,
      obsTdC ?? Number.NaN,
      predTdC,
      obsWindMs ?? Number.NaN,
      predWindMs,
      obsPressHpa ?? Number.NaN,
      predPressHpa,
      obsAgeMin,
      distKm,
      stationElevM ?? Number.NaN,
      cityElevM
    );
    if (out.length < 6) return null;
    return {
      rawTempDeltaC: out[0],
      appliedTempDeltaC: out[1],
      confidence: out[2],
      appliedTdDeltaC: Number.isFinite(out[3]) ? out[3] : null,
      appliedWindDeltaMs: Number.isFinite(out[4]) ? out[4] : null,
      appliedPressureDeltaHpa: Number.isFinite(out[5]) ? out[5] : null,
    };
  }
  if (
    !Number.isFinite(obsTempC) ||
    !Number.isFinite(predTempC) ||
    distKm > 45 ||
    obsAgeMin < -15 ||
    obsAgeMin > 95
  ) {
    return null;
  }
  const elevDiff = stationElevM !== null && Number.isFinite(stationElevM) ? cityElevM - stationElevM : 0;
  const adjT = Math.abs(elevDiff) > 100 && Math.abs(elevDiff) < 4000 ? obsTempC - 0.0065 * elevDiff : obsTempC;
  const rawT = adjT - predTempC;
  const distConf = Math.max(0.15, Math.min(1, 1 - Math.max(0, distKm) / 50));
  const ageConf = Math.max(0.25, Math.min(1, 1 - Math.max(0, obsAgeMin) / 110));
  const conf = Math.max(0.15, Math.min(0.92, distConf * ageConf));
  const appliedT = Math.max(-6, Math.min(6, rawT)) * conf;
  const appliedTd =
    obsTdC !== null && Number.isFinite(obsTdC)
      ? Math.max(-6, Math.min(6, obsTdC - 0.002 * elevDiff - predTdC)) * conf
      : null;
  const appliedW =
    obsWindMs !== null && Number.isFinite(obsWindMs) && obsWindMs >= 0 && obsWindMs <= 120
      ? Math.max(-8, Math.min(8, obsWindMs - predWindMs)) * conf * 0.75
      : null;
  const appliedP =
    obsPressHpa !== null && Number.isFinite(obsPressHpa) && obsPressHpa >= 870 && obsPressHpa <= 1085
      ? Math.max(-12, Math.min(12, obsPressHpa - predPressHpa)) * conf * 0.85
      : null;
  return {
    rawTempDeltaC: rawT,
    appliedTempDeltaC: appliedT,
    confidence: conf,
    appliedTdDeltaC: appliedTd,
    appliedWindDeltaMs: appliedW,
    appliedPressureDeltaHpa: appliedP,
  };
}

export interface SoundingIndicesJS {
  cape_j_kg: number;
  cin_j_kg: number;
  lfc_hpa: number | null;
  el_hpa: number | null;
  lifted_index: number;
  k_index: number;
  shear_0_1km_ms: number;
  shear_0_6km_ms: number;
  srh_0_3km_m2s2: number;
}

export function computeSoundingIndices(
  pHpa: number[],
  tC: number[],
  tdC: number[],
  heightM: number[],
  windMs: number[],
  windDirDeg: number[]
): SoundingIndicesJS {
  if (wasmReady && pHpa.length >= 2) {
    const out = wasm_compute_sounding_indices(
      new Float64Array(pHpa),
      new Float64Array(tC),
      new Float64Array(tdC),
      new Float64Array(heightM),
      new Float64Array(windMs),
      new Float64Array(windDirDeg)
    );
    if (out.length >= 9) {
      return {
        cape_j_kg: out[0],
        cin_j_kg: out[1],
        lfc_hpa: Number.isFinite(out[2]) ? out[2] : null,
        el_hpa: Number.isFinite(out[3]) ? out[3] : null,
        lifted_index: out[4],
        k_index: out[5],
        shear_0_1km_ms: out[6],
        shear_0_6km_ms: out[7],
        srh_0_3km_m2s2: out[8],
      };
    }
  }
  const n = Math.min(pHpa.length, tC.length, tdC.length, heightM.length, windMs.length, windDirDeg.length);
  if (n < 2) {
    return {
      cape_j_kg: 0,
      cin_j_kg: 0,
      lfc_hpa: null,
      el_hpa: null,
      lifted_index: 0,
      k_index: 0,
      shear_0_1km_ms: 0,
      shear_0_6km_ms: 0,
      srh_0_3km_m2s2: 0,
    };
  }
  const order = Array.from({ length: n }, (_, i) => i).sort((a, b) => pHpa[b] - pHpa[a]);
  const ps = order.map((i) => pHpa[i]);
  const ts = order.map((i) => tC[i]);
  const tds = order.map((i) => Math.min(tdC[i], tC[i]));
  const hs = order.map((i) => heightM[i]);
  const us = order.map((i) => -windMs[i] * Math.sin((windDirDeg[i] * Math.PI) / 180));
  const vs = order.map((i) => -windMs[i] * Math.cos((windDirDeg[i] * Math.PI) / 180));
  const interpP = (ys: number[], tp: number) => {
    for (let i = 0; i < ps.length - 1; i++) {
      if ((ps[i] >= tp && tp >= ps[i + 1]) || (ps[i + 1] >= tp && tp >= ps[i])) {
        const d = ps[i + 1] - ps[i];
        return Math.abs(d) < 1e-9 ? ys[i] : ys[i] + ((tp - ps[i]) / d) * (ys[i + 1] - ys[i]);
      }
    }
    return null;
  };
  const pSfc = ps[0];
  const tSfc = ts[0];
  const tdSfc = tds[0];
  const pTop = Math.max(150, ps[n - 1]);
  const lclH = lclCloudBaseM(tSfc, tdSfc);
  const pLcl = pSfc * Math.pow(Math.max(0.2, (tSfc - 0.0098 * lclH + 273.15) / (tSfc + 273.15)), 3.496);
  let pCur = pSfc;
  let tPar = tSfc;
  let cape = 0;
  let cin = 0;
  let lfc: number | null = null;
  let el: number | null = null;
  let prevB = 0;
  let tPar500 = tSfc;
  while (pCur - 10 >= pTop) {
    const pNext = pCur - 10;
    const pMid = 0.5 * (pCur + pNext);
    const dlnp = Math.log(pNext / pCur);
    const tNext =
      pMid > pLcl
        ? (tPar + 273.15) * Math.pow(pNext / pCur, 0.2857) - 273.15
        : tPar + dlnp * moistAdiabatDtDlnp(tPar + 0.5 * dlnp * moistAdiabatDtDlnp(tPar, pCur), pMid);
    if (pCur >= 500 && pNext <= 500) {
      tPar500 = tPar + ((500 - pCur) / (pNext - pCur)) * (tNext - tPar);
    }
    const tEnv = interpP(ts, pMid);
    if (tEnv !== null) {
      const diff = 0.5 * (tPar + tNext) - tEnv;
      const e = 287.05 * diff * Math.log(pCur / pNext);
      if (diff > 0) {
        cape += e;
        if (lfc === null && pMid <= pLcl + 40) lfc = Math.round(pMid);
      } else if (pMid > 400 && lfc === null) {
        cin += e;
      }
      if (prevB > 0 && diff <= 0 && lfc !== null) el = Math.round(pMid);
      prevB = diff;
    }
    pCur = pNext;
    tPar = tNext;
  }
  const t500 = interpP(ts, 500) ?? ts[n - 1];
  const t850 = interpP(ts, 850) ?? tSfc;
  const td850 = interpP(tds, 850) ?? tdSfc;
  const t700 = interpP(ts, 700) ?? t850 - 8;
  const td700 = interpP(tds, 700) ?? td850 - 10;
  const hSfc = hs[0];
  const hAgl = hs.map((h) => Math.max(0, h - hSfc));
  const uvAt = (th: number): [number, number] => {
    if (th <= hAgl[0]) return [us[0], vs[0]];
    if (th >= hAgl[n - 1]) return [us[n - 1], vs[n - 1]];
    for (let i = 0; i < n - 1; i++) {
      if (hAgl[i] <= th && th <= hAgl[i + 1]) {
        const f = (th - hAgl[i]) / Math.max(1e-6, hAgl[i + 1] - hAgl[i]);
        return [us[i] + f * (us[i + 1] - us[i]), vs[i] + f * (vs[i + 1] - vs[i])];
      }
    }
    return [us[0], vs[0]];
  };
  const [u0, v0] = uvAt(0);
  const [u1, v1] = uvAt(1000);
  const [u6, v6] = uvAt(6000);
  return {
    cape_j_kg: Math.round(Math.max(0, cape)),
    cin_j_kg: Math.round(Math.min(0, cin)),
    lfc_hpa: lfc,
    el_hpa: el,
    lifted_index: Math.round((t500 - tPar500) * 10) / 10,
    k_index: Math.round((t850 - t500 + td850 - (t700 - td700)) * 10) / 10,
    shear_0_1km_ms: Math.round(Math.hypot(u1 - u0, v1 - v0) * 10) / 10,
    shear_0_6km_ms: Math.round(Math.hypot(u6 - u0, v6 - v0) * 10) / 10,
    srh_0_3km_m2s2: 0,
  };
}
