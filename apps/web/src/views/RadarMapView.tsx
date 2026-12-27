import React, { useEffect, useRef, useState } from 'react';
import maplibregl from 'maplibre-gl';
import { Crosshair, Loader2, Pause, Play, Plus, Radar, Wind, X } from 'lucide-react';
import { WeatherIcon } from '../components/WeatherIcon';
import { isTouchDevice } from '../lib/platform';
import { transport } from '../lib/transport';
import type { FusedWeatherReport, RadarFrames } from '../lib/types';
import { cityDisplayName, formatLocalTime, formatTemp, formatWind, formatWindDir } from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';

type BasemapMode = 'dark' | 'satellite' | 'light' | 'street';

function buildBasemapStyle(mode: BasemapMode): maplibregl.StyleSpecification {
  if (mode === 'satellite') {
    return {
      version: 8,
      sources: {
        basemap: {
          type: 'raster',
          tiles: ['https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}'],
          tileSize: 256,
          maxzoom: 17,
          attribution: '© Esri · RainViewer',
        },
        labels: {
          type: 'raster',
          tiles: [
            'https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Dark_Gray_Reference/MapServer/tile/{z}/{y}/{x}',
          ],
          tileSize: 256,
          maxzoom: 16,
        },
      },
      layers: [
        { id: 'basemap-layer', type: 'raster', source: 'basemap' },
        { id: 'labels-layer', type: 'raster', source: 'labels', paint: { 'raster-opacity': 0.85 } },
      ],
    };
  }

  if (mode === 'street') {
    return {
      version: 8,
      sources: {
        basemap: {
          type: 'raster',
          tiles: ['https://tile.openstreetmap.org/{z}/{x}/{y}.png'],
          tileSize: 256,
          maxzoom: 18,
          attribution: '© OpenStreetMap · RainViewer',
        },
      },
      layers: [{ id: 'basemap-layer', type: 'raster', source: 'basemap' }],
    };
  }

  const isLight = mode === 'light';
  const baseService = isLight ? 'World_Light_Gray_Base' : 'World_Dark_Gray_Base';
  const refService = isLight ? 'World_Light_Gray_Reference' : 'World_Dark_Gray_Reference';

  return {
    version: 8,
    sources: {
      basemap: {
        type: 'raster',
        tiles: [
          `https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/${baseService}/MapServer/tile/{z}/{y}/{x}`,
        ],
        tileSize: 256,
        maxzoom: 16,
        attribution: '© Esri · RainViewer',
      },
      labels: {
        type: 'raster',
        tiles: [
          `https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/${refService}/MapServer/tile/{z}/{y}/{x}`,
        ],
        tileSize: 256,
        maxzoom: 16,
      },
    },
    layers: [
      { id: 'basemap-layer', type: 'raster', source: 'basemap' },
      { id: 'labels-layer', type: 'raster', source: 'labels' },
    ],
  };
}

export const RadarMapView: React.FC = () => {
  const { cities, activeCityId, report, reportCache, unit, lang, theme, addAndSelectCity } = useWeatherStore();
  const mapContainerRef = useRef<HTMLDivElement>(null);
  const windCanvasRef = useRef<HTMLCanvasElement>(null);
  const mapRef = useRef<maplibregl.Map | null>(null);
  const markersRef = useRef<maplibregl.Marker[]>([]);

  const [basemapMode, setBasemapMode] = useState<BasemapMode>(theme === 'light' ? 'light' : 'dark');
  const [timelineMode, setTimelineMode] = useState<'radar' | 'forecast'>('radar');
  const [radar, setRadar] = useState<RadarFrames | null>(null);
  const [frameIdx, setFrameIdx] = useState(0);
  const [forecastHourIdx, setForecastHourIdx] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [opacity, setOpacity] = useState(0.68);
  const [showRadar, setShowRadar] = useState(true);
  const [showWindParticles, setShowWindParticles] = useState(true);
  const [styleEpoch, setStyleEpoch] = useState(0);
  const [pinLoading, setPinLoading] = useState(false);
  const [pinReport, setPinReport] = useState<FusedWeatherReport | null>(null);

  const activeCity = cities.find((c) => c.id === activeCityId) ?? cities[0];

  // Sync dark/light mode changes if user isn't explicitly viewing satellite or street
  useEffect(() => {
    setBasemapMode((prev) => {
      if (prev === 'satellite' || prev === 'street') return prev;
      return theme === 'light' ? 'light' : 'dark';
    });
  }, [theme]);

  useEffect(() => {
    transport
      .getRadarFrames()
      .then((frames) => {
        setRadar(frames);
        const total = frames.past.length + frames.nowcast.length;
        setFrameIdx(Math.max(0, total - 1));
      })
      .catch(() => {});
  }, []);

  const allFrames = radar ? [...radar.past, ...radar.nowcast] : [];

  useEffect(() => {
    if (!mapContainerRef.current) return;
    const map = new maplibregl.Map({
      container: mapContainerRef.current,
      style: buildBasemapStyle(basemapMode),
      center: activeCity ? [activeCity.lon, activeCity.lat] : [116.4, 39.9],
      zoom: 4.2,
      attributionControl: false,
    });
    map.addControl(new maplibregl.NavigationControl(), 'top-right');
    map.addControl(new maplibregl.AttributionControl({ compact: true }), 'top-left');

    map.on('click', async (ev) => {
      const { lng, lat } = ev.lngLat;
      setPinLoading(true);
      try {
        const res = await transport.fetchPointWeather(lat, lng, undefined, 5);
        setPinReport(res);
      } catch {
        // ignore transient errors
      } finally {
        setPinLoading(false);
      }
    });

    map.on('style.load', () => {
      setStyleEpoch((n) => n + 1);
    });

    mapRef.current = map;
    return () => {
      markersRef.current.forEach((m) => m.remove());
      markersRef.current = [];
      map.remove();
      mapRef.current = null;
    };
  }, []);

  useEffect(() => {
    const map = mapRef.current;
    if (!map) return;
    map.setStyle(buildBasemapStyle(basemapMode));
  }, [basemapMode]);

  useEffect(() => {
    const map = mapRef.current;
    if (!map) return;
    markersRef.current.forEach((m) => m.remove());
    markersRef.current = [];

    for (const c of cities) {
      const cached = reportCache[c.id];
      const el = document.createElement('div');
      el.className =
        'px-2.5 py-1 rounded-full bg-slate-900/90 border border-sky-400/55 text-slate-100 text-[11px] font-semibold shadow-lg cursor-pointer hover:scale-105 transition-transform flex items-center gap-1.5 backdrop-blur-md';

      const dot = document.createElement('span');
      dot.style.cssText = 'width:7px;height:7px;border-radius:999px;background:#38bdf8;display:inline-block';
      const nameSpan = document.createElement('span');
      nameSpan.textContent = cityDisplayName(c, lang);
      el.appendChild(dot);
      el.appendChild(nameSpan);

      if (cached) {
        const pt = timelineMode === 'forecast' ? cached.hourly[Math.min(forecastHourIdx, cached.hourly.length - 1)] : cached.current;
        const tempSpan = document.createElement('span');
        tempSpan.style.cssText = 'color:#38bdf8;font-family:monospace';
        tempSpan.textContent = formatTemp(pt?.temp_c ?? cached.current.temp_c, unit, 0);
        el.appendChild(tempSpan);
        if (timelineMode === 'forecast' && pt && pt.precip_mm >= 0.2) {
          const rainSpan = document.createElement('span');
          rainSpan.style.cssText = 'color:#22d3ee;font-size:10px';
          rainSpan.textContent = `${pt.precip_mm.toFixed(1)}mm`;
          el.appendChild(rainSpan);
        }
      }

      el.addEventListener('click', (e) => {
        e.stopPropagation();
        map.flyTo({ center: [c.lon, c.lat], zoom: 6.5, duration: 900 });
        if (cached) {
          setPinReport(cached);
        } else {
          setPinLoading(true);
          transport
            .fetchPointWeather(c.lat, c.lon, cityDisplayName(c, lang), 5)
            .then((r) => setPinReport(r))
            .finally(() => setPinLoading(false));
        }
      });

      const marker = new maplibregl.Marker({ element: el }).setLngLat([c.lon, c.lat]).addTo(map);
      markersRef.current.push(marker);
    }
  }, [cities, reportCache, unit, lang, styleEpoch, timelineMode, forecastHourIdx]);

  useEffect(() => {
    const map = mapRef.current;
    if (!map) return;

    const applyLayer = () => {
      if (map.getLayer('rainviewer-layer')) map.removeLayer('rainviewer-layer');
      if (map.getSource('rainviewer')) map.removeSource('rainviewer');
      if (!showRadar || timelineMode !== 'radar' || !allFrames.length) return;
      const frame = allFrames[Math.min(frameIdx, allFrames.length - 1)];
      if (!frame) return;

      map.addSource('rainviewer', {
        type: 'raster',
        tiles: [frame.tile_url_template],
        tileSize: 256,
        minzoom: 0,
        // RainViewer free public tiles support up to z=7; setting maxzoom=7 tells MapLibre
        // to smoothly overzoom z=7 radar at city zoom levels (z=8..18) instead of requesting invalid tiles!
        maxzoom: 7,
      });
      // Place radar beneath the crisp reference labels if present so city/country names remain sharp!
      const beforeId = map.getLayer('labels-layer') ? 'labels-layer' : undefined;
      map.addLayer(
        {
          id: 'rainviewer-layer',
          type: 'raster',
          source: 'rainviewer',
          paint: { 'raster-opacity': opacity, 'raster-resampling': 'linear' },
        },
        beforeId
      );
    };

    if (map.isStyleLoaded()) {
      applyLayer();
    } else {
      map.once('style.load', applyLayer);
    }
  }, [frameIdx, allFrames.length, opacity, radar, styleEpoch, showRadar, timelineMode]);

  useEffect(() => {
    const canvas = windCanvasRef.current;
    if (!canvas || !showWindParticles) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let rafId = 0;
    const syncSize = () => {
      const rect = canvas.getBoundingClientRect();
      canvas.width = Math.max(1, Math.floor(rect.width));
      canvas.height = Math.max(1, Math.floor(rect.height));
    };
    syncSize();
    const ro = new ResizeObserver(syncSize);
    ro.observe(canvas);

    const windReport = pinReport ?? report;
    const windPt =
      timelineMode === 'forecast' && windReport?.hourly.length
        ? windReport.hourly[Math.min(forecastHourIdx, windReport.hourly.length - 1)]
        : windReport?.current;
    const spd = Math.max(1.2, Math.min(18, windPt?.wind_speed_ms ?? 3.5));
    const dirDeg = windPt?.wind_dir_deg ?? 285;
    const rad = ((dirDeg + 180) * Math.PI) / 180;
    const vxBase = Math.sin(rad) * (0.45 + spd * 0.22);
    const vyBase = -Math.cos(rad) * (0.45 + spd * 0.22);

    const count = isTouchDevice() ? 60 : 135;
    const particles = Array.from({ length: count }, () => ({
      x: Math.random() * canvas.width,
      y: Math.random() * canvas.height,
      age: Math.random() * 90,
      maxAge: 55 + Math.random() * 65,
    }));

    const isLightBg = basemapMode === 'light' || basemapMode === 'street';
    const stroke = isLightBg ? 'rgba(2, 132, 199, 0.55)' : 'rgba(125, 211, 252, 0.58)';

    const tick = () => {
      ctx.globalCompositeOperation = 'destination-in';
      ctx.fillStyle = 'rgba(0, 0, 0, 0.90)';
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.globalCompositeOperation = 'source-over';
      ctx.strokeStyle = stroke;
      ctx.lineWidth = 1.35;

      for (const p of particles) {
        const curl = Math.sin(p.y * 0.008 + p.x * 0.004) * 0.35;
        const nx = p.x + vxBase + curl;
        const ny = p.y + vyBase + Math.cos(p.x * 0.006) * 0.25;

        ctx.beginPath();
        ctx.moveTo(p.x, p.y);
        ctx.lineTo(nx, ny);
        ctx.stroke();

        p.x = nx;
        p.y = ny;
        p.age += 1;

        if (p.age > p.maxAge || p.x < 0 || p.x > canvas.width || p.y < 0 || p.y > canvas.height) {
          p.x = Math.random() * canvas.width;
          p.y = Math.random() * canvas.height;
          p.age = 0;
        }
      }
      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      ctx.clearRect(0, 0, canvas.width, canvas.height);
    };
  }, [showWindParticles, pinReport, report, basemapMode, timelineMode, forecastHourIdx]);

  useEffect(() => {
    if (!playing) return;
    if (timelineMode === 'radar') {
      if (allFrames.length < 2) return;
      const timer = setInterval(() => {
        setFrameIdx((idx) => (idx + 1) % allFrames.length);
      }, 650);
      return () => clearInterval(timer);
    }
    const maxHours = Math.min(48, report?.hourly.length ?? 48);
    if (maxHours < 2) return;
    const timer = setInterval(() => {
      setForecastHourIdx((idx) => (idx + 1) % maxHours);
    }, 600);
    return () => clearInterval(timer);
  }, [playing, allFrames.length, timelineMode, report?.hourly.length]);

  const currentFrame = allFrames[frameIdx];
  const forecastMaxIdx = Math.max(0, Math.min(47, (report?.hourly.length ?? 48) - 1));
  const activeForecastPt = report?.hourly.length
    ? report.hourly[Math.min(forecastHourIdx, report.hourly.length - 1)]
    : null;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold flex items-center gap-2">
            <Radar className="w-5 h-5 text-sky-400" />
            {lang === 'zh' ? '全球交互式降水雷达、动态风场与即点即融地图' : 'Interactive Global Radar, Wind Flow & Click-to-Fuse Map'}
          </h2>
          <p className="hidden sm:flex text-xs text-slate-400 mt-0.5 items-center gap-1.5">
            <Crosshair className="w-3.5 h-3.5 text-cyan-400" />
            {lang === 'zh'
              ? '免 Key 全球高清底图（暗色/卫星/浅色/街道）；点击任意经纬度触发 6 源实时融合'
              : 'Zero-key global basemaps (Dark / Satellite / Light / Street); click anywhere for 6-source fusion'}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 w-full sm:w-auto">
          {/* Timeline Mode Switcher: Live Radar vs +48h Forecast */}
          <div className="inline-flex rounded-lg p-0.5 bg-slate-900/70 border border-slate-800 text-[11px]">
            <button
              onClick={() => {
                setPlaying(false);
                setTimelineMode('radar');
              }}
              className={`px-2 py-1 rounded-md font-medium cursor-pointer transition-colors ${
                timelineMode === 'radar' ? 'bg-sky-500 text-white' : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              {lang === 'zh' ? '实况雷达' : 'Live Radar'}
            </button>
            <button
              onClick={() => {
                setPlaying(false);
                setTimelineMode('forecast');
              }}
              className={`px-2 py-1 rounded-md font-medium cursor-pointer transition-colors ${
                timelineMode === 'forecast' ? 'bg-violet-500 text-white' : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              {lang === 'zh' ? '预测 +48h' : 'Forecast +48h'}
            </button>
          </div>

          {/* Basemap Style Switcher */}
          <div className="inline-flex rounded-lg p-0.5 bg-slate-900/70 border border-slate-800 text-[11px]">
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
              showRadar
                ? 'bg-sky-500/20 text-sky-300 border-sky-400/45'
                : 'glass-card text-slate-400'
            }`}
          >
            <Radar className="w-3.5 h-3.5" />
            {lang === 'zh' ? '降水雷达' : 'Radar'}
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

          <div className="flex flex-nowrap sm:flex-wrap items-center gap-1.5 overflow-x-auto pb-0.5 w-full sm:w-auto">
            {cities.slice(0, 6).map((c) => (
              <button
                key={c.id}
                onClick={() => mapRef.current?.flyTo({ center: [c.lon, c.lat], zoom: 6.5, duration: 900 })}
                className="shrink-0 px-2.5 py-1 rounded-lg text-xs glass-card hover:border-sky-400/50 transition-colors cursor-pointer"
              >
                {cityDisplayName(c, lang)}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className="relative rounded-3xl overflow-hidden border border-slate-700/50 h-[calc(100dvh-16.5rem)] min-h-[380px] sm:h-[620px]">
        <div ref={mapContainerRef} className="w-full h-full" />

        {showWindParticles && (
          <canvas ref={windCanvasRef} className="absolute inset-0 w-full h-full pointer-events-none z-10" />
        )}

        {(pinLoading || pinReport) && (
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
                  <button
                    onClick={() => setPinReport(null)}
                    className="p-1 rounded-lg hover:bg-slate-700/50 text-slate-400 cursor-pointer"
                  >
                    <X className="w-4 h-4" />
                  </button>
                </div>

                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-3">
                    <WeatherIcon condition={pinReport.current.condition} className="w-10 h-10" />
                    <div>
                      <div className="text-2xl font-bold tabular-nums">
                        {formatTemp(pinReport.current.temp_c, unit, 1)}
                      </div>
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
                    onClick={() => addAndSelectCity(pinReport.city)}
                    className="w-full py-2 rounded-xl bg-sky-500/20 hover:bg-sky-500/30 border border-sky-400/40 text-sky-300 text-xs font-medium flex items-center justify-center gap-1.5 cursor-pointer"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    {lang === 'zh' ? '将此坐标收藏到关注城市' : 'Save Pin to Watchlist'}
                  </button>
                )}
              </div>
            ) : null}
          </div>
        )}

        {timelineMode === 'forecast' && activeForecastPt && (
          <div className="absolute top-28 right-3 sm:right-4 z-20 glass-panel rounded-2xl px-3.5 py-2.5 border border-violet-400/40 shadow-xl text-xs space-y-1 min-w-[180px]">
            <div className="flex items-center justify-between gap-3">
              <span className="font-semibold text-violet-300">
                T+{forecastHourIdx}h · {activeCity ? cityDisplayName(activeCity, lang) : ''}
              </span>
              <span className="tabular-nums text-[11px] text-emerald-400 font-semibold">
                {Math.round(activeForecastPt.consensus_score)}%
              </span>
            </div>
            <div className="flex items-baseline justify-between gap-2 tabular-nums">
              <span className="text-lg font-bold">{formatTemp(activeForecastPt.temp_c, unit, 1)}</span>
              <span className="text-[10px] text-slate-400">
                P10–90 {formatTemp(activeForecastPt.temp_p10, unit, 0)}~{formatTemp(activeForecastPt.temp_p90, unit, 0)}
              </span>
            </div>
            <div className="flex items-center justify-between text-[10px] text-slate-400 tabular-nums">
              <span>{activeForecastPt.precip_mm.toFixed(1)} mm/h</span>
              <span>{Math.round(activeForecastPt.cloud_cover_pct)}% cloud</span>
              <span>{Math.round(activeForecastPt.pressure_hpa)} hPa</span>
            </div>
          </div>
        )}

        <div className="absolute bottom-3 inset-x-3 sm:bottom-4 sm:inset-x-4 z-20 glass-panel rounded-2xl px-3 py-2 sm:px-4 sm:py-3 flex items-center gap-2 sm:gap-3 border border-slate-700/60">
          <button
            onClick={() => setPlaying((p) => !p)}
            disabled={timelineMode === 'radar' ? allFrames.length < 2 : forecastMaxIdx < 1}
            className={`w-9 h-9 rounded-xl text-white flex items-center justify-center shrink-0 cursor-pointer disabled:opacity-40 ${
              timelineMode === 'forecast' ? 'bg-violet-500 hover:bg-violet-400' : 'bg-sky-500 hover:bg-sky-400'
            }`}
          >
            {playing ? <Pause className="w-4 h-4" /> : <Play className="w-4 h-4 ml-0.5" />}
          </button>

          <div className="flex-1 min-w-[180px]">
            {timelineMode === 'radar' ? (
              <>
                <div className="flex items-center justify-between text-xs mb-1">
                  <span className="font-medium text-sky-300">
                    {lang === 'zh' ? 'RainViewer 实时降水雷达回波' : 'RainViewer Live Precipitation Radar'}
                  </span>
                  <span className="tabular-nums text-slate-300">
                    {currentFrame
                      ? formatLocalTime(currentFrame.time, activeCity?.timezone || 'UTC', {
                          month: 'numeric',
                          day: 'numeric',
                          hour: '2-digit',
                          minute: '2-digit',
                        })
                      : '--:--'}
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={Math.max(0, allFrames.length - 1)}
                  value={frameIdx}
                  onChange={(e) => {
                    setPlaying(false);
                    setFrameIdx(Number(e.target.value));
                  }}
                  className="w-full accent-sky-400 cursor-pointer"
                />
              </>
            ) : (
              <>
                <div className="flex items-center justify-between text-xs mb-1">
                  <span className="font-medium text-violet-300">
                    {lang === 'zh' ? `融合预报时间轴 (T+${forecastHourIdx}h / +48h)` : `Fused Forecast Timeline (T+${forecastHourIdx}h / +48h)`}
                  </span>
                  <span className="tabular-nums text-slate-300">
                    {activeForecastPt
                      ? formatLocalTime(activeForecastPt.timestamp, activeCity?.timezone || 'UTC', {
                          month: 'numeric',
                          day: 'numeric',
                          hour: '2-digit',
                          minute: '2-digit',
                        })
                      : '--:--'}
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={forecastMaxIdx}
                  value={Math.min(forecastHourIdx, forecastMaxIdx)}
                  onChange={(e) => {
                    setPlaying(false);
                    setForecastHourIdx(Number(e.target.value));
                  }}
                  className="w-full accent-violet-400 cursor-pointer"
                />
              </>
            )}
          </div>

          <div className="hidden sm:flex flex-col gap-0.5 text-[10px] text-slate-400">
            <div className="flex justify-between">
              <span>{lang === 'zh' ? '小雨' : 'Light'}</span>
              <span>{lang === 'zh' ? '暴雨 dBZ' : 'Heavy'}</span>
            </div>
            <div className="w-28 h-2 rounded-full bg-gradient-to-r from-sky-400 via-emerald-400 via-amber-400 to-rose-500" />
          </div>

          <div className="hidden sm:flex items-center gap-2 text-xs text-slate-400">
            <span>{lang === 'zh' ? '透明度' : 'Opacity'}</span>
            <input
              type="range"
              min={0.15}
              max={0.95}
              step={0.05}
              value={opacity}
              onChange={(e) => setOpacity(Number(e.target.value))}
              className="w-16 accent-cyan-400 cursor-pointer"
            />
          </div>
        </div>
      </div>
    </div>
  );
};
export default RadarMapView;
