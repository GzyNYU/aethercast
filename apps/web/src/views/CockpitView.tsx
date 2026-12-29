import React from 'react';
import {
  AlertTriangle,
  Mountain,
  Radio,
  Sparkles,
} from 'lucide-react';
import { CockpitAlertsStack } from '../components/cockpit/CockpitAlertsStack';
import { CockpitMetricsGrid } from '../components/cockpit/CockpitMetricsGrid';
import { PrecipNowcastBar } from '../components/cockpit/PrecipNowcastBar';
import { ProvidersTelemetryStrip } from '../components/cockpit/ProvidersTelemetryStrip';
import { MetarTruthCard } from '../components/MetarTruthCard';
import { SpaghettiChart } from '../components/SpaghettiChart';
import { WeatherIcon } from '../components/WeatherIcon';
import { useHorizontalSwipe } from '../lib/gestures';
import { hapticSelection } from '../lib/mobileNative';
import {
  cityDisplayName,
  formatLocalShortDate,
  formatLocalTime,
  formatTemp,
  formatTempDelta,
} from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';

export const CockpitView: React.FC = () => {
  const {
    cities,
    activeCityId,
    selectCity,
    report,
    loading,
    isProgressive,
    error,
    unit,
    lang,
    theme,
    experienceMode,
    setExperienceMode,
    setSelectedAuditHour,
    setActiveView,
  } = useWeatherStore();

  const isPro = experienceMode === 'pro';

  const currentIdx = cities.findIndex((c) => c.id === activeCityId);
  const swipeHandlers = useHorizontalSwipe({
    onLeft: () => {
      if (currentIdx >= 0 && currentIdx < cities.length - 1) {
        hapticSelection();
        selectCity(cities[currentIdx + 1].id);
      }
    },
    onRight: () => {
      if (currentIdx > 0) {
        hapticSelection();
        selectCity(cities[currentIdx - 1].id);
      }
    },
  });

  const isLight = theme === 'light';

  if (error && !report) {
    return (
      <div className="glass-card rounded-2xl p-8 text-center">
        <AlertTriangle className="w-10 h-10 text-rose-400 mx-auto mb-3" />
        <h3 className="font-semibold text-lg">{lang === 'zh' ? '气象数据加载失败' : 'Failed to load weather data'}</h3>
        <p className="text-sm text-slate-400 mt-1">{error}</p>
      </div>
    );
  }

  if (!report) {
    return (
      <div className="space-y-4 animate-pulse">
        <div className="h-52 rounded-2xl glass-card" />
        <div className="h-28 rounded-2xl glass-card" />
        <div className="h-96 rounded-2xl glass-card" />
      </div>
    );
  }

  const cur = report.current;
  const tz = report.city.timezone || 'UTC';
  const today = report.daily[0];
  const weekMin = Math.min(...report.daily.map((d) => d.temp_min));
  const weekMax = Math.max(...report.daily.map((d) => d.temp_max));
  const weekSpan = Math.max(1, weekMax - weekMin);

  const consensusBadgeColor =
    cur.consensus_tier === 'high'
      ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/35'
      : cur.consensus_tier === 'moderate'
      ? 'bg-amber-500/15 text-amber-300 border-amber-500/35'
      : 'bg-rose-500/15 text-rose-300 border-rose-500/40';

  return (
    <div className="space-y-5">
      {/* Progressive / Offline Status Banner */}
      {(isProgressive || report.used_offline_fallback) && (
        <div className="flex flex-wrap items-center gap-3 px-4 py-2.5 rounded-xl bg-sky-500/15 border border-sky-400/30 text-xs text-sky-300">
          <Radio className="w-4 h-4 animate-pulse shrink-0" />
          {isProgressive ? (
            <span>
              {lang === 'zh'
                ? `渐进式流式融合中：已到达 ${report.active_source_count}/${report.total_enabled_sources} 个独立气象源，正在收敛保形置信带...`
                : `Progressive fusion streaming: ${report.active_source_count}/${report.total_enabled_sources} sources converged...`}
            </span>
          ) : (
            <span>
              {lang === 'zh'
                ? '部分或全部数据源当前离线，已自动启用本地 SQLite 离线快照兜底。'
                : 'One or more upstream sources were unreachable; serving resilient local SQLite fallback cache.'}
            </span>
          )}
        </div>
      )}


      {/* Official Alerts + Triggered Custom Rules + Inter-Model Divergence Alerts */}
      <CockpitAlertsStack
        report={report}
        lang={lang}
        onSelectAuditHour={setSelectedAuditHour}
      />

      {/* Hero Atmospheric Fusion Card (swipe horizontally on mobile to switch cities) */}
      <section className="glass-panel rounded-3xl p-5 sm:p-7 relative overflow-hidden" {...swipeHandlers}>
        <div className="flex flex-col xl:flex-row xl:items-center justify-between gap-6">
          <div className="space-y-3">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-2xl sm:text-3xl font-bold tracking-tight">
                {cityDisplayName(report.city, lang)}
              </h1>
              {cities.length > 1 && (
                <div className="lg:hidden flex items-center gap-1.5 basis-full order-last pt-0.5" aria-hidden="true">
                  {cities.slice(0, 10).map((c) => (
                    <span
                      key={c.id}
                      className={`h-1.5 rounded-full transition-all ${
                        c.id === activeCityId ? 'bg-sky-400 w-4' : 'bg-slate-500/45 w-1.5'
                      }`}
                    />
                  ))}
                </div>
              )}
              <span className={`text-xs px-2.5 py-0.5 rounded-full border ${isLight ? 'border-slate-300 text-slate-600' : 'border-slate-700 text-slate-300'}`}>
                {report.city.country} · {tz}
              </span>
              {report.city.elevation_m >= 200 && (
                <span className="inline-flex items-center gap-1 text-xs px-2.5 py-0.5 rounded-full bg-amber-500/15 text-amber-300 border border-amber-500/30 tabular-nums">
                  <Mountain className="w-3.5 h-3.5" />
                  {Math.round(report.city.elevation_m)}m {lang === 'zh' ? '海拔校正' : 'Lapse-Adj'}
                </span>
              )}
              {isPro && report.has_learned_priors && (
                <span className="text-[11px] px-2.5 py-0.5 rounded-full bg-violet-500/18 text-violet-300 border border-violet-400/35">
                  {lang === 'zh' ? '24h 谐波已校准' : '24h Harmonic Calibrated'}
                </span>
              )}
              {report.climate_anomaly && (
                <span
                  data-testid="climate-anomaly-pill"
                  className={`text-[11px] px-2.5 py-0.5 rounded-full border tabular-nums ${
                    report.climate_anomaly.delta_c >= 1.5
                      ? 'bg-orange-500/15 text-orange-300 border-orange-400/35'
                      : report.climate_anomaly.delta_c <= -1.5
                      ? 'bg-sky-500/15 text-sky-300 border-sky-400/35'
                      : 'bg-emerald-500/12 text-emerald-300 border-emerald-400/30'
                  }`}
                >
                  {report.climate_anomaly.delta_c >= 0 ? '+' : ''}
                  {report.climate_anomaly.delta_c.toFixed(1)}°C{' '}
                  {lang === 'zh'
                    ? `vs ${report.climate_anomaly.baseline_years}年常年 · ${Math.round(report.climate_anomaly.percentile)}%分位`
                    : `vs ${report.climate_anomaly.baseline_years}y norm · ${Math.round(report.climate_anomaly.percentile)}th %ile`}
                </span>
              )}
              <button
                onClick={() => setSelectedAuditHour(cur)}
                className={`inline-flex items-center gap-1.5 text-xs font-medium px-2.5 py-0.5 rounded-full border cursor-pointer hover:brightness-110 transition-all tabular-nums ${consensusBadgeColor}`}
              >
                <Sparkles className="w-3.5 h-3.5" />
                {isPro
                  ? `${lang === 'zh' ? '共识度' : 'Consensus'} ${cur.consensus_score.toFixed(0)}% · N_eff=${cur.effective_independent_sources.toFixed(1)}`
                  : `${
                      cur.consensus_tier === 'high'
                        ? lang === 'zh'
                          ? '预报高度可靠'
                          : 'High Confidence'
                        : cur.consensus_tier === 'moderate'
                        ? lang === 'zh'
                          ? '存在一定分歧'
                          : 'Moderate Spread'
                        : lang === 'zh'
                        ? '多源分歧较大'
                        : 'Low Confidence'
                    } · ${Math.round(cur.consensus_score)}%`}
              </button>
            </div>

            <div className="flex items-center gap-5 pt-1">
              <WeatherIcon condition={cur.condition} className="w-16 h-16 sm:w-20 sm:h-20 shrink-0" />
              <div>
                <div className="flex items-baseline gap-3 flex-wrap">
                  <span className="text-5xl sm:text-6xl font-bold tracking-tight tabular-nums leading-none">
                    {formatTemp(cur.temp_c, unit, 1)}
                  </span>
                  <span className={`text-sm tabular-nums ${isLight ? 'text-slate-500' : 'text-slate-400'}`}>
                    P10–P90: {formatTemp(cur.temp_p10, unit, 1)} ~ {formatTemp(cur.temp_p90, unit, 1)}
                  </span>
                </div>
                <div className="flex flex-wrap items-center gap-x-4 gap-y-1 mt-2 text-sm">
                  <span className="font-medium text-sky-400">
                    {lang === 'zh' ? cur.condition.label_zh : cur.condition.label_en}
                  </span>
                  <span className={isLight ? 'text-slate-600' : 'text-slate-300'}>
                    {lang === 'zh' ? '体感' : 'Feels'} <b className="tabular-nums">{formatTemp(cur.feels_like_c, unit, 1)}</b>
                  </span>
                  {today && (
                    <span className={`tabular-nums ${isLight ? 'text-slate-600' : 'text-slate-300'}`}>
                      H {formatTemp(today.temp_max, unit, 0)} · L {formatTemp(today.temp_min, unit, 0)}
                    </span>
                  )}
                  {isPro ? (
                    <span className="text-xs text-amber-400 tabular-nums">
                      v1 {lang === 'zh' ? '原始中位数' : 'Raw Median'}: {formatTemp(cur.temp_baseline_median, unit, 1)}
                    </span>
                  ) : (
                    <button
                      onClick={() => setActiveView('planner')}
                      className="text-xs text-emerald-400 hover:underline cursor-pointer text-left"
                    >
                      {(() => {
                        const rain = cur.precip_prob_pct >= 40;
                        const cold = cur.feels_like_c <= 5;
                        const hot = cur.feels_like_c >= 29;
                        const msg = rain
                          ? lang === 'zh'
                            ? '有明显降水可能，出门建议备伞或防水外套'
                            : 'Rain likely — bring an umbrella or rain shell'
                          : cold
                          ? lang === 'zh'
                            ? '体感偏冷，建议注意防风保暖叠穿'
                            : 'Chilly feel — wear windproof warm layers'
                          : hot
                          ? lang === 'zh'
                            ? '体感偏热，注意防晒与及时补水'
                            : 'Hot feel — stay hydrated and use sun protection'
                          : cur.consensus_tier === 'divergent'
                          ? lang === 'zh'
                            ? '未来各模型分歧较大，出行前建议再次刷新'
                            : 'Models disagree — recheck before heading out'
                          : lang === 'zh'
                          ? '当前气象条件总体舒适，适宜常规出行'
                          : 'Comfortable conditions for general outdoor plans';
                        return `${msg} · ${lang === 'zh' ? '出行决策 →' : 'Trip Planner →'}`;
                      })()}
                    </button>
                  )}
                </div>
              </div>
            </div>
          </div>

          <div className="flex flex-col sm:flex-row xl:flex-col gap-3 xl:items-end">
            {report.metar_observation && report.metar_observation.temp_c != null && (
              <MetarTruthCard
                metar={report.metar_observation}
                current={cur}
                assimilation={report.nowcast_assimilation}
                unit={unit}
                lang={lang}
                tz={tz}
              />
            )}

            <div className="flex flex-wrap gap-2">
              <button
                onClick={() => setSelectedAuditHour(cur)}
                className="px-3.5 py-2 rounded-xl text-xs font-medium bg-sky-500/18 text-sky-300 border border-sky-400/35 hover:bg-sky-500/28 transition-colors cursor-pointer"
              >
                {lang === 'zh' ? '查看逐源融合审计' : 'Inspect Source Audit'}
              </button>
              <button
                onClick={() => setActiveView('backtest')}
                className="px-3.5 py-2 rounded-xl text-xs font-medium bg-violet-500/18 text-violet-300 border border-violet-400/35 hover:bg-violet-500/28 transition-colors cursor-pointer"
              >
                {lang === 'zh' ? '历史回测与谐波调权' : 'Backtest & Calibrate'}
              </button>
              <button
                onClick={() => setActiveView('planner')}
                className="hidden lg:inline-flex px-3.5 py-2 rounded-xl text-xs font-medium bg-emerald-500/18 text-emerald-300 border border-emerald-400/35 hover:bg-emerald-500/28 transition-colors cursor-pointer"
              >
                {lang === 'zh' ? '出行与活动决策' : 'Trip Planner'}
              </button>
            </div>
          </div>
        </div>
      </section>

      {/* 15-Minute Hyperlocal Precipitation Nowcast Bar */}
      <PrecipNowcastBar
        nowcast={report.precip_nowcast}
        tz={tz}
        lang={lang}
        isLight={isLight}
      />

      {/* Interactive 24-Hour Horizontal Scrub Strip */}
      <section className="glass-card rounded-2xl p-3.5">
        <div className="flex items-center justify-between px-1 mb-2">
          <span className="text-xs font-semibold text-slate-400 uppercase tracking-wider">
            {lang === 'zh' ? '未来 24 小时逐时融合速览（点击单小时审计）' : 'Next 24 Hours (Click Any Hour to Audit)'}
          </span>
          <span className="text-[11px] text-slate-500">{lang === 'zh' ? '左右滑动查看更多 →' : 'Scroll horizontally →'}</span>
        </div>
        <div className="flex items-stretch gap-2 overflow-x-auto pb-1 pr-6 snap-x snap-proximity [mask-image:linear-gradient(to_right,black_90%,transparent)]">
          {report.hourly.slice(0, 24).map((h, i) => (
            <button
              key={h.timestamp}
              onClick={() => setSelectedAuditHour(h)}
              className={`shrink-0 snap-start w-[72px] rounded-xl p-2.5 border text-center transition-all cursor-pointer flex flex-col items-center justify-between gap-1.5 ${
                i === 0
                  ? 'bg-sky-500/18 border-sky-400/45'
                  : isLight
                  ? 'bg-white/60 border-slate-200 hover:border-sky-400'
                  : 'bg-slate-900/50 border-slate-800/80 hover:border-sky-400/50'
              }`}
            >
              <span className="text-[11px] text-slate-400 tabular-nums">
                {i === 0 ? (lang === 'zh' ? '现在' : 'Now') : formatLocalTime(h.timestamp, tz)}
              </span>
              <WeatherIcon condition={h.condition} className="w-5 h-5" />
              <span className="text-sm font-bold tabular-nums">{formatTemp(h.temp_c, unit, 0)}</span>
              <span className="text-[10px] text-cyan-400 tabular-nums">
                {h.precip_prob_pct >= 10 ? `${Math.round(h.precip_prob_pct)}%` : `${Math.round(h.consensus_score)}%`}
              </span>
            </button>
          ))}
        </div>
      </section>

      {/* Main Spaghetti + Conformal Confidence Ribbon Chart */}
      <SpaghettiChart
        report={report}
        unit={unit}
        lang={lang}
        theme={theme}
        onSelectHour={setSelectedAuditHour}
      />

      {/* Middle Grid: 7-Day Fused Forecast + Physics/Wind/AQI Cards */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-5">
        <div className="xl:col-span-7 glass-card rounded-2xl p-5">
          <div className="flex items-center justify-between mb-3.5">
            <h3 className="font-semibold text-base">
              {lang === 'zh' ? '未来 7 天多源融合预报' : '7-Day Multi-Source Fused Forecast'}
            </h3>
            <span className="text-xs text-slate-400">
              {lang === 'zh' ? '含最大模型分歧极差 & 日共识度' : 'Includes max spread & daily consensus'}
            </span>
          </div>

          <div className="space-y-2">
            {report.daily.slice(0, 7).map((d, i) => {
              const leftPct = ((d.temp_min - weekMin) / weekSpan) * 100;
              const widthPct = Math.max(8, ((d.temp_max - d.temp_min) / weekSpan) * 100);
              return (
                <div
                  key={d.date}
                  className={`grid grid-cols-12 items-center gap-2 px-3 py-2.5 rounded-xl border ${
                    isLight ? 'bg-white/60 border-slate-200/70' : 'bg-slate-900/45 border-slate-800/70'
                  }`}
                >
                  <div className="col-span-3 sm:col-span-2 text-xs font-medium">
                    {i === 0 ? (lang === 'zh' ? '今天' : 'Today') : formatLocalShortDate(d.timestamp_utc, tz, lang)}
                  </div>
                  <div className="col-span-2 flex items-center gap-1.5">
                    <WeatherIcon condition={d.condition} className="w-5 h-5 shrink-0" />
                    <span className="text-[11px] text-sky-400 tabular-nums">
                      {d.precip_prob_max >= 10 ? `${Math.round(d.precip_prob_max)}%` : ''}
                    </span>
                  </div>
                  <div className="col-span-4 sm:col-span-5 flex items-center gap-2">
                    <span className="text-xs text-slate-400 tabular-nums w-10 text-right">
                      {formatTemp(d.temp_min, unit, 0)}
                    </span>
                    <div className="flex-1 h-1.5 rounded-full bg-slate-800 relative overflow-hidden">
                      <div
                        className="absolute top-0 bottom-0 rounded-full bg-gradient-to-r from-sky-400 via-cyan-300 to-amber-400"
                        style={{ left: `${leftPct}%`, width: `${widthPct}%` }}
                      />
                    </div>
                    <span className="text-xs font-semibold tabular-nums w-10">
                      {formatTemp(d.temp_max, unit, 0)}
                    </span>
                  </div>
                  <div className="col-span-3 flex items-center justify-end gap-2 text-[11px] tabular-nums">
                    <span
                      title={lang === 'zh' ? '最大多源温差极差' : 'Max model temperature spread'}
                      className={`hidden sm:inline-block px-1.5 py-0.5 rounded ${
                        d.temp_spread_max >= 4.0
                          ? 'bg-amber-500/20 text-amber-300'
                          : 'bg-slate-800/70 text-slate-400'
                      }`}
                    >
                      ±{formatTempDelta(d.temp_spread_max / 2, unit, 1)}
                    </span>
                    <span className="text-emerald-400 font-medium">{Math.round(d.consensus_avg)}%</span>
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        <CockpitMetricsGrid
          report={report}
          cur={cur}
          today={today}
          tz={tz}
          unit={unit}
          lang={lang}
          isPro={isPro}
          isLight={isLight}
        />
      </div>

      <ProvidersTelemetryStrip
        statuses={report.provider_statuses}
        activeSourceCount={report.active_source_count}
        loading={loading}
        isPro={isPro}
        isLight={isLight}
        lang={lang}
        onSwitchToPro={() => setExperienceMode('pro')}
      />
    </div>
  );
};
