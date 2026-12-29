import React, { lazy, Suspense, useEffect, useState } from 'react';
import { ChevronDown, HelpCircle, Languages, Loader2, MapPin, Moon, RefreshCw, Search, Sun } from 'lucide-react';
import { CitySearchModal } from './components/CitySearchModal';
import { MobileCitiesSheet } from './components/MobileCitiesSheet';
import { ShortcutsModal } from './components/ShortcutsModal';
import { Sidebar } from './components/Sidebar';
import { SourceAuditDrawer } from './components/SourceAuditDrawer';
import { usePullToRefresh } from './lib/gestures';
import { isDemoMode } from './lib/demoTransport';
import { isMacDesktopShell, isMacOS, isTouchDevice } from './lib/platform';
import type { ActiveView, UnitSystem } from './lib/types';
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
const ProWorkbenchView = lazy(() =>
  import('./views/ProWorkbenchView').then((m) => ({ default: m.ProWorkbenchView }))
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
    experienceMode,
    selectedAuditHour,
    init,
    refreshActiveCity,
    setActiveView,
    setUnit,
    setLang,
    toggleTheme,
    setExperienceMode,
    setSelectedAuditHour,
    setSearchOpen,
  } = useWeatherStore();

  const [citiesSheetOpen, setCitiesSheetOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [demoBannerOpen, setDemoBannerOpen] = useState(() => isDemoMode());

  useEffect(() => {
    init();
  }, [init]);

  // Auto silent refresh when returning to foreground after >15 minutes
  useEffect(() => {
    const onVisibility = () => {
      if (document.visibilityState !== 'visible') return;
      const st = useWeatherStore.getState();
      if (st.loading || !st.report) return;
      const ageSecs = Math.floor(Date.now() / 1000) - st.report.fetched_at_utc;
      if (ageSecs > 900) {
        st.refreshActiveCity();
      }
    };
    document.addEventListener('visibilitychange', onVisibility);
    return () => document.removeEventListener('visibilitychange', onVisibility);
  }, []);

  // Global keyboard shortcuts: Cmd/Ctrl+K, 1-7 view switch, R refresh, ? shortcuts modal, Esc close
  useEffect(() => {
    const viewOrder: ActiveView[] = [
      'cockpit',
      'map',
      'compare',
      'backtest',
      'planner',
      'pro',
      'telemetry',
    ];
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setSearchOpen(true);
        return;
      }
      if (e.key === 'Escape') {
        setSearchOpen(false);
        setSelectedAuditHour(null);
        setShortcutsOpen(false);
        return;
      }
      const target = e.target as HTMLElement | null;
      const isEditable =
        target != null &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable);
      if (isEditable || e.metaKey || e.ctrlKey || e.altKey) return;

      if (e.key === '?') {
        e.preventDefault();
        setShortcutsOpen((v) => !v);
      } else if (e.key.toLowerCase() === 'r') {
        e.preventDefault();
        refreshActiveCity();
      } else if (e.key >= '1' && e.key <= '7') {
        const idx = Number(e.key) - 1;
        const view = viewOrder[idx];
        if (view) {
          e.preventDefault();
          setActiveView(view);
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [setSearchOpen, setSelectedAuditHour, setActiveView, refreshActiveCity]);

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
  const isMacDesktop = isMacDesktopShell();
  const { pull, refreshing } = usePullToRefresh(
    refreshActiveCity,
    isTouchDevice() && activeView !== 'map'
  );

  return (
    <div className={`min-h-screen flex transition-colors duration-700 ${skyClass}`}>
      <Sidebar />

      <div className="flex-1 min-w-0 flex flex-col pb-[calc(5.5rem+env(safe-area-inset-bottom))] lg:pb-8">
        {/* Global Top Control Bar (draggable macOS Overlay region on Desktop) */}
        <header
          data-tauri-drag-region
          className={`sticky top-0 z-30 glass-panel border-b px-4 sm:px-6 ${
            isMacDesktop ? 'pt-3.5 pb-3' : 'pt-[max(0.75rem,env(safe-area-inset-top))] pb-3'
          } flex flex-wrap items-center justify-between gap-3 ${
            isLight ? 'border-slate-200/80' : 'border-slate-800/70'
          }`}
        >
          <div className="flex items-center gap-2.5 flex-1 min-w-[200px]">
            <button
              onClick={() => setCitiesSheetOpen(true)}
              className={`lg:hidden flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border transition-colors cursor-pointer shrink-0 max-w-[132px] ${
                isLight
                  ? 'bg-white/90 border-slate-300 text-slate-900 hover:border-sky-400'
                  : 'bg-slate-900/80 border-slate-700/80 text-slate-100 hover:border-sky-400/60'
              }`}
            >
              <MapPin className="w-3.5 h-3.5 text-sky-400 shrink-0" />
              <span className="truncate">
                {(() => {
                  const active = cities.find((c) => c.id === activeCityId);
                  return active ? cityDisplayName(active, lang) : lang === 'zh' ? '城市' : 'Cities';
                })()}
              </span>
              <ChevronDown className="w-3.5 h-3.5 text-slate-400 shrink-0" />
            </button>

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
                {isMacOS() ? '⌘K' : 'Ctrl+K'}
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
              className={`hidden sm:inline-flex rounded-xl p-0.5 border text-xs ${
                isLight ? 'bg-slate-100 border-slate-300' : 'bg-slate-900/70 border-slate-800'
              }`}
            >
              {(
                [
                  ['simple', lang === 'zh' ? '简洁' : 'Simple'],
                  ['pro', 'Pro'],
                ] as const
              ).map(([m, label]) => (
                <button
                  key={m}
                  onClick={() => setExperienceMode(m)}
                  className={`px-2 py-1 rounded-lg font-medium cursor-pointer transition-colors ${
                    experienceMode === m
                      ? m === 'pro'
                        ? 'bg-violet-500 text-white'
                        : 'bg-sky-500 text-white'
                      : 'text-slate-400'
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            <div
              className={`hidden sm:inline-flex rounded-xl p-0.5 border text-xs ${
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
              className={`hidden sm:flex px-2.5 py-1.5 rounded-xl text-xs font-medium border items-center gap-1 cursor-pointer ${
                isLight ? 'bg-white/80 border-slate-300 text-slate-700' : 'bg-slate-900/60 border-slate-700/70 text-slate-200'
              }`}
            >
              <Languages className="w-3.5 h-3.5 text-cyan-400" />
              {lang === 'zh' ? 'EN' : '中文'}
            </button>

            <button
              onClick={toggleTheme}
              className={`hidden sm:flex p-2 rounded-xl border cursor-pointer ${
                isLight ? 'bg-white/80 border-slate-300 text-amber-500' : 'bg-slate-900/60 border-slate-700/70 text-indigo-300'
              }`}
            >
              {theme === 'dark' ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
            </button>

            <button
              onClick={() => setShortcutsOpen(true)}
              title={lang === 'zh' ? '键盘快捷键 (?)' : 'Keyboard shortcuts (?)'}
              aria-label="Keyboard shortcuts"
              className={`hidden sm:flex p-2 rounded-xl border cursor-pointer ${
                isLight ? 'bg-white/80 border-slate-300 text-slate-500 hover:border-sky-400' : 'bg-slate-900/60 border-slate-700/70 text-slate-400 hover:border-sky-400/50'
              }`}
            >
              <HelpCircle className="w-4 h-4" />
            </button>
          </div>
        </header>

        {demoBannerOpen && (
          <div className="bg-gradient-to-r from-sky-500/20 via-violet-500/20 to-pink-500/20 border-b border-sky-400/25 px-4 py-1.5 flex items-center justify-between gap-3 text-[11px] sm:text-xs">
            <span className="truncate text-sky-200">
              {lang === 'zh'
                ? '实时 Web 版（浏览器直连多源引擎 + 2D 风场 + 路线天气）· 下载桌面版获托盘与自动更新'
                : 'Live Web Edition (Real-Time Multi-Source Browser Engine) · Download Desktop for Tray, Auto-Updater & SQLite'}
            </span>
            <div className="flex items-center gap-2 shrink-0">
              <a
                href="https://github.com/GzyNYU/aethercast/releases/latest"
                target="_blank"
                rel="noopener noreferrer"
                className="px-2 py-0.5 rounded-md bg-sky-500/25 hover:bg-sky-500/40 text-sky-200 font-semibold border border-sky-400/40"
              >
                {lang === 'zh' ? '下载客户端' : 'Download'}
              </a>
              <button
                onClick={() => setDemoBannerOpen(false)}
                className="text-slate-400 hover:text-slate-200 cursor-pointer px-1"
                aria-label="Dismiss"
              >
                ✕
              </button>
            </div>
          </div>
        )}

        {(pull > 0 || refreshing) && (
          <div
            className="fixed left-1/2 -translate-x-1/2 z-40 pointer-events-none px-3 py-1.5 rounded-full glass-panel border border-sky-400/40 shadow-lg flex items-center gap-1.5 text-xs text-sky-400"
            style={{ top: `calc(max(0.75rem, env(safe-area-inset-top)) + ${Math.max(44, pull)}px)` }}
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${refreshing ? 'animate-spin' : ''}`}
              style={!refreshing ? { transform: `rotate(${pull * 3.2}deg)` } : undefined}
            />
            <span>
              {refreshing
                ? lang === 'zh'
                  ? '刷新中...'
                  : 'Refreshing...'
                : pull >= 72
                ? lang === 'zh'
                  ? '松开刷新'
                  : 'Release to refresh'
                : lang === 'zh'
                ? '下拉刷新'
                : 'Pull to refresh'}
            </span>
          </div>
        )}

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
            {activeView === 'pro' && <ProWorkbenchView />}
            {activeView === 'telemetry' && <TelemetrySettingsView />}
          </Suspense>
        </main>
      </div>

      <CitySearchModal onOpenShortcuts={() => setShortcutsOpen(true)} />
      <ShortcutsModal open={shortcutsOpen} lang={lang} onClose={() => setShortcutsOpen(false)} />
      <MobileCitiesSheet open={citiesSheetOpen} onClose={() => setCitiesSheetOpen(false)} />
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
