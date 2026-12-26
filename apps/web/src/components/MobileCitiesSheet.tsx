import React, { useState } from 'react';
import { ArrowDown, ArrowUp, Loader2, LocateFixed, MapPin, Plus, Trash2 } from 'lucide-react';
import { transport } from '../lib/transport';
import { cityDisplayName, formatTemp } from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';
import { BottomSheet } from './BottomSheet';
import { WeatherIcon } from './WeatherIcon';

interface Props {
  open: boolean;
  onClose: () => void;
}

export const MobileCitiesSheet: React.FC<Props> = ({ open, onClose }) => {
  const {
    cities,
    activeCityId,
    reportCache,
    unit,
    lang,
    theme,
    selectCity,
    addAndSelectCity,
    reorderCities,
    removeCity,
    setSearchOpen,
  } = useWeatherStore();

  const [locating, setLocating] = useState(false);
  const [locError, setLocError] = useState<string | null>(null);
  const isLight = theme === 'light';

  const moveCity = (idx: number, delta: -1 | 1) => {
    const target = idx + delta;
    if (target < 0 || target >= cities.length) return;
    const next = [...cities];
    [next[idx], next[target]] = [next[target], next[idx]];
    reorderCities(next.map((c) => c.id));
  };

  const handleLocate = () => {
    if (!('geolocation' in navigator) || locating) {
      setLocError(
        lang === 'zh' ? '当前设备不支持定位功能' : 'Geolocation is not available on this device'
      );
      return;
    }
    setLocating(true);
    setLocError(null);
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
          onClose();
        } catch (err) {
          setLocError(err instanceof Error ? err.message : String(err));
        } finally {
          setLocating(false);
        }
      },
      (err) => {
        setLocating(false);
        if (err.code === 1) {
          setLocError(
            lang === 'zh'
              ? '未授予位置权限，请在系统「设置 → 隐私与安全性 → 定位服务」中开启。'
              : 'Location permission denied. Enable it in System Settings → Privacy → Location Services.'
          );
        } else {
          setLocError(
            lang === 'zh' ? '定位失败，请稍后重试或直接搜索城市。' : 'Unable to determine location.'
          );
        }
      },
      { timeout: 8000, enableHighAccuracy: false }
    );
  };

  return (
    <BottomSheet
      open={open}
      onClose={onClose}
      title={`${lang === 'zh' ? '管理关注城市' : 'Manage Cities'} (${cities.length})`}
    >
      <div className="space-y-3">
        {/* Top Action Row */}
        <div className="grid grid-cols-2 gap-2.5">
          <button
            onClick={handleLocate}
            disabled={locating}
            className="min-h-[42px] px-3 py-2 rounded-xl bg-cyan-500/18 border border-cyan-400/40 text-cyan-300 text-xs font-semibold flex items-center justify-center gap-1.5 cursor-pointer disabled:opacity-50"
          >
            {locating ? (
              <Loader2 className="w-4 h-4 animate-spin" />
            ) : (
              <LocateFixed className="w-4 h-4" />
            )}
            {lang === 'zh' ? '定位当前位置' : 'Locate Me'}
          </button>

          <button
            onClick={() => {
              onClose();
              setSearchOpen(true);
            }}
            className="min-h-[42px] px-3 py-2 rounded-xl bg-sky-500/18 border border-sky-400/40 text-sky-300 text-xs font-semibold flex items-center justify-center gap-1.5 cursor-pointer"
          >
            <Plus className="w-4 h-4" />
            {lang === 'zh' ? '添加城市' : 'Add City'}
          </button>
        </div>

        {locError && (
          <div className="px-3 py-2 rounded-xl bg-amber-500/12 border border-amber-500/35 text-xs text-amber-300 leading-relaxed">
            {locError}
          </div>
        )}

        {/* Saved Cities List with Reorder & Delete */}
        <div className="space-y-2 pt-1">
          {cities.map((c, idx) => {
            const selected = c.id === activeCityId;
            const cached = reportCache[c.id];
            return (
              <div
                key={c.id}
                onClick={() => {
                  selectCity(c.id);
                  onClose();
                }}
                className={`flex items-center justify-between gap-2 px-3 py-2.5 rounded-2xl border transition-all cursor-pointer ${
                  selected
                    ? 'bg-gradient-to-r from-sky-500/20 to-cyan-500/10 border-sky-400/45'
                    : isLight
                    ? 'bg-white/75 border-slate-200'
                    : 'bg-slate-900/55 border-slate-800'
                }`}
              >
                <div className="min-w-0 flex-1 flex items-center gap-2.5">
                  {cached ? (
                    <WeatherIcon condition={cached.current.condition} className="w-6 h-6 shrink-0" />
                  ) : (
                    <MapPin className="w-5 h-5 text-sky-400 shrink-0" />
                  )}
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="font-semibold text-sm truncate">{cityDisplayName(c, lang)}</span>
                      {c.elevation_m >= 1000 && (
                        <span className="text-[10px] px-1.5 rounded bg-amber-500/15 text-amber-400 tabular-nums shrink-0">
                          {Math.round(c.elevation_m)}m
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] text-slate-400 truncate tabular-nums">
                      {cached
                        ? `${formatTemp(cached.current.temp_c, unit, 1)} · ${lang === 'zh' ? '共识' : 'Cons.'} ${Math.round(cached.current.consensus_score)}%`
                        : `${c.country_code} · ${c.group_tag}`}
                    </div>
                  </div>
                </div>

                {/* Touch-friendly reorder & delete buttons */}
                <div className="flex items-center gap-0.5 shrink-0" onClick={(e) => e.stopPropagation()}>
                  <button
                    onClick={() => moveCity(idx, -1)}
                    disabled={idx === 0}
                    aria-label={lang === 'zh' ? '上移' : 'Move up'}
                    className="w-9 h-9 rounded-xl flex items-center justify-center text-slate-400 hover:bg-slate-700/40 hover:text-sky-300 disabled:opacity-25 cursor-pointer"
                  >
                    <ArrowUp className="w-4 h-4" />
                  </button>
                  <button
                    onClick={() => moveCity(idx, 1)}
                    disabled={idx === cities.length - 1}
                    aria-label={lang === 'zh' ? '下移' : 'Move down'}
                    className="w-9 h-9 rounded-xl flex items-center justify-center text-slate-400 hover:bg-slate-700/40 hover:text-sky-300 disabled:opacity-25 cursor-pointer"
                  >
                    <ArrowDown className="w-4 h-4" />
                  </button>
                  {cities.length > 1 && (
                    <button
                      onClick={() => removeCity(c.id)}
                      aria-label={lang === 'zh' ? '删除' : 'Remove'}
                      className="w-9 h-9 rounded-xl flex items-center justify-center text-slate-400 hover:bg-rose-500/15 hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </BottomSheet>
  );
};
