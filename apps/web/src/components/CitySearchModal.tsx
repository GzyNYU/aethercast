import React, { useEffect, useState } from 'react';
import { Loader2, MapPin, Plus, Search, X } from 'lucide-react';
import { transport } from '../lib/transport';
import type { City } from '../lib/types';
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

export const CitySearchModal: React.FC = () => {
  const { searchOpen, setSearchOpen, addAndSelectCity, lang, theme } = useWeatherStore();
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<City[]>([]);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!searchOpen) return;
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

  if (!searchOpen) return null;
  const isLight = theme === 'light';

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-[max(1rem,env(safe-area-inset-top))] sm:pt-24 px-4 bg-black/60 backdrop-blur-sm"
      onClick={() => setSearchOpen(false)}
    >
      <div
        className={`w-full max-w-lg rounded-2xl glass-panel border shadow-2xl overflow-hidden ${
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
            onKeyDown={(e) => {
              if (e.key === 'Enter') e.currentTarget.blur();
            }}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={
              lang === 'zh'
                ? '输入中文或英文城市名（如：杭州、成都、Paris、Sydney）...'
                : 'Search city in English or Chinese (e.g. Paris, Hangzhou, Denver)...'
            }
            className="flex-1 bg-transparent outline-none text-sm placeholder:text-slate-400"
          />
          {loading && <Loader2 className="w-4 h-4 animate-spin text-sky-400" />}
          <button
            onClick={() => setSearchOpen(false)}
            className="p-1 rounded-lg hover:bg-slate-700/40 text-slate-400 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="max-h-[48dvh] sm:max-h-96 overflow-y-auto p-3 space-y-1.5">
          {query.trim().length > 0 ? (
            results.length > 0 ? (
              results.map((c) => (
                <button
                  key={c.id}
                  onClick={() => addAndSelectCity(c)}
                  className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-left transition-colors cursor-pointer ${
                    isLight ? 'hover:bg-sky-50' : 'hover:bg-slate-800/70'
                  }`}
                >
                  <div>
                    <div className="flex items-center gap-2 font-medium text-sm">
                      <MapPin className="w-3.5 h-3.5 text-sky-400" />
                      <span>{c.name}</span>
                      {c.admin1 && <span className="text-xs text-slate-400">{c.admin1}</span>}
                    </div>
                    <div className="text-xs text-slate-400 mt-0.5 tabular-nums">
                      {c.country} ({c.country_code}) · {c.lat.toFixed(2)}°, {c.lon.toFixed(2)}° · {Math.round(c.elevation_m)}m · {c.timezone}
                    </div>
                  </div>
                  <Plus className="w-4 h-4 text-sky-400 shrink-0" />
                </button>
              ))
            ) : !loading ? (
              <div className="py-8 text-center text-sm text-slate-400">
                {lang === 'zh' ? '未找到匹配城市，请尝试不同拼写' : 'No matching cities found'}
              </div>
            ) : null
          ) : (
            <div>
              <div className="px-2 pb-2 text-xs font-medium text-slate-400">
                {lang === 'zh' ? '快速添加代表性气候城市' : 'Quick-Add Diverse Climate Cities'}
              </div>
              {QUICK_PICKS.map((c) => (
                <button
                  key={c.id}
                  onClick={() => addAndSelectCity(c)}
                  className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-left transition-colors cursor-pointer ${
                    isLight ? 'hover:bg-sky-50' : 'hover:bg-slate-800/70'
                  }`}
                >
                  <div>
                    <div className="text-sm font-medium">
                      {lang === 'zh' ? `${c.local_name} · ${c.name}` : `${c.name} (${c.country})`}
                    </div>
                    <div className="text-xs text-slate-400 tabular-nums">
                      {c.lat.toFixed(2)}°, {c.lon.toFixed(2)}° · {Math.round(c.elevation_m)}m
                    </div>
                  </div>
                  <Plus className="w-4 h-4 text-sky-400" />
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
