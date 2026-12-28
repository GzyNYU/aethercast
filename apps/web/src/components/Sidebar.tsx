import React, { useMemo, useState } from 'react';
import {
  Activity,
  ArrowDown,
  ArrowUp,
  CalendarCheck,
  Compass,
  FlaskConical,
  Gauge,
  Globe,
  Info,
  Layers,
  LayoutGrid,
  LocateFixed,
  MapPin,
  Plus,
  Trash2,
} from 'lucide-react';
import { hapticSelection } from '../lib/mobileNative';
import { isMacDesktopShell, runtimeKind, runtimeLabel } from '../lib/platform';
import { transport } from '../lib/transport';
import type { ActiveView } from '../lib/types';
import { cityDisplayName, formatTemp } from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';
import { AboutModal } from './AboutModal';
import { MobileMoreSheet } from './MobileMoreSheet';
import { WeatherIcon } from './WeatherIcon';

const NAV_ITEMS: { id: ActiveView; zh: string; en: string; icon: React.FC<{ className?: string }> }[] = [
  { id: 'cockpit', zh: '融合驾驶舱', en: 'Cockpit', icon: Gauge },
  { id: 'map', zh: '雷达风场地图', en: 'Radar & Wind', icon: Globe },
  { id: 'compare', zh: '多城对比', en: 'Compare', icon: Layers },
  { id: 'backtest', zh: '回测实验室', en: 'Backtest Lab', icon: FlaskConical },
  { id: 'planner', zh: '出行与活动决策', en: 'Trip Planner', icon: CalendarCheck },
  { id: 'pro', zh: '专业大气工作台', en: 'Pro Lab', icon: Compass },
  { id: 'telemetry', zh: '观测与预警', en: 'Telemetry', icon: Activity },
];

export const Sidebar: React.FC = () => {
  const {
    cities,
    activeCityId,
    activeView,
    reportCache,
    unit,
    lang,
    theme,
    setActiveView,
    selectCity,
    addAndSelectCity,
    reorderCities,
    removeCity,
    setSearchOpen,
  } = useWeatherStore();

  const [groupFilter, setGroupFilter] = useState<string>('ALL');
  const [locating, setLocating] = useState(false);
  const [moreOpen, setMoreOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);

  const isMacDesktop = isMacDesktopShell();
  const isLight = theme === 'light';
  const kind = runtimeKind();
  const isMoreActive = activeView === 'backtest' || activeView === 'pro' || activeView === 'telemetry';

  const groups = useMemo(() => {
    const s = new Set<string>(['ALL']);
    for (const c of cities) if (c.group_tag) s.add(c.group_tag);
    return Array.from(s);
  }, [cities]);

  const filteredCities = useMemo(
    () => (groupFilter === 'ALL' ? cities : cities.filter((c) => c.group_tag === groupFilter)),
    [cities, groupFilter]
  );

  const moveCity = (id: string, delta: -1 | 1) => {
    const idx = cities.findIndex((c) => c.id === id);
    const target = idx + delta;
    if (idx < 0 || target < 0 || target >= cities.length) return;
    const next = [...cities];
    [next[idx], next[target]] = [next[target], next[idx]];
    reorderCities(next.map((c) => c.id));
  };

  const handleAutoLocate = () => {
    if (!('geolocation' in navigator) || locating) return;
    setLocating(true);
    navigator.geolocation.getCurrentPosition(
      async (pos) => {
        try {
          const { latitude, longitude } = pos.coords;
          const rep = await transport.fetchPointWeather(
            latitude,
            longitude,
            lang === 'zh' ? '当前定位' : 'Current Location',
            5
          );
          await addAndSelectCity({
            ...rep.city,
            id: `gps-${latitude.toFixed(2)}-${longitude.toFixed(2)}`,
            group_tag: 'GPS',
          });
        } finally {
          setLocating(false);
        }
      },
      () => setLocating(false),
      { timeout: 6000 }
    );
  };

  return (
    <>
      <aside
        className={`hidden lg:flex lg:flex-col w-72 shrink-0 h-screen sticky top-0 glass-panel border-r ${
          isLight ? 'border-slate-200/80 text-slate-800' : 'border-slate-800/70 text-slate-100'
        }`}
      >
        {/* Brand Header (extra top clearance for macOS Overlay traffic lights!) */}
        <div
          data-tauri-drag-region
          className={`px-5 ${isMacDesktop ? 'pt-9' : 'pt-5'} pb-4 border-b border-slate-700/30 flex items-center justify-between select-none`}
        >
          <div className="flex items-center gap-3 pointer-events-none">
            <img
              src={`${import.meta.env.BASE_URL}icon-192.png`}
              alt="AetherCast"
              className="w-9 h-9 rounded-xl shadow-lg shadow-cyan-500/20 shrink-0"
            />
            <div>
              <div className="font-semibold text-[15px] tracking-tight leading-tight">AetherCast</div>
              <div className={`text-[11px] ${isLight ? 'text-slate-500' : 'text-slate-400'}`}>
                v5.1 · Open-Source
              </div>
            </div>
          </div>
          <span
            className={`text-[10px] font-medium px-2 py-0.5 rounded-full border ${
              kind === 'desktop'
                ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30'
                : 'bg-sky-500/15 text-sky-400 border-sky-500/30'
            }`}
          >
            {runtimeLabel()}
          </span>
        </div>

        {/* Navigation Links */}
        <nav className="px-3 py-3 space-y-1">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = activeView === item.id;
            return (
              <button
                key={item.id}
                onClick={() => setActiveView(item.id)}
                className={`w-full flex items-center gap-3 px-3 py-2.5 rounded-xl text-sm font-medium transition-all cursor-pointer ${
                  active
                    ? 'bg-sky-500/18 text-sky-400 border border-sky-400/30 shadow-sm'
                    : isLight
                    ? 'text-slate-600 hover:bg-slate-200/60 border border-transparent'
                    : 'text-slate-300 hover:bg-slate-800/60 border border-transparent'
                }`}
              >
                <Icon className="w-4 h-4 shrink-0" />
                <span>{lang === 'zh' ? item.zh : item.en}</span>
              </button>
            );
          })}
        </nav>

        {/* Saved Cities Header */}
        <div className="px-4 pt-3 pb-1.5 flex items-center justify-between border-t border-slate-700/30">
          <span className={`text-xs font-semibold uppercase tracking-wider ${isLight ? 'text-slate-500' : 'text-slate-400'}`}>
            {lang === 'zh' ? '关注城市' : 'Cities'} ({cities.length})
          </span>
          <div className="flex items-center gap-1">
            <button
              onClick={handleAutoLocate}
              disabled={locating}
              title={lang === 'zh' ? '定位当前所在位置' : 'Locate current position'}
              className="p-1 rounded-lg bg-slate-800/60 text-cyan-400 hover:bg-sky-500/20 transition-colors cursor-pointer disabled:opacity-40"
            >
              <LocateFixed className={`w-3.5 h-3.5 ${locating ? 'animate-spin' : ''}`} />
            </button>
            <button
              onClick={() => setSearchOpen(true)}
              className="flex items-center gap-1 text-xs font-medium px-2 py-1 rounded-lg bg-sky-500/15 text-sky-400 hover:bg-sky-500/25 transition-colors cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" />
              {lang === 'zh' ? '添加' : 'Add'}
            </button>
          </div>
        </div>

        {/* Group Filter Pills */}
        {groups.length > 2 && (
          <div className="px-3 pb-2 flex items-center gap-1 overflow-x-auto">
            {groups.map((g) => (
              <button
                key={g}
                onClick={() => setGroupFilter(g)}
                className={`text-[10px] px-2 py-0.5 rounded-full shrink-0 cursor-pointer border ${
                  groupFilter === g
                    ? 'bg-sky-500/20 text-sky-300 border-sky-400/40'
                    : 'text-slate-400 border-slate-800 hover:border-slate-600'
                }`}
              >
                {g === 'ALL' ? (lang === 'zh' ? '全部' : 'All') : g}
              </button>
            ))}
          </div>
        )}

        {/* Saved Cities List */}
        <div className="flex-1 overflow-y-auto px-3 pb-4 space-y-1.5">
          {filteredCities.map((c, idx) => {
            const selected = c.id === activeCityId;
            const cached = reportCache[c.id];
            return (
              <div
                key={c.id}
                onClick={() => {
                  selectCity(c.id);
                  if (activeView !== 'cockpit' && activeView !== 'backtest' && activeView !== 'planner') {
                    setActiveView('cockpit');
                  }
                }}
                className={`group relative flex items-center justify-between px-3 py-2.5 rounded-xl border transition-all cursor-pointer ${
                  selected
                    ? 'bg-gradient-to-r from-sky-500/20 to-cyan-500/10 border-sky-400/40'
                    : isLight
                    ? 'bg-white/60 border-slate-200/60 hover:border-sky-300'
                    : 'bg-slate-900/40 border-slate-800/70 hover:border-slate-600/70'
                }`}
              >
                <div className="min-w-0 pr-2">
                  <div className="flex items-center gap-1.5">
                    <MapPin className="w-3.5 h-3.5 text-sky-400 shrink-0" />
                    <span className="font-medium text-sm truncate">{cityDisplayName(c, lang)}</span>
                    {c.elevation_m >= 1000 && (
                      <span className="text-[10px] px-1.5 rounded bg-amber-500/15 text-amber-400 tabular-nums">
                        {Math.round(c.elevation_m)}m
                      </span>
                    )}
                  </div>
                  <div className={`text-[11px] truncate mt-0.5 ${isLight ? 'text-slate-500' : 'text-slate-400'}`}>
                    {c.country_code} · {c.group_tag}
                  </div>
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  {cached ? (
                    <div className="flex items-center gap-1.5">
                      <WeatherIcon condition={cached.current.condition} className="w-4 h-4" />
                      <div className="text-right">
                        <div className="text-sm font-semibold tabular-nums leading-none">
                          {formatTemp(cached.current.temp_c, unit, 0)}
                        </div>
                        <div className="text-[10px] text-emerald-400 tabular-nums mt-0.5">
                          {Math.round(cached.current.consensus_score)}%
                        </div>
                      </div>
                    </div>
                  ) : (
                    <span className="text-[11px] text-slate-500">--</span>
                  )}

                  {/* Quick Reorder & Delete on hover */}
                  <div className="hidden group-hover:flex items-center gap-0.5 ml-0.5">
                    {groupFilter === 'ALL' && idx > 0 && (
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          moveCity(c.id, -1);
                        }}
                        className="p-0.5 rounded text-slate-400 hover:text-sky-300 cursor-pointer"
                      >
                        <ArrowUp className="w-3 h-3" />
                      </button>
                    )}
                    {groupFilter === 'ALL' && idx < filteredCities.length - 1 && (
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          moveCity(c.id, 1);
                        }}
                        className="p-0.5 rounded text-slate-400 hover:text-sky-300 cursor-pointer"
                      >
                        <ArrowDown className="w-3 h-3" />
                      </button>
                    )}
                    {cities.length > 1 && (
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          removeCity(c.id);
                        }}
                        title={lang === 'zh' ? '移除城市' : 'Remove city'}
                        className="p-0.5 rounded text-slate-400 hover:text-rose-400 cursor-pointer"
                      >
                        <Trash2 className="w-3 h-3" />
                      </button>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </div>

        <div className="px-3 py-2 border-t border-slate-700/30">
          <button
            onClick={() => setAboutOpen(true)}
            className="w-full flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-xl text-[11px] text-slate-400 hover:text-sky-300 hover:bg-slate-800/50 transition-colors cursor-pointer"
          >
            <Info className="w-3.5 h-3.5" />
            <span>{lang === 'zh' ? '关于与数据源致谢' : 'About & Data Sources'}</span>
          </button>
        </div>
      </aside>

      {/* Mobile / PWA 5-Tab Bottom Navigation with safe-area padding */}
      <nav
        className={`lg:hidden fixed bottom-0 inset-x-0 z-40 glass-panel border-t px-1 pt-1 pb-[max(0.45rem,env(safe-area-inset-bottom))] flex items-center justify-around ${
          isLight ? 'border-slate-200 text-slate-700' : 'border-slate-800 text-slate-200'
        }`}
      >
        {(
          [
            { id: 'cockpit', zh: '天气', en: 'Weather', icon: Gauge },
            { id: 'planner', zh: '出行', en: 'Trip', icon: CalendarCheck },
            { id: 'map', zh: '雷达', en: 'Radar', icon: Globe },
            { id: 'compare', zh: '对比', en: 'Compare', icon: Layers },
          ] as { id: ActiveView; zh: string; en: string; icon: React.FC<{ className?: string }> }[]
        ).map((item) => {
          const Icon = item.icon;
          const active = activeView === item.id;
          return (
            <button
              key={item.id}
              onClick={() => {
                hapticSelection();
                setActiveView(item.id);
              }}
              className={`flex-1 min-h-[44px] flex flex-col items-center justify-center gap-0.5 px-1 py-1 rounded-lg text-[10px] font-medium cursor-pointer ${
                active ? 'text-sky-400' : 'text-slate-400'
              }`}
            >
              <Icon className="w-4 h-4" />
              <span className="truncate">{lang === 'zh' ? item.zh : item.en}</span>
            </button>
          );
        })}
        <button
          onClick={() => {
            hapticSelection();
            setMoreOpen(true);
          }}
          className={`flex-1 min-h-[44px] flex flex-col items-center justify-center gap-0.5 px-1 py-1 rounded-lg text-[10px] font-medium cursor-pointer ${
            isMoreActive ? 'text-sky-400' : 'text-slate-400'
          }`}
        >
          <LayoutGrid className="w-4 h-4" />
          <span className="truncate">{lang === 'zh' ? '更多' : 'More'}</span>
        </button>
      </nav>

      <MobileMoreSheet
        open={moreOpen}
        onClose={() => setMoreOpen(false)}
        onOpenAbout={() => setAboutOpen(true)}
      />
      <AboutModal open={aboutOpen} onClose={() => setAboutOpen(false)} />
    </>
  );
};
