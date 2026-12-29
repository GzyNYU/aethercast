import type {
  BacktestReport,
  CanonicalCondition,
  City,
  EnsembleSnapshot,
  FusedDailySummary,
  FusedHourlyPoint,
  FusedWeatherReport,
  LeadTimeModelCurve,
  MarineSnapshot,
  PrecipNowcastSummary,
  ProAtmosphereReport,
  RadarFrames,
  RouteWaypointWeather,
  RouteWeatherReport,
  RouteWeatherRequest,
  SoundingLevel,
  SpaceWeatherSnapshot,
  SpatialGridPoint,
  SpatialWeatherGrid,
  WeatherAlert,
  WeatherCategory,
} from './types';

const OM_MODELS = [
  { id: 'open_meteo_ecmwf', name: 'ECMWF IFS', param: 'ecmwf_ifs025', w: 1.35, tier: 'free_nwp' },
  { id: 'open_meteo_aifs', name: 'ECMWF AIFS (AI)', param: 'ecmwf_aifs025_single', w: 1.3, tier: 'free_ai' },
  { id: 'open_meteo_gfs', name: 'NOAA GFS', param: 'gfs_seamless', w: 1.1, tier: 'free_nwp' },
  { id: 'open_meteo_icon', name: 'DWD ICON', param: 'icon_seamless', w: 1.15, tier: 'free_nwp' },
  { id: 'open_meteo_jma', name: 'JMA GSM/MSM', param: 'jma_seamless', w: 1.05, tier: 'free_nwp' },
  { id: 'open_meteo_gem', name: 'CMC GEM', param: 'gem_seamless', w: 1.0, tier: 'free_nwp' },
  { id: 'open_meteo_hrrr', name: 'NOAA HRRR (3km)', param: 'gfs_hrrr', w: 1.25, tier: 'free_regional' },
  { id: 'open_meteo_arome', name: 'Météo-France AROME (2km)', param: 'meteofrance_arome_france_hd', w: 1.22, tier: 'free_regional' },
  { id: 'open_meteo_ukmo', name: 'UK Met Office', param: 'ukmo_seamless', w: 1.15, tier: 'free_regional' },
] as const;

function regionalModelApplies(id: string, lat: number, lon: number): boolean {
  if (id === 'open_meteo_hrrr') return lat >= 22 && lat <= 52.5 && lon >= -126 && lon <= -66;
  if (id === 'open_meteo_arome') return lat >= 38 && lat <= 55 && lon >= -8.5 && lon <= 15.5;
  if (id === 'open_meteo_ukmo') return lat >= 47 && lat <= 61 && lon >= -11 && lon <= 10;
  return true;
}

import {
  auroraVisibilityPct,
  computeSoundingIndices,
  cqrInterval,
  dewPointC,
  feelsLikeC,
  lclCloudBaseM,
  leadTimeWeightFactor,
  madZScores,
  median,
  minutely15PeakMmH,
  moonIlluminationPct,
  quantile,
  stargazingScore,
  wbgtC,
  weightedHuber,
  wetBulbC,
} from './wasmMath';

export { dewPointC, madZScores, median, quantile, wbgtC, weightedHuber, wetBulbC };

function wmoCondition(code: number, isDay = true): CanonicalCondition {
  let category: WeatherCategory = 'clear';
  let intensity = 1;
  let en = 'Clear';
  let zh = '晴朗';
  if (code === 2) {
    category = 'partly_cloudy';
    en = 'Partly Cloudy';
    zh = '多云';
  } else if (code === 3) {
    category = 'cloudy';
    intensity = 2;
    en = 'Overcast';
    zh = '阴天';
  } else if (code === 45 || code === 48) {
    category = 'fog';
    intensity = 2;
    en = 'Fog';
    zh = '雾/霾';
  } else if (code >= 51 && code <= 55) {
    category = 'drizzle';
    intensity = code === 55 ? 3 : code === 53 ? 2 : 1;
    en = 'Drizzle';
    zh = '毛毛雨';
  } else if (code === 56 || code === 57 || code === 66 || code === 67) {
    category = 'freezing_rain';
    intensity = 3;
    en = 'Freezing Rain';
    zh = '冻雨';
  } else if ((code >= 61 && code <= 65) || (code >= 80 && code <= 82)) {
    category = 'rain';
    intensity = code === 65 || code === 82 ? 3 : code === 63 || code === 81 ? 2 : 1;
    en = intensity === 3 ? 'Heavy Rain' : intensity === 2 ? 'Moderate Rain' : 'Light Rain';
    zh = intensity === 3 ? '大雨' : intensity === 2 ? '中雨' : '小雨';
  } else if ((code >= 71 && code <= 77) || code === 85 || code === 86) {
    category = 'snow';
    intensity = code === 75 || code === 86 ? 3 : code === 73 ? 2 : 1;
    en = intensity === 3 ? 'Heavy Snow' : intensity === 2 ? 'Moderate Snow' : 'Light Snow';
    zh = intensity === 3 ? '大雪' : intensity === 2 ? '中雪' : '小雪';
  } else if (code >= 95) {
    category = 'thunderstorm';
    intensity = code >= 96 ? 3 : 2;
    en = 'Thunderstorm';
    zh = '雷暴';
  }
  return { category, intensity, is_day: isDay, label_en: en, label_zh: zh };
}

function haversineKm(lat1: number, lon1: number, lat2: number, lon2: number): number {
  const r = 6371;
  const dLat = ((lat2 - lat1) * Math.PI) / 180;
  const dLon = ((lon2 - lon1) * Math.PI) / 180;
  const a =
    Math.sin(dLat / 2) ** 2 +
    Math.cos((lat1 * Math.PI) / 180) *
      Math.cos((lat2 * Math.PI) / 180) *
      Math.sin(dLon / 2) ** 2;
  return 2 * r * Math.atan2(Math.sqrt(a), Math.sqrt(Math.max(0, 1 - a)));
}

function round(v: number, d = 2): number {
  const f = 10 ** d;
  return Math.round(v * f) / f;
}

export const liveWebEngine = {
  async searchCities(query: string, lang = 'en'): Promise<City[]> {
    const q = query.trim();
    if (!q) return [];
    const url = `https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(q)}&count=8&language=${lang === 'zh' ? 'zh' : 'en'}&format=json`;
    const res = await fetch(url);
    if (!res.ok) throw new Error(`Geocoding HTTP ${res.status}`);
    const data = await res.json();
    const list: Record<string, unknown>[] = Array.isArray(data.results) ? data.results : [];
    return list.map((r, i) => ({
      id: `city-${String(r.id ?? i)}`,
      name: String(r.name ?? q),
      local_name: null,
      country: String(r.country ?? ''),
      country_code: String(r.country_code ?? ''),
      admin1: r.admin1 ? String(r.admin1) : null,
      lat: Number(r.latitude ?? 0),
      lon: Number(r.longitude ?? 0),
      elevation_m: Number(r.elevation ?? 0),
      timezone: String(r.timezone ?? 'UTC'),
      group_tag: 'Search',
      sort_order: i,
    }));
  },

  async fetchFusedWeather(city: City, days = 7): Promise<FusedWeatherReport> {
    const d = Math.max(1, Math.min(7, days));
    const activeModels = OM_MODELS.filter((m) => regionalModelApplies(m.id, city.lat, city.lon));
    const modelsCsv = activeModels.map((m) => m.param).join(',');
    const fcUrl = `https://api.open-meteo.com/v1/forecast?latitude=${city.lat.toFixed(4)}&longitude=${city.lon.toFixed(4)}&hourly=temperature_2m,relative_humidity_2m,precipitation,precipitation_probability,weather_code,surface_pressure,wind_speed_10m,wind_direction_10m,uv_index,cloud_cover&models=${modelsCsv}&wind_speed_unit=ms&precipitation_unit=mm&temperature_unit=celsius&timezone=auto&forecast_days=${d}&timeformat=unixtime`;
    const ensUrl = `https://ensemble-api.open-meteo.com/v1/ensemble?latitude=${city.lat.toFixed(4)}&longitude=${city.lon.toFixed(4)}&hourly=temperature_2m&models=ecmwf_ifs025&forecast_days=${d}&timeformat=unixtime`;
    const m15Url = `https://api.open-meteo.com/v1/forecast?latitude=${city.lat.toFixed(4)}&longitude=${city.lon.toFixed(4)}&minutely_15=precipitation,snowfall,weather_code&forecast_minutely_15=16&timeformat=unixtime`;
    const isUs = city.lat >= 18 && city.lat <= 72 && city.lon >= -170 && city.lon <= -65;
    const nwsUrl = isUs
      ? `https://api.weather.gov/alerts/active?point=${city.lat.toFixed(4)},${city.lon.toFixed(4)}`
      : null;

    const [fcRes, ensRes, m15Res, nwsRes] = await Promise.all([
      fetch(fcUrl),
      fetch(ensUrl).catch(() => null),
      fetch(m15Url).catch(() => null),
      nwsUrl ? fetch(nwsUrl, { headers: { Accept: 'application/geo+json' } }).catch(() => null) : Promise.resolve(null),
    ]);
    if (!fcRes.ok) throw new Error(`Open-Meteo HTTP ${fcRes.status}`);
    const fcJson = await fcRes.json();
    const h: Record<string, (number | null)[]> = fcJson.hourly ?? {};
    const times = (h.time ?? []).map((t) => Number(t));

    let precipNowcast: PrecipNowcastSummary | null = null;
    if (m15Res && m15Res.ok) {
      try {
        const mj = await m15Res.json();
        const mb = mj.minutely_15 ?? {};
        const mt: number[] = (mb.time ?? []).map(Number);
        const mp: number[] = mb.precipitation ?? [];
        const ms: number[] = mb.snowfall ?? [];
        const mc: number[] = mb.weather_code ?? [];
        const nowEpoch = Math.floor(Date.now() / 1000);
        const pts = mt
          .map((ts, idx) => ({
            timestamp: ts,
            precip_mm: round(Math.max(0, Number(mp[idx] ?? 0)), 2),
            snowfall_cm: round(Math.max(0, Number(ms[idx] ?? 0)), 2),
            weather_code: Number(mc[idx] ?? 0),
          }))
          .filter((p) => p.timestamp >= nowEpoch - 900)
          .slice(0, 16);
        if (pts.length) {
          const isWet = (p: (typeof pts)[number]) => p.precip_mm >= 0.05 || p.snowfall_cm >= 0.02;
          const anyWet = pts.some(isWet);
          const isSnow = pts.some((p) => p.snowfall_cm >= 0.02);
          const peakMmH = round(Math.max(minutely15PeakMmH(pts.map((p) => p.precip_mm)), Math.max(...pts.map((p) => p.snowfall_cm * 10 * 4))), 1);
          let status = 'dry';
          let startsIn: number | null = null;
          let endsIn: number | null = null;
          let headlineEn = 'Dry for the next 4 hours';
          let headlineZh = '未来 4 小时无明显降水';
          const kindEn = isSnow ? 'Snow' : 'Rain';
          const kindZh = isSnow ? '降雪' : '降雨';
          if (anyWet) {
            if (isWet(pts[0])) {
              const endPt = pts.slice(1).find((p) => !isWet(p));
              if (endPt) {
                status = 'ending';
                endsIn = Math.max(15, Math.round((endPt.timestamp - nowEpoch) / 60));
                headlineEn = `${kindEn} ongoing, easing in ~${endsIn} min (peak ${peakMmH.toFixed(1)} mm/h)`;
                headlineZh = `正在${kindZh}，约 ${endsIn} 分钟后转停（峰值 ${peakMmH.toFixed(1)} mm/h）`;
              } else {
                status = 'ongoing';
                headlineEn = `${kindEn} expected through the next 4 hours (peak ${peakMmH.toFixed(1)} mm/h)`;
                headlineZh = `未来 4 小时持续${kindZh}（峰值 ${peakMmH.toFixed(1)} mm/h）`;
              }
            } else {
              const sIdx = pts.findIndex(isWet);
              startsIn = Math.max(1, Math.round((pts[sIdx].timestamp - nowEpoch) / 60));
              const endPt = pts.slice(sIdx + 1).find((p) => !isWet(p));
              if (endPt) endsIn = Math.max(startsIn + 15, Math.round((endPt.timestamp - nowEpoch) / 60));
              status = 'starting';
              headlineEn = endsIn
                ? `${kindEn} starting in ~${startsIn} min, easing in ~${endsIn} min (peak ${peakMmH.toFixed(1)} mm/h)`
                : `${kindEn} starting in ~${startsIn} min (peak ${peakMmH.toFixed(1)} mm/h)`;
              headlineZh = endsIn
                ? `约 ${startsIn} 分钟后开始${kindZh}，约 ${endsIn} 分钟后转停（峰值 ${peakMmH.toFixed(1)} mm/h）`
                : `约 ${startsIn} 分钟后开始${kindZh}（峰值 ${peakMmH.toFixed(1)} mm/h）`;
            }
          }
          precipNowcast = { points: pts, status, starts_in_min: startsIn, ends_in_min: endsIn, peak_mm_h: peakMmH, is_snow: isSnow, headline_en: headlineEn, headline_zh: headlineZh };
        }
      } catch {
        precipNowcast = null;
      }
    }

    let alerts: WeatherAlert[] = [];
    if (nwsRes && nwsRes.ok) {
      try {
        const nj = await nwsRes.json();
        const feats: any[] = Array.isArray(nj.features) ? nj.features : [];
        alerts = feats.map((f) => ({
          source: 'NOAA / NWS',
          event: f.properties?.event ?? 'Weather Alert',
          severity: f.properties?.severity ?? 'Moderate',
          headline: f.properties?.headline ?? '',
          description: f.properties?.description ?? '',
          effective_utc: f.properties?.effective ? Math.floor(Date.parse(f.properties.effective) / 1000) : null,
          expires_utc: f.properties?.expires ? Math.floor(Date.parse(f.properties.expires) / 1000) : null,
          geometry_geojson: f.geometry ?? null,
        }));
      } catch {
        alerts = [];
      }
    }

    let ensemble: EnsembleSnapshot | null = null;
    if (ensRes && ensRes.ok) {
      try {
        const ej = await ensRes.json();
        const eh: Record<string, (number | null)[]> = ej.hourly ?? {};
        const etimes = (eh.time ?? []).map((t) => Number(t));
        const memberKeys = Object.keys(eh).filter((k) => k.startsWith('temperature_2m'));
        const eHourly = etimes
          .map((ts, idx) => {
            const vals = memberKeys
              .map((k) => eh[k]?.[idx])
              .filter((v): v is number => typeof v === 'number' && Number.isFinite(v));
            if (vals.length < 3) return null;
            const mean = vals.reduce((a, b) => a + b, 0) / vals.length;
            const std = Math.sqrt(vals.reduce((a, v) => a + (v - mean) ** 2, 0) / vals.length);
            return {
              timestamp: ts,
              member_count: vals.length,
              p10_c: round(quantile(vals, 0.1)),
              p50_c: round(quantile(vals, 0.5)),
              p90_c: round(quantile(vals, 0.9)),
              std_c: round(std),
            };
          })
          .filter((x): x is NonNullable<typeof x> => x !== null);
        if (eHourly.length) {
          ensemble = {
            model: 'ECMWF IFS ENS',
            member_count: eHourly[0].member_count,
            hourly: eHourly,
          };
        }
      } catch {
        ensemble = null;
      }
    }

    const nowSec = Math.floor(Date.now() / 3600000) * 3600;
    const startIdx = Math.max(0, times.findIndex((t) => t >= nowSec));
    const hourly: FusedHourlyPoint[] = [];

    for (let i = startIdx; i < times.length; i++) {
      const ts = times[i];
      const leadHours = Math.max(0, (ts - nowSec) / 3600);
      const temps: number[] = [];
      const ws: number[] = [];
      const contribs = activeModels.map((m) => {
        const t = h[`temperature_2m_${m.param}`]?.[i] ?? null;
        const rh = h[`relative_humidity_2m_${m.param}`]?.[i] ?? null;
        const p = h[`precipitation_${m.param}`]?.[i] ?? null;
        const pop = h[`precipitation_probability_${m.param}`]?.[i] ?? null;
        const w = h[`wind_speed_10m_${m.param}`]?.[i] ?? null;
        const wd = h[`wind_direction_10m_${m.param}`]?.[i] ?? null;
        const pr = h[`surface_pressure_${m.param}`]?.[i] ?? null;
        const wc = h[`weather_code_${m.param}`]?.[i] ?? null;
        const ltFactor = leadTimeWeightFactor(m.id, leadHours);
        if (typeof t === 'number' && Number.isFinite(t)) {
          temps.push(t);
          ws.push(m.w * ltFactor);
        }
        return {
          provider_id: m.id,
          provider_name: m.name,
          raw_temp_c: typeof t === 'number' ? round(t) : null,
          elevation_adjusted_temp_c: typeof t === 'number' ? round(t) : null,
          bias_adjusted_temp_c: typeof t === 'number' ? round(t) : null,
          diurnal_bias_applied_c: 0,
          collinearity_discount: 1,
          lead_time_factor: round(ltFactor),
          weight: m.w,
          effective_weight: m.w * ltFactor,
          mad_z_score: null as number | null,
          is_outlier: false,
          humidity_pct: typeof rh === 'number' ? rh : null,
          pressure_hpa: typeof pr === 'number' ? pr : null,
          wind_speed_ms: typeof w === 'number' ? w : null,
          wind_dir_deg: typeof wd === 'number' ? wd : null,
          precip_mm: typeof p === 'number' ? p : null,
          precip_prob_pct: typeof pop === 'number' ? pop : null,
          condition: typeof wc === 'number' ? wmoCondition(Math.round(wc)) : null,
          latency_ms: 0,
          from_cache: false,
        };
      });
      if (!temps.length) continue;
      const zs = madZScores(temps);
      const effWs = ws.map((w, idx) => (Math.abs(zs[idx]) > 3.5 ? w * 0.1 : w));
      const fusedT = weightedHuber(temps, effWs, 1.5);
      const medT = median(temps);
      const meanT = temps.reduce((a, b) => a + b, 0) / temps.length;
      const stdT = Math.sqrt(temps.reduce((a, v) => a + (v - meanT) ** 2, 0) / temps.length);
      const rhVals = contribs.map((c) => c.humidity_pct).filter((v): v is number => v !== null);
      const rh = rhVals.length ? median(rhVals) : 60;
      const prVals = contribs.map((c) => c.pressure_hpa).filter((v): v is number => v !== null);
      const pres = prVals.length ? median(prVals) : 1013.2;
      const pVals = contribs.map((c) => c.precip_mm).filter((v): v is number => v !== null);
      const precip = pVals.length ? median(pVals) : 0;
      const popVals = contribs.map((c) => c.precip_prob_pct).filter((v): v is number => v !== null);
      const pop = popVals.length ? median(popVals) : 0;
      const windVals = contribs.map((c) => c.wind_speed_ms).filter((v): v is number => v !== null);
      const wind = windVals.length ? median(windVals) : 2.5;
      const wdVals = contribs.map((c) => c.wind_dir_deg).filter((v): v is number => v !== null);
      const wdir = wdVals.length ? wdVals[0] : 270;
      const cond = contribs.find((c) => c.condition !== null)?.condition ?? wmoCondition(0);
      const consensus = Math.max(15, Math.min(100, 100 - stdT * 11));
      const wSum = effWs.reduce((a, b) => a + b, 0);
      const wSq = effWs.reduce((a, b) => a + b * b, 0);
      const nEff = wSq > 0 ? (wSum * wSum) / wSq : temps.length;

      const [cqrP10, cqrP90] = cqrInterval(
        fusedT,
        quantile(temps, 0.1),
        quantile(temps, 0.9),
        1.05,
        0.1
      );
      hourly.push({
        timestamp: ts,
        temp_c: round(fusedT),
        temp_p10: round(cqrP10),
        temp_p25: round(quantile(temps, 0.25)),
        temp_p75: round(quantile(temps, 0.75)),
        temp_p90: round(cqrP90),
        temp_min: round(Math.min(...temps)),
        temp_max: round(Math.max(...temps)),
        temp_spread_std: round(stdT),
        temp_baseline_median: round(medT),
        temp_simple_mean: round(meanT),
        conformal_scale_applied: 1.05,
        feels_like_c: round(feelsLikeC(fusedT, rh, wind)),
        dew_point_c: round(dewPointC(fusedT, rh)),
        wet_bulb_c: round(wetBulbC(fusedT, rh)),
        wbgt_c: round(wbgtC(fusedT, rh, wind, 2)),
        vpd_kpa: round(Math.max(0, 0.61078 * Math.exp((17.27 * fusedT) / (fusedT + 237.3)) * (1 - rh / 100))),
        humidity_pct: round(rh, 1),
        pressure_hpa: round(pres, 1),
        wind_speed_ms: round(wind),
        wind_p10_ms: round(windVals.length ? Math.min(wind, quantile(windVals, 0.1)) : wind),
        wind_p90_ms: round(windVals.length ? Math.max(wind, quantile(windVals, 0.9)) : wind),
        wind_dir_deg: round(wdir, 1),
        wind_dir_consensus: 0.9,
        precip_mm: round(precip),
        precip_p10: round(quantile(pVals, 0.1)),
        precip_p90: round(quantile(pVals, 0.9)),
        precip_prob_pct: round(pop, 1),
        uv_index: 2,
        cloud_cover_pct: 50,
        condition: cond,
        hazard_preserved: false,
        consensus_score: round(consensus, 1),
        consensus_tier: consensus >= 82 ? 'high' : consensus >= 62 ? 'moderate' : 'divergent',
        outlier_count: zs.filter((z) => Math.abs(z) > 3.5).length,
        active_sources: temps.length,
        effective_independent_sources: round(nEff),
        contributions: contribs,
      });
    }

    const dailyMap = new Map<string, FusedHourlyPoint[]>();
    for (const pt of hourly) {
      const dateKey = new Date(pt.timestamp * 1000).toISOString().slice(0, 10);
      const arr = dailyMap.get(dateKey) ?? [];
      arr.push(pt);
      dailyMap.set(dateKey, arr);
    }
    const daily: FusedDailySummary[] = Array.from(dailyMap.entries()).map(([date, pts]) => ({
      date,
      timestamp_utc: pts[0].timestamp,
      temp_max: round(Math.max(...pts.map((p) => p.temp_c)), 1),
      temp_min: round(Math.min(...pts.map((p) => p.temp_c)), 1),
      temp_spread_max: round(Math.max(...pts.map((p) => p.temp_max - p.temp_min)), 1),
      precip_sum_mm: round(pts.reduce((a, p) => a + p.precip_mm, 0)),
      precip_prob_max: round(Math.max(...pts.map((p) => p.precip_prob_pct)), 0),
      wind_speed_max: round(Math.max(...pts.map((p) => p.wind_speed_ms)), 1),
      wind_dir_deg: pts[0].wind_dir_deg,
      humidity_avg: round(pts.reduce((a, p) => a + p.humidity_pct, 0) / pts.length, 0),
      uv_max: round(Math.max(...pts.map((p) => p.uv_index)), 1),
      consensus_avg: round(pts.reduce((a, p) => a + p.consensus_score, 0) / pts.length, 0),
      condition: pts[Math.floor(pts.length / 2)].condition,
      sunrise_utc: pts[0].timestamp + 7 * 3600,
      sunset_utc: pts[0].timestamp + 17 * 3600,
    }));

    return {
      city,
      fetched_at_utc: Math.floor(Date.now() / 1000),
      is_partial: false,
      active_source_count: OM_MODELS.length,
      total_enabled_sources: OM_MODELS.length,
      used_offline_fallback: false,
      has_learned_priors: false,
      current: hourly[0],
      hourly,
      daily,
      aqi: null,
      alerts,
      custom_alerts: [],
      divergence_alerts: [],
      provider_statuses: activeModels.map((m) => ({
        provider_id: m.id,
        provider_name: m.name,
        tier: m.tier,
        ok: true,
        latency_ms: 0,
        from_cache: false,
        stale: false,
        batched: true,
        points_count: hourly.length,
        grid_elevation_m: fcJson.elevation ?? null,
        weight_used: m.w,
        bias_correction_c: 0,
        has_diurnal_harmonic: false,
        error: null,
      })),
      metar_observation: null,
      nowcast_assimilation: null,
      ensemble,
      precip_nowcast: precipNowcast,
      climate_anomaly: null,
    };
  },

  async getRadarFrames(): Promise<RadarFrames> {
    const res = await fetch('https://api.rainviewer.com/public/weather-maps.json');
    if (!res.ok) throw new Error(`RainViewer HTTP ${res.status}`);
    const j = await res.json();
    const host = String(j.host ?? 'https://tilecache.rainviewer.com');
    const mapFrames = (arr: { time: number; path: string }[] = []) =>
      arr.map((f) => ({
        time: f.time,
        path: f.path,
        tile_url_template: `${host}${f.path}/256/{z}/{x}/{y}/2/1_1.png`,
      }));
    return {
      host,
      generated_utc: Number(j.generated ?? Math.floor(Date.now() / 1000)),
      past: mapFrames(j.radar?.past),
      nowcast: mapFrames(j.radar?.nowcast),
      satellite: (j.satellite?.infrared ?? []).map((it: { time: number; path: string }) => ({
        time: it.time,
        path: it.path,
        tile_url_template: `${host}${it.path}/256/{z}/{x}/{y}/0/0_0.png`,
      })),
    };
  },

  async getSpatialField(
    south: number,
    west: number,
    north: number,
    east: number,
    hourOffset = 0,
    level: 'surface' | '850hpa' | '500hpa' = 'surface'
  ): Promise<SpatialWeatherGrid> {
    const rows = 5;
    const cols = 5;
    const s = Math.max(-80, Math.min(80, south));
    const n = Math.max(s + 0.5, Math.min(85, north));
    const w = Math.max(-180, Math.min(179, west));
    const e = Math.max(w + 0.5, Math.min(180, east));
    const vars =
      level === '850hpa'
        ? 'temperature_850hPa,wind_speed_850hPa,wind_direction_850hPa,geopotential_height_850hPa'
        : level === '500hpa'
        ? 'temperature_500hPa,wind_speed_500hPa,wind_direction_500hPa,geopotential_height_500hPa'
        : 'temperature_2m,wind_speed_10m,wind_direction_10m,surface_pressure,precipitation,cloud_cover';
    const coords: [number, number][] = [];
    for (let r = 0; r < rows; r++) {
      const lat = s + (n - s) * (r / (rows - 1));
      for (let c = 0; c < cols; c++) {
        const lon = w + (e - w) * (c / (cols - 1));
        coords.push([lat, lon]);
      }
    }
    const lats = coords.map(([la]) => la.toFixed(3)).join(',');
    const lons = coords.map(([, lo]) => lo.toFixed(3)).join(',');
    const url = `https://api.open-meteo.com/v1/forecast?latitude=${lats}&longitude=${lons}&hourly=${vars}&wind_speed_unit=ms&forecast_days=3&timeformat=unixtime`;
    const res = await fetch(url);
    if (!res.ok) throw new Error(`Grid HTTP ${res.status}`);
    const val = await res.json();
    const list: { hourly?: Record<string, (number | null)[]> }[] = Array.isArray(val) ? val : [val];
    const idx = Math.min(47, Math.max(0, hourOffset));
    const points: SpatialGridPoint[] = coords.map(([lat, lon], i) => {
      const h = list[i]?.hourly ?? {};
      const pick = (k: string, fb: number) => {
        const v = h[k]?.[idx] ?? h[k]?.[0];
        return typeof v === 'number' && Number.isFinite(v) ? v : fb;
      };
      if (level === '850hpa') {
        return {
          lat: round(lat, 3),
          lon: round(lon, 3),
          temp_c: round(pick('temperature_850hPa', 0), 1),
          wind_speed_ms: round(pick('wind_speed_850hPa', 8), 1),
          wind_dir_deg: (pick('wind_direction_850hPa', 270) + 360) % 360,
          pressure_hpa: 850,
          precip_mm: 0,
          cloud_cover_pct: 0,
          geopotential_height_m: round(pick('geopotential_height_850hPa', 1457), 1),
        };
      }
      if (level === '500hpa') {
        return {
          lat: round(lat, 3),
          lon: round(lon, 3),
          temp_c: round(pick('temperature_500hPa', -22), 1),
          wind_speed_ms: round(pick('wind_speed_500hPa', 20), 1),
          wind_dir_deg: (pick('wind_direction_500hPa', 275) + 360) % 360,
          pressure_hpa: 500,
          precip_mm: 0,
          cloud_cover_pct: 0,
          geopotential_height_m: round(pick('geopotential_height_500hPa', 5560), 1),
        };
      }
      return {
        lat: round(lat, 3),
        lon: round(lon, 3),
        temp_c: round(pick('temperature_2m', 10), 1),
        wind_speed_ms: round(pick('wind_speed_10m', 3), 1),
        wind_dir_deg: (pick('wind_direction_10m', 270) + 360) % 360,
        pressure_hpa: round(pick('surface_pressure', 1013.2), 1),
        precip_mm: round(pick('precipitation', 0), 2),
        cloud_cover_pct: Math.max(0, Math.min(100, pick('cloud_cover', 0))),
      };
    });
    return { rows, cols, south: s, west: w, north: n, east: e, forecast_hour_offset: idx, level, points };
  },

  async planRouteWeather(req: RouteWeatherRequest): Promise<RouteWeatherReport> {
    const [origins, dests] = await Promise.all([
      this.searchCities(req.origin_query, 'en'),
      this.searchCities(req.destination_query, 'en'),
    ]);
    const origin = origins[0];
    const dest = dests[0];
    if (!origin || !dest) throw new Error('Origin or destination not found');
    const mode = req.mode === 'cycling' ? 'cycling' : 'driving';
    let geometry: [number, number][] = [[origin.lon, origin.lat], [dest.lon, dest.lat]];
    let distKm = haversineKm(origin.lat, origin.lon, dest.lat, dest.lon) * 1.2;
    let durMin = (distKm / (mode === 'cycling' ? 18 : 78)) * 60;
    try {
      const r = await fetch(
        `https://router.project-osrm.org/route/v1/${mode}/${origin.lon.toFixed(5)},${origin.lat.toFixed(5)};${dest.lon.toFixed(5)},${dest.lat.toFixed(5)}?overview=simplified&geometries=geojson`
      );
      if (r.ok) {
        const j = await r.json();
        const rt = j.routes?.[0];
        if (rt?.geometry?.coordinates?.length >= 2) {
          geometry = rt.geometry.coordinates;
          distKm = rt.distance / 1000;
          durMin = rt.duration / 60;
        }
      }
    } catch {
      // keep fallback polyline
    }
    const sampleCount = 6;
    const coords: [number, number][] = Array.from({ length: sampleCount }, (_, i) => {
      const frac = i / (sampleCount - 1);
      const idxf = frac * (geometry.length - 1);
      const lo = Math.floor(idxf);
      const hi = Math.ceil(idxf);
      const t = idxf - lo;
      return [
        geometry[lo][1] * (1 - t) + geometry[hi][1] * t,
        geometry[lo][0] * (1 - t) + geometry[hi][0] * t,
      ];
    });
    const lats = coords.map(([la]) => la.toFixed(4)).join(',');
    const lons = coords.map(([, lo]) => lo.toFixed(4)).join(',');
    const wr = await fetch(
      `https://api.open-meteo.com/v1/forecast?latitude=${lats}&longitude=${lons}&hourly=temperature_2m,precipitation,precipitation_probability,wind_speed_10m,wind_direction_10m,weather_code&wind_speed_unit=ms&forecast_days=4&timeformat=unixtime`
    );
    if (!wr.ok) throw new Error(`Route weather HTTP ${wr.status}`);
    const wj = await wr.json();
    const wList: { hourly?: Record<string, (number | null)[]> }[] = Array.isArray(wj) ? wj : [wj];
    const departUtc = Math.floor(Date.now() / 1000) + Math.min(48, req.depart_in_hours || 0) * 3600;
    let maxPen = 0;
    let sumPen = 0;
    const waypoints: RouteWaypointWeather[] = coords.map(([lat, lon], i) => {
      const frac = i / (sampleCount - 1);
      const eta = departUtc + Math.round(frac * durMin * 60);
      const h = wList[i]?.hourly ?? {};
      const times = (h.time ?? []).map((t) => Number(t));
      let best = 0;
      let bestDiff = Infinity;
      times.forEach((t, idx) => {
        const diff = Math.abs(t - eta);
        if (diff < bestDiff) {
          bestDiff = diff;
          best = idx;
        }
      });
      const pick = (k: string, fb: number) => {
        const v = h[k]?.[best];
        return typeof v === 'number' && Number.isFinite(v) ? v : fb;
      };
      const temp = pick('temperature_2m', 10);
      const rain = Math.max(0, pick('precipitation', 0));
      const pop = Math.max(0, Math.min(100, pick('precipitation_probability', 0)));
      const wind = Math.max(0, pick('wind_speed_10m', 3));
      const wd = (pick('wind_direction_10m', 270) + 360) % 360;
      const cond = wmoCondition(Math.round(pick('weather_code', 0)));
      let pen = 0;
      const nEn: string[] = [];
      const nZh: string[] = [];
      if (rain >= 2 || pop >= 70) {
        pen += mode === 'cycling' ? 38 : 24;
        nEn.push('Heavy rain');
        nZh.push('较强降水');
      } else if (rain >= 0.2 || pop >= 40) {
        pen += mode === 'cycling' ? 20 : 10;
        nEn.push('Light rain possible');
        nZh.push('局地小雨');
      }
      if (wind >= 10) {
        pen += mode === 'cycling' ? 40 : 22;
        nEn.push('Strong crosswind');
        nZh.push('强横风');
      }
      if (temp <= 0.5 && (rain >= 0.1 || pop >= 30)) {
        pen += 30;
        nEn.push('Ice / snow risk');
        nZh.push('结冰/降雪');
      }
      maxPen = Math.max(maxPen, pen);
      sumPen += pen;
      return {
        index: i,
        progress_pct: Math.round(frac * 100),
        lat: round(lat, 3),
        lon: round(lon, 3),
        eta_utc: eta,
        distance_km: round(distKm * frac, 1),
        temp_c: round(temp, 1),
        precip_mm: round(rain, 2),
        precip_prob_pct: Math.round(pop),
        wind_speed_ms: round(wind, 1),
        wind_dir_deg: Math.round(wd),
        condition: cond,
        risk_level: pen >= 32 ? 'high' : pen >= 14 ? 'moderate' : 'low',
        risk_note_en: nEn.join(' · ') || 'Clear conditions',
        risk_note_zh: nZh.join(' · ') || '路况平稳',
      };
    });
    const safety = Math.round(Math.max(15, Math.min(100, 100 - 0.55 * (sumPen / sampleCount) - 0.45 * maxPen)));
    return {
      origin_name: origin.name,
      destination_name: dest.name,
      mode,
      total_distance_km: round(distKm, 1),
      total_duration_min: Math.round(durMin),
      depart_utc: departUtc,
      safety_score: safety,
      verdict_en:
        safety >= 82
          ? 'Smooth corridor conditions across the entire trip.'
          : safety >= 60
          ? 'Moderate weather hazards along parts of the route — allow extra buffer.'
          : 'High weather risk along route — consider delaying departure.',
      verdict_zh:
        safety >= 82
          ? '全程气象条件良好，适合出发。'
          : safety >= 60
          ? '部分路段存在降水或阵风干扰，建议预留缓冲时间。'
          : '沿途存在高风险天气，建议推迟出发。',
      geometry,
      waypoints,
    };
  },

  async runLeadTimeOnly(city: City, days = 7): Promise<LeadTimeModelCurve[]> {
    const models = [
      { id: 'open_meteo_ecmwf', name: 'ECMWF IFS', param: 'ecmwf_ifs025', isAi: false },
      { id: 'open_meteo_aifs', name: 'ECMWF AIFS (AI)', param: 'ecmwf_aifs025_single', isAi: true },
      { id: 'open_meteo_gfs', name: 'NOAA GFS', param: 'gfs_seamless', isAi: false },
      { id: 'open_meteo_icon', name: 'DWD ICON', param: 'icon_seamless', isAi: false },
    ];
    const url = `https://previous-runs-api.open-meteo.com/v1/forecast?latitude=${city.lat.toFixed(4)}&longitude=${city.lon.toFixed(4)}&past_days=${Math.max(5, Math.min(14, days))}&forecast_days=1&hourly=temperature_2m,temperature_2m_previous_day1,temperature_2m_previous_day2,temperature_2m_previous_day3,temperature_2m_previous_day5&models=${models.map((m) => m.param).join(',')}&timeformat=unixtime`;
    const res = await fetch(url);
    if (!res.ok) return [];
    const h: Record<string, (number | null)[]> = (await res.json()).hourly ?? {};
    const times = h.time ?? [];
    const truth = times.map((_, i) => {
      const vals = models.map((m) => h[`temperature_2m_${m.param}`]?.[i]).filter((v): v is number => typeof v === 'number');
      return vals.length ? median(vals) : null;
    });
    const leads = [1, 2, 3, 5];
    return models.map((m) => ({
      model_id: m.id,
      display_name: m.name,
      is_ai: m.isAi,
      is_fusion: false,
      points: leads
        .map((d) => {
          const errs: number[] = [];
          const ser = h[`temperature_2m_previous_day${d}_${m.param}`] ?? [];
          truth.forEach((tr, i) => {
            const fc = ser[i];
            if (tr !== null && typeof fc === 'number') errs.push(fc - tr);
          });
          if (!errs.length) return null;
          return {
            lead_days: d,
            mae_c: round(errs.reduce((a, e) => a + Math.abs(e), 0) / errs.length, 3),
            rmse_c: round(Math.sqrt(errs.reduce((a, e) => a + e * e, 0) / errs.length), 3),
            bias_c: round(errs.reduce((a, e) => a + e, 0) / errs.length, 3),
            sample_count: errs.length,
          };
        })
        .filter((x): x is NonNullable<typeof x> => x !== null),
    }));
  },

  async runBacktest(city: City, days = 7): Promise<BacktestReport | null> {
    const curves = await this.runLeadTimeOnly(city, days).catch(() => []);
    if (!curves.length) return null;
    return null;
  },

  async fetchProAtmosphere(city: City): Promise<ProAtmosphereReport> {
    const levels = [1000, 925, 850, 700, 500, 300];
    const vars = [
      'temperature_2m',
      'dew_point_2m',
      'relative_humidity_2m',
      'wind_speed_10m',
      'precipitation_probability',
      'cloud_cover_low',
      'cloud_cover_mid',
      'cloud_cover_high',
      'cape',
      'visibility',
      'freezing_level_height',
      ...levels.flatMap((p) => [
        `temperature_${p}hPa`,
        `relative_humidity_${p}hPa`,
        `geopotential_height_${p}hPa`,
        `wind_speed_${p}hPa`,
        `wind_direction_${p}hPa`,
      ]),
    ];
    const fcUrl = `https://api.open-meteo.com/v1/forecast?latitude=${city.lat.toFixed(4)}&longitude=${city.lon.toFixed(4)}&hourly=${vars.join(',')}&wind_speed_unit=ms&forecast_days=1&timeformat=unixtime`;
    const marineUrl = `https://marine-api.open-meteo.com/v1/marine?latitude=${city.lat.toFixed(4)}&longitude=${city.lon.toFixed(4)}&hourly=wave_height,wave_period,wave_direction,swell_wave_height,swell_wave_period,swell_wave_direction,sea_surface_temperature&forecast_days=1&timeformat=unixtime`;
    const fetchWithTimeout = (url: string, ms = 2500) => {
      const ctrl = new AbortController();
      const t = setTimeout(() => ctrl.abort(), ms);
      return fetch(url, { signal: ctrl.signal }).finally(() => clearTimeout(t));
    };
    const [fcRes, marineRes, kpRes, windRes] = await Promise.all([
      fetch(fcUrl),
      fetchWithTimeout(marineUrl, 3000).catch(() => null),
      fetchWithTimeout('https://services.swpc.noaa.gov/products/noaa-planetary-k-index.json', 2500).catch(() => null),
      fetchWithTimeout('https://services.swpc.noaa.gov/json/rtsw/rtsw_wind_1m.json', 2500).catch(() => null),
    ]);
    if (!fcRes.ok) throw new Error(`Pro sounding HTTP ${fcRes.status}`);
    const h: Record<string, (number | null)[]> = (await fcRes.json()).hourly ?? {};
    const first = (k: string) => (h[k] ?? []).find((v): v is number => typeof v === 'number' && Number.isFinite(v));
    const st = first('temperature_2m') ?? 10;
    const std = first('dew_point_2m') ?? st - 4;
    const rh = first('relative_humidity_2m') ?? 60;
    const ws = first('wind_speed_10m') ?? 3;
    const pop = first('precipitation_probability') ?? 0;
    const cl = first('cloud_cover_low') ?? 0;
    const cm = first('cloud_cover_mid') ?? 0;
    const ch = first('cloud_cover_high') ?? 0;
    const vis = first('visibility') ?? 10000;
    const lcl = lclCloudBaseM(st, std);
    const freezing = first('freezing_level_height') ?? Math.max(0, city.elevation_m + (st > 0 ? st / 0.0065 : 0));
    const ceilFt = (cl >= 55 ? lcl : cm >= 65 ? 3000 : 10000) * 3.28084;
    const visSm = vis / 1609.344;
    const fltCat = ceilFt < 500 || visSm < 1 ? 'LIFR' : ceilFt < 1000 || visSm < 3 ? 'IFR' : ceilFt <= 3000 || visSm <= 5 ? 'MVFR' : 'VFR';
    const sounding: SoundingLevel[] = levels
      .map((p) => {
        const t = first(`temperature_${p}hPa`);
        if (t == null) return null;
        const prh = first(`relative_humidity_${p}hPa`) ?? 50;
        return {
          pressure_hpa: p,
          height_m: Math.round(first(`geopotential_height_${p}hPa`) ?? 0),
          temp_c: round(t, 1),
          dew_point_c: round(dewPointC(t, prh), 1),
          humidity_pct: Math.round(prh),
          wind_speed_ms: round(first(`wind_speed_${p}hPa`) ?? 0, 1),
          wind_dir_deg: Math.round(first(`wind_direction_${p}hPa`) ?? 0),
        };
      })
      .filter((x): x is SoundingLevel => x !== null);
    let marine: MarineSnapshot | null = null;
    if (marineRes && marineRes.ok) {
      try {
        const mh: Record<string, (number | null)[]> = (await marineRes.json()).hourly ?? {};
        const mf = (k: string) => (mh[k] ?? []).find((v): v is number => typeof v === 'number' && Number.isFinite(v));
        const wh = mf('wave_height');
        if (wh != null) {
          marine = {
            wave_height_m: round(wh, 2),
            wave_period_s: round(mf('wave_period') ?? 0, 1),
            wave_direction_deg: Math.round(mf('wave_direction') ?? 0),
            swell_height_m: round(mf('swell_wave_height') ?? 0, 2),
            swell_period_s: round(mf('swell_wave_period') ?? 0, 1),
            swell_direction_deg: Math.round(mf('swell_wave_direction') ?? 0),
            sea_surface_temp_c: mf('sea_surface_temperature') != null ? round(mf('sea_surface_temperature')!, 1) : null,
          };
        }
      } catch {
        marine = null;
      }
    }
    let spaceWeather: SpaceWeatherSnapshot | null = null;
    if (kpRes && kpRes.ok) {
      try {
        const karr: any[] = await kpRes.json();
        const latest = [...karr].reverse().find((x) => Number.isFinite(Number(x?.Kp ?? x?.kp)));
        if (latest) {
          const kp = Math.max(0, Math.min(9, Number(latest.Kp ?? latest.kp)));
          let windKms: number | null = null;
          if (windRes && windRes.ok) {
            try {
              const warr: any[] = await windRes.json();
              const wlatest = [...warr].reverse().slice(0, 30).find((x) => Number.isFinite(Number(x?.proton_speed)) && Number(x.proton_speed) > 0);
              if (wlatest) windKms = round(Number(wlatest.proton_speed), 1);
            } catch {}
          }
          const scale = kp >= 9 ? 'G5' : kp >= 8 ? 'G4' : kp >= 7 ? 'G3' : kp >= 6 ? 'G2' : kp >= 5 ? 'G1' : 'G0';
          const [auroraProb, minLat] = auroraVisibilityPct(city.lat, kp);
          spaceWeather = {
            kp_index: round(kp, 2),
            geomagnetic_scale: scale,
            solar_wind_kms: windKms,
            aurora_probability_pct: auroraProb,
            min_aurora_lat_deg: minLat,
            observed_at: String(latest.time_tag ?? ''),
          };
        }
      } catch {
        spaceWeather = null;
      }
    }
    const nowSec = Math.floor(Date.now() / 1000);
    const soundingIndices = computeSoundingIndices(
      sounding.map((l) => l.pressure_hpa),
      sounding.map((l) => l.temp_c),
      sounding.map((l) => l.dew_point_c),
      sounding.map((l) => l.height_m),
      sounding.map((l) => l.wind_speed_ms),
      sounding.map((l) => l.wind_dir_deg)
    );
    return {
      city_id: city.id,
      city_name: city.name,
      lat: city.lat,
      lon: city.lon,
      elevation_m: city.elevation_m,
      generated_at_utc: nowSec,
      surface_temp_c: round(st, 1),
      surface_dew_point_c: round(std, 1),
      lcl_cloud_base_m: lcl,
      freezing_level_m: Math.round(freezing),
      cape_j_kg: Math.round(Math.max(first('cape') ?? 0, soundingIndices.cape_j_kg)),
      visibility_m: Math.round(vis),
      flight_category: fltCat,
      cloud_low_pct: Math.round(cl),
      cloud_mid_pct: Math.round(cm),
      cloud_high_pct: Math.round(ch),
      stargazing_score: round(stargazingScore(cl, cm, ch, rh, ws, pop), 1),
      moon_illumination_pct: round(moonIlluminationPct(nowSec), 1),
      sounding,
      marine,
      space_weather: spaceWeather,
      sounding_indices: soundingIndices,
    };
  },
};
