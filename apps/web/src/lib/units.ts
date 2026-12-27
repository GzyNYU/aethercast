import type { City, Lang, UnitSystem } from './types';

export function convertTemp(tempC: number, unit: UnitSystem): number {
  if (unit === 'imperial') return (tempC * 9) / 5 + 32;
  if (unit === 'scientific') return tempC + 273.15;
  return tempC;
}

export function tempUnitLabel(unit: UnitSystem): string {
  if (unit === 'imperial') return '°F';
  if (unit === 'scientific') return 'K';
  return '°C';
}

export function formatTemp(tempC: number, unit: UnitSystem, decimals = 1): string {
  return `${convertTemp(tempC, unit).toFixed(decimals)}${tempUnitLabel(unit)}`;
}

export function formatTempDelta(deltaC: number, unit: UnitSystem, decimals = 1): string {
  const scaled = unit === 'imperial' ? (deltaC * 9) / 5 : deltaC;
  return `${scaled.toFixed(decimals)}${tempUnitLabel(unit)}`;
}

export function formatWind(ms: number, unit: UnitSystem): string {
  if (unit === 'imperial') return `${(ms * 2.23694).toFixed(1)} mph`;
  return `${ms.toFixed(1)} m/s`;
}

export function formatPrecip(mm: number, unit: UnitSystem): string {
  if (unit === 'imperial') return `${(mm / 25.4).toFixed(2)} in`;
  return `${mm.toFixed(1)} mm`;
}

const COMPASS_EN = ['N', 'NNE', 'NE', 'ENE', 'E', 'ESE', 'SE', 'SSE', 'S', 'SSW', 'SW', 'WSW', 'W', 'WNW', 'NW', 'NNW'];
const COMPASS_ZH = ['北', '北东北', '东北', '东东北', '东', '东东南', '东南', '南东南', '南', '南西南', '西南', '西西南', '西', '西西北', '西北', '北西北'];

export function formatWindDir(deg: number, lang: Lang): string {
  const idx = Math.round((((deg % 360) + 360) % 360) / 22.5) % 16;
  return lang === 'zh' ? COMPASS_ZH[idx] : COMPASS_EN[idx];
}

export function cityDisplayName(city: City, lang: Lang): string {
  if (lang === 'zh' && city.local_name) return city.local_name;
  return city.name;
}

export function formatLocalTime(unixSecs: number, tz: string, opts?: Intl.DateTimeFormatOptions): string {
  try {
    return new Intl.DateTimeFormat('en-GB', {
      timeZone: tz || 'UTC',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
      ...opts,
    }).format(new Date(unixSecs * 1000));
  } catch {
    return new Date(unixSecs * 1000).toISOString().slice(11, 16);
  }
}

export function formatLocalShortDate(unixSecs: number, tz: string, lang: Lang): string {
  try {
    return new Intl.DateTimeFormat(lang === 'zh' ? 'zh-CN' : 'en-US', {
      timeZone: tz || 'UTC',
      month: 'numeric',
      day: 'numeric',
      weekday: 'short',
    }).format(new Date(unixSecs * 1000));
  } catch {
    return new Date(unixSecs * 1000).toISOString().slice(5, 10);
  }
}

export const MODEL_COLORS: Record<string, string> = {
  open_meteo_ecmwf: '#38bdf8',
  open_meteo_aifs: '#ec4899',
  open_meteo_gfs: '#f59e0b',
  open_meteo_icon: '#a78bfa',
  open_meteo_jma: '#fb7185',
  open_meteo_gem: '#34d399',
  open_meteo_hrrr: '#22d3ee',
  open_meteo_arome: '#c084fc',
  open_meteo_ukmo: '#facc15',
  met_norway: '#60a5fa',
  openweathermap: '#fb923c',
  weatherapi: '#2dd4bf',
  qweather: '#f43f5e',
};
