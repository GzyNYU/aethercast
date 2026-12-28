import React, { useEffect, useRef, useState } from 'react';
import maplibregl from 'maplibre-gl';
import { Crosshair, Pause, Play, Radar } from 'lucide-react';
import { type BasemapMode, MapControlsBar } from '../components/MapControlsBar';
import { MapPinCard } from '../components/map/MapPinCard';
import { SpatialFieldCanvas } from '../components/map/SpatialFieldCanvas';
import { WindFieldCanvas } from '../components/map/WindFieldCanvas';
import { isTouchDevice } from '../lib/platform';
import { transport } from '../lib/transport';
import type {
  AtmosphericLevel,
  FusedWeatherReport,
  RadarFrames,
  SpatialWeatherGrid,
} from '../lib/types';
import { cityDisplayName, formatLocalTime, formatTemp } from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';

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
          tiles: ['https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Dark_Gray_Reference/MapServer/tile/{z}/{y}/{x}'],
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
        tiles: [`https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/${baseService}/MapServer/tile/{z}/{y}/{x}`],
        tileSize: 256,
        maxzoom: 16,
        attribution: '© Esri · RainViewer',
      },
      labels: {
        type: 'raster',
        tiles: [`https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/${refService}/MapServer/tile/{z}/{y}/{x}`],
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
  const { cities, activeCityId, report, reportCache, unit, lang, theme, addAndSelectCity } =
    useWeatherStore();
  const mapContainerRef = useRef<HTMLDivElement>(null);
  const mapRef = useRef<maplibregl.Map | null>(null);
  const markersRef = useRef<maplibregl.Marker[]>([]);

  const [basemapMode, setBasemapMode] = useState<BasemapMode>(theme === 'light' ? 'light' : 'dark');
  const [level, setLevel] = useState<AtmosphericLevel>('surface');
  const [timelineMode, setTimelineMode] = useState<'radar' | 'forecast'>('radar');
  const [radar, setRadar] = useState<RadarFrames | null>(null);
  const [frameIdx, setFrameIdx] = useState(0);
  const [forecastHourIdx, setForecastHourIdx] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [opacity, setOpacity] = useState(0.68);
  const [showRadar, setShowRadar] = useState(true);
  const [showSatelliteIr, setShowSatelliteIr] = useState(false);
  const [showWindParticles, setShowWindParticles] = useState(true);
  const [showIsobars, setShowIsobars] = useState(false);
  const [showThermal, setShowThermal] = useState(false);
  const [showAlertPolygons, setShowAlertPolygons] = useState(true);
  const [spatialGrid, setSpatialGrid] = useState<SpatialWeatherGrid | null>(null);
  const [viewportTick, setViewportTick] = useState(0);
  const [styleEpoch, setStyleEpoch] = useState(0);
  const [pinLoading, setPinLoading] = useState(false);
  const [pinReport, setPinReport] = useState<FusedWeatherReport | null>(null);
  const [mapError, setMapError] = useState<string | null>(null);

  const activeCity = cities.find((c) => c.id === activeCityId) ?? cities[0];
  const allFrames = [...(radar?.past ?? []), ...(radar?.nowcast ?? [])];
  const currentFrame = allFrames[Math.min(frameIdx, Math.max(0, allFrames.length - 1))];
  const forecastMaxIdx = Math.max(0, Math.min(47, (report?.hourly.length ?? 1) - 1));
  const activeForecastPt = report?.hourly[Math.min(forecastHourIdx, forecastMaxIdx)];

  useEffect(() => {
    setBasemapMode((prev) => (prev === 'satellite' || prev === 'street' ? prev : theme === 'light' ? 'light' : 'dark'));
  }, [theme]);

  useEffect(() => {
    transport
      .getRadarFrames()
      .then((res) => {
        setRadar(res);
        setFrameIdx(Math.max(0, res.past.length - 1));
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (!playing) return;
    if (timelineMode === 'radar' && allFrames.length < 2) return;
    const id = window.setInterval(() => {
      if (timelineMode === 'radar') {
        setFrameIdx((i) => (i + 1) % allFrames.length);
      } else {
        setForecastHourIdx((i) => (i + 1) % Math.max(1, forecastMaxIdx + 1));
      }
    }, 650);
    return () => window.clearInterval(id);
  }, [playing, timelineMode, allFrames.length, forecastMaxIdx]);

  useEffect(() => {
    if (!mapContainerRef.current || mapRef.current) return;
    const center: [number, number] = activeCity ? [activeCity.lon, activeCity.lat] : [116.4, 39.9];
    let map: maplibregl.Map;
    try {
      map = new maplibregl.Map({
        container: mapContainerRef.current,
        style: buildBasemapStyle(basemapMode),
        center,
        zoom: 4.5,
        attributionControl: { compact: true },
      });
    } catch (err) {
      setMapError(err instanceof Error ? err.message : 'WebGL map initialization unavailable');
      return;
    }
    if (!isTouchDevice()) map.addControl(new maplibregl.NavigationControl(), 'top-right');
    map.on('style.load', () => setStyleEpoch((n) => n + 1));
    map.on('moveend', () => setViewportTick((n) => n + 1));
    map.on('click', (e) => {
      setPinLoading(true);
      transport
        .fetchPointWeather(e.lngLat.lat, e.lngLat.lng, undefined, 5)
        .then((r) => setPinReport(r))
        .finally(() => setPinLoading(false));
    });
    mapRef.current = map;
    return () => {
      map.remove();
      mapRef.current = null;
    };
  }, []);

  useEffect(() => {
    mapRef.current?.setStyle(buildBasemapStyle(basemapMode));
  }, [basemapMode]);

  useEffect(() => {
    const map = mapRef.current;
    if (!map || (!showWindParticles && !showIsobars && !showThermal && level === 'surface')) return;
    const b = map.getBounds();
    const hour = timelineMode === 'forecast' ? forecastHourIdx : 0;
    const timer = window.setTimeout(() => {
      transport
        .getSpatialField(b.getSouth(), b.getWest(), b.getNorth(), b.getEast(), hour, level)
        .then((g) => setSpatialGrid(g))
        .catch(() => {});
    }, 320);
    return () => window.clearTimeout(timer);
  }, [viewportTick, forecastHourIdx, timelineMode, showWindParticles, showIsobars, showThermal, level]);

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
        const pt =
          timelineMode === 'forecast'
            ? cached.hourly[Math.min(forecastHourIdx, cached.hourly.length - 1)]
            : cached.current;
        const tempSpan = document.createElement('span');
        tempSpan.style.cssText = 'color:#38bdf8;font-family:monospace';
        tempSpan.textContent = formatTemp(pt?.temp_c ?? cached.current.temp_c, unit, 0);
        el.appendChild(tempSpan);
      }
      el.addEventListener('click', (e) => {
        e.stopPropagation();
        map.flyTo({ center: [c.lon, c.lat], zoom: 6.5, duration: 900 });
        if (cached) setPinReport(cached);
        else {
          setPinLoading(true);
          transport
            .fetchPointWeather(c.lat, c.lon, cityDisplayName(c, lang), 5)
            .then((r) => setPinReport(r))
            .finally(() => setPinLoading(false));
        }
      });
      markersRef.current.push(new maplibregl.Marker({ element: el }).setLngLat([c.lon, c.lat]).addTo(map));
    }
  }, [cities, reportCache, unit, lang, styleEpoch, timelineMode, forecastHourIdx]);

  useEffect(() => {
    const map = mapRef.current;
    if (!map) return;
    const applyLayer = () => {
      if (map.getLayer('rainviewer-layer')) map.removeLayer('rainviewer-layer');
      if (map.getSource('rainviewer')) map.removeSource('rainviewer');
      if (map.getLayer('rainviewer-sat-layer')) map.removeLayer('rainviewer-sat-layer');
      if (map.getSource('rainviewer-sat')) map.removeSource('rainviewer-sat');
      const beforeId = map.getLayer('labels-layer') ? 'labels-layer' : undefined;

      if (showSatelliteIr && radar?.satellite?.length) {
        const satFrame = radar.satellite[radar.satellite.length - 1];
        map.addSource('rainviewer-sat', {
          type: 'raster',
          tiles: [satFrame.tile_url_template],
          tileSize: 256,
          minzoom: 0,
          maxzoom: 7,
        });
        map.addLayer(
          {
            id: 'rainviewer-sat-layer',
            type: 'raster',
            source: 'rainviewer-sat',
            paint: { 'raster-opacity': Math.min(0.6, opacity), 'raster-resampling': 'linear' },
          },
          beforeId
        );
      }
      if (!showRadar || timelineMode !== 'radar' || !allFrames.length) return;
      const frame = allFrames[Math.min(frameIdx, allFrames.length - 1)];
      if (!frame) return;
      map.addSource('rainviewer', {
        type: 'raster',
        tiles: [frame.tile_url_template],
        tileSize: 256,
        minzoom: 0,
        maxzoom: 7,
      });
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
    if (map.isStyleLoaded()) applyLayer();
    else map.once('style.load', applyLayer);
  }, [frameIdx, allFrames.length, opacity, radar, styleEpoch, showRadar, showSatelliteIr, timelineMode]);

  const windReport = pinReport ?? report;
  const alertFeatures = (() => {
    const seen = new Set<string>();
    const features: Array<{
      type: 'Feature';
      geometry: Record<string, unknown>;
      properties: { event: string; severity: string; color: string; headline: string };
    }> = [];
    const reports = [windReport, ...Object.values(reportCache)];
    for (const rep of reports) {
      if (!rep?.alerts?.length) continue;
      for (const a of rep.alerts) {
        if (!a.geometry_geojson) continue;
        const key = `${a.event}:${a.headline}`;
        if (seen.has(key)) continue;
        seen.add(key);
        const sev = a.severity.toLowerCase();
        const color = sev.includes('extreme')
          ? '#ef4444'
          : sev.includes('severe')
          ? '#f97316'
          : '#f59e0b';
        features.push({
          type: 'Feature',
          geometry: a.geometry_geojson,
          properties: {
            event: a.event,
            severity: a.severity,
            color,
            headline: a.headline,
          },
        });
      }
    }
    return features;
  })();

  useEffect(() => {
    const map = mapRef.current;
    if (!map) return;
    const applyAlerts = () => {
      if (map.getLayer('nws-alerts-outline')) map.removeLayer('nws-alerts-outline');
      if (map.getLayer('nws-alerts-fill')) map.removeLayer('nws-alerts-fill');
      if (map.getSource('nws-alerts')) map.removeSource('nws-alerts');
      if (!showAlertPolygons || !alertFeatures.length) return;
      const beforeId = map.getLayer('labels-layer') ? 'labels-layer' : undefined;
      map.addSource('nws-alerts', {
        type: 'geojson',
        data: {
          type: 'FeatureCollection',
          features: alertFeatures as never,
        },
      });
      map.addLayer(
        {
          id: 'nws-alerts-fill',
          type: 'fill',
          source: 'nws-alerts',
          paint: {
            'fill-color': ['get', 'color'],
            'fill-opacity': 0.24,
          },
        },
        beforeId
      );
      map.addLayer(
        {
          id: 'nws-alerts-outline',
          type: 'line',
          source: 'nws-alerts',
          paint: {
            'line-color': ['get', 'color'],
            'line-width': 2,
            'line-dasharray': [3, 2],
          },
        },
        beforeId
      );
    };
    if (map.isStyleLoaded()) applyAlerts();
    else map.once('style.load', applyAlerts);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [showAlertPolygons, styleEpoch, alertFeatures.length, windReport?.fetched_at_utc]);

  const windPt =
    timelineMode === 'forecast' && windReport?.hourly.length
      ? windReport.hourly[Math.min(forecastHourIdx, windReport.hourly.length - 1)]
      : windReport?.current;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold flex items-center gap-2">
            <Radar className="w-5 h-5 text-sky-400" />
            {lang === 'zh'
              ? '全球交互式雷达、高空 850/500hPa 与 WebGL 风场'
              : 'Interactive Global Radar, 850/500 hPa Upper-Air & WebGL Wind'}
          </h2>
          <p className="hidden sm:flex text-xs text-slate-400 mt-0.5 items-center gap-1.5">
            <Crosshair className="w-3.5 h-3.5 text-cyan-400" />
            {lang === 'zh'
              ? '点击任意坐标触发 6 源实时融合；支持红外云图、高空位势高度线与 GPU 风场流线'
              : 'Click anywhere for 6-source fusion; toggle Sat IR, upper-air contours & GPU wind streamlines'}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 w-full sm:w-auto">
          <div className="inline-flex rounded-lg p-0.5 bg-slate-900/70 border border-slate-800 text-[11px]">
            <button
              onClick={() => { setPlaying(false); setTimelineMode('radar'); }}
              className={`px-2 py-1 rounded-md font-medium cursor-pointer transition-colors ${
                timelineMode === 'radar' ? 'bg-sky-500 text-white' : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              {lang === 'zh' ? '实况雷达' : 'Live Radar'}
            </button>
            <button
              onClick={() => { setPlaying(false); setTimelineMode('forecast'); }}
              className={`px-2 py-1 rounded-md font-medium cursor-pointer transition-colors ${
                timelineMode === 'forecast' ? 'bg-violet-500 text-white' : 'text-slate-400 hover:text-slate-200'
              }`}
            >
              {lang === 'zh' ? '预测 +48h' : 'Forecast +48h'}
            </button>
          </div>

          <MapControlsBar
            basemapMode={basemapMode}
            setBasemapMode={setBasemapMode}
            level={level}
            setLevel={setLevel}
            showRadar={showRadar}
            setShowRadar={setShowRadar}
            showSatelliteIr={showSatelliteIr}
            setShowSatelliteIr={setShowSatelliteIr}
            showWindParticles={showWindParticles}
            setShowWindParticles={setShowWindParticles}
            showIsobars={showIsobars}
            setShowIsobars={setShowIsobars}
            showThermal={showThermal}
            setShowThermal={setShowThermal}
            showAlertPolygons={showAlertPolygons}
            setShowAlertPolygons={setShowAlertPolygons}
            alertPolygonCount={alertFeatures.length}
            hasSatelliteFrames={Boolean(radar?.satellite?.length)}
            cities={cities}
            lang={lang}
            onFlyToCity={(c) => mapRef.current?.flyTo({ center: [c.lon, c.lat], zoom: 6.5, duration: 900 })}
          />
        </div>
      </div>

      <div className="relative rounded-3xl overflow-hidden border border-slate-700/50 h-[calc(100dvh-16.5rem)] min-h-[380px] sm:h-[620px]">
        <div ref={mapContainerRef} className="w-full h-full" />

        {mapError && (
          <div className="absolute inset-0 z-10 flex items-center justify-center bg-slate-950/90 text-xs text-slate-300 p-6 text-center">
            {lang === 'zh'
              ? `当前环境暂不支持 WebGL 地图渲染（${mapError}）`
              : `WebGL map canvas unavailable in this environment (${mapError})`}
          </div>
        )}

        <SpatialFieldCanvas
          spatialGrid={spatialGrid}
          showThermal={showThermal}
          showIsobars={showIsobars}
          level={level}
          viewportTick={viewportTick}
        />

        <WindFieldCanvas
          spatialGrid={spatialGrid}
          fallbackSpeedMs={windPt?.wind_speed_ms ?? 3.5}
          fallbackDirDeg={windPt?.wind_dir_deg ?? 285}
          level={level}
          enabled={showWindParticles}
        />

        <MapPinCard
          pinLoading={pinLoading}
          pinReport={pinReport}
          unit={unit}
          lang={lang}
          onClose={() => setPinReport(null)}
          onSaveCity={addAndSelectCity}
        />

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

          <div className="flex-1 min-w-[160px]">
            {timelineMode === 'radar' ? (
              <>
                <div className="flex items-center justify-between text-xs mb-1">
                  <span className="font-medium text-sky-300">
                    {lang === 'zh' ? 'RainViewer 实时降水雷达' : 'RainViewer Live Radar'}
                    {level !== 'surface' ? ` · ${level.toUpperCase()}` : ''}
                  </span>
                  <span className="tabular-nums text-slate-300">
                    {currentFrame
                      ? formatLocalTime(currentFrame.time, activeCity?.timezone || 'UTC', {
                          month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit',
                        })
                      : '--:--'}
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={Math.max(0, allFrames.length - 1)}
                  value={frameIdx}
                  onChange={(e) => { setPlaying(false); setFrameIdx(Number(e.target.value)); }}
                  className="w-full accent-sky-400 cursor-pointer"
                />
              </>
            ) : (
              <>
                <div className="flex items-center justify-between text-xs mb-1">
                  <span className="font-medium text-violet-300">
                    {lang === 'zh' ? `融合预报时间轴 (T+${forecastHourIdx}h)` : `Fused Forecast (T+${forecastHourIdx}h / +48h)`}
                  </span>
                  <span className="tabular-nums text-slate-300">
                    {activeForecastPt
                      ? formatLocalTime(activeForecastPt.timestamp, activeCity?.timezone || 'UTC', {
                          month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit',
                        })
                      : '--:--'}
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={forecastMaxIdx}
                  value={Math.min(forecastHourIdx, forecastMaxIdx)}
                  onChange={(e) => { setPlaying(false); setForecastHourIdx(Number(e.target.value)); }}
                  className="w-full accent-violet-400 cursor-pointer"
                />
              </>
            )}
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
