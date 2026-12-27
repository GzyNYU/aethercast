import type {
  BacktestReport,
  City,
  CustomAlertRule,
  FusedWeatherReport,
  ProviderTelemetry,
  RadarFrames,
  SnapshotVerificationReport,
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

const jsonCache = new Map<string, Promise<unknown>>();
async function fetchDemoJson<T>(file: string): Promise<T> {
  if (!jsonCache.has(file)) {
    jsonCache.set(
      file,
      fetch(`${baseUrl()}${file}`).then((res) => {
        if (!res.ok) throw new Error(`Demo snapshot missing: ${file}`);
        return res.json();
      })
    );
  }
  return (await jsonCache.get(file)) as T;
}

let alertRulesMem: CustomAlertRule[] = [];

export const demoTransport = {
  async listCities(): Promise<City[]> {
    return fetchDemoJson<City[]>('cities.json');
  },

  async fetchCityWeather(cityId: string): Promise<FusedWeatherReport> {
    try {
      return await fetchDemoJson<FusedWeatherReport>(`weather-${cityId}.json`);
    } catch {
      return fetchDemoJson<FusedWeatherReport>('weather-city-london.json');
    }
  },

  async fetchPointWeather(lat: number, lon: number, name?: string): Promise<FusedWeatherReport> {
    const base = await fetchDemoJson<FusedWeatherReport>('weather-city-london.json');
    return {
      ...base,
      city: {
        ...base.city,
        id: `pin-${lat.toFixed(2)}-${lon.toFixed(2)}`,
        name: name || `${lat.toFixed(2)}°, ${lon.toFixed(2)}°`,
        local_name: null,
        lat,
        lon,
      },
    };
  },

  async compareCities(cityIds: string[]): Promise<FusedWeatherReport[]> {
    const all = await Promise.all(
      cityIds.slice(0, 6).map((id) => demoTransport.fetchCityWeather(id))
    );
    return all;
  },

  async getRadarFrames(): Promise<RadarFrames> {
    return fetchDemoJson<RadarFrames>('radar.json');
  },

  async runBacktest(cityId: string): Promise<BacktestReport> {
    try {
      return await fetchDemoJson<BacktestReport>(`backtest-${cityId}.json`);
    } catch {
      return fetchDemoJson<BacktestReport>('backtest-city-beijing.json');
    }
  },

  async verifyCitySnapshots(cityId: string): Promise<SnapshotVerificationReport> {
    return {
      city_id: cityId,
      total_snapshots_stored: 0,
      reconciled_samples: 0,
      buckets: [],
      note_zh: '在线演示模式展示预采集的真实多源快照；下载桌面版可在本地 SQLite 持续积累快照。',
      note_en: 'Live Demo uses real captured snapshots. Download the desktop app for continuous SQLite longitudinal tracking.',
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

  async listAlertRules(): Promise<CustomAlertRule[]> {
    return alertRulesMem;
  },

  async upsertAlertRule(rule: CustomAlertRule): Promise<CustomAlertRule[]> {
    alertRulesMem = [...alertRulesMem.filter((r) => r.id !== rule.id), rule];
    return alertRulesMem;
  },

  async deleteAlertRule(id: string): Promise<CustomAlertRule[]> {
    alertRulesMem = alertRulesMem.filter((r) => r.id !== id);
    return alertRulesMem;
  },
};
