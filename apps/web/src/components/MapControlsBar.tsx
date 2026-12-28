import React from 'react';
import { Cloud, Radar, ShieldAlert, Wind } from 'lucide-react';
import type { AtmosphericLevel, City } from '../lib/types';
import { cityDisplayName } from '../lib/units';

export type BasemapMode = 'dark' | 'satellite' | 'light' | 'street';

interface MapControlsBarProps {
  basemapMode: BasemapMode;
  setBasemapMode: (m: BasemapMode) => void;
  level: AtmosphericLevel;
  setLevel: (l: AtmosphericLevel) => void;
  showRadar: boolean;
  setShowRadar: React.Dispatch<React.SetStateAction<boolean>>;
  showSatelliteIr: boolean;
  setShowSatelliteIr: React.Dispatch<React.SetStateAction<boolean>>;
  showWindParticles: boolean;
  setShowWindParticles: React.Dispatch<React.SetStateAction<boolean>>;
  showIsobars: boolean;
  setShowIsobars: React.Dispatch<React.SetStateAction<boolean>>;
  showThermal: boolean;
  setShowThermal: React.Dispatch<React.SetStateAction<boolean>>;
  showAlertPolygons: boolean;
  setShowAlertPolygons: React.Dispatch<React.SetStateAction<boolean>>;
  alertPolygonCount: number;
  hasSatelliteFrames: boolean;
  cities: City[];
  lang: 'zh' | 'en';
  onFlyToCity: (city: City) => void;
}

export const MapControlsBar: React.FC<MapControlsBarProps> = ({
  basemapMode,
  setBasemapMode,
  level,
  setLevel,
  showRadar,
  setShowRadar,
  showSatelliteIr,
  setShowSatelliteIr,
  showWindParticles,
  setShowWindParticles,
  showIsobars,
  setShowIsobars,
  showThermal,
  setShowThermal,
  showAlertPolygons,
  setShowAlertPolygons,
  alertPolygonCount,
  hasSatelliteFrames,
  cities,
  lang,
  onFlyToCity,
}) => (
  <div className="flex flex-wrap items-center gap-2 w-full xl:w-auto">
    <div className="flex items-center p-0.5 rounded-lg glass-card text-[11px]">
      {(
        [
          ['dark', '暗色', 'Dark'],
          ['satellite', '卫星', 'Satellite'],
          ['light', '浅色', 'Light'],
          ['street', '街道', 'Street'],
        ] as [BasemapMode, string, string][]
      ).map(([m, zh, en]) => (
        <button
          key={m}
          onClick={() => setBasemapMode(m)}
          className={`px-2 py-1 rounded-md font-medium cursor-pointer transition-colors ${
            basemapMode === m ? 'bg-sky-500 text-white' : 'text-slate-400 hover:text-slate-200'
          }`}
        >
          {lang === 'zh' ? zh : en}
        </button>
      ))}
    </div>

    <button
      onClick={() => setShowRadar((v) => !v)}
      className={`px-2.5 py-1 rounded-lg text-xs font-medium border flex items-center gap-1.5 cursor-pointer ${
        showRadar ? 'bg-sky-500/20 text-sky-300 border-sky-400/45' : 'glass-card text-slate-400'
      }`}
    >
      <Radar className="w-3.5 h-3.5" />
      {lang === 'zh' ? '降水雷达' : 'Radar'}
    </button>

    <button
      onClick={() => setShowSatelliteIr((v) => !v)}
      disabled={!hasSatelliteFrames}
      title={hasSatelliteFrames ? 'RainViewer Infrared Cloud Layer' : 'No satellite frames available'}
      className={`px-2.5 py-1 rounded-lg text-xs font-medium border flex items-center gap-1.5 cursor-pointer disabled:opacity-40 ${
        showSatelliteIr
          ? 'bg-slate-400/20 text-slate-100 border-slate-300/50'
          : 'glass-card text-slate-400'
      }`}
    >
      <Cloud className="w-3.5 h-3.5" />
      {lang === 'zh' ? '红外云图' : 'Sat IR'}
    </button>

    <button
      onClick={() => setShowWindParticles((v) => !v)}
      className={`px-2.5 py-1 rounded-lg text-xs font-medium border flex items-center gap-1.5 cursor-pointer ${
        showWindParticles
          ? 'bg-cyan-500/20 text-cyan-300 border-cyan-400/45'
          : 'glass-card text-slate-400'
      }`}
    >
      <Wind className="w-3.5 h-3.5" />
      {lang === 'zh' ? '风场流线' : 'Wind'}
    </button>

    <div className="flex items-center p-0.5 rounded-lg glass-card text-[11px]" role="group" aria-label="Atmospheric Level">
      {(
        [
          ['surface', '地面', 'Surface'],
          ['850hpa', '850hPa', '850 hPa'],
          ['500hpa', '500hPa', '500 hPa'],
        ] as [AtmosphericLevel, string, string][]
      ).map(([lvl, zh, en]) => (
        <button
          key={lvl}
          onClick={() => setLevel(lvl)}
          className={`px-2 py-1 rounded-md font-medium cursor-pointer transition-colors ${
            level === lvl ? 'bg-violet-500 text-white' : 'text-slate-400 hover:text-slate-200'
          }`}
        >
          {lang === 'zh' ? zh : en}
        </button>
      ))}
    </div>

    <button
      onClick={() => setShowIsobars((v) => !v)}
      className={`px-2.5 py-1 rounded-lg text-xs font-medium border cursor-pointer ${
        showIsobars
          ? 'bg-indigo-500/20 text-indigo-300 border-indigo-400/45'
          : 'glass-card text-slate-400'
      }`}
    >
      {lang === 'zh' ? '等压线' : 'Isobars'}
    </button>

    <button
      onClick={() => setShowThermal((v) => !v)}
      className={`px-2.5 py-1 rounded-lg text-xs font-medium border cursor-pointer ${
        showThermal
          ? 'bg-amber-500/20 text-amber-300 border-amber-400/45'
          : 'glass-card text-slate-400'
      }`}
    >
      {lang === 'zh' ? '气温场' : 'Thermal'}
    </button>

    <button
      onClick={() => setShowAlertPolygons((v) => !v)}
      className={`px-2.5 py-1 rounded-lg text-xs font-medium border flex items-center gap-1 cursor-pointer ${
        showAlertPolygons
          ? 'bg-rose-500/20 text-rose-300 border-rose-400/45'
          : 'glass-card text-slate-400'
      }`}
    >
      <ShieldAlert className="w-3.5 h-3.5" />
      {lang === 'zh' ? '预警区' : 'Alert Zones'}
      {alertPolygonCount > 0 && (
        <span className="ml-0.5 px-1.5 py-0 rounded-full text-[10px] bg-rose-500/35 text-rose-100 tabular-nums">
          {alertPolygonCount}
        </span>
      )}
    </button>

    <div className="flex flex-nowrap sm:flex-wrap items-center gap-1.5 overflow-x-auto pb-0.5 w-full sm:w-auto">
      {cities.slice(0, 6).map((c) => (
        <button
          key={c.id}
          onClick={() => onFlyToCity(c)}
          className="shrink-0 px-2.5 py-1 rounded-lg text-xs glass-card hover:border-sky-400/50 transition-colors cursor-pointer"
        >
          {cityDisplayName(c, lang)}
        </button>
      ))}
    </div>
  </div>
);
