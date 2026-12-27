import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  Bike,
  BookmarkPlus,
  Calendar,
  CalendarCheck,
  Camera,
  Car,
  CheckCircle2,
  Clock,
  Coffee,
  Compass,
  Droplets,
  Loader2,
  MapPin,
  Search,
  Share2,
  ShieldAlert,
  ShieldCheck,
  Shirt,
  Sparkles,
  Sun,
  Sunrise,
  Sunset,
  Tent,
  Thermometer,
  Umbrella,
  Wind,
  X,
} from 'lucide-react';
import { RouteWeatherPanel } from '../components/RouteWeatherPanel';
import { WeatherIcon } from '../components/WeatherIcon';
import { isNativeMobile } from '../lib/platform';
import { transport } from '../lib/transport';
import type { City, TripHourSlot, TripPlanReport } from '../lib/types';
import {
  cityDisplayName,
  formatLocalTime,
  formatPrecip,
  formatTemp,
  formatWind,
  formatWindDir,
} from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';

type ActivityId =
  | 'city_walk'
  | 'running_cycling'
  | 'camping_hiking'
  | 'photography'
  | 'commute_drive'
  | 'outdoor_dining';

type TimeWindowId = 'daytime' | 'morning' | 'afternoon' | 'evening' | 'all_24h';

const ACTIVITIES: {
  id: ActivityId;
  zh: string;
  en: string;
  icon: React.FC<{ className?: string }>;
}[] = [
  { id: 'city_walk', zh: '城市漫步/逛岛', en: 'City Walk', icon: Compass },
  { id: 'running_cycling', zh: '跑步/骑行', en: 'Run & Cycle', icon: Bike },
  { id: 'camping_hiking', zh: '露营/徒步', en: 'Camp & Hike', icon: Tent },
  { id: 'photography', zh: '风光摄影', en: 'Photography', icon: Camera },
  { id: 'commute_drive', zh: '通勤/驾车', en: 'Commute', icon: Car },
  { id: 'outdoor_dining', zh: '户外休闲', en: 'Leisure & Park', icon: Coffee },
];

const TIME_WINDOWS: { id: TimeWindowId; zh: string; en: string }[] = [
  { id: 'daytime', zh: '白天 08–22h', en: 'Daytime' },
  { id: 'morning', zh: '上午 07–12h', en: 'Morning' },
  { id: 'afternoon', zh: '下午 12–18h', en: 'Afternoon' },
  { id: 'evening', zh: '晚间 18–23h', en: 'Evening' },
  { id: 'all_24h', zh: '全天 24h', en: 'Full 24h' },
];

function scorePalette(score: number) {
  if (score >= 80) {
    return {
      text: 'text-emerald-400',
      bar: 'bg-emerald-400',
      badge: 'bg-emerald-500/15 text-emerald-300 border-emerald-500/35',
      ring: 'border-emerald-400/50 bg-emerald-500/10',
    };
  }
  if (score >= 64) {
    return {
      text: 'text-sky-400',
      bar: 'bg-sky-400',
      badge: 'bg-sky-500/15 text-sky-300 border-sky-500/35',
      ring: 'border-sky-400/50 bg-sky-500/10',
    };
  }
  if (score >= 46) {
    return {
      text: 'text-amber-400',
      bar: 'bg-amber-400',
      badge: 'bg-amber-500/15 text-amber-300 border-amber-500/35',
      ring: 'border-amber-400/50 bg-amber-500/10',
    };
  }
  return {
    text: 'text-rose-400',
    bar: 'bg-rose-400',
    badge: 'bg-rose-500/15 text-rose-300 border-rose-500/35',
    ring: 'border-rose-400/50 bg-rose-500/10',
  };
}

function formatDatePill(dateStr: string, idx: number, lang: 'zh' | 'en'): { tag: string; short: string } {
  const short = dateStr.length >= 10 ? dateStr.slice(5) : dateStr;
  if (idx === 0) return { tag: lang === 'zh' ? '今天' : 'Today', short };
  if (idx === 1) return { tag: lang === 'zh' ? '明天' : 'Tomorrow', short };
  if (idx === 2) return { tag: lang === 'zh' ? '后天' : '+2 Days', short };

  try {
    const dt = new Date(`${dateStr}T12:00:00Z`);
    const weekday = new Intl.DateTimeFormat(lang === 'zh' ? 'zh-CN' : 'en-US', {
      weekday: 'short',
      timeZone: 'UTC',
    }).format(dt);
    return { tag: weekday, short };
  } catch {
    return { tag: `+${idx}d`, short };
  }
}

function packingIcon(category: string) {
  switch (category) {
    case 'attire':
      return <Shirt className="w-4 h-4 text-sky-400 shrink-0" />;
    case 'rain':
      return <Umbrella className="w-4 h-4 text-cyan-400 shrink-0" />;
    case 'sun':
      return <Sun className="w-4 h-4 text-amber-400 shrink-0" />;
    default:
      return <ShieldAlert className="w-4 h-4 text-rose-400 shrink-0" />;
  }
}

export const TripPlannerView: React.FC = () => {
  const {
    cities,
    activeCityId,
    reportCache,
    unit,
    lang,
    theme,
    addAndSelectCity,
    setSelectedAuditHour,
  } = useWeatherStore();

  const [selectedCityId, setSelectedCityId] = useState<string>(activeCityId);
  const [customCity, setCustomCity] = useState<City | null>(null);
  const [targetDate, setTargetDate] = useState<string>('');
  const [activity, setActivity] = useState<ActivityId>('city_walk');
  const [timeWindow, setTimeWindow] = useState<TimeWindowId>('daytime');

  const [plan, setPlan] = useState<TripPlanReport | null>(null);
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  // Inline global place search (for ad-hoc destinations like Manhattan, Mt. Fuji, etc.)
  const [searchQuery, setSearchQuery] = useState('');
  const [searchResults, setSearchResults] = useState<City[]>([]);
  const [searching, setSearching] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [savedNotice, setSavedNotice] = useState<string | null>(null);
  const [plannerMode, setPlannerMode] = useState<'destination' | 'route'>('destination');

  const reqSeqRef = useRef(0);
  const searchBoxRef = useRef<HTMLDivElement>(null);

  // Sync saved selection if user hasn't picked an ad-hoc place
  useEffect(() => {
    if (!customCity && activeCityId) {
      setSelectedCityId(activeCityId);
    }
  }, [activeCityId, customCity]);

  // Close inline search dropdown on outside click
  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (searchBoxRef.current && !searchBoxRef.current.contains(e.target as Node)) {
        setSearchOpen(false);
      }
    };
    document.addEventListener('mousedown', onDocClick);
    return () => document.removeEventListener('mousedown', onDocClick);
  }, []);

  // Debounced global geocoding search
  useEffect(() => {
    const q = searchQuery.trim();
    if (q.length < 2) {
      setSearchResults([]);
      setSearching(false);
      return;
    }
    let cancelled = false;
    setSearching(true);
    const timer = setTimeout(async () => {
      try {
        const res = await transport.searchCities(q, lang);
        if (!cancelled) {
          setSearchResults(res.slice(0, 7));
          setSearchOpen(true);
        }
      } catch {
        if (!cancelled) setSearchResults([]);
      } finally {
        if (!cancelled) setSearching(false);
      }
    }, 280);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [searchQuery, lang]);

  // Trigger deterministic Trip Plan computation whenever inputs change
  useEffect(() => {
    if (!customCity && !selectedCityId) return;
    const seq = ++reqSeqRef.current;
    setLoading(true);
    setError(null);

    transport
      .planTrip({
        city_id: customCity ? null : selectedCityId,
        custom_city: customCity,
        target_date: targetDate,
        activity,
        time_window: timeWindow,
      })
      .then((res) => {
        if (seq !== reqSeqRef.current) return;
        setPlan(res);
        setLoading(false);
      })
      .catch((err) => {
        if (seq !== reqSeqRef.current) return;
        setError(err instanceof Error ? err.message : String(err));
        setLoading(false);
      });
  }, [selectedCityId, customCity, targetDate, activity, timeWindow]);

  const isAlreadySaved = useMemo(() => {
    if (!customCity) return true;
    return cities.some(
      (c) =>
        c.id === customCity.id ||
        (Math.abs(c.lat - customCity.lat) < 0.03 && Math.abs(c.lon - customCity.lon) < 0.03)
    );
  }, [cities, customCity]);

  const handleSelectCustomCity = (city: City) => {
    setCustomCity(city);
    setSearchQuery('');
    setSearchResults([]);
    setSearchOpen(false);
    // Keep targetDate if it's still valid or let backend resolve smoothly
  };

  const handleSelectSavedCity = (cityId: string) => {
    setCustomCity(null);
    setSelectedCityId(cityId);
  };

  const handleSaveAdHocCity = async () => {
    if (!customCity) return;
    await addAndSelectCity(customCity);
    setSelectedCityId(customCity.id);
    setCustomCity(null);
    setSavedNotice(
      lang === 'zh'
        ? `已将 ${cityDisplayName(customCity, lang)} 加入左侧关注列表`
        : `Saved ${customCity.name} to watchlist`
    );
    setTimeout(() => setSavedNotice(null), 2600);
  };

  const handleInspectSlot = (slot: TripHourSlot) => {
    if (!plan) return;
    const cached = reportCache[plan.city.id];
    const match = cached?.hourly.find((h) => h.timestamp === slot.timestamp);
    if (match) {
      setSelectedAuditHour(match);
    }
  };

  const handleShareBrief = async () => {
    if (!plan) return;
    const cityLabel = cityDisplayName(plan.city, lang);
    const lines = [
      lang === 'zh'
        ? `【AetherCast 出行气象简报】${plan.target_date} · ${cityLabel}`
        : `[AetherCast Trip Brief] ${plan.target_date} · ${cityLabel}`,
      lang === 'zh'
        ? `活动：${plan.activity_title_zh}｜适宜度 ${Math.round(plan.overall_score)}/100（${plan.verdict_zh}）`
        : `Activity: ${plan.activity_title_en} | Score ${Math.round(plan.overall_score)}/100 (${plan.verdict_en})`,
    ];
    if (plan.best_window) {
      lines.push(lang === 'zh' ? `最佳时段：${plan.best_window.reason_zh}` : `Best Window: ${plan.best_window.reason_en}`);
    }
    for (const p of plan.periods) {
      lines.push(
        lang === 'zh'
          ? `· ${p.label_zh}：${formatTemp(p.temp_min, unit, 0)}~${formatTemp(p.temp_max, unit, 0)}，降水 ≤${Math.round(p.precip_prob_max)}%，评分 ${Math.round(p.score)}`
          : `· ${p.label_en}: ${formatTemp(p.temp_min, unit, 0)}~${formatTemp(p.temp_max, unit, 0)}, rain ≤${Math.round(p.precip_prob_max)}%, score ${Math.round(p.score)}`
      );
    }
    if (plan.packing_checklist.length > 0) {
      const items = plan.packing_checklist.map((i) => (lang === 'zh' ? i.title_zh : i.title_en)).join(' / ');
      lines.push(lang === 'zh' ? `穿衣与装备：${items}` : `Packing: ${items}`);
    }
    if (plan.risk_flags.length > 0) {
      const risks = plan.risk_flags.map((r) => (lang === 'zh' ? r.title_zh : r.title_en)).join('；');
      lines.push(lang === 'zh' ? `风险提示：${risks}` : `Risks: ${risks}`);
    }
    const text = lines.join('\n');

    if (isNativeMobile() && typeof navigator !== 'undefined' && typeof navigator.share === 'function') {
      try {
        await navigator.share({ title: `${cityLabel} ${plan.target_date}`, text });
        return;
      } catch {
        // Fallback to clipboard
      }
    }
    try {
      await navigator.clipboard.writeText(text);
      setSavedNotice(lang === 'zh' ? '已复制行程气象简报到剪贴板' : 'Copied trip brief to clipboard');
      setTimeout(() => setSavedNotice(null), 2600);
    } catch {
      setSavedNotice(lang === 'zh' ? '复制失败，请稍后重试' : 'Copy failed');
      setTimeout(() => setSavedNotice(null), 2600);
    }
  };

  const isLight = theme === 'light';
  const activeDate = plan?.target_date || targetDate;
  const palette = scorePalette(plan?.overall_score ?? 75);
  const canAuditHours = Boolean(plan && reportCache[plan.city.id]);

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold flex items-center gap-2">
            <CalendarCheck className="w-5 h-5 text-sky-400" />
            {lang === 'zh'
              ? '出行与活动气象决策台（零幻觉确定性引擎）'
              : 'Trip & Activity Weather Planner (Deterministic Engine)'}
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            {lang === 'zh'
              ? '直连 7 源融合逐小时数据（含 ECMWF AIFS AI 模式）：全球任意地点即搜即查、未来 7 天评分与穿衣风险清单'
              : 'Powered by 7-source fused hourly data (incl. ECMWF AIFS AI): query any global place across the next 7 days'}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="inline-flex rounded-xl p-0.5 bg-slate-900/70 border border-slate-800 text-xs">
            <button
              onClick={() => setPlannerMode('destination')}
              className={`px-3 py-1.5 rounded-lg font-medium cursor-pointer transition-colors ${
                plannerMode === 'destination' ? 'bg-sky-500 text-white' : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              {lang === 'zh' ? '单点行程' : 'Destination'}
            </button>
            <button
              onClick={() => setPlannerMode('route')}
              className={`px-3 py-1.5 rounded-lg font-medium cursor-pointer transition-colors ${
                plannerMode === 'route' ? 'bg-cyan-500 text-white' : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              {lang === 'zh' ? '沿途路线 (A→B)' : 'Route (A → B)'}
            </button>
          </div>
          {plannerMode === 'destination' && plan && (
            <button
              onClick={handleShareBrief}
              className="px-3 py-1.5 rounded-xl bg-sky-500/18 hover:bg-sky-500/28 border border-sky-400/40 text-sky-300 text-xs font-medium flex items-center gap-1.5 cursor-pointer"
            >
              <Share2 className="w-3.5 h-3.5" />
              {lang === 'zh' ? '分享行程简报' : 'Share Brief'}
            </button>
          )}
          {savedNotice && (
            <div className="px-3 py-1.5 rounded-xl bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 text-xs flex items-center gap-1.5">
              <CheckCircle2 className="w-3.5 h-3.5" />
              {savedNotice}
            </div>
          )}
        </div>
      </div>

      {plannerMode === 'route' ? (
        <RouteWeatherPanel />
      ) : (
        <>
      {/* Interactive Control Panel */}
      <div className="glass-panel rounded-2xl p-4 sm:p-5 space-y-4 border border-sky-500/20">
        {/* Row 1: Destination Picker (Saved Cities + Inline Global Ad-Hoc Search) */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-3 items-center">
          <div className="lg:col-span-5 flex items-center gap-2">
            <MapPin className="w-4 h-4 text-sky-400 shrink-0" />
            <span className="text-xs text-slate-400 shrink-0">
              {lang === 'zh' ? '目的地' : 'Destination'}
            </span>
            <select
              value={customCity ? '__custom__' : selectedCityId}
              onChange={(e) => {
                if (e.target.value !== '__custom__') handleSelectSavedCity(e.target.value);
              }}
              className={`flex-1 min-w-0 px-3 py-2 rounded-xl text-xs font-medium border outline-none ${
                isLight
                  ? 'bg-white border-slate-300 text-slate-900'
                  : 'bg-slate-900/90 border-slate-700 text-slate-100'
              }`}
            >
              {customCity && (
                <option value="__custom__">
                  📍 {cityDisplayName(customCity, lang)} ({customCity.country}) ·{' '}
                  {lang === 'zh' ? '临时查询' : 'Ad-hoc'}
                </option>
              )}
              {cities.map((c) => (
                <option key={c.id} value={c.id}>
                  {cityDisplayName(c, lang)} · {c.country_code}
                </option>
              ))}
            </select>
          </div>

          {/* Inline Global Search Input */}
          <div ref={searchBoxRef} className="lg:col-span-7 relative">
            <div className="flex items-center gap-2">
              <div
                className={`flex-1 flex items-center gap-2 px-3 py-2 rounded-xl border text-xs ${
                  isLight
                    ? 'bg-white border-slate-300 focus-within:border-sky-400'
                    : 'bg-slate-950/75 border-slate-700/80 focus-within:border-sky-400/70'
                }`}
              >
                <Search className="w-3.5 h-3.5 text-sky-400 shrink-0" />
                <input
                  value={searchQuery}
                  enterKeyHint="search"
                  autoCorrect="off"
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') e.currentTarget.blur();
                  }}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  onFocus={() => {
                    if (searchResults.length > 0) setSearchOpen(true);
                  }}
                  placeholder={
                    lang === 'zh'
                      ? '临时查全球任意地点（例如：曼哈顿 / Manhattan / 杭州 / 富士山）...'
                      : 'Search any global place ad-hoc (e.g. Manhattan, Kyoto, Zermatt)...'
                  }
                  className="flex-1 bg-transparent outline-none min-w-0"
                />
                {searching && <Loader2 className="w-3.5 h-3.5 text-sky-400 animate-spin shrink-0" />}
                {searchQuery && (
                  <button
                    onClick={() => {
                      setSearchQuery('');
                      setSearchResults([]);
                      setSearchOpen(false);
                    }}
                    className="text-slate-400 hover:text-slate-200 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>

              {customCity && !isAlreadySaved && (
                <button
                  onClick={handleSaveAdHocCity}
                  className="px-3 py-2 rounded-xl bg-sky-500/20 hover:bg-sky-500/30 border border-sky-500/40 text-sky-300 text-xs font-medium flex items-center gap-1.5 shrink-0 cursor-pointer"
                >
                  <BookmarkPlus className="w-3.5 h-3.5" />
                  {lang === 'zh' ? '收藏此地' : 'Save'}
                </button>
              )}

              {customCity && (
                <button
                  onClick={() => setCustomCity(null)}
                  title={lang === 'zh' ? '返回关注列表城市' : 'Back to saved city'}
                  className="p-2 rounded-xl border border-slate-700/80 hover:border-slate-500 text-slate-400 hover:text-slate-200 cursor-pointer shrink-0"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              )}
            </div>

            {/* Instant Search Dropdown */}
            {searchOpen && searchResults.length > 0 && (
              <div
                className={`absolute left-0 right-0 top-full mt-1.5 z-40 rounded-xl border shadow-2xl overflow-hidden ${
                  isLight
                    ? 'bg-white border-slate-200'
                    : 'bg-slate-900/95 backdrop-blur-xl border-slate-700'
                }`}
              >
                {searchResults.map((c) => (
                  <button
                    key={c.id}
                    onClick={() => handleSelectCustomCity(c)}
                    className={`w-full px-3.5 py-2.5 text-left flex items-center justify-between gap-2 text-xs transition-colors cursor-pointer ${
                      isLight ? 'hover:bg-sky-50' : 'hover:bg-sky-500/15'
                    }`}
                  >
                    <div className="min-w-0">
                      <span className="font-semibold">{cityDisplayName(c, lang)}</span>
                      {c.local_name && c.local_name !== c.name && (
                        <span className="text-slate-400 ml-1.5">{c.name}</span>
                      )}
                      <span className="text-slate-400 ml-2">
                        {[c.admin1, c.country].filter(Boolean).join(', ')}
                      </span>
                    </div>
                    <span className="text-[11px] text-slate-400 tabular-nums shrink-0">
                      {c.lat.toFixed(2)}°, {c.lon.toFixed(2)}° · {Math.round(c.elevation_m)}m
                    </span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Row 2: 7-Day Date Pills */}
        <div className="flex items-center gap-2 overflow-x-auto pb-1 sm:flex-wrap">
          <span className="text-xs text-slate-400 flex items-center gap-1.5 mr-1 shrink-0">
            <Calendar className="w-3.5 h-3.5 text-cyan-400" />
            {lang === 'zh' ? '出行日期' : 'Date'}
          </span>
          {(plan?.available_dates ?? []).map((dateStr, idx) => {
            const { tag, short } = formatDatePill(dateStr, idx, lang);
            const isActive = activeDate === dateStr;
            return (
              <button
                key={dateStr}
                onClick={() => setTargetDate(dateStr)}
                className={`shrink-0 px-3 py-1.5 rounded-xl text-xs border transition-all cursor-pointer tabular-nums ${
                  isActive
                    ? 'bg-sky-500 text-white border-sky-400 font-semibold shadow-sm shadow-sky-500/30'
                    : isLight
                    ? 'bg-white/80 border-slate-300 text-slate-700 hover:border-sky-400'
                    : 'bg-slate-900/60 border-slate-700/70 text-slate-300 hover:border-sky-400/50'
                }`}
              >
                <span>{tag}</span>
                <span className={`ml-1.5 text-[11px] ${isActive ? 'text-sky-100' : 'text-slate-400'}`}>
                  {short}
                </span>
              </button>
            );
          })}
          {!plan && (
            <span className="text-xs text-slate-500">
              {lang === 'zh' ? '正在载入未来 7 天可选日期...' : 'Loading next 7 days...'}
            </span>
          )}
        </div>

        {/* Row 3: 6 Activity Profiles + Time Window */}
        <div className="flex flex-wrap items-center justify-between gap-2.5 pt-1 border-t border-slate-700/30">
          <div className="flex items-center gap-1.5 overflow-x-auto pb-1 sm:flex-wrap w-full lg:w-auto">
            {ACTIVITIES.map((act) => {
              const Icon = act.icon;
              const active = activity === act.id;
              return (
                <button
                  key={act.id}
                  onClick={() => setActivity(act.id)}
                  className={`shrink-0 px-3 py-1.5 rounded-xl text-xs border flex items-center gap-1.5 transition-all cursor-pointer ${
                    active
                      ? 'bg-cyan-500/20 text-cyan-300 border-cyan-400/60 font-semibold'
                      : isLight
                      ? 'bg-white/80 border-slate-300 text-slate-700 hover:border-cyan-400'
                      : 'bg-slate-900/50 border-slate-700/70 text-slate-300 hover:border-slate-500'
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {lang === 'zh' ? act.zh : act.en}
                </button>
              );
            })}
          </div>

          <div className="max-w-full overflow-x-auto pb-0.5">
            <div
              className={`inline-flex flex-nowrap rounded-xl p-0.5 border text-xs ${
                isLight ? 'bg-slate-100 border-slate-300' : 'bg-slate-950/70 border-slate-800'
              }`}
            >
              {TIME_WINDOWS.map((tw) => (
                <button
                  key={tw.id}
                  onClick={() => setTimeWindow(tw.id)}
                  className={`shrink-0 px-2.5 py-1 rounded-lg transition-colors cursor-pointer ${
                    timeWindow === tw.id
                      ? 'bg-sky-500 text-white font-semibold'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  {lang === 'zh' ? tw.zh : tw.en}
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>

      {/* Loading / Error Banner */}
      {error && (
        <div className="rounded-2xl p-4 bg-rose-500/15 border border-rose-500/35 text-rose-300 text-xs flex items-center gap-2">
          <AlertTriangle className="w-4 h-4 shrink-0" />
          <span>{error}</span>
        </div>
      )}

      {loading && !plan && (
        <div className="h-72 rounded-3xl glass-card flex items-center justify-center gap-2.5 text-sm text-sky-400">
          <Loader2 className="w-5 h-5 animate-spin" />
          {lang === 'zh'
            ? '正在聚合 6 源气象数据并计算目标时段适宜度...'
            : 'Aggregating 6-source ensemble & scoring target window...'}
        </div>
      )}

      {plan && (
        <div className={`space-y-5 transition-opacity duration-200 ${loading ? 'opacity-65' : 'opacity-100'}`}>
          {/* Hero Verdict & 4 Quantitative Sub-Scores */}
          <div className="glass-panel rounded-3xl p-5 sm:p-6 grid grid-cols-1 lg:grid-cols-12 gap-6 border border-slate-700/40">
            {/* Left: Score Badge + Verdict + Best Window */}
            <div className="lg:col-span-7 space-y-4">
              <div className="flex flex-wrap items-center gap-4">
                <div
                  className={`w-24 h-24 rounded-2xl border-2 flex flex-col items-center justify-center shrink-0 tabular-nums ${palette.ring}`}
                >
                  <span className={`text-3xl font-bold leading-none ${palette.text}`}>
                    {Math.round(plan.overall_score)}
                  </span>
                  <span className="text-[11px] text-slate-400 mt-1">/ 100</span>
                </div>

                <div className="flex-1 min-w-[200px] space-y-1.5">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className={`text-xs px-2.5 py-0.5 rounded-full border font-semibold ${palette.badge}`}>
                      {lang === 'zh' ? plan.verdict_zh : plan.verdict_en}
                    </span>
                    <span className="text-xs text-slate-400 tabular-nums">
                      {plan.target_date} · {plan.city.timezone}
                    </span>
                    {loading && <Loader2 className="w-3.5 h-3.5 text-sky-400 animate-spin" />}
                  </div>

                  <h3 className="text-lg sm:text-xl font-bold leading-snug">
                    {lang === 'zh' ? plan.headline_zh : plan.headline_en}
                  </h3>

                  <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-400 tabular-nums">
                    <span className="flex items-center gap-1">
                      <MapPin className="w-3.5 h-3.5 text-sky-400" />
                      {cityDisplayName(plan.city, lang)} ({Math.round(plan.city.elevation_m)}m)
                    </span>
                    {plan.sunrise_utc && (
                      <span className="flex items-center gap-1">
                        <Sunrise className="w-3.5 h-3.5 text-amber-400" />
                        {formatLocalTime(plan.sunrise_utc, plan.city.timezone)}
                      </span>
                    )}
                    {plan.sunset_utc && (
                      <span className="flex items-center gap-1">
                        <Sunset className="w-3.5 h-3.5 text-orange-400" />
                        {formatLocalTime(plan.sunset_utc, plan.city.timezone)}
                      </span>
                    )}
                  </div>
                </div>
              </div>

              {plan.best_window && (
                <div className="rounded-2xl p-3.5 bg-sky-500/10 border border-sky-500/30 flex items-start gap-3">
                  <Sparkles className="w-4 h-4 text-sky-400 mt-0.5 shrink-0" />
                  <div className="text-xs space-y-1">
                    <div className="font-semibold text-sky-300 flex items-center gap-2 flex-wrap">
                      <span>{lang === 'zh' ? plan.best_window.title_zh : plan.best_window.title_en}</span>
                      <span className="px-2 py-0.5 rounded-full bg-sky-500/20 text-sky-200 tabular-nums">
                        {plan.best_window.score.toFixed(0)}/100
                      </span>
                    </div>
                    <p className="text-slate-300 leading-relaxed">
                      {lang === 'zh' ? plan.best_window.reason_zh : plan.best_window.reason_en}
                    </p>
                  </div>
                </div>
              )}
            </div>

            {/* Right: 4 Quantitative Sub-Score Gauges */}
            <div className="lg:col-span-5 flex flex-col justify-center space-y-3 bg-slate-950/30 rounded-2xl p-4 border border-slate-800/60">
              <div className="text-xs font-semibold text-slate-300 flex items-center justify-between">
                <span>{lang === 'zh' ? '四维物理评分拆解' : '4-Factor Physical Score Breakdown'}</span>
                <span className="text-[11px] text-slate-500">0 – 100</span>
              </div>

              {(
                [
                  {
                    key: 'thermal',
                    zh: '体感热舒适度 (36%)',
                    en: 'Thermal Comfort (36%)',
                    val: plan.sub_scores.thermal_comfort,
                    icon: Thermometer,
                  },
                  {
                    key: 'precip',
                    zh: '降水与灾害安全 (34%)',
                    en: 'Precip & Hazard Safety (34%)',
                    val: plan.sub_scores.precip_safety,
                    icon: Droplets,
                  },
                  {
                    key: 'wind',
                    zh: '风速与风寒舒适 (16%)',
                    en: 'Wind Comfort (16%)',
                    val: plan.sub_scores.wind_comfort,
                    icon: Wind,
                  },
                  {
                    key: 'certainty',
                    zh: '多源预报确定性 (14%)',
                    en: 'Ensemble Certainty (14%)',
                    val: plan.sub_scores.forecast_certainty,
                    icon: ShieldCheck,
                  },
                ] as const
              ).map((item) => {
                const Icon = item.icon;
                const sp = scorePalette(item.val);
                return (
                  <div key={item.key} className="space-y-1">
                    <div className="flex items-center justify-between text-xs">
                      <span className="flex items-center gap-1.5 text-slate-300">
                        <Icon className={`w-3.5 h-3.5 ${sp.text}`} />
                        {lang === 'zh' ? item.zh : item.en}
                      </span>
                      <span className={`font-semibold tabular-nums ${sp.text}`}>{item.val.toFixed(0)}</span>
                    </div>
                    <div className="h-2 rounded-full bg-slate-800/90 overflow-hidden">
                      <div
                        className={`h-full rounded-full transition-all duration-500 ${sp.bar}`}
                        style={{ width: `${Math.min(100, Math.max(4, item.val))}%` }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          {/* 3-Period Breakdown: Morning / Afternoon / Evening */}
          {plan.periods.length > 0 && (
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              {plan.periods.map((p) => {
                const pp = scorePalette(p.score);
                return (
                  <div
                    key={p.period_id}
                    className="glass-card rounded-2xl p-4 space-y-3 border border-slate-700/40"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2.5">
                        <WeatherIcon condition={p.condition} className="w-7 h-7" />
                        <div>
                          <div className="text-sm font-semibold">
                            {lang === 'zh' ? p.label_zh : p.label_en}
                          </div>
                          <div className="text-xs text-slate-400">
                            {lang === 'zh' ? p.condition.label_zh : p.condition.label_en}
                          </div>
                        </div>
                      </div>
                      <span className={`px-2.5 py-1 rounded-xl text-xs font-bold border tabular-nums ${pp.badge}`}>
                        {Math.round(p.score)}
                      </span>
                    </div>

                    <div className="grid grid-cols-2 gap-2 text-xs tabular-nums bg-slate-950/35 rounded-xl p-2.5">
                      <div>
                        <div className="text-[11px] text-slate-400">
                          {lang === 'zh' ? '气温区间' : 'Temp Range'}
                        </div>
                        <div className="font-semibold mt-0.5">
                          {formatTemp(p.temp_min, unit, 0)} ~ {formatTemp(p.temp_max, unit, 0)}
                        </div>
                      </div>
                      <div>
                        <div className="text-[11px] text-slate-400">
                          {lang === 'zh' ? '平均体感' : 'Avg Feels'}
                        </div>
                        <div className="font-semibold mt-0.5">{formatTemp(p.feels_like_avg, unit, 1)}</div>
                      </div>
                      <div>
                        <div className="text-[11px] text-slate-400">
                          {lang === 'zh' ? '降水概率 / 量' : 'Rain Prob / Sum'}
                        </div>
                        <div className="font-semibold mt-0.5 text-cyan-300">
                          {Math.round(p.precip_prob_max)}% · {formatPrecip(p.precip_sum_mm, unit)}
                        </div>
                      </div>
                      <div>
                        <div className="text-[11px] text-slate-400">
                          {lang === 'zh' ? '最大风 / 共识' : 'Max Wind / Cons.'}
                        </div>
                        <div className="font-semibold mt-0.5">
                          {formatWind(p.wind_max_ms, unit)} · {Math.round(p.consensus_avg)}%
                        </div>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          {/* 2-Column Action Grid: Packing Checklist + Risks */}
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            {/* Packing & Attire Checklist */}
            <div className="glass-panel rounded-2xl p-5 space-y-3 border border-slate-700/40">
              <h3 className="text-sm font-semibold flex items-center gap-2">
                <Shirt className="w-4 h-4 text-sky-400" />
                {lang === 'zh' ? '穿衣与随行装备清单' : 'Attire & Packing Checklist'}
              </h3>

              <div className="space-y-2.5">
                {plan.packing_checklist.map((item, idx) => (
                  <div
                    key={`${item.category}-${idx}`}
                    className="rounded-xl p-3 glass-card border border-slate-700/40 flex items-start gap-3"
                  >
                    <div className="mt-0.5">{packingIcon(item.category)}</div>
                    <div className="flex-1 min-w-0 space-y-0.5">
                      <div className="flex items-center gap-2 flex-wrap">
                        <span className="text-xs font-semibold">
                          {lang === 'zh' ? item.title_zh : item.title_en}
                        </span>
                        <span
                          className={`text-[10px] px-1.5 py-0.5 rounded-full font-medium ${
                            item.priority === 'essential'
                              ? 'bg-amber-500/20 text-amber-300 border border-amber-500/35'
                              : 'bg-slate-800 text-slate-300 border border-slate-700'
                          }`}
                        >
                          {item.priority === 'essential'
                            ? lang === 'zh'
                              ? '必备'
                              : 'Essential'
                            : lang === 'zh'
                            ? '建议'
                            : 'Recommended'}
                        </span>
                      </div>
                      <p className="text-xs text-slate-400 leading-relaxed">
                        {lang === 'zh' ? item.detail_zh : item.detail_en}
                      </p>
                    </div>
                  </div>
                ))}
              </div>
            </div>

            {/* Risk & Divergence Advisories */}
            <div className="glass-panel rounded-2xl p-5 space-y-3 border border-slate-700/40">
              <h3 className="text-sm font-semibold flex items-center gap-2">
                <AlertTriangle className="w-4 h-4 text-amber-400" />
                {lang === 'zh' ? '风险与多模型分歧提示' : 'Risk & Divergence Advisories'}
              </h3>

              {plan.risk_flags.length === 0 ? (
                <div className="rounded-xl p-4 bg-emerald-500/10 border border-emerald-500/30 flex items-center gap-3 text-xs text-emerald-300">
                  <ShieldCheck className="w-5 h-5 shrink-0 text-emerald-400" />
                  <div>
                    <div className="font-semibold">
                      {lang === 'zh'
                        ? '目标时段无显著高危气象或模型分歧风险'
                        : 'No Significant Weather Hazards or Model Divergence'}
                    </div>
                    <p className="text-emerald-200/75 mt-0.5">
                      {lang === 'zh'
                        ? '各大数值模型在该日预报结论相对一致，可按常规穿衣清单放心出行。'
                        : 'Numerical weather models agree closely for this window; follow standard attire tips.'}
                    </p>
                  </div>
                </div>
              ) : (
                <div className="space-y-2.5">
                  {plan.risk_flags.map((flag, idx) => {
                    const isHigh = flag.severity === 'high';
                    return (
                      <div
                        key={idx}
                        className={`rounded-xl p-3 border flex items-start gap-3 ${
                          isHigh
                            ? 'bg-rose-500/12 border-rose-500/35'
                            : 'bg-amber-500/10 border-amber-500/30'
                        }`}
                      >
                        <AlertTriangle
                          className={`w-4 h-4 mt-0.5 shrink-0 ${isHigh ? 'text-rose-400' : 'text-amber-400'}`}
                        />
                        <div className="space-y-0.5 text-xs">
                          <div className={`font-semibold ${isHigh ? 'text-rose-300' : 'text-amber-300'}`}>
                            {lang === 'zh' ? flag.title_zh : flag.title_en}
                          </div>
                          <p className="text-slate-300 leading-relaxed">
                            {lang === 'zh' ? flag.detail_zh : flag.detail_en}
                          </p>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </div>

          {/* Hour-by-Hour Suitability Timeline */}
          <div className="glass-panel rounded-2xl p-5 space-y-3 border border-slate-700/40">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-sm font-semibold flex items-center gap-2">
                <Clock className="w-4 h-4 text-cyan-400" />
                {lang === 'zh'
                  ? `逐小时适宜度与融合气象明细（${plan.hourly_slots.length} 小时）`
                  : `Hourly Suitability & Fused Weather (${plan.hourly_slots.length} hrs)`}
              </h3>
              {canAuditHours && (
                <span className="text-[11px] text-slate-400">
                  {lang === 'zh' ? '点击任意小时卡片可抽屉审计 6 源明细' : 'Click any hour to audit 6 raw models'}
                </span>
              )}
            </div>

            <div className="flex gap-2.5 overflow-x-auto pb-2">
              {plan.hourly_slots.map((slot) => {
                const sp = scorePalette(slot.score);
                return (
                  <button
                    key={slot.timestamp}
                    type="button"
                    onClick={() => handleInspectSlot(slot)}
                    className={`min-w-[118px] shrink-0 rounded-2xl p-3 text-left glass-card border border-slate-700/40 space-y-2 transition-all ${
                      canAuditHours ? 'hover:border-sky-400/60 cursor-pointer' : 'cursor-default'
                    }`}
                  >
                    <div className="flex items-center justify-between text-xs tabular-nums">
                      <span className="font-semibold">{String(slot.local_hour).padStart(2, '0')}:00</span>
                      <span className={`font-bold ${sp.text}`}>{Math.round(slot.score)}</span>
                    </div>

                    <div className="h-1.5 rounded-full bg-slate-800 overflow-hidden">
                      <div className={`h-full rounded-full ${sp.bar}`} style={{ width: `${slot.score}%` }} />
                    </div>

                    <div className="flex items-center justify-between">
                      <WeatherIcon condition={slot.condition} className="w-6 h-6" />
                      <div className="text-right tabular-nums">
                        <div className="text-sm font-bold leading-tight">{formatTemp(slot.temp_c, unit, 1)}</div>
                        <div className="text-[10px] text-slate-400">
                          {lang === 'zh' ? '体' : 'FL'} {formatTemp(slot.feels_like_c, unit, 0)}
                        </div>
                      </div>
                    </div>

                    <div className="text-[10px] text-slate-400 space-y-0.5 tabular-nums border-t border-slate-700/35 pt-1.5">
                      <div className="flex justify-between">
                        <span>P10–P90</span>
                        <span>
                          {formatTemp(slot.temp_p10, unit, 0).replace(/[°CFK]/g, '')}~
                          {formatTemp(slot.temp_p90, unit, 0)}
                        </span>
                      </div>
                      <div className="flex justify-between text-cyan-300">
                        <span>{lang === 'zh' ? '降水' : 'Rain'}</span>
                        <span>{Math.round(slot.precip_prob_pct)}%</span>
                      </div>
                      <div className="flex justify-between">
                        <span>{formatWindDir(slot.wind_dir_deg, lang)}</span>
                        <span>{formatWind(slot.wind_speed_ms, unit)}</span>
                      </div>
                      <div className="flex justify-between">
                        <span>{lang === 'zh' ? '共识' : 'Cons.'}</span>
                        <span>{Math.round(slot.consensus_score)}%</span>
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Next 72-Hour Optimal Windows Overview */}
          {plan.next_72h_windows.length > 0 && (
            <div className="glass-panel rounded-2xl p-5 space-y-3 border border-slate-700/40">
              <div className="flex items-center justify-between">
                <h3 className="text-sm font-semibold flex items-center gap-2">
                  <Sparkles className="w-4 h-4 text-emerald-400" />
                  {lang === 'zh'
                    ? `${cityDisplayName(plan.city, lang)} · 未来 72 小时各活动最佳窗口`
                    : `${plan.city.name} · Peak Activity Windows (Next 72h)`}
                </h3>
                <span className="text-[11px] text-slate-400">
                  {lang === 'zh' ? '点击卡片快速切换对应活动' : 'Click card to inspect activity'}
                </span>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-3">
                {plan.next_72h_windows.map((win) => {
                  const wp = scorePalette(win.score);
                  return (
                    <button
                      key={win.activity_id}
                      type="button"
                      onClick={() => setActivity(win.activity_id as ActivityId)}
                      className="text-left rounded-2xl p-3.5 glass-card border border-slate-700/40 hover:border-sky-400/50 transition-all space-y-1.5 cursor-pointer"
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-semibold">
                          {lang === 'zh' ? win.title_zh : win.title_en}
                        </span>
                        <span className={`text-xs px-2 py-0.5 rounded-full border font-bold tabular-nums ${wp.badge}`}>
                          {Math.round(win.score)}
                        </span>
                      </div>
                      <p className="text-[11px] text-slate-400 leading-relaxed">
                        {lang === 'zh' ? win.reason_zh : win.reason_en}
                      </p>
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      )}
        </>
      )}
    </div>
  );
};

export default TripPlannerView;
