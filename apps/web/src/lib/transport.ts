import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { demoTransport, isDemoMode } from './demoTransport';
import { isTauri } from './platform';
import type {
  ActiveView,
  BacktestReport,
  City,
  CustomAlertRule,
  FusedWeatherReport,
  Lang,
  ProAtmosphereReport,
  ProviderConfigUpdate,
  ProviderTelemetry,
  RadarFrames,
  RouteWeatherReport,
  RouteWeatherRequest,
  SnapshotVerificationReport,
  SpatialWeatherGrid,
  TripPlanReport,
  TripPlanRequest,
  UnitSystem,
} from './types';

export interface UpdateCheckResult {
  available: boolean;
  version: string | null;
  body: string | null;
  current_version: string;
}

/** Returns true when running inside a Tauri native shell (desktop or mobile). */
export function isDesktopRuntime(): boolean {
  return isTauri();
}

// Track active EventSource so rapid city switches cancel stale SSE connections immediately
let activeEventSource: EventSource | null = null;

async function httpJson<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(path, {
    headers: { 'Content-Type': 'application/json', ...(init?.headers || {}) },
    ...init,
  });
  if (!res.ok) {
    const body = await res.text().catch(() => '');
    let msg = `HTTP ${res.status}`;
    try {
      const parsed = JSON.parse(body);
      if (parsed.error) msg = parsed.error;
    } catch {
      if (body) msg = body.slice(0, 200);
    }
    throw new Error(msg);
  }
  return res.json();
}

export const transport = {
  async listCities(): Promise<City[]> {
    if (isDemoMode()) return demoTransport.listCities();
    if (isDesktopRuntime()) return invoke<City[]>('list_cities');
    return httpJson<City[]>('/api/cities');
  },

  async addCity(city: City): Promise<City[]> {
    if (isDemoMode()) {
      const list = await demoTransport.listCities();
      return demoTransport.saveCities(list.some((c) => c.id === city.id) ? list : [...list, city]);
    }
    if (isDesktopRuntime()) return invoke<City[]>('add_city', { city });
    return httpJson<City[]>('/api/cities', { method: 'POST', body: JSON.stringify(city) });
  },

  async reorderCities(orderedIds: string[]): Promise<City[]> {
    if (isDemoMode()) {
      const list = await demoTransport.listCities();
      return demoTransport.saveCities(
        orderedIds.map((id) => list.find((c) => c.id === id)).filter((x): x is City => !!x)
      );
    }
    if (isDesktopRuntime()) return invoke<City[]>('reorder_cities', { orderedIds });
    return httpJson<City[]>('/api/cities/reorder', {
      method: 'POST',
      body: JSON.stringify({ ordered_ids: orderedIds }),
    });
  },

  async removeCity(cityId: string): Promise<City[]> {
    if (isDemoMode()) {
      const list = await demoTransport.listCities();
      return demoTransport.saveCities(list.filter((c) => c.id !== cityId));
    }
    if (isDesktopRuntime()) return invoke<City[]>('remove_city', { cityId });
    return httpJson<City[]>(`/api/cities/${encodeURIComponent(cityId)}`, { method: 'DELETE' });
  },

  async searchCities(query: string, lang: string): Promise<City[]> {
    if (isDemoMode()) return demoTransport.searchCities(query, lang);
    if (isDesktopRuntime()) return invoke<City[]>('search_cities', { query, lang });
    return httpJson<City[]>(
      `/api/cities/search?q=${encodeURIComponent(query)}&lang=${encodeURIComponent(lang)}`
    );
  },

  async fetchCityWeatherProgressive(
    cityId: string,
    days: number,
    refresh: boolean,
    unit: UnitSystem,
    lang: Lang,
    onUpdate: (report: FusedWeatherReport) => void,
    signal?: AbortSignal
  ): Promise<FusedWeatherReport> {
    if (isDemoMode()) {
      const report = await demoTransport.fetchCityWeather(cityId, refresh);
      if (!signal?.aborted) onUpdate(report);
      return report;
    }

    if (isDesktopRuntime()) {
      const unlisten = await listen<FusedWeatherReport>('weather-fusion-progress', (ev) => {
        if (!signal?.aborted && ev.payload.city.id === cityId) {
          onUpdate(ev.payload);
        }
      });
      try {
        const finalReport = await invoke<FusedWeatherReport>('fetch_city_weather', {
          cityId,
          days,
          refresh,
          unit,
          lang,
        });
        if (!signal?.aborted) onUpdate(finalReport);
        return finalReport;
      } finally {
        unlisten();
      }
    }

    // Cancel any previous in-flight SSE stream before opening a new one
    if (activeEventSource) {
      activeEventSource.close();
      activeEventSource = null;
    }

    return new Promise<FusedWeatherReport>((resolve, reject) => {
      const url = `/api/weather/city/${encodeURIComponent(cityId)}/stream?days=${days}&refresh=${refresh}`;
      const es = new EventSource(url);
      activeEventSource = es;
      let latest: FusedWeatherReport | null = null;
      let settled = false;

      const cleanup = () => {
        es.close();
        if (activeEventSource === es) activeEventSource = null;
      };

      if (signal) {
        signal.addEventListener('abort', () => {
          if (!settled) {
            settled = true;
            cleanup();
            reject(new DOMException('Aborted', 'AbortError'));
          }
        });
      }

      es.addEventListener('update', (ev) => {
        if (signal?.aborted) return;
        try {
          const parsed: FusedWeatherReport = JSON.parse((ev as MessageEvent).data);
          latest = parsed;
          onUpdate(parsed);
          if (!parsed.is_partial && !settled) {
            settled = true;
            cleanup();
            resolve(parsed);
          }
        } catch {
          // ignore malformed chunk
        }
      });

      es.addEventListener('error', () => {
        cleanup();
        if (settled || signal?.aborted) return;
        settled = true;
        if (latest) {
          resolve(latest);
        } else {
          httpJson<FusedWeatherReport>(
            `/api/weather/city/${encodeURIComponent(cityId)}?days=${days}&refresh=${refresh}`,
            { signal }
          )
            .then((r) => {
              if (!signal?.aborted) onUpdate(r);
              resolve(r);
            })
            .catch(reject);
        }
      });
    });
  },

  async fetchPointWeather(
    lat: number,
    lon: number,
    name?: string,
    days = 5
  ): Promise<FusedWeatherReport> {
    if (isDemoMode()) return demoTransport.fetchPointWeather(lat, lon, name);
    if (isDesktopRuntime()) {
      return invoke<FusedWeatherReport>('fetch_point_weather', { lat, lon, name: name ?? null, days });
    }
    const qs = new URLSearchParams({
      lat: String(lat),
      lon: String(lon),
      days: String(days),
    });
    if (name) qs.set('name', name);
    return httpJson<FusedWeatherReport>(`/api/weather/point?${qs.toString()}`);
  },

  async compareCities(cityIds: string[], days = 5): Promise<FusedWeatherReport[]> {
    if (isDemoMode()) return demoTransport.compareCities(cityIds);
    if (isDesktopRuntime()) {
      return invoke<FusedWeatherReport[]>('compare_cities', { cityIds, days });
    }
    return httpJson<FusedWeatherReport[]>('/api/weather/compare', {
      method: 'POST',
      body: JSON.stringify({ city_ids: cityIds, days }),
    });
  },

  async getRadarFrames(): Promise<RadarFrames> {
    if (isDemoMode()) return demoTransport.getRadarFrames();
    if (isDesktopRuntime()) return invoke<RadarFrames>('get_radar_frames');
    return httpJson<RadarFrames>('/api/radar/frames');
  },

  async getSpatialField(
    south: number,
    west: number,
    north: number,
    east: number,
    hour = 0,
    level: 'surface' | '850hpa' | '500hpa' = 'surface'
  ): Promise<SpatialWeatherGrid> {
    if (isDemoMode()) return demoTransport.getSpatialField(south, west, north, east, hour, level);
    if (isDesktopRuntime()) {
      return invoke<SpatialWeatherGrid>('get_spatial_field', { south, west, north, east, hour, level });
    }
    const qs = new URLSearchParams({
      south: String(south),
      west: String(west),
      north: String(north),
      east: String(east),
      hour: String(hour),
      level,
    });
    return httpJson<SpatialWeatherGrid>(`/api/map/field?${qs.toString()}`);
  },

  async planRouteWeather(req: RouteWeatherRequest): Promise<RouteWeatherReport> {
    if (isDemoMode()) return demoTransport.planRouteWeather(req);
    if (isDesktopRuntime()) return invoke<RouteWeatherReport>('plan_route_weather', { req });
    return httpJson<RouteWeatherReport>('/api/planner/route', {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async runBacktest(cityId: string, days = 7): Promise<BacktestReport> {
    if (isDemoMode()) return demoTransport.runBacktest(cityId);
    if (isDesktopRuntime()) return invoke<BacktestReport>('run_backtest', { cityId, days });
    return httpJson<BacktestReport>(`/api/backtest/${encodeURIComponent(cityId)}?days=${days}`, {
      method: 'POST',
    });
  },

  async resetCityPriors(cityId: string): Promise<void> {
    if (isDemoMode()) return;
    if (isDesktopRuntime()) {
      await invoke('reset_city_priors', { cityId });
      return;
    }
    await httpJson(`/api/backtest/${encodeURIComponent(cityId)}/reset-priors`, { method: 'POST' });
  },

  async verifyCitySnapshots(cityId: string): Promise<SnapshotVerificationReport> {
    if (isDemoMode()) return demoTransport.verifyCitySnapshots(cityId);
    if (isDesktopRuntime()) {
      return invoke<SnapshotVerificationReport>('verify_city_snapshots', { cityId });
    }
    return httpJson<SnapshotVerificationReport>(`/api/backtest/${encodeURIComponent(cityId)}/snapshots`);
  },

  async planTrip(req: TripPlanRequest): Promise<TripPlanReport> {
    if (isDemoMode()) return demoTransport.planTrip(req);
    if (isDesktopRuntime()) return invoke<TripPlanReport>('plan_trip', { req });
    return httpJson<TripPlanReport>('/api/planner/trip', {
      method: 'POST',
      body: JSON.stringify(req),
    });
  },

  async getTelemetry(): Promise<ProviderTelemetry[]> {
    if (isDemoMode()) return demoTransport.getTelemetry();
    if (isDesktopRuntime()) return invoke<ProviderTelemetry[]>('get_telemetry');
    return httpJson<ProviderTelemetry[]>('/api/telemetry');
  },

  async updateProviderConfig(upd: ProviderConfigUpdate): Promise<ProviderTelemetry[]> {
    if (isDemoMode()) return demoTransport.getTelemetry();
    if (isDesktopRuntime()) return invoke<ProviderTelemetry[]>('update_provider_config', { upd });
    return httpJson<ProviderTelemetry[]>('/api/providers/config', {
      method: 'POST',
      body: JSON.stringify(upd),
    });
  },

  async getProAtmosphere(cityId: string): Promise<ProAtmosphereReport> {
    if (isDemoMode()) return demoTransport.getProAtmosphere(cityId);
    if (isDesktopRuntime()) return invoke<ProAtmosphereReport>('get_pro_atmosphere', { cityId });
    return httpJson<ProAtmosphereReport>(`/api/pro/city/${encodeURIComponent(cityId)}`);
  },

  async clearCache(): Promise<void> {
    if (isDemoMode()) return;
    if (isDesktopRuntime()) {
      await invoke('clear_cache');
      return;
    }
    await httpJson('/api/cache/clear', { method: 'POST' });
  },

  async listAlertRules(cityId?: string): Promise<CustomAlertRule[]> {
    if (isDemoMode()) return demoTransport.listAlertRules();
    if (isDesktopRuntime()) return invoke<CustomAlertRule[]>('list_alert_rules', { cityId: cityId ?? null });
    const qs = cityId ? `?city_id=${encodeURIComponent(cityId)}` : '';
    return httpJson<CustomAlertRule[]>(`/api/alerts/rules${qs}`);
  },

  async upsertAlertRule(rule: CustomAlertRule): Promise<CustomAlertRule[]> {
    if (isDemoMode()) return demoTransport.upsertAlertRule(rule);
    if (isDesktopRuntime()) return invoke<CustomAlertRule[]>('upsert_alert_rule', { rule });
    return httpJson<CustomAlertRule[]>('/api/alerts/rules', { method: 'POST', body: JSON.stringify(rule) });
  },

  async deleteAlertRule(id: string): Promise<CustomAlertRule[]> {
    if (isDemoMode()) return demoTransport.deleteAlertRule(id);
    if (isDesktopRuntime()) return invoke<CustomAlertRule[]>('delete_alert_rule', { id });
    return httpJson<CustomAlertRule[]>(`/api/alerts/rules/${encodeURIComponent(id)}`, { method: 'DELETE' });
  },

  async sendNativeNotification(title: string, body: string): Promise<void> {
    if (isDemoMode()) return;
    if (isDesktopRuntime()) {
      await invoke('send_native_notification', { title, body });
    } else if ('Notification' in window) {
      if (Notification.permission === 'granted') {
        new Notification(title, { body });
      } else if (Notification.permission !== 'denied') {
        const perm = await Notification.requestPermission();
        if (perm === 'granted') new Notification(title, { body });
      }
    }
  },

  async subscribeTrayRefresh(cb: () => void): Promise<() => void> {
    if (!isDesktopRuntime()) return () => {};
    return listen('tray-refresh-requested', () => cb());
  },

  async subscribeTrayEvents(handlers: {
    onRefresh?: () => void;
    onNavigate?: (view: ActiveView) => void;
    onSelectCity?: (cityId: string) => void;
    onReportUpdated?: (report: FusedWeatherReport) => void;
  }): Promise<() => void> {
    if (!isDesktopRuntime()) return () => {};
    const unlisteners: Array<() => void> = [];
    if (handlers.onRefresh) {
      unlisteners.push(await listen('tray-refresh-requested', () => handlers.onRefresh?.()));
    }
    if (handlers.onNavigate) {
      unlisteners.push(
        await listen<ActiveView>('tray-navigate', (e) => {
          if (e.payload) handlers.onNavigate?.(e.payload);
        })
      );
    }
    if (handlers.onSelectCity) {
      unlisteners.push(
        await listen<string>('tray-select-city', (e) => {
          if (e.payload) handlers.onSelectCity?.(e.payload);
        })
      );
    }
    if (handlers.onReportUpdated) {
      unlisteners.push(
        await listen<FusedWeatherReport>('tray-report-updated', (e) => {
          if (e.payload) handlers.onReportUpdated?.(e.payload);
        })
      );
    }
    return () => {
      for (const fn of unlisteners) fn();
    };
  },

  async checkForUpdate(): Promise<UpdateCheckResult> {
    if (!isDesktopRuntime()) {
      return { available: false, version: null, body: null, current_version: '5.1.0' };
    }
    return invoke<UpdateCheckResult>('check_for_update');
  },

  async installUpdate(): Promise<void> {
    if (!isDesktopRuntime()) return;
    await invoke('install_update');
  },
};
