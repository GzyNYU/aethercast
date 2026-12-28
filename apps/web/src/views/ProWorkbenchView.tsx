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

const SoundingSvg: React.FC<{ report: ProAtmosphereReport; lang: 'zh' | 'en' }> = ({ report, lang }) => {
  const levels = report.sounding;
  if (levels.length < 2) {
    return (
      <div className="h-64 flex items-center justify-center text-sm text-slate-400">
        {lang === 'zh' ? '暂无垂直探空廓线数据' : 'Vertical sounding unavailable'}
      </div>
    );
  }
  const w = 640;
  const h = 290;
  const padL = 62;
  const padR = 28;
  const padT = 22;
  const padB = 34;

  const allT = levels.flatMap((l) => [l.temp_c, l.dew_point_c]);
  const minT = Math.min(-55, Math.floor(Math.min(...allT) / 10) * 10);
  const maxT = Math.max(25, Math.ceil(Math.max(...allT) / 10) * 10);
  const minP = 300;
  const maxP = 1000;

  const tx = (t: number) => padL + ((t - minT) / Math.max(1, maxT - minT)) * (w - padL - padR);
  const py = (p: number) => padT + ((Math.log(maxP) - Math.log(p)) / (Math.log(maxP) - Math.log(minP))) * (h - padT - padB);

  const tPath = levels
    .map((l, i) => `${i === 0 ? 'M' : 'L'} ${tx(l.temp_c).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`)
    .join(' ');
  const tdPath = levels
    .map((l, i) => `${i === 0 ? 'M' : 'L'} ${tx(l.dew_point_c).toFixed(1)},${py(l.pressure_hpa).toFixed(1)}`)
    .join(' ');
  const zeroX = tx(0);

  return (
    <svg viewBox={`0 0 ${w} ${h}`} className="w-full h-auto">
      {[1000, 925, 850, 700, 500, 300].map((p) => {
        const y = py(p);
        return (
          <g key={p}>
            <line x1={padL} y1={y} x2={w - padR} y2={y} stroke="rgba(148,163,184,0.16)" strokeDasharray="3,4" />
            <text x={padL - 8} y={y + 4} textAnchor="end" fill="#94a3b8" fontSize="11" fontFamily="ui-monospace,monospace">
              {p}hPa
            </text>
          </g>
        );
      })}
      {zeroX >= padL && zeroX <= w - padR && (
        <g>
          <line x1={zeroX} y1={padT} x2={zeroX} y2={h - padB} stroke="rgba(56,189,248,0.45)" strokeDasharray="5,4" strokeWidth="1.5" />
          <text x={zeroX + 6} y={h - padB - 8} fill="#7dd3fc" fontSize="10" fontWeight="600">
            0°C isotherm
          </text>
        </g>
      )}
      {[-40, -20, 0, 20].filter((t) => t >= minT && t <= maxT).map((t) => (
        <text key={t} x={tx(t)} y={h - 10} textAnchor="middle" fill="#64748b" fontSize="11" fontFamily="ui-monospace,monospace">
          {t}°C
        </text>
      ))}
      <path d={tdPath} fill="none" stroke="#34d399" strokeWidth="2.4" strokeDasharray="6,4" />
      <path d={tPath} fill="none" stroke="#fb7185" strokeWidth="2.8" />
      {levels.map((l) => (
        <g key={l.pressure_hpa}>
          <circle cx={tx(l.temp_c)} cy={py(l.pressure_hpa)} r="3.5" fill="#fb7185" />
          <circle cx={tx(l.dew_point_c)} cy={py(l.pressure_hpa)} r="3" fill="#34d399" />
          <text
            x={w - padR - 4}
            y={py(l.pressure_hpa) - 5}
            textAnchor="end"
            fill="rgba(148,163,184,0.8)"
            fontSize="9.5"
            fontFamily="ui-monospace,monospace"
          >
            {Math.round(l.height_m)}m · {l.wind_speed_ms.toFixed(0)}m/s
          </text>
        </g>
      ))}
    </svg>
  );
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
            <div className={cardCls}>
              <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
                <div>
                  <h3 className="text-sm font-bold">
                    {lang === 'zh' ? '垂直温湿探空廓线（1000–300 hPa）' : 'Vertical Sounding Profile (1000–300 hPa)'}
                  </h3>
                  <p className="text-[11px] text-slate-400">
                    {lang === 'zh' ? '红线 = 气温 (T) · 绿虚线 = 露点 (Td) · CAPE 对流有效位能' : 'Solid red = Temperature (T) · Dashed green = Dew Point (Td)'}
                  </p>
                </div>
                <span className="px-2.5 py-1 rounded-lg text-xs font-semibold bg-amber-500/15 text-amber-300 border border-amber-400/30 tabular-nums">
                  CAPE {Math.round(pro.cape_j_kg)} J/kg
                </span>
              </div>
              <SoundingSvg report={pro} lang={lang} />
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
