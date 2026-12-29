import React from 'react';
import { Compass, Droplets, Flower2, Gauge, Sunrise, Sunset, Thermometer, Wind } from 'lucide-react';
import type { FusedDailySummary, FusedHourlyPoint, FusedWeatherReport, UnitSystem } from '../../lib/types';
import { formatLocalTime, formatPrecip, formatTemp, formatWind, formatWindDir } from '../../lib/units';

interface CockpitMetricsGridProps {
  report: FusedWeatherReport;
  cur: FusedHourlyPoint;
  today?: FusedDailySummary;
  tz: string;
  unit: UnitSystem;
  lang: 'zh' | 'en';
  isPro: boolean;
  isLight: boolean;
}

export const CockpitMetricsGrid: React.FC<CockpitMetricsGridProps> = ({
  report,
  cur,
  today,
  tz,
  unit,
  lang,
  isPro,
  isLight,
}) => (
        <div className="xl:col-span-5 grid grid-cols-1 sm:grid-cols-2 gap-4">
          {/* Wind Vector Compass */}
          <div className="glass-card rounded-2xl p-4 flex flex-col justify-between">
            <div className="flex items-center justify-between text-xs text-slate-400">
              <span className="flex items-center gap-1.5 font-medium">
                <Wind className="w-4 h-4 text-sky-400" />
                {lang === 'zh' ? '风场矢量融合' : 'Wind Vector Fusion'}
              </span>
              <span className="tabular-nums text-emerald-400">
                R={(cur.wind_dir_consensus * 100).toFixed(0)}%
              </span>
            </div>
            <div className="flex items-center justify-between my-3">
              <div>
                <div className="text-2xl font-bold tabular-nums">{formatWind(cur.wind_speed_ms, unit)}</div>
                <div className="text-xs text-slate-400 mt-1">
                  {formatWindDir(cur.wind_dir_deg, lang)} ({Math.round(cur.wind_dir_deg)}°)
                </div>
                {cur.wind_p10_ms != null && cur.wind_p90_ms != null && (
                  <div className="text-[10px] text-sky-300/85 tabular-nums mt-0.5">
                    P10–90: {formatWind(cur.wind_p10_ms, unit)} ~ {formatWind(cur.wind_p90_ms, unit)}
                  </div>
                )}
              </div>
              <div className="relative w-16 h-16 rounded-full border border-slate-700/80 flex items-center justify-center">
                <span className="absolute top-1 text-[9px] text-slate-500">N</span>
                <span className="absolute bottom-1 text-[9px] text-slate-500">S</span>
                <span className="absolute left-1.5 text-[9px] text-slate-500">W</span>
                <span className="absolute right-1.5 text-[9px] text-slate-500">E</span>
                <Compass
                  className="w-7 h-7 text-sky-400 transition-transform duration-500"
                  style={{ transform: `rotate(${cur.wind_dir_deg}deg)` }}
                />
              </div>
            </div>
            <div className="text-[11px] text-slate-400">
              {lang === 'zh'
                ? '经 (u, v) PCHIP 矢量插值与稳健合成'
                : 'Fused via (u, v) PCHIP interpolation & robust Huber'}
            </div>
          </div>

          {/* Thermodynamics Card */}
          <div className="glass-card rounded-2xl p-4 flex flex-col justify-between">
            <div className="flex items-center gap-1.5 text-xs text-slate-400 font-medium">
              <Thermometer className="w-4 h-4 text-amber-400" />
              {isPro
                ? lang === 'zh'
                  ? '热力学与舒适指标'
                  : 'Thermodynamics'
                : lang === 'zh'
                ? '体感与舒适度'
                : 'Comfort Metrics'}
            </div>
            <div className="grid grid-cols-2 gap-2.5 my-2.5">
              <div>
                <div className="text-[11px] text-slate-400">
                  {isPro
                    ? lang === 'zh'
                      ? '湿球温度'
                      : 'Wet-Bulb'
                    : lang === 'zh'
                    ? '闷热指数（湿球）'
                    : 'Heat Stress'}
                </div>
                <div className="text-lg font-bold tabular-nums text-cyan-300">{formatTemp(cur.wet_bulb_c, unit, 1)}</div>
              </div>
              <div>
                <div className="text-[11px] text-slate-400">
                  {isPro
                    ? lang === 'zh'
                      ? '露点温度'
                      : 'Dew Point'
                    : lang === 'zh'
                    ? '空气露点'
                    : 'Dew Point'}
                </div>
                <div className="text-lg font-bold tabular-nums">{formatTemp(cur.dew_point_c, unit, 1)}</div>
              </div>
              <div>
                <div className="text-[11px] text-slate-400">{lang === 'zh' ? '相对湿度' : 'Humidity'}</div>
                <div className="text-sm font-semibold tabular-nums">{Math.round(cur.humidity_pct)}%</div>
              </div>
              <div>
                <div className="text-[11px] text-slate-400">
                  {isPro ? 'VPD / hPa' : lang === 'zh' ? '干燥程度' : 'Dryness'}
                </div>
                <div className="text-sm font-semibold tabular-nums">
                  {isPro
                    ? `${cur.vpd_kpa.toFixed(2)} kPa`
                    : cur.vpd_kpa > 1.5
                    ? lang === 'zh'
                      ? '偏干燥'
                      : 'Dry'
                    : cur.vpd_kpa < 0.4
                    ? lang === 'zh'
                      ? '偏潮湿'
                      : 'Humid'
                    : lang === 'zh'
                    ? '舒适'
                    : 'Balanced'}
                </div>
              </div>
            </div>
            <div className="flex items-center justify-between gap-2 text-[11px] text-slate-400 tabular-nums">
              <span>
                {lang === 'zh' ? '气压' : 'Pressure'}: {cur.pressure_hpa.toFixed(1)} hPa · UV {cur.uv_index.toFixed(1)}
              </span>
              {cur.wbgt_c != null && (
                <span
                  className={`px-1.5 py-0.5 rounded font-semibold shrink-0 ${
                    cur.wbgt_c >= 31
                      ? 'bg-rose-500/20 text-rose-300'
                      : cur.wbgt_c >= 28
                      ? 'bg-orange-500/20 text-orange-300'
                      : cur.wbgt_c >= 25
                      ? 'bg-amber-500/20 text-amber-300'
                      : 'bg-emerald-500/15 text-emerald-300'
                  }`}
                >
                  WBGT {formatTemp(cur.wbgt_c, unit, 1)}
                </span>
              )}
            </div>
          </div>

          {/* Air Quality + Pollen Allergen Card */}
          <div className="glass-card rounded-2xl p-4 flex flex-col justify-between">
            <div className="flex items-center justify-between text-xs text-slate-400">
              <span className="flex items-center gap-1.5 font-medium">
                <Gauge className="w-4 h-4 text-emerald-400" />
                {lang === 'zh' ? '空气质量 & 花粉' : 'AQI & Pollen'}
              </span>
              {report.aqi && (
                <span className="px-2 py-0.5 rounded-full text-[10px] font-semibold bg-emerald-500/15 text-emerald-400">
                  {lang === 'zh' ? report.aqi.category_zh : report.aqi.category_en}
                </span>
              )}
            </div>
            {report.aqi ? (
              <>
                <div className="flex items-baseline justify-between my-2">
                  <div className="flex items-baseline gap-1.5">
                    <span className="text-3xl font-bold tabular-nums">
                      {report.aqi.us_aqi != null ? Math.round(report.aqi.us_aqi) : '--'}
                    </span>
                    <span className="text-xs text-slate-400">US AQI</span>
                  </div>
                  {report.aqi.pollen && (
                    <span className="inline-flex items-center gap-1 text-[10px] px-2 py-0.5 rounded-full bg-amber-500/15 text-amber-300">
                      <Flower2 className="w-3 h-3" />
                      {lang === 'zh' ? report.aqi.pollen.risk_zh : report.aqi.pollen.risk_en}
                    </span>
                  )}
                </div>
                <div className="grid grid-cols-3 gap-1.5 text-[11px] tabular-nums text-slate-400">
                  <div>PM2.5: <b className={isLight ? 'text-slate-700' : 'text-slate-200'}>{report.aqi.pm2_5?.toFixed(0) ?? '--'}</b></div>
                  <div>PM10: <b className={isLight ? 'text-slate-700' : 'text-slate-200'}>{report.aqi.pm10?.toFixed(0) ?? '--'}</b></div>
                  <div>O₃: <b className={isLight ? 'text-slate-700' : 'text-slate-200'}>{report.aqi.ozone?.toFixed(0) ?? '--'}</b></div>
                </div>
              </>
            ) : (
              <div className="text-xs text-slate-500 my-4">{lang === 'zh' ? 'AQI 数据加载中...' : 'Loading AQI...'}</div>
            )}
          </div>

          {/* Precipitation & Solar Arc */}
          <div className="glass-card rounded-2xl p-4 flex flex-col justify-between">
            <div className="flex items-center gap-1.5 text-xs text-slate-400 font-medium">
              <Droplets className="w-4 h-4 text-cyan-400" />
              {lang === 'zh' ? '降水与日照周期' : 'Precip & Solar Cycle'}
            </div>
            <div className="my-2 space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="text-slate-400">{lang === 'zh' ? '当前降水 / 概率' : 'Current / PoP'}</span>
                <span className="font-semibold tabular-nums">
                  {formatPrecip(cur.precip_mm, unit)} · {Math.round(cur.precip_prob_pct)}%
                </span>
              </div>
              {today && (
                <>
                  <div className="flex items-center justify-between text-xs">
                    <span className="flex items-center gap-1 text-amber-300">
                      <Sunrise className="w-3.5 h-3.5" /> {lang === 'zh' ? '日出' : 'Sunrise'}
                    </span>
                    <span className="tabular-nums font-medium">{formatLocalTime(today.sunrise_utc, tz)}</span>
                  </div>
                  <div className="flex items-center justify-between text-xs">
                    <span className="flex items-center gap-1 text-indigo-300">
                      <Sunset className="w-3.5 h-3.5" /> {lang === 'zh' ? '日落' : 'Sunset'}
                    </span>
                    <span className="tabular-nums font-medium">{formatLocalTime(today.sunset_utc, tz)}</span>
                  </div>
                </>
              )}
            </div>
            <div className="text-[11px] text-slate-400 tabular-nums">
              {lang === 'zh' ? '今日累计降水' : '24h Precip'}: {today ? formatPrecip(today.precip_sum_mm, unit) : '--'}
            </div>
          </div>
        </div>
);
