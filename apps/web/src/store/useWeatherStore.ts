import { create } from 'zustand';
import { persist } from 'zustand/middleware';
import { isDemoMode } from '../lib/demoTransport';
import { transport } from '../lib/transport';
import type { ActiveView, City, FusedHourlyPoint, FusedWeatherReport, Lang, UnitSystem } from '../lib/types';

let currentFetchController: AbortController | null = null;

interface WeatherStore {
  cities: City[];
  activeCityId: string;
  activeView: ActiveView;
  report: FusedWeatherReport | null;
  reportCache: Record<string, FusedWeatherReport>;
  loading: boolean;
  isProgressive: boolean;
  error: string | null;
  unit: UnitSystem;
  lang: Lang;
  theme: 'dark' | 'light';
  experienceMode: 'simple' | 'pro';
  selectedAuditHour: FusedHourlyPoint | null;
  searchOpen: boolean;

  init: () => Promise<void>;
  selectCity: (cityId: string, forceRefresh?: boolean) => Promise<void>;
  refreshActiveCity: () => Promise<void>;
  addAndSelectCity: (city: City) => Promise<void>;
  reorderCities: (orderedIds: string[]) => Promise<void>;
  removeCity: (cityId: string) => Promise<void>;
  setActiveView: (view: ActiveView) => void;
  setUnit: (unit: UnitSystem) => void;
  setLang: (lang: Lang) => void;
  toggleTheme: () => void;
  setExperienceMode: (mode: 'simple' | 'pro') => void;
  setSelectedAuditHour: (pt: FusedHourlyPoint | null) => void;
  setSearchOpen: (open: boolean) => void;
}

export const useWeatherStore = create<WeatherStore>()(
  persist(
    (set, get) => ({
      cities: [],
      activeCityId: isDemoMode() ? 'city-london' : 'city-beijing',
      activeView: 'cockpit',
      report: null,
      reportCache: {},
      loading: false,
      isProgressive: false,
      error: null,
      unit: 'metric',
      lang: isDemoMode() ? 'en' : 'zh',
      theme: 'dark',
      experienceMode: isDemoMode() ? 'pro' : 'simple',
      selectedAuditHour: null,
      searchOpen: false,

      async init() {
        try {
          const cities = await transport.listCities();
          // Sync URL parameters if opened in Web mode (shareable URLs!)
          const params = new URLSearchParams(window.location.search);
          const urlView = params.get('view') as ActiveView | null;
          const urlCity = params.get('city');
          const validViews: ActiveView[] = ['cockpit', 'map', 'compare', 'backtest', 'planner', 'pro', 'telemetry'];

          const persistedId = get().activeCityId;
          const resolvedId =
            (urlCity && cities.some((c) => c.id === urlCity) ? urlCity : null) ??
            (cities.some((c) => c.id === persistedId) ? persistedId : null) ??
            cities[0]?.id ??
            'city-beijing';

          set({
            cities,
            activeCityId: resolvedId,
            activeView: urlView && validViews.includes(urlView) ? urlView : get().activeView,
          });
          if (resolvedId) {
            await get().selectCity(resolvedId, false);
          }
          await transport.subscribeTrayEvents({
            onRefresh: () => {
              get().refreshActiveCity();
            },
            onNavigate: (view) => {
              if (validViews.includes(view)) {
                get().setActiveView(view);
              }
            },
            onSelectCity: (cityId) => {
              get().selectCity(cityId, false);
            },
            onReportUpdated: (updated) => {
              set((s) => ({
                reportCache: { ...s.reportCache, [updated.city.id]: updated },
                report: s.activeCityId === updated.city.id ? updated : s.report,
              }));
            },
          });
        } catch (e) {
          set({ error: e instanceof Error ? e.message : String(e) });
        }
      },

      async selectCity(cityId: string, forceRefresh = false) {
        if (currentFetchController) {
          currentFetchController.abort();
        }
        const controller = new AbortController();
        currentFetchController = controller;

        const cached = get().reportCache[cityId];
        set({
          activeCityId: cityId,
          report: cached ?? get().report,
          loading: true,
          isProgressive: false,
          error: null,
          selectedAuditHour: null,
        });

        // Update Web URL without reload for shareable links
        if (typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window)) {
          const url = new URL(window.location.href);
          url.searchParams.set('city', cityId);
          window.history.replaceState({}, '', url.toString());
        }

        try {
          const finalReport = await transport.fetchCityWeatherProgressive(
            cityId,
            7,
            forceRefresh,
            get().unit,
            get().lang,
            (partialOrFinal) => {
              if (controller.signal.aborted || get().activeCityId !== cityId) return;
              set((s) => ({
                report: partialOrFinal,
                isProgressive: partialOrFinal.is_partial,
                loading: partialOrFinal.is_partial,
                reportCache: { ...s.reportCache, [cityId]: partialOrFinal },
              }));
            },
            controller.signal
          );
          if (!controller.signal.aborted && get().activeCityId === cityId) {
            set((s) => ({
              report: finalReport,
              loading: false,
              isProgressive: false,
              reportCache: { ...s.reportCache, [cityId]: finalReport },
            }));
          }
        } catch (e) {
          if (e instanceof DOMException && e.name === 'AbortError') return;
          set({
            loading: false,
            isProgressive: false,
            error: e instanceof Error ? e.message : String(e),
          });
        }
      },

      async refreshActiveCity() {
        const id = get().activeCityId;
        if (id) await get().selectCity(id, true);
      },

      async addAndSelectCity(city: City) {
        const cities = await transport.addCity(city);
        set({ cities, searchOpen: false });
        await get().selectCity(city.id, false);
      },

      async reorderCities(orderedIds: string[]) {
        const cities = await transport.reorderCities(orderedIds);
        set({ cities });
      },

      async removeCity(cityId: string) {
        const cities = await transport.removeCity(cityId);
        const cur = get().activeCityId;
        set({ cities });
        if (cur === cityId && cities.length > 0) {
          await get().selectCity(cities[0].id, false);
        }
      },

      setActiveView(view) {
        set({ activeView: view });
        if (typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window)) {
          const url = new URL(window.location.href);
          url.searchParams.set('view', view);
          window.history.replaceState({}, '', url.toString());
        }
      },
      setUnit(unit) {
        set({ unit });
        // Re-sync native desktop tray title with updated unit (hits cache instantaneously!)
        const id = get().activeCityId;
        if (id && typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
          get().selectCity(id, false);
        }
      },
      setLang(lang) {
        set({ lang });
        const id = get().activeCityId;
        if (id && typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
          get().selectCity(id, false);
        }
      },
      toggleTheme() {
        set((s) => ({ theme: s.theme === 'dark' ? 'light' : 'dark' }));
      },
      setExperienceMode(experienceMode) {
        set({ experienceMode });
      },
      setSelectedAuditHour(pt) {
        set({ selectedAuditHour: pt });
      },
      setSearchOpen(open) {
        set({ searchOpen: open });
      },
    }),
    {
      name: 'aethercast-v2-prefs',
      partialize: (s) => ({
        unit: s.unit,
        lang: s.lang,
        theme: s.theme,
        experienceMode: s.experienceMode,
        activeCityId: s.activeCityId,
      }),
    }
  )
);
