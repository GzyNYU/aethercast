import { liveWebEngine } from './liveWebEngine';
import type {
  BacktestReport,
  City,
  CustomAlertRule,
  FusedWeatherReport,
  ProAtmosphereReport,
  ProviderTelemetry,
  RadarFrames,
  RouteWeatherReport,
  RouteWeatherRequest,
  SnapshotVerificationReport,
  SpatialWeatherGrid,
  TripPlanReport,
  TripPlanRequest,
} from './types';

export function isDemoMode(): boolean {
  if (import.meta.env.VITE_DEMO_MODE === 'true') return true;
  if (typeof window !== 'undefined') {
    const params = new URLSearchParams(window.location.search);
    if (params.get('demo') === '1') return true;
  }
  return false;
}

const baseUrl = () => `${import.meta.env.BASE_URL}demo-data/`;
const CITIES_KEY = 'aethercast-web-cities-v1';
const RULES_KEY = 'aethercast-web-rules-v1';

const jsonCache = new Map<string, Promise<unknown>>();
async function fetchDemoJson<T>(file: string): Promise<T> {
  if (!jsonCache.has(file)) {
    jsonCache.set(
      file,
      fetch(`${baseUrl()}${file}`).then((res) => {
        if (!res.ok) throw new Error(`Snapshot missing: ${file}`);
        return res.json();
      })
    );
  }
  return (await jsonCache.get(file)) as T;
}

export const demoTransport = {
  async listCities(): Promise<City[]> {
    try {
      const saved = localStorage.getItem(CITIES_KEY);
      if (saved) {
        const parsed = JSON.parse(saved);
        if (Array.isArray(parsed) && parsed.length > 0) return parsed;
      }
    } catch {}
    return fetchDemoJson<City[]>('cities.json');
  },

  async saveCities(list: City[]): Promise<City[]> {
    try {
      localStorage.setItem(CITIES_KEY, JSON.stringify(list));
    } catch {}
    return list;
  },

  async searchCities(query: string, lang: string): Promise<City[]> {
    try {
      return await liveWebEngine.searchCities(query, lang);
    } catch {
      const list = await demoTransport.listCities();
      const q = query.trim().toLowerCase();
      return list.filter(
        (c) =>
          c.name.toLowerCase().includes(q) ||
          (c.local_name ?? '').toLowerCase().includes(q) ||
          c.country.toLowerCase().includes(q)
      );
    }
  },

  async fetchCityWeather(cityId: string, forceRefresh = false): Promise<FusedWeatherReport> {
    if (forceRefresh) {
      const cities = await demoTransport.listCities();
      const target = cities.find((c) => c.id === cityId);
      if (target) {
        try {
          return await liveWebEngine.fetchFusedWeather(target, 7);
        } catch {}
      }
    }
    // Check if user added a custom city not present in pre-baked snapshots
    const knownSnapshots = new Set([
      'city-beijing',
      'city-shanghai',
      'city-lhasa',
      'city-newyork',
      'city-london',
      'city-tokyo',
    ]);
    if (!knownSnapshots.has(cityId)) {
      const cities = await demoTransport.listCities();
      const target = cities.find((c) => c.id === cityId);
      if (target) {
        return liveWebEngine.fetchFusedWeather(target, 7);
      }
    }
    let rep: FusedWeatherReport;
    try {
      rep = await fetchDemoJson<FusedWeatherReport>(`weather-${cityId}.json`);
    } catch {
      rep = await fetchDemoJson<FusedWeatherReport>('weather-city-london.json');
    }
    if (!rep.precip_nowcast) {
      const nowEpoch = Math.floor(Date.now() / 1000);
      const sampleMm = [0, 0, 0.12, 0.28, 0.45, 0.35, 0.18, 0.05, 0, 0, 0, 0, 0, 0, 0, 0];
      rep = {
        ...rep,
        precip_nowcast: {
          points: sampleMm.map((mm, i) => ({
            timestamp: nowEpoch + i * 900,
            precip_mm: mm,
            snowfall_cm: 0,
            weather_code: mm > 0 ? 61 : 2,
          })),
          status: 'starting',
          starts_in_min: 30,
          ends_in_min: 120,
          peak_mm_h: 1.8,
          is_snow: false,
          headline_en: 'Light rain starting in ~30 min, easing in ~120 min (peak 1.8 mm/h)',
          headline_zh: '约 30 分钟后开始小雨，约 120 分钟后转停（峰值 1.8 mm/h）',
        },
      };
    }
    return rep;
  },

  async fetchPointWeather(lat: number, lon: number, name?: string): Promise<FusedWeatherReport> {
    const city: City = {
      id: `pin-${lat.toFixed(2)}-${lon.toFixed(2)}`,
      name: name || `${lat.toFixed(2)}°, ${lon.toFixed(2)}°`,
      local_name: null,
      country: 'Live Pin',
      country_code: '',
      admin1: null,
      lat,
      lon,
      elevation_m: 0,
      timezone: 'UTC',
      group_tag: 'Pins',
      sort_order: 99,
    };
    try {
      return await liveWebEngine.fetchFusedWeather(city, 5);
    } catch {
      const base = await fetchDemoJson<FusedWeatherReport>('weather-city-london.json');
      return { ...base, city };
    }
  },

  async compareCities(cityIds: string[]): Promise<FusedWeatherReport[]> {
    return Promise.all(cityIds.slice(0, 6).map((id) => demoTransport.fetchCityWeather(id)));
  },

  async getRadarFrames(): Promise<RadarFrames> {
    try {
      return await liveWebEngine.getRadarFrames();
    } catch {
      return fetchDemoJson<RadarFrames>('radar.json');
    }
  },

  async getSpatialField(
    south: number,
    west: number,
    north: number,
    east: number,
    hourOffset = 0,
    level: 'surface' | '850hpa' | '500hpa' = 'surface'
  ): Promise<SpatialWeatherGrid> {
    return liveWebEngine.getSpatialField(south, west, north, east, hourOffset, level);
  },

  async planRouteWeather(req: RouteWeatherRequest): Promise<RouteWeatherReport> {
    return liveWebEngine.planRouteWeather(req);
  },

  async runBacktest(cityId: string): Promise<BacktestReport> {
    try {
      return await fetchDemoJson<BacktestReport>(`backtest-${cityId}.json`);
    } catch {
      return fetchDemoJson<BacktestReport>('backtest-city-london.json');
    }
  },

  async verifyCitySnapshots(cityId: string): Promise<SnapshotVerificationReport> {
    return {
      city_id: cityId,
      total_snapshots_stored: 0,
      reconciled_samples: 0,
      buckets: [],
      note_zh: '在线 Web 版支持全球实时搜索、2D 风场等压线与路线天气；下载桌面版可在本地 SQLite 持续积累快照与自校准先验。',
      note_en: 'Live Web supports real-time global search, 2D spatial fields & route weather. Download the desktop app for SQLite longitudinal tracking.',
    };
  },

  async planTrip(req: TripPlanRequest): Promise<TripPlanReport> {
    try {
      return await fetchDemoJson<TripPlanReport>(`trip-${req.city_id || 'city-london'}.json`);
    } catch {
      return fetchDemoJson<TripPlanReport>('trip-city-london.json');
    }
  },

  async getTelemetry(): Promise<ProviderTelemetry[]> {
    return fetchDemoJson<ProviderTelemetry[]>('telemetry.json');
  },

  async getProAtmosphere(cityId: string): Promise<ProAtmosphereReport> {
    const cities = await demoTransport.listCities();
    const city = cities.find((c) => c.id === cityId) ?? cities[0];
    return liveWebEngine.fetchProAtmosphere(city);
  },

  async listAlertRules(): Promise<CustomAlertRule[]> {
    try {
      const saved = localStorage.getItem(RULES_KEY);
      if (saved) return JSON.parse(saved);
    } catch {}
    return [];
  },

  async upsertAlertRule(rule: CustomAlertRule): Promise<CustomAlertRule[]> {
    const next = [...(await demoTransport.listAlertRules()).filter((r) => r.id !== rule.id), rule];
    try {
      localStorage.setItem(RULES_KEY, JSON.stringify(next));
    } catch {}
    return next;
  },

  async deleteAlertRule(id: string): Promise<CustomAlertRule[]> {
    const next = (await demoTransport.listAlertRules()).filter((r) => r.id !== id);
    try {
      localStorage.setItem(RULES_KEY, JSON.stringify(next));
    } catch {}
    return next;
  },
};
