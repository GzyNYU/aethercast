import React from 'react';
import { Loader2, Plus, X } from 'lucide-react';
import type { FusedWeatherReport, Lang, UnitSystem } from '../../lib/types';
import { cityDisplayName, formatTemp, formatWind, formatWindDir } from '../../lib/units';
import { WeatherIcon } from '../WeatherIcon';

interface MapPinCardProps {
  pinLoading: boolean;
  pinReport: FusedWeatherReport | null;
  unit: UnitSystem;
  lang: Lang;
  onClose: () => void;
  onSaveCity: (city: FusedWeatherReport['city']) => void;
}

export const MapPinCard: React.FC<MapPinCardProps> = ({
  pinLoading,
  pinReport,
  unit,
  lang,
  onClose,
  onSaveCity,
}) => {
  if (!pinLoading && !pinReport) return null;
  return (
    <div className="absolute top-12 left-4 z-20 w-80 max-w-[calc(100%-2rem)] glass-panel rounded-2xl p-4 shadow-2xl border border-sky-400/35">
      {pinLoading ? (
        <div className="flex items-center gap-2.5 text-sm text-sky-300 py-4 justify-center">
          <Loader2 className="w-4 h-4 animate-spin" />
          {lang === 'zh' ? '正在查询坐标海拔与多源融合...' : 'Fetching elevation & running 6-source fusion...'}
        </div>
      ) : pinReport ? (
        <div className="space-y-3">
          <div className="flex items-start justify-between gap-2">
            <div>
              <div className="font-semibold text-sm">{cityDisplayName(pinReport.city, lang)}</div>
              <div className="text-[11px] text-slate-400 tabular-nums">
                {pinReport.city.lat.toFixed(3)}°, {pinReport.city.lon.toFixed(3)}° · {Math.round(pinReport.city.elevation_m)}m
              </div>
            </div>
            <button onClick={onClose} className="p-1 rounded-lg hover:bg-slate-700/50 text-slate-400 cursor-pointer">
              <X className="w-4 h-4" />
            </button>
          </div>
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-3">
              <WeatherIcon condition={pinReport.current.condition} className="w-10 h-10" />
              <div>
                <div className="text-2xl font-bold tabular-nums">{formatTemp(pinReport.current.temp_c, unit, 1)}</div>
                <div className="text-xs text-sky-400">
                  {lang === 'zh' ? pinReport.current.condition.label_zh : pinReport.current.condition.label_en}
                </div>
              </div>
            </div>
            <div className="text-right text-xs tabular-nums">
              <div className="text-emerald-400 font-semibold">
                {Math.round(pinReport.current.consensus_score)}% {lang === 'zh' ? '共识' : 'Cons.'}
              </div>
              <div className="text-slate-400">
                {pinReport.active_source_count} {lang === 'zh' ? '源在线' : 'sources'}
              </div>
            </div>
          </div>
          <div className="grid grid-cols-3 gap-2 text-[11px] pt-2 border-t border-slate-700/40 tabular-nums">
            <div>
              <div className="text-slate-400">P10–P90</div>
              <div className="font-medium">
                {formatTemp(pinReport.current.temp_p10, unit, 0)}~{formatTemp(pinReport.current.temp_p90, unit, 0)}
              </div>
            </div>
            <div>
              <div className="text-slate-400">{lang === 'zh' ? '风场' : 'Wind'}</div>
              <div className="font-medium">
                {formatWind(pinReport.current.wind_speed_ms, unit)} {formatWindDir(pinReport.current.wind_dir_deg, lang)}
              </div>
            </div>
            <div>
              <div className="text-slate-400">{lang === 'zh' ? '湿度' : 'RH'}</div>
              <div className="font-medium">{Math.round(pinReport.current.humidity_pct)}%</div>
            </div>
          </div>
          {pinReport.city.id.startsWith('pin-') && (
            <button
              onClick={() => onSaveCity(pinReport.city)}
              className="w-full py-2 rounded-xl bg-sky-500/20 hover:bg-sky-500/30 border border-sky-400/40 text-sky-300 text-xs font-medium flex items-center justify-center gap-1.5 cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" />
              {lang === 'zh' ? '将此坐标收藏到关注城市' : 'Save Pin to Watchlist'}
            </button>
          )}
        </div>
      ) : null}
    </div>
  );
};
