import React, { useEffect, useState } from 'react';
import {
  Compass,
  Loader2,
  Moon,
  Mountain,
  Plane,
  RefreshCw,
  Waves,
} from 'lucide-react';
import { HodographSvg } from '../components/pro/HodographSvg';
import { SkewTSoundingSvg } from '../components/pro/SkewTSoundingSvg';
import { transport } from '../lib/transport';
import type { ProAtmosphereReport } from '../lib/types';
import { formatTemp } from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';

type ProTab = 'aviation' | 'alpine' | 'stargazing' | 'marine';

const FLT_BADGE: Record<string, string> = {
  VFR: 'bg-emerald-500/20 text-emerald-300 border-emerald-400/40',
  MVFR: 'bg-sky-500/20 text-sky-300 border-sky-400/40',
  IFR: 'bg-amber-500/20 text-amber-300 border-amber-400/40',
  LIFR: 'bg-rose-500/20 text-rose-300 border-rose-400/40',
};


export const ProWorkbenchView: React.FC = () => {
  const { activeCityId, cities, lang, unit, theme } = useWeatherStore();
  const isLight = theme === 'light';
  const activeCity = cities.find((c) => c.id === activeCityId);

  const [tab, setTab] = useState<ProTab>('aviation');
  const [pro, setPro] = useState<ProAtmosphereReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = async () => {
    if (!activeCityId) return;
    setLoading(true);
    setError(null);
    try {
      const data = await transport.getProAtmosphere(activeCityId);
      setPro(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeCityId]);

  const tabs: { id: ProTab; zh: string; en: string; icon: React.FC<{ className?: string }> }[] = [
    { id: 'aviation', zh: '航空探空', en: 'Aviation & Sounding', icon: Plane },
    { id: 'alpine', zh: '户外高海拔', en: 'Alpine & Outdoor', icon: Mountain },
    { id: 'stargazing', zh: '观星与摄影', en: 'Stargazing & Photo', icon: Moon },
    { id: 'marine', zh: '航海与冲浪', en: 'Marine & Surf', icon: Waves },
  ];

  const cardCls = `glass-card rounded-2xl p-5 border ${isLight ? 'border-slate-200/80' : 'border-slate-800/70'}`;

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold flex items-center gap-2">
            <Compass className="w-5 h-5 text-cyan-400" />
            {lang === 'zh' ? '专业大气工作台' : 'Pro Atmospheric Workbench'}
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            {lang === 'zh'
              ? `${activeCity?.name ?? ''} · 垂直探空 (1000–300 hPa)、0°C 冻层、LCL 云底高、观星分层云量与海洋涌浪`
              : `${activeCity?.name ?? ''} · Vertical sounding (1000–300 hPa), 0°C freezing level, LCL ceiling, stargazing & marine swell`}
          </p>
        </div>
        <button
          onClick={load}
          disabled={loading}
          className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-semibold bg-cyan-500/15 text-cyan-300 border border-cyan-400/35 hover:bg-cyan-500/25 transition-colors cursor-pointer"
        >
          {loading ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <RefreshCw className="w-3.5 h-3.5" />}
          {lang === 'zh' ? '刷新廓线' : 'Refresh'}
        </button>
      </div>

      <div className="flex flex-wrap gap-2">
        {tabs.map((t) => {
          const Icon = t.icon;
          const active = tab === t.id;
          return (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className={`flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-semibold border transition-colors cursor-pointer ${
                active
                  ? 'bg-sky-500/20 text-sky-300 border-sky-400/45'
                  : isLight
                  ? 'bg-white/70 text-slate-600 border-slate-200 hover:bg-white'
                  : 'bg-slate-900/60 text-slate-300 border-slate-800 hover:border-slate-700'
              }`}
            >
              <Icon className="w-3.5 h-3.5" />
              {lang === 'zh' ? t.zh : t.en}
            </button>
          );
        })}
      </div>

      {error && (
        <div className="glass-card rounded-2xl p-4 border border-rose-500/35 text-rose-300 text-sm">
          {error}
        </div>
      )}

      {loading && !pro && (
        <div className={`${cardCls} h-56 flex items-center justify-center gap-2 text-slate-400 text-sm`}>
          <Loader2 className="w-4 h-4 animate-spin" />
          {lang === 'zh' ? '正在拉取高空探空与海洋数据…' : 'Fetching atmospheric sounding & marine feed…'}
        </div>
      )}

      {pro && (
        <>
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
            <div className={cardCls}>
              <div className="text-[11px] text-slate-400 uppercase tracking-wide">
                {lang === 'zh' ? '飞行条件等级' : 'Flight Category'}
              </div>
              <div className="mt-2 flex items-center gap-2">
                <span className={`px-2.5 py-1 rounded-lg text-sm font-bold border ${FLT_BADGE[pro.flight_category] ?? FLT_BADGE.VFR}`}>
                  {pro.flight_category}
                </span>
                <span className="text-xs text-slate-400 tabular-nums">
                  {(pro.visibility_m / 1000).toFixed(1)} km vis
                </span>
              </div>
            </div>
            <div className={cardCls}>
              <div className="text-[11px] text-slate-400 uppercase tracking-wide">
                {lang === 'zh' ? 'LCL 估算云底高' : 'LCL Cloud Base'}
              </div>
              <div className="mt-1 text-2xl font-bold tabular-nums">
                {Math.round(pro.lcl_cloud_base_m)} <span className="text-sm font-medium text-slate-400">m AGL</span>
              </div>
            </div>
            <div className={cardCls}>
              <div className="text-[11px] text-slate-400 uppercase tracking-wide">
                {lang === 'zh' ? '0°C 冻层海拔' : '0°C Freezing Level'}
              </div>
              <div className="mt-1 text-2xl font-bold tabular-nums text-sky-300">
                {Math.round(pro.freezing_level_m)} <span className="text-sm font-medium text-slate-400">m MSL</span>
              </div>
            </div>
            <div className={cardCls}>
              <div className="text-[11px] text-slate-400 uppercase tracking-wide">
                {lang === 'zh' ? '观星适宜指数' : 'Stargazing Score'}
              </div>
              <div className="mt-1 text-2xl font-bold tabular-nums text-emerald-300">
                {pro.stargazing_score.toFixed(0)}<span className="text-sm font-medium text-slate-400">/100</span>
              </div>
            </div>
          </div>

          {tab === 'aviation' && (
            <div className="grid grid-cols-1 xl:grid-cols-3 gap-4">
              <div className={`${cardCls} xl:col-span-2`}>
                <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
                  <div>
                    <h3 className="text-sm font-bold">
                      {lang === 'zh' ? '标准 Skew-T log-P 探空图（1000–300 hPa）' : 'Skew-T log-P Sounding (1000–300 hPa)'}
                    </h3>
                    <p className="text-[11px] text-slate-400">
                      {lang === 'zh'
                        ? '红线 = 气温 T · 绿虚线 = 露点 Td · 橙虚线 = 气块绝热上升 · 阴影 = CAPE · 右侧 = 风羽'
                        : 'Red T · Green dashed Td · Amber parcel ascent · CAPE shading · Wind barbs (NH)'}
                    </p>
                  </div>
                  <span className="px-2.5 py-1 rounded-lg text-xs font-semibold bg-amber-500/15 text-amber-300 border border-amber-400/30 tabular-nums">
                    CAPE {Math.round(pro.cape_j_kg)} J/kg
                  </span>
                </div>
                <SkewTSoundingSvg report={pro} lang={lang} />
                {pro.sounding_indices && (
                  <div className="mt-3 grid grid-cols-2 sm:grid-cols-4 gap-2 text-[11px] tabular-nums" data-testid="sounding-indices">
                    {[
                      { k: 'CIN', v: `${Math.round(pro.sounding_indices.cin_j_kg)} J/kg` },
                      {
                        k: 'LFC / EL',
                        v: `${pro.sounding_indices.lfc_hpa ? `${Math.round(pro.sounding_indices.lfc_hpa)}` : '—'} / ${pro.sounding_indices.el_hpa ? `${Math.round(pro.sounding_indices.el_hpa)}` : '—'} hPa`,
                      },
                      { k: 'Lifted Idx', v: `${pro.sounding_indices.lifted_index.toFixed(1)}°C` },
                      { k: 'K-Index', v: `${pro.sounding_indices.k_index.toFixed(1)}` },
                      { k: '0–1km Shear', v: `${pro.sounding_indices.shear_0_1km_ms.toFixed(1)} m/s` },
                      { k: '0–6km Shear', v: `${pro.sounding_indices.shear_0_6km_ms.toFixed(1)} m/s` },
                      { k: '0–3km SRH', v: `${Math.round(pro.sounding_indices.srh_0_3km_m2s2)} m²/s²` },
                      { k: 'Parcel CAPE', v: `${Math.round(pro.sounding_indices.cape_j_kg)} J/kg` },
                    ].map((it) => (
                      <div key={it.k} className="px-2.5 py-1.5 rounded-xl bg-slate-950/45 border border-slate-800/70">
                        <div className="text-[10px] text-slate-400">{it.k}</div>
                        <div className="font-semibold text-slate-100 mt-0.5">{it.v}</div>
                      </div>
                    ))}
                  </div>
                )}
              </div>
              <div className={cardCls}>
                <div className="mb-3">
                  <h3 className="text-sm font-bold">
                    {lang === 'zh' ? '0–6 km Hodograph 风矢端图' : '0–6 km Hodograph'}
                  </h3>
                  <p className="text-[11px] text-slate-400">
                    {lang === 'zh' ? '评估风切变强度与风暴组织化潜力' : 'Bulk wind shear & storm organization'}
                  </p>
                </div>
                <HodographSvg report={pro} lang={lang} />
              </div>
            </div>
          )}

          {tab === 'alpine' && (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div className={cardCls}>
                <h3 className="text-sm font-bold mb-3">
                  {lang === 'zh' ? '海拔递减温度估算（-6.5°C / 1000m）' : 'Summit Temperature Lapse Projections'}
                </h3>
                <div className="space-y-2.5 text-sm tabular-nums">
                  {[0, 500, 1000, 1500, 2000].map((gain) => {
                    const estElev = pro.elevation_m + gain;
                    const estTemp = pro.surface_temp_c - 0.0065 * gain;
                    const isBelow = estTemp <= 0;
                    return (
                      <div key={gain} className="flex items-center justify-between py-1.5 border-b border-slate-800/60">
                        <span className="text-slate-300">
                          {Math.round(estElev)} m MSL {gain > 0 ? `(+${gain}m)` : '(Base)'}
                        </span>
                        <span className={`font-bold ${isBelow ? 'text-sky-300' : 'text-amber-300'}`}>
                          {formatTemp(estTemp, unit, 1)} {isBelow ? '❄️' : ''}
                        </span>
                      </div>
                    );
                  })}
                </div>
              </div>
              <div className={cardCls}>
                <h3 className="text-sm font-bold mb-3">
                  {lang === 'zh' ? '对流与能见度评估' : 'Convection & Visibility Assessment'}
                </h3>
                <div className="space-y-3 text-sm">
                  <div className="flex justify-between">
                    <span className="text-slate-400">CAPE</span>
                    <span className="font-semibold tabular-nums">{Math.round(pro.cape_j_kg)} J/kg</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-slate-400">{lang === 'zh' ? '地表能见度' : 'Surface Visibility'}</span>
                    <span className="font-semibold tabular-nums">{(pro.visibility_m / 1000).toFixed(1)} km</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-slate-400">{lang === 'zh' ? '地表露点' : 'Surface Dew Point'}</span>
                    <span className="font-semibold tabular-nums">{formatTemp(pro.surface_dew_point_c, unit, 1)}</span>
                  </div>
                </div>
              </div>
            </div>
          )}

          {tab === 'stargazing' && (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div className={cardCls}>
                <h3 className="text-sm font-bold mb-4">
                  {lang === 'zh' ? '低 / 中 / 高三层云量分离' : 'Layered Cloud Cover Breakdown'}
                </h3>
                <div className="space-y-4">
                  {[
                    { label: lang === 'zh' ? '低云 (0–2 km)' : 'Low Clouds (0–2 km)', val: pro.cloud_low_pct, color: 'bg-rose-400' },
                    { label: lang === 'zh' ? '中云 (2–6 km)' : 'Mid Clouds (2–6 km)', val: pro.cloud_mid_pct, color: 'bg-amber-400' },
                    { label: lang === 'zh' ? '高云 (> 6 km)' : 'High Clouds (> 6 km)', val: pro.cloud_high_pct, color: 'bg-sky-400' },
                  ].map((c) => (
                    <div key={c.label}>
                      <div className="flex justify-between text-xs mb-1">
                        <span className="text-slate-300">{c.label}</span>
                        <span className="tabular-nums font-semibold">{Math.round(c.val)}%</span>
                      </div>
                      <div className="h-2.5 rounded-full bg-slate-800/80 overflow-hidden">
                        <div className={`h-full rounded-full ${c.color}`} style={{ width: `${Math.min(100, c.val)}%` }} />
                      </div>
                    </div>
                  ))}
                </div>
              </div>
              <div className={cardCls}>
                <h3 className="text-sm font-bold mb-3">
                  {lang === 'zh' ? '月相与光害窗口' : 'Lunar Illumination & Darkness Window'}
                </h3>
                <div className="text-4xl font-bold tabular-nums text-indigo-300 mt-4">
                  {pro.moon_illumination_pct.toFixed(0)}%
                </div>
                <p className="text-xs text-slate-400 mt-2">
                  {pro.moon_illumination_pct < 25
                    ? lang === 'zh'
                      ? '暗夜窗口极佳，非常适合银河/深空拍摄'
                      : 'Excellent dark-sky window for Milky Way & deep-sky imaging.'
                    : lang === 'zh'
                    ? '月光较亮，建议避开月升方向或拍摄月面/广角地景'
                    : 'Elevated moonlight — favor wide-field landscapes or lunar targets.'}
                </p>
              </div>
              <div className={`${cardCls} md:col-span-2`}>
                <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
                  <div>
                    <h3 className="text-sm font-bold">
                      {lang === 'zh' ? '空间天气与极光观测（NOAA SWPC 零密钥实况）' : 'Space Weather & Aurora Watch (NOAA SWPC)'}
                    </h3>
                    <p className="text-[11px] text-slate-400">
                      {pro.space_weather?.observed_at
                        ? `${lang === 'zh' ? '观测时间' : 'Observed'}: ${pro.space_weather.observed_at} UTC`
                        : lang === 'zh'
                        ? '实时行星 Kp 指数、太阳风速与当地纬度极光概率估算'
                        : 'Live planetary Kp index, solar wind & aurora probability'}
                    </p>
                  </div>
                  {pro.space_weather && (
                    <span
                      className={`px-2.5 py-1 rounded-lg text-xs font-bold border ${
                        pro.space_weather.kp_index >= 5
                          ? 'bg-emerald-500/20 text-emerald-300 border-emerald-400/40'
                          : 'bg-slate-800/80 text-slate-300 border-slate-700'
                      }`}
                    >
                      {pro.space_weather.geomagnetic_scale} · Kp {pro.space_weather.kp_index.toFixed(2)}
                    </span>
                  )}
                </div>
                {pro.space_weather ? (
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-4 text-sm tabular-nums">
                    <div>
                      <div className="text-xs text-slate-400">{lang === 'zh' ? 'Kp 指数 (0–9)' : 'Planetary Kp'}</div>
                      <div className="text-2xl font-bold text-emerald-300 mt-1">{pro.space_weather.kp_index.toFixed(2)}</div>
                      <div className="h-2 rounded-full bg-slate-800/80 overflow-hidden mt-1.5">
                        <div
                          className="h-full rounded-full bg-gradient-to-r from-emerald-400 via-amber-400 to-rose-500"
                          style={{ width: `${Math.min(100, (pro.space_weather.kp_index / 9) * 100)}%` }}
                        />
                      </div>
                    </div>
                    <div>
                      <div className="text-xs text-slate-400">{lang === 'zh' ? '太阳风速' : 'Solar Wind'}</div>
                      <div className="text-2xl font-bold text-sky-300 mt-1">
                        {pro.space_weather.solar_wind_kms != null ? `${Math.round(pro.space_weather.solar_wind_kms)} km/s` : '—'}
                      </div>
                    </div>
                    <div>
                      <div className="text-xs text-slate-400">{lang === 'zh' ? '本地极光概率' : 'Aurora Probability'}</div>
                      <div className="text-2xl font-bold text-violet-300 mt-1">{pro.space_weather.aurora_probability_pct.toFixed(1)}%</div>
                    </div>
                    <div>
                      <div className="text-xs text-slate-400">{lang === 'zh' ? '最低可见纬度' : 'Min Visible Lat'}</div>
                      <div className="text-2xl font-bold text-slate-200 mt-1">{pro.space_weather.min_aurora_lat_deg.toFixed(1)}°</div>
                    </div>
                  </div>
                ) : (
                  <div className="text-xs text-slate-400">
                    {lang === 'zh' ? '暂未获取 NOAA SWPC 空间天气数据' : 'NOAA SWPC space weather feed temporarily unavailable.'}
                  </div>
                )}
              </div>
            </div>
          )}

          {tab === 'marine' && (
            <div className={cardCls}>
              {pro.marine ? (
                <div className="grid grid-cols-2 md:grid-cols-4 gap-4 text-sm tabular-nums">
                  <div>
                    <div className="text-xs text-slate-400">{lang === 'zh' ? '有效浪高' : 'Significant Wave'}</div>
                    <div className="text-2xl font-bold text-cyan-300 mt-1">{pro.marine.wave_height_m.toFixed(2)} m</div>
                    <div className="text-xs text-slate-400">{pro.marine.wave_period_s.toFixed(1)}s · {Math.round(pro.marine.wave_direction_deg)}°</div>
                  </div>
                  <div>
                    <div className="text-xs text-slate-400">{lang === 'zh' ? '涌浪高度' : 'Swell Wave'}</div>
                    <div className="text-2xl font-bold text-sky-300 mt-1">{pro.marine.swell_height_m.toFixed(2)} m</div>
                    <div className="text-xs text-slate-400">{pro.marine.swell_period_s.toFixed(1)}s · {Math.round(pro.marine.swell_direction_deg)}°</div>
                  </div>
                  <div>
                    <div className="text-xs text-slate-400">{lang === 'zh' ? '海表温度' : 'Sea Surface Temp'}</div>
                    <div className="text-2xl font-bold text-emerald-300 mt-1">
                      {pro.marine.sea_surface_temp_c != null ? formatTemp(pro.marine.sea_surface_temp_c, unit, 1) : '—'}
                    </div>
                  </div>
                  <div>
                    <div className="text-xs text-slate-400">{lang === 'zh' ? '数据源' : 'Source'}</div>
                    <div className="text-sm font-semibold mt-2 text-slate-200">Open-Meteo Marine</div>
                    <div className="text-[11px] text-slate-400">Zero-key API</div>
                  </div>
                </div>
              ) : (
                <div className="py-10 text-center text-sm text-slate-400">
                  {lang === 'zh'
                    ? '当前坐标为内陆地区，无海浪/涌浪数据。搜索沿海城市（如伦敦、纽约、东京、悉尼）即可查看海洋预报。'
                    : 'No marine grid data at this inland coordinate. Switch to a coastal city (e.g. London, New York, Tokyo, Sydney) for wave & swell forecasts.'}
                </div>
              )}
            </div>
          )}
        </>
      )}
    </div>
  );
};
