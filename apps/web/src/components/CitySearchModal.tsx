import React, { useEffect, useMemo, useState } from 'react';
import {
  Activity,
  BarChart3,
  BookOpen,
  Calendar,
  Compass,
  Gauge,
  HelpCircle,
  Languages,
  Loader2,
  Map as MapIcon,
  MapPin,
  Moon,
  Plus,
  RefreshCw,
  Search,
  Sparkles,
  Sun,
  X,
} from 'lucide-react';
import { isDemoMode } from '../lib/demoTransport';
import { runtimeKind } from '../lib/platform';
import { transport } from '../lib/transport';
import type { ActiveView, City, UnitSystem } from '../lib/types';
import { useWeatherStore } from '../store/useWeatherStore';

const QUICK_PICKS: City[] = [
  {
    id: 'preset-shenzhen',
    name: 'Shenzhen',
    local_name: '深圳',
    country: 'China',
    country_code: 'CN',
    admin1: 'Guangdong',
    lat: 22.5431,
    lon: 114.0579,
    elevation_m: 18,
    timezone: 'Asia/Shanghai',
    group_tag: 'China',
    sort_order: 10,
  },
  {
    id: 'preset-chengdu',
    name: 'Chengdu',
    local_name: '成都',
    country: 'China',
    country_code: 'CN',
    admin1: 'Sichuan',
    lat: 30.5728,
    lon: 104.0668,
    elevation_m: 500,
    timezone: 'Asia/Shanghai',
    group_tag: 'China',
    sort_order: 11,
  },
  {
    id: 'preset-zurich',
    name: 'Zurich',
    local_name: '苏黎世',
    country: 'Switzerland',
    country_code: 'CH',
    admin1: 'Zurich',
    lat: 47.3769,
    lon: 8.5417,
    elevation_m: 408,
    timezone: 'Europe/Zurich',
    group_tag: 'Global',
    sort_order: 12,
  },
  {
    id: 'preset-singapore',
    name: 'Singapore',
    local_name: '新加坡',
    country: 'Singapore',
    country_code: 'SG',
    admin1: 'Central',
    lat: 1.3521,
    lon: 103.8198,
    elevation_m: 15,
    timezone: 'Asia/Singapore',
    group_tag: 'Global',
    sort_order: 13,
  },
  {
    id: 'preset-denver',
    name: 'Denver',
    local_name: '丹佛',
    country: 'United States',
    country_code: 'US',
    admin1: 'Colorado',
    lat: 39.7392,
    lon: -104.9903,
    elevation_m: 1609,
    timezone: 'America/Denver',
    group_tag: 'Plateau',
    sort_order: 14,
  },
];

interface PaletteAction {
  id: string;
  labelEn: string;
  labelZh: string;
  keywords: string;
  shortcut?: string;
  icon: React.ReactNode;
  run: () => void;
}

type PaletteItem =
  | { kind: 'action'; key: string; action: PaletteAction }
  | { kind: 'city'; key: string; city: City; isQuickPick: boolean };

interface CitySearchModalProps {
  onOpenShortcuts?: () => void;
}

export const CitySearchModal: React.FC<CitySearchModalProps> = ({ onOpenShortcuts }) => {
  const {
    searchOpen,
    setSearchOpen,
    addAndSelectCity,
    setActiveView,
    toggleTheme,
    unit,
    setUnit,
    lang,
    setLang,
    refreshActiveCity,
    theme,
  } = useWeatherStore();

  const [query, setQuery] = useState('');
  const [results, setResults] = useState<City[]>([]);
  const [loading, setLoading] = useState(false);
  const [activeIndex, setActiveIndex] = useState(0);

  useEffect(() => {
    if (!searchOpen) {
      setQuery('');
      setResults([]);
      setActiveIndex(0);
      return;
    }
    const q = query.trim();
    if (q.length < 1) {
      setResults([]);
      return;
    }
    const timer = setTimeout(async () => {
      setLoading(true);
      try {
        const res = await transport.searchCities(q, lang);
        setResults(res);
      } catch {
        setResults([]);
      } finally {
        setLoading(false);
      }
    }, 280);
    return () => clearTimeout(timer);
  }, [query, lang, searchOpen]);

  const actions = useMemo<PaletteAction[]>(() => {
    const go = (view: ActiveView) => () => {
      setActiveView(view);
      setSearchOpen(false);
    };
    const nextUnit: UnitSystem =
      unit === 'metric' ? 'imperial' : unit === 'imperial' ? 'scientific' : 'metric';
    const list: PaletteAction[] = [
      {
        id: 'view-cockpit',
        labelEn: 'Go to Fusion Cockpit',
        labelZh: '切换到融合驾驶舱',
        keywords: 'cockpit home forecast fusion 1 首页 驾驶舱',
        shortcut: '1',
        icon: <Compass className="w-4 h-4 text-sky-400" />,
        run: go('cockpit'),
      },
      {
        id: 'view-map',
        labelEn: 'Go to Radar & Wind Field',
        labelZh: '切换到雷达与风场地图',
        keywords: 'radar map wind field 850 500 2 雷达 地图 风场',
        shortcut: '2',
        icon: <MapIcon className="w-4 h-4 text-cyan-400" />,
        run: go('map'),
      },
      {
        id: 'view-compare',
        labelEn: 'Go to Multi-City Compare',
        labelZh: '切换到多城市对比',
        keywords: 'compare cities matrix 3 对比',
        shortcut: '3',
        icon: <BarChart3 className="w-4 h-4 text-indigo-400" />,
        run: go('compare'),
      },
      {
        id: 'view-backtest',
        labelEn: 'Go to ERA5 Backtest Lab',
        labelZh: '切换到 ERA5 回测实验室',
        keywords: 'backtest era5 mae accuracy 4 回测',
        shortcut: '4',
        icon: <Activity className="w-4 h-4 text-emerald-400" />,
        run: go('backtest'),
      },
      {
        id: 'view-planner',
        labelEn: 'Go to Trip Planner & Best Windows',
        labelZh: '切换到出行规划与最佳窗口',
        keywords: 'trip planner window hiking route 5 出行 规划 窗口',
        shortcut: '5',
        icon: <Calendar className="w-4 h-4 text-amber-400" />,
        run: go('planner'),
      },
      {
        id: 'view-pro',
        labelEn: 'Go to Pro Atmospheric Lab',
        labelZh: '切换到专业大气实验室',
        keywords: 'pro skew-t sounding cape marine aurora 6 专业 探空',
        shortcut: '6',
        icon: <Sparkles className="w-4 h-4 text-violet-400" />,
        run: go('pro'),
      },
      {
        id: 'view-telemetry',
        labelEn: 'Go to Telemetry & Settings',
        labelZh: '切换到遥测观测与设置',
        keywords: 'telemetry settings api key webhook pws ics 7 设置 遥测',
        shortcut: '7',
        icon: <Gauge className="w-4 h-4 text-slate-300" />,
        run: go('telemetry'),
      },
      {
        id: 'toggle-theme',
        labelEn: `Switch to ${theme === 'dark' ? 'Light' : 'Dark'} Theme`,
        labelZh: `切换为${theme === 'dark' ? '浅色' : '深色'}主题`,
        keywords: 'theme dark light mode 主题 深色 浅色',
        icon:
          theme === 'dark' ? (
            <Sun className="w-4 h-4 text-amber-400" />
          ) : (
            <Moon className="w-4 h-4 text-indigo-400" />
          ),
        run: () => {
          toggleTheme();
          setSearchOpen(false);
        },
      },
      {
        id: 'cycle-unit',
        labelEn: `Cycle Units → ${nextUnit}`,
        labelZh: `切换单位 → ${nextUnit}`,
        keywords: 'unit metric imperial scientific c f k 单位',
        icon: <Gauge className="w-4 h-4 text-cyan-400" />,
        run: () => {
          setUnit(nextUnit);
          setSearchOpen(false);
        },
      },
      {
        id: 'toggle-lang',
        labelEn: `Switch Language → ${lang === 'zh' ? 'English' : '中文'}`,
        labelZh: `切换语言 → ${lang === 'zh' ? 'English' : '中文'}`,
        keywords: 'language zh en chinese english 语言 中文 英文',
        icon: <Languages className="w-4 h-4 text-sky-400" />,
        run: () => {
          setLang(lang === 'zh' ? 'en' : 'zh');
          setSearchOpen(false);
        },
      },
      {
        id: 'refresh-forecast',
        labelEn: 'Force Refresh Active Forecast',
        labelZh: '强制刷新当前城市预报',
        keywords: 'refresh reload fetch r 刷新',
        shortcut: 'R',
        icon: <RefreshCw className="w-4 h-4 text-emerald-400" />,
        run: () => {
          refreshActiveCity();
          setSearchOpen(false);
        },
      },
    ];
    if (onOpenShortcuts) {
      list.push({
        id: 'open-shortcuts',
        labelEn: 'Open Keyboard Shortcuts',
        labelZh: '打开键盘快捷键面板',
        keywords: 'shortcuts help keys ? 快捷键 帮助',
        shortcut: '?',
        icon: <HelpCircle className="w-4 h-4 text-slate-300" />,
        run: () => {
          setSearchOpen(false);
          onOpenShortcuts();
        },
      });
    }
    if (runtimeKind() === 'web' && !isDemoMode()) {
      list.push({
        id: 'open-api-docs',
        labelEn: 'Open Interactive API Docs (/api/docs)',
        labelZh: '打开交互式 API 文档 (/api/docs)',
        keywords: 'api openapi docs swagger 文档',
        icon: <BookOpen className="w-4 h-4 text-emerald-400" />,
        run: () => {
          setSearchOpen(false);
          window.open('/api/docs', '_blank', 'noopener,noreferrer');
        },
      });
    }
    return list;
  }, [
    lang,
    onOpenShortcuts,
    refreshActiveCity,
    setActiveView,
    setLang,
    setSearchOpen,
    setUnit,
    theme,
    toggleTheme,
    unit,
  ]);

  const items = useMemo<PaletteItem[]>(() => {
    const q = query.trim().toLowerCase();
    const matchedActions = actions.filter(
      (a) =>
        !q ||
        a.labelEn.toLowerCase().includes(q) ||
        a.labelZh.toLowerCase().includes(q) ||
        a.keywords.toLowerCase().includes(q)
    );
    const cityItems: PaletteItem[] = q
      ? results.map((city) => ({ kind: 'city', key: `city-${city.id}`, city, isQuickPick: false }))
      : QUICK_PICKS.map((city) => ({
          kind: 'city',
          key: `pick-${city.id}`,
          city,
          isQuickPick: true,
        }));
    const actionItems: PaletteItem[] = matchedActions.map((action) => ({
      kind: 'action',
      key: `act-${action.id}`,
      action,
    }));
    return q ? [...actionItems, ...cityItems] : [...cityItems, ...actionItems];
  }, [actions, query, results]);

  useEffect(() => {
    setActiveIndex(0);
  }, [items.length, query]);

  if (!searchOpen) return null;
  const isLight = theme === 'light';

  const executeItem = (item: PaletteItem | undefined) => {
    if (!item) return;
    if (item.kind === 'action') {
      item.action.run();
    } else {
      addAndSelectCity(item.city);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (items.length > 0) setActiveIndex((i) => (i + 1) % items.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (items.length > 0) setActiveIndex((i) => (i - 1 + items.length) % items.length);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (items[activeIndex]) {
        executeItem(items[activeIndex]);
      } else {
        e.currentTarget.blur();
      }
    } else if (e.key === 'Escape') {
      setSearchOpen(false);
    }
  };

  return (
    <div
      data-testid="command-palette"
      className="fixed inset-0 z-50 flex items-start justify-center pt-[max(1rem,env(safe-area-inset-top))] sm:pt-20 px-4 bg-black/60 backdrop-blur-sm"
      onClick={() => setSearchOpen(false)}
    >
      <div
        className={`w-full max-w-xl rounded-2xl glass-panel border shadow-2xl overflow-hidden ${
          isLight ? 'border-slate-300 text-slate-900' : 'border-slate-700/80 text-slate-100'
        }`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-3 px-4 py-3.5 border-b border-slate-700/40">
          <Search className="w-5 h-5 text-sky-400 shrink-0" />
          <input
            autoFocus
            enterKeyHint="search"
            autoCorrect="off"
            value={query}
            onKeyDown={handleKeyDown}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={
              lang === 'zh'
                ? '搜索全球城市或执行指令（如：Paris、探空、浅色主题、刷新）...'
                : 'Search cities or run commands (e.g. Paris, Pro Lab, theme, refresh)...'
            }
            className="flex-1 bg-transparent outline-none text-sm placeholder:text-slate-400"
          />
          {loading && <Loader2 className="w-4 h-4 animate-spin text-sky-400" />}
          <kbd className="hidden sm:inline-block px-1.5 py-0.5 text-[10px] font-mono rounded bg-slate-800/70 text-slate-400 border border-slate-700">
            ↑↓↵
          </kbd>
          <button
            onClick={() => setSearchOpen(false)}
            className="p-1 rounded-lg hover:bg-slate-700/40 text-slate-400 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="max-h-[56dvh] sm:max-h-[28rem] overflow-y-auto p-3 space-y-1">
          {items.length > 0 ? (
            items.map((item, idx) => {
              const selected = idx === activeIndex;
              if (item.kind === 'action') {
                return (
                  <button
                    key={item.key}
                    type="button"
                    onMouseEnter={() => setActiveIndex(idx)}
                    onClick={() => executeItem(item)}
                    className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-left transition-colors cursor-pointer ${
                      selected
                        ? isLight
                          ? 'bg-sky-100 text-slate-900'
                          : 'bg-sky-500/20 text-slate-100'
                        : isLight
                        ? 'hover:bg-sky-50'
                        : 'hover:bg-slate-800/70'
                    }`}
                  >
                    <span className="flex items-center gap-2.5 text-sm font-medium">
                      {item.action.icon}
                      {lang === 'zh' ? item.action.labelZh : item.action.labelEn}
                    </span>
                    {item.action.shortcut ? (
                      <kbd className="px-1.5 py-0.5 rounded text-[10px] font-mono bg-slate-800/70 text-slate-300 border border-slate-700">
                        {item.action.shortcut}
                      </kbd>
                    ) : (
                      <span className="text-[10px] uppercase tracking-wide text-slate-400">
                        {lang === 'zh' ? '指令' : 'Action'}
                      </span>
                    )}
                  </button>
                );
              }

              const c = item.city;
              return (
                <button
                  key={item.key}
                  type="button"
                  onMouseEnter={() => setActiveIndex(idx)}
                  onClick={() => executeItem(item)}
                  className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-left transition-colors cursor-pointer ${
                    selected
                      ? isLight
                        ? 'bg-sky-100 text-slate-900'
                        : 'bg-sky-500/20 text-slate-100'
                      : isLight
                      ? 'hover:bg-sky-50'
                      : 'hover:bg-slate-800/70'
                  }`}
                >
                  <div>
                    <div className="flex items-center gap-2 font-medium text-sm">
                      <MapPin className="w-3.5 h-3.5 text-sky-400" />
                      <span>
                        {item.isQuickPick && lang === 'zh' && c.local_name
                          ? `${c.local_name} · ${c.name}`
                          : c.name}
                      </span>
                      {c.admin1 && !item.isQuickPick && (
                        <span className="text-xs text-slate-400">{c.admin1}</span>
                      )}
                    </div>
                    <div className="text-xs text-slate-400 mt-0.5 tabular-nums">
                      {c.country} ({c.country_code}) · {c.lat.toFixed(2)}°, {c.lon.toFixed(2)}° ·{' '}
                      {Math.round(c.elevation_m)}m
                    </div>
                  </div>
                  <Plus className="w-4 h-4 text-sky-400 shrink-0" />
                </button>
              );
            })
          ) : !loading ? (
            <div className="py-8 text-center text-sm text-slate-400">
              {lang === 'zh' ? '未找到匹配城市或指令' : 'No matching cities or commands found'}
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
};
