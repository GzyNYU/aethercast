import React, { useEffect, useState } from 'react';
import { DownloadCloud, Loader2, ShieldCheck, Sparkles, X } from 'lucide-react';
import { useSwipeToDismiss } from '../lib/gestures';
import { isTauri, isMobileUA, runtimeLabel } from '../lib/platform';
import { transport, type UpdateCheckResult } from '../lib/transport';
import { useWeatherStore } from '../store/useWeatherStore';

interface Props {
  open: boolean;
  onClose: () => void;
}

const DATA_SOURCES: { name: string; license: string; noteZh: string; noteEn: string }[] = [
  {
    name: 'Open-Meteo',
    license: 'CC-BY 4.0',
    noteZh: 'ECMWF IFS、ECMWF AIFS (AI)、NOAA GFS、DWD ICON、JMA、CMC GEM、ERA5 历史真值、AQI/花粉、地理编码与海拔',
    noteEn: 'ECMWF IFS, ECMWF AIFS (AI), NOAA GFS, DWD ICON, JMA, CMC GEM, ERA5 archive, AQI/pollen, geocoding & elevation',
  },
  {
    name: 'MET Norway',
    license: 'CC-BY 4.0',
    noteZh: 'Locationforecast 2.0（支持 If-Modified-Since / 304 省流缓存）',
    noteEn: 'Locationforecast 2.0 with conditional 304 caching',
  },
  {
    name: 'RainViewer',
    license: 'Public Free Tier',
    noteZh: '全球实时降水雷达回波瓦片（z=0–7 平滑超采样）',
    noteEn: 'Global precipitation radar tiles (z=0–7 overzoomed)',
  },
  {
    name: 'Esri ArcGIS & OpenStreetMap',
    license: 'Esri / ODbL',
    noteZh: '暗色 / 浅色 / 卫星 / 街道免 Key 全球底图',
    noteEn: 'Zero-key Dark, Light, Satellite & Street basemaps',
  },
  {
    name: 'NOAA / NWS & Aviation Weather',
    license: 'Public Domain',
    noteZh: '官方极端气象预警与机场 METAR 地面站实况',
    noteEn: 'Official severe weather alerts & airport METAR observations',
  },
];

export const AboutModal: React.FC<Props> = ({ open, onClose }) => {
  const { lang, theme } = useWeatherStore();
  const { handlers, style } = useSwipeToDismiss(onClose);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const canCheckUpdate = isTauri() && !isMobileUA();

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    setUpdateError(null);
    try {
      const res = await transport.checkForUpdate();
      setUpdateInfo(res);
    } catch (e) {
      setUpdateError(e instanceof Error ? e.message : String(e));
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleInstallUpdate = async () => {
    setInstallingUpdate(true);
    setUpdateError(null);
    try {
      await transport.installUpdate();
    } catch (e) {
      setUpdateError(e instanceof Error ? e.message : String(e));
      setInstallingUpdate(false);
    }
  };

  useEffect(() => {
    if (!open) return;
    const prev = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => {
      document.body.style.overflow = prev;
      window.removeEventListener('keydown', onKey);
    };
  }, [open, onClose]);

  if (!open) return null;
  const isLight = theme === 'light';

  return (
    <div
      className="fixed inset-0 z-50 bg-black/60 backdrop-blur-xs flex items-end sm:items-center justify-center sm:p-4"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
    >
      <div
        className={`w-full sm:max-w-lg max-h-[88vh] overflow-y-auto glass-panel rounded-t-3xl sm:rounded-3xl border-t sm:border p-5 pb-[max(1.25rem,env(safe-area-inset-bottom))] shadow-2xl space-y-4 ${
          isLight ? 'border-slate-300 text-slate-900' : 'border-slate-700/70 text-slate-100'
        }`}
        style={style}
        onClick={(e) => e.stopPropagation()}
        {...handlers}
      >
        <div className="sm:hidden flex justify-center -mt-2 pb-1">
          <div className="w-10 h-1 rounded-full bg-slate-500/50" />
        </div>

        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3">
            <img
              src={`${import.meta.env.BASE_URL}icon-192.png`}
              alt="AetherCast"
              className="w-12 h-12 rounded-2xl shadow-lg shadow-cyan-500/20 shrink-0"
            />
            <div>
              <h3 className="text-lg font-bold leading-tight">AetherCast v4.1.0</h3>
              <p className="text-xs text-slate-400 mt-0.5">
                {runtimeLabel()} · MIT Open-Source Edition
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            aria-label="Close"
            className="p-1.5 rounded-xl text-slate-400 hover:bg-slate-700/40 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="rounded-2xl p-3.5 bg-emerald-500/10 border border-emerald-500/30 flex items-start gap-2.5 text-xs">
          <ShieldCheck className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
          <div className="space-y-0.5">
            <div className="font-semibold text-emerald-300">
              {lang === 'zh' ? '纯端侧隐私承诺 · 零追踪、零账号' : 'Local-First Privacy · Zero Tracking'}
            </div>
            <p className="text-slate-300 leading-relaxed">
              {lang === 'zh'
                ? '全部 7 源气象融合（含 ECMWF AIFS AI 大模型）、SQLite 离线缓存与可选密钥均仅在本地设备运行与存储；位置信息仅用于查询当前点天气，绝不上传至任何第三方统计平台。'
                : 'All 7-source fusion (incl. ECMWF AIFS AI), SQLite cache & optional API keys stay strictly on your device. Location is used solely for weather lookups with zero analytics or tracking.'}
            </p>
          </div>
        </div>

        <div className="space-y-2">
          <div className="text-xs font-semibold text-slate-400 flex items-center gap-1.5">
            <Sparkles className="w-3.5 h-3.5 text-sky-400" />
            {lang === 'zh' ? '数据源致谢与许可（免费非商用）' : 'Data Sources & Attributions'}
          </div>
          <div className="space-y-1.5">
            {DATA_SOURCES.map((src) => (
              <div
                key={src.name}
                className={`rounded-xl px-3 py-2 border text-xs ${
                  isLight ? 'bg-white/75 border-slate-200' : 'bg-slate-900/55 border-slate-800'
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="font-semibold">{src.name}</span>
                  <span className="text-[10px] px-1.5 py-0.5 rounded bg-sky-500/15 text-sky-300 font-mono">
                    {src.license}
                  </span>
                </div>
                <p className="text-[11px] text-slate-400 mt-0.5 leading-relaxed">
                  {lang === 'zh' ? src.noteZh : src.noteEn}
                </p>
              </div>
            ))}
          </div>
        </div>

        {canCheckUpdate && (
          <div className="rounded-2xl p-3 bg-sky-500/10 border border-sky-500/30 flex flex-wrap items-center justify-between gap-2 text-xs">
            <div className="space-y-0.5 min-w-0">
              <div className="font-semibold text-sky-300 flex items-center gap-1.5">
                <DownloadCloud className="w-3.5 h-3.5" />
                {lang === 'zh' ? '应用内自动更新' : 'In-App Auto-Updater'}
              </div>
              {updateError ? (
                <div className="text-[11px] text-rose-300 truncate">{updateError}</div>
              ) : updateInfo?.available ? (
                <div className="text-[11px] text-emerald-300">
                  {lang === 'zh'
                    ? `发现新版本 v${updateInfo.version}（当前 v${updateInfo.current_version}）`
                    : `New version v${updateInfo.version} available (current v${updateInfo.current_version})`}
                </div>
              ) : updateInfo ? (
                <div className="text-[11px] text-slate-300">
                  {lang === 'zh'
                    ? `已是最新版本 v${updateInfo.current_version}`
                    : `Up to date on v${updateInfo.current_version}`}
                </div>
              ) : (
                <div className="text-[11px] text-slate-400">
                  {lang === 'zh' ? '通过 Ed25519 签名验证 GitHub Releases' : 'Checks Ed25519-signed GitHub Releases'}
                </div>
              )}
            </div>
            {updateInfo?.available ? (
              <button
                onClick={handleInstallUpdate}
                disabled={installingUpdate}
                className="px-3 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-white font-semibold cursor-pointer disabled:opacity-50 inline-flex items-center gap-1.5"
              >
                {installingUpdate && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                {lang === 'zh' ? '更新并重启' : 'Update & Restart'}
              </button>
            ) : (
              <button
                onClick={handleCheckUpdate}
                disabled={checkingUpdate}
                className="px-3 py-1.5 rounded-xl bg-sky-500/20 hover:bg-sky-500/30 border border-sky-400/40 text-sky-200 font-medium cursor-pointer disabled:opacity-50 inline-flex items-center gap-1.5"
              >
                {checkingUpdate && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                {lang === 'zh' ? '检查更新' : 'Check for Updates'}
              </button>
            )}
          </div>
        )}

        <p className="text-[11px] text-center text-slate-500 pt-1">
          © 2026 AetherCast Contributors · Licensed under MIT
        </p>
      </div>
    </div>
  );
};
