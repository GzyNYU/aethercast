import React, { lazy, Suspense, useEffect } from 'react';
import { Languages, Loader2, Moon, RefreshCw, Search, Sun } from 'lucide-react';
import { CitySearchModal } from './components/CitySearchModal';
import { Sidebar } from './components/Sidebar';
import { SourceAuditDrawer } from './components/SourceAuditDrawer';
import { isDesktopRuntime } from './lib/transport';
import type { UnitSystem } from './lib/types';
import { cityDisplayName } from './lib/units';
import { useWeatherStore } from './store/useWeatherStore';
import { CockpitView } from './views/CockpitView';

// Route-level code splitting: MapLibre (~1MB) & secondary views load strictly on demand!
const RadarMapView = lazy(() => import('./views/RadarMapView').then((m) => ({ default: m.RadarMapView })));
const CompareView = lazy(() => import('./views/CompareView').then((m) => ({ default: m.CompareView })));
const BacktestLabView = lazy(() => import('./views/BacktestLabView').then((m) => ({ default: m.BacktestLabView })));
const TripPlannerView = lazy(() =>
  import('./views/TripPlannerView').then((m) => ({ default: m.TripPlannerView }))
);
const TelemetrySettingsView = lazy(() =>
  import('./views/TelemetrySettingsView').then((m) => ({ default: m.TelemetrySettingsView }))
);

export const App: React.FC = () => {
  const {
    cities,
    activeCityId,
    activeView,
    report,
    loading,
    unit,
    lang,
    theme,
    selectedAuditHour,
    init,
    selectCity,
    refreshActiveCity,
    setUnit,
    setLang,
    toggleTheme,
    setSelectedAuditHour,
    setSearchOpen,
  } = useWeatherStore();

  useEffect(() => {
    init();
  }, [init]);

  // Global Cmd/Ctrl + K shortcut for instant city search & Esc close
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setSearchOpen(true);
      } else if (e.key === 'Escape') {
        setSearchOpen(false);
        setSelectedAuditHour(null);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [setSearchOpen, setSelectedAuditHour]);

  const skyClass = (() => {
    if (theme === 'light') return 'sky-light light-mode text-slate-900';
    const cond = report?.current.condition;
    if (!cond) return 'sky-clear-night text-slate-100';
    if (cond.category === 'thunderstorm') return 'sky-storm text-slate-100';
    if (cond.category === 'snow' || cond.category === 'sleet' || cond.category === 'freezing_rain')
      return 'sky-snow text-slate-100';
    if (cond.category === 'rain' || cond.category === 'drizzle') return 'sky-rain text-slate-100';
    return cond.is_day ? 'sky-clear-day text-slate-100' : 'sky-clear-night text-slate-100';
  })();

  const isLight = theme === 'light';
  const isDesktop = isDesktopRuntime();

  return (
    <div className={`min-h-screen flex transition-colors duration-700 ${skyClass}`}>
      <Sidebar />

      <div className="flex-1 min-w-0 flex flex-col pb-20 lg:pb-8">
        {/* Global Top Control Bar (draggable macOS Overlay region on Desktop) */}
        <header
          data-tauri-drag-region
          className={`sticky top-0 z-30 glass-panel border-b px-4 sm:px-6 ${
            isDesktop ? 'pt-3.5 pb-3' : 'py-3'
          } flex flex-wrap items-center justify-between gap-3 ${
            isLight ? 'border-slate-200/80' : 'border-slate-800/70'
          }`}
        >
          <div className="flex items-center gap-2.5 flex-1 min-w-[200px]">
            <select
              value={activeCityId}
              onChange={(e) => selectCity(e.target.value)}
              className={`lg:hidden px-2.5 py-1.5 rounded-xl text-xs font-semibold border outline-none ${
                isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-900 border-slate-700 text-slate-100'
              }`}
            >
              {cities.map((c) => (
                <option key={c.id} value={c.id}>
                  {cityDisplayName(c, lang)}
                </option>
              ))}
            </select>

            <button
              onClick={() => setSearchOpen(true)}
              className={`flex items-center justify-between gap-2 px-3.5 py-1.5 rounded-xl text-xs border transition-colors cursor-pointer max-w-xs w-full ${
                isLight
                  ? 'bg-white/80 border-slate-300 text-slate-500 hover:border-sky-400'
                  : 'bg-slate-900/60 border-slate-700/70 text-slate-400 hover:border-sky-400/50'
              }`}
            >
              <span className="flex items-center gap-2 truncate">
                <Search className="w-3.5 h-3.5 text-sky-400 shrink-0" />
                <span className="truncate">
                  {lang === 'zh' ? '搜索全球城市（中英文）...' : 'Search global cities...'}
                </span>
              </span>
              <kbd className="hidden sm:inline-block text-[10px] px-1.5 py-0.5 rounded bg-slate-800/70 text-slate-400 font-mono">
                ⌘K
              </kbd>
            </button>
          </div>

          <div className="flex items-center gap-2">
            <button
              onClick={() => refreshActiveCity()}
              disabled={loading}
              title={lang === 'zh' ? '强制穿透缓存重新聚合' : 'Force refresh all sources'}
              className={`p-2 rounded-xl border transition-colors cursor-pointer ${
                isLight ? 'bg-white/80 border-slate-300 hover:border-sky-400' : 'bg-slate-900/60 border-slate-700/70 hover:border-sky-400/50'
              }`}
            >
              <RefreshCw className={`w-4 h-4 text-sky-400 ${loading ? 'animate-spin' : ''}`} />
            </button>

            <div
              className={`inline-flex rounded-xl p-0.5 border text-xs ${
                isLight ? 'bg-slate-100 border-slate-300' : 'bg-slate-900/70 border-slate-800'
              }`}
            >
              {(
                [
                  ['metric', '°C'],
                  ['imperial', '°F'],
                  ['scientific', 'K'],
                ] as [UnitSystem, string][]
              ).map(([u, label]) => (
                <button
                  key={u}
                  onClick={() => setUnit(u)}
                  className={`px-2 py-1 rounded-lg font-medium tabular-nums cursor-pointer ${
                    unit === u ? 'bg-sky-500 text-white' : 'text-slate-400'
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            <button
              onClick={() => setLang(lang === 'zh' ? 'en' : 'zh')}
              className={`px-2.5 py-1.5 rounded-xl text-xs font-medium border flex items-center gap-1 cursor-pointer ${
                isLight ? 'bg-white/80 border-slate-300 text-slate-700' : 'bg-slate-900/60 border-slate-700/70 text-slate-200'
              }`}
            >
              <Languages className="w-3.5 h-3.5 text-cyan-400" />
              {lang === 'zh' ? 'EN' : '中文'}
            </button>

            <button
              onClick={toggleTheme}
              className={`p-2 rounded-xl border cursor-pointer ${
                isLight ? 'bg-white/80 border-slate-300 text-amber-500' : 'bg-slate-900/60 border-slate-700/70 text-indigo-300'
              }`}
            >
              {theme === 'dark' ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
            </button>
          </div>
        </header>

        <main className="flex-1 p-4 sm:p-6 max-w-[1600px] w-full mx-auto">
          <Suspense
            fallback={
              <div className="h-96 rounded-3xl glass-card flex items-center justify-center gap-2 text-sm text-sky-400">
                <Loader2 className="w-5 h-5 animate-spin" />
                {lang === 'zh' ? '按需加载模块中...' : 'Loading module...'}
              </div>
            }
          >
            {activeView === 'cockpit' && <CockpitView />}
            {activeView === 'map' && <RadarMapView />}
            {activeView === 'compare' && <CompareView />}
            {activeView === 'backtest' && <BacktestLabView />}
            {activeView === 'planner' && <TripPlannerView />}
            {activeView === 'telemetry' && <TelemetrySettingsView />}
          </Suspense>
        </main>
      </div>

      <CitySearchModal />
      <SourceAuditDrawer
        hour={selectedAuditHour}
        timezone={report?.city.timezone || 'UTC'}
        unit={unit}
        lang={lang}
        theme={theme}
        onClose={() => setSelectedAuditHour(null)}
      />
    </div>
  );
};

export default App;
