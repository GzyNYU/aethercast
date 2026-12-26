import React from 'react';
import { Activity, ChevronRight, FlaskConical, Languages, Moon, Sun } from 'lucide-react';
import { runtimeLabel } from '../lib/platform';
import type { UnitSystem } from '../lib/types';
import { useWeatherStore } from '../store/useWeatherStore';
import { BottomSheet } from './BottomSheet';

interface Props {
  open: boolean;
  onClose: () => void;
}

export const MobileMoreSheet: React.FC<Props> = ({ open, onClose }) => {
  const { activeView, unit, lang, theme, setActiveView, setUnit, setLang, toggleTheme } = useWeatherStore();
  const isLight = theme === 'light';

  const navTo = (view: 'backtest' | 'telemetry') => {
    setActiveView(view);
    onClose();
  };

  return (
    <BottomSheet open={open} onClose={onClose} title={lang === 'zh' ? '更多功能与偏好设置' : 'More & Preferences'}>
      <div className="space-y-4">
        {/* Secondary Modules */}
        <div className="space-y-2">
          <button
            onClick={() => navTo('backtest')}
            className={`w-full flex items-center justify-between px-4 py-3.5 rounded-2xl border transition-colors cursor-pointer ${
              activeView === 'backtest'
                ? 'bg-sky-500/18 border-sky-400/40 text-sky-400'
                : isLight
                ? 'bg-white/70 border-slate-200 text-slate-800'
                : 'bg-slate-900/60 border-slate-800 text-slate-100'
            }`}
          >
            <div className="flex items-center gap-3">
              <div className="w-9 h-9 rounded-xl bg-violet-500/15 text-violet-400 flex items-center justify-center">
                <FlaskConical className="w-5 h-5" />
              </div>
              <div className="text-left">
                <div className="text-sm font-semibold">{lang === 'zh' ? '回测实验室' : 'Backtest Lab'}</div>
                <div className="text-[11px] text-slate-400">
                  {lang === 'zh' ? 'ERA5 实况验证、24h 谐波去偏与调权' : 'ERA5 verification & harmonic calibration'}
                </div>
              </div>
            </div>
            <ChevronRight className="w-4 h-4 text-slate-400" />
          </button>

          <button
            onClick={() => navTo('telemetry')}
            className={`w-full flex items-center justify-between px-4 py-3.5 rounded-2xl border transition-colors cursor-pointer ${
              activeView === 'telemetry'
                ? 'bg-sky-500/18 border-sky-400/40 text-sky-400'
                : isLight
                ? 'bg-white/70 border-slate-200 text-slate-800'
                : 'bg-slate-900/60 border-slate-800 text-slate-100'
            }`}
          >
            <div className="flex items-center gap-3">
              <div className="w-9 h-9 rounded-xl bg-cyan-500/15 text-cyan-400 flex items-center justify-center">
                <Activity className="w-5 h-5" />
              </div>
              <div className="text-left">
                <div className="text-sm font-semibold">{lang === 'zh' ? '观测与预警' : 'Telemetry & Alerts'}</div>
                <div className="text-[11px] text-slate-400">
                  {lang === 'zh' ? '9 源健康监控、自定义规则与密钥管理' : 'Provider health, rules & API keys'}
                </div>
              </div>
            </div>
            <ChevronRight className="w-4 h-4 text-slate-400" />
          </button>
        </div>

        {/* Preferences */}
        <div
          className={`rounded-2xl p-4 space-y-3.5 border ${
            isLight ? 'bg-white/60 border-slate-200' : 'bg-slate-950/45 border-slate-800/80'
          }`}
        >
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-slate-400">
              {lang === 'zh' ? '温度单位' : 'Temperature Unit'}
            </span>
            <div
              className={`inline-flex rounded-xl p-0.5 border text-xs ${
                isLight ? 'bg-slate-100 border-slate-300' : 'bg-slate-900 border-slate-800'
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
                  className={`px-3 py-1 rounded-lg font-medium tabular-nums cursor-pointer ${
                    unit === u ? 'bg-sky-500 text-white' : 'text-slate-400'
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-slate-400">
              {lang === 'zh' ? '界面语言' : 'Language'}
            </span>
            <button
              onClick={() => setLang(lang === 'zh' ? 'en' : 'zh')}
              className={`px-3 py-1.5 rounded-xl text-xs font-medium border flex items-center gap-1.5 cursor-pointer ${
                isLight
                  ? 'bg-white border-slate-300 text-slate-700'
                  : 'bg-slate-900 border-slate-700 text-slate-200'
              }`}
            >
              <Languages className="w-3.5 h-3.5 text-cyan-400" />
              {lang === 'zh' ? 'Switch to English' : '切换为中文'}
            </button>
          </div>

          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-slate-400">
              {lang === 'zh' ? '外观主题' : 'Appearance'}
            </span>
            <button
              onClick={toggleTheme}
              className={`px-3 py-1.5 rounded-xl text-xs font-medium border flex items-center gap-1.5 cursor-pointer ${
                isLight
                  ? 'bg-white border-slate-300 text-amber-600'
                  : 'bg-slate-900 border-slate-700 text-indigo-300'
              }`}
            >
              {theme === 'dark' ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />}
              {theme === 'dark' ? (lang === 'zh' ? '深色模式' : 'Dark') : lang === 'zh' ? '浅色模式' : 'Light'}
            </button>
          </div>
        </div>

        {/* Footer Version Badge */}
        <div className="text-center text-[11px] text-slate-500 pt-1">
          AetherCast v2.2 · {runtimeLabel()}
        </div>
      </div>
    </BottomSheet>
  );
};
