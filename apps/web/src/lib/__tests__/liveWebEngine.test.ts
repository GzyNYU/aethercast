import { describe, expect, it } from 'vitest';
import {
  dewPointC,
  madZScores,
  median,
  quantile,
  wbgtC,
  weightedHuber,
} from '../liveWebEngine';
import { convertTemp, formatTemp } from '../units';

describe('liveWebEngine meteorology math', () => {
  it('computes median and quantiles accurately', () => {
    expect(median([10, 2, 6])).toBe(6);
    expect(median([1, 2, 3, 4])).toBe(2.5);
    expect(quantile([0, 10], 0.25)).toBeCloseTo(2.5, 5);
  });

  it('rejects extreme outliers via MAD + Huber M-estimation', () => {
    const vals = [10.0, 10.2, 9.9, 10.1, 42.0];
    const zs = madZScores(vals);
    expect(Math.abs(zs[4])).toBeGreaterThan(3.5);
    const weights = zs.map((z) => (Math.abs(z) > 3.5 ? 0.1 : 1.0));
    const est = weightedHuber(vals, weights, 1.5);
    expect(est).toBeGreaterThan(9.5);
    expect(est).toBeLessThan(11.0);
  });

  it('bounds dew point and WBGT physically', () => {
    expect(dewPointC(24, 65)).toBeLessThanOrEqual(24);
    const hot = wbgtC(34, 80, 1, 9);
    const cool = wbgtC(10, 40, 5, 1);
    expect(hot).toBeGreaterThan(30);
    expect(hot).toBeGreaterThan(cool);
  });
});

describe('unit conversion helpers', () => {
  it('converts metric to imperial and scientific', () => {
    expect(convertTemp(0, 'imperial')).toBeCloseTo(32, 3);
    expect(convertTemp(0, 'scientific')).toBeCloseTo(273.15, 2);
    expect(formatTemp(12.34, 'metric', 1)).toBe('12.3°C');
  });
});
