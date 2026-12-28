import { describe, expect, it } from 'vitest';
import { formatDatePill, scorePalette } from '../../components/trip/tripPlannerConfig';
import { cityDisplayName, formatPrecip, formatTemp, formatWind, formatWindDir } from '../units';
import type { City } from '../types';

const sampleCity: City = {
  id: 'city-test',
  name: 'Beijing',
  local_name: '北京',
  country: 'China',
  country_code: 'CN',
  admin1: null,
  lat: 39.9,
  lon: 116.4,
  elevation_m: 43,
  timezone: 'Asia/Shanghai',
  group_tag: 'China',
  sort_order: 0,
};

describe('units formatting & trip planner config helpers', () => {
  it('formats temperature accurately across metric, imperial, and scientific units', () => {
    expect(formatTemp(0, 'metric', 1)).toBe('0.0°C');
    expect(formatTemp(0, 'imperial', 1)).toBe('32.0°F');
    expect(formatTemp(0, 'scientific', 1)).toBe('273.1K');
  });

  it('formats wind speed, direction, and precipitation', () => {
    expect(formatWind(10, 'metric')).toContain('m/s');
    expect(formatWind(10, 'imperial')).toContain('mph');
    expect(formatWindDir(0, 'en')).toBe('N');
    expect(formatWindDir(180, 'zh')).toBe('南');
    expect(formatPrecip(2.5, 'metric')).toContain('mm');
    expect(formatPrecip(25.4, 'imperial')).toContain('in');
  });

  it('resolves localized city display name', () => {
    expect(cityDisplayName(sampleCity, 'zh')).toBe('北京');
    expect(cityDisplayName(sampleCity, 'en')).toBe('Beijing');
  });

  it('classifies trip planner score palettes and date pills', () => {
    expect(scorePalette(85).text).toContain('emerald');
    expect(scorePalette(70).text).toContain('sky');
    expect(scorePalette(50).text).toContain('amber');
    expect(scorePalette(30).text).toContain('rose');
    expect(formatDatePill('2026-12-28', 0, 'en')).toEqual({ tag: 'Today', short: '12-28' });
    expect(formatDatePill('2026-12-29', 1, 'zh')).toEqual({ tag: '明天', short: '12-29' });
  });
});
