import { describe, expect, it } from 'vitest';
import manifest from '../../../public/manifest.json';
import {
  auroraVisibilityPct,
  computeSoundingIndices,
  cqrInterval,
  dewPointC,
  empiricalCrps,
  feelsLikeC,
  isotonicCalibrateProbs,
  lclCloudBaseM,
  leadTimeWeightFactor,
  madZScores,
  median,
  minutely15PeakMmH,
  moistAdiabatDtDlnp,
  moonIlluminationPct,
  multiVarNowcastDeltas,
  nowcastNudgeDelta,
  quantile,
  rhFromTempDewpoint,
  satMixingRatioGKg,
  stargazingScore,
  wbgtC,
  weightedHuber,
} from '../wasmMath';

describe('wasmMath shared meteorological primitives', () => {
  it('computes lead-time aware AI vs physics weight tilt accurately', () => {
    const iconD1 = leadTimeWeightFactor('open_meteo_icon', 12);
    const aifsD1 = leadTimeWeightFactor('open_meteo_aifs', 12);
    expect(iconD1).toBeGreaterThan(aifsD1);

    const iconD5 = leadTimeWeightFactor('open_meteo_icon', 120);
    const aifsD5 = leadTimeWeightFactor('open_meteo_aifs', 120);
    expect(aifsD5).toBeGreaterThan(1.3);
    expect(aifsD5).toBeGreaterThan(iconD5);
  });

  it('produces strictly wider monotonic CQR intervals', () => {
    const [lo, hi] = cqrInterval(15.0, 14.4, 15.7, 1.25, 0.3);
    expect(lo).toBeLessThan(14.4);
    expect(hi).toBeGreaterThan(15.7);
    expect(hi - lo).toBeGreaterThan(2.0);
  });

  it('handles thermodynamic invariants and empirical CRPS', () => {
    expect(dewPointC(22, 55)).toBeLessThan(22);
    expect(wbgtC(30, 70, 2, 7)).toBeGreaterThan(20);
    expect(wbgtC(30, 70, 2, 7)).toBeLessThan(40);
    expect(empiricalCrps([10, 12, 14], 12)).toBeGreaterThanOrEqual(0);
  });

  it('computes wind chill accurately at low temperature and high wind', () => {
    expect(feelsLikeC(-5, 50, 8)).toBeLessThan(-5);
  });

  it('computes median and quantiles monotonically', () => {
    const data = [14, 10, 12, 18, 16];
    expect(median(data)).toBe(14);
    expect(quantile(data, 0.1)).toBeLessThanOrEqual(quantile(data, 0.5));
    expect(quantile(data, 0.5)).toBeLessThanOrEqual(quantile(data, 0.9));
  });

  it('suppresses extreme outlier via MAD z-scores and Huber estimate', () => {
    const vals = [10.0, 10.2, 10.1, 9.9, 28.0];
    const zs = madZScores(vals);
    expect(Math.abs(zs[4])).toBeGreaterThan(3.5);
    const est = weightedHuber(vals, [1, 1, 1, 1, 0.1], 1.5);
    expect(est).toBeCloseTo(10.05, 1);
  });

  it('uses relative subpath-safe PWA manifest URLs for GitHub Pages /demo/', () => {
    expect(manifest.start_url.startsWith('./')).toBe(true);
    expect(manifest.scope.startsWith('./')).toBe(true);
    for (const icon of manifest.icons) {
      expect(icon.src.startsWith('./')).toBe(true);
    }
  });

  it('calibrates precipitation probabilities monotonically via PAV isotonic regression', () => {
    const cal = isotonicCalibrateProbs([0.1, 0.3, 0.4, 0.7, 0.9], [0, 1, 0, 1, 1]);
    expect(cal).toHaveLength(5);
    for (let i = 1; i < cal.length; i++) {
      expect(cal[i] + 1e-9).toBeGreaterThanOrEqual(cal[i - 1]);
    }
    expect(cal[1]).toBeCloseTo(0.5, 6);
    expect(cal[2]).toBeCloseTo(0.5, 6);
  });

  it('decays METAR nowcast assimilation nudge smoothly and gates stale/distant stations', () => {
    expect(nowcastNudgeDelta(10, 6, 10, 50, 10, 10, 0)).toBe(0);
    expect(nowcastNudgeDelta(10, 6, 120, 5, 10, 10, 0)).toBe(0);
    const d0 = nowcastNudgeDelta(10, 6, 10, 5, 0, 200, 0);
    const d3 = nowcastNudgeDelta(10, 6, 10, 5, 0, 200, 3);
    const d8 = nowcastNudgeDelta(10, 6, 10, 5, 0, 200, 8);
    expect(d0).toBeGreaterThan(d3);
    expect(d3).toBeGreaterThan(0);
    expect(d8).toBe(0);
    expect(leadTimeWeightFactor('open_meteo_hrrr', 6)).toBeGreaterThan(
      leadTimeWeightFactor('open_meteo_icon', 6)
    );
  });

  it('computes LCL cloud base, stargazing score, and lunar illumination', () => {
    expect(lclCloudBaseM(20, 12)).toBe(1000);
    expect(stargazingScore(0, 0, 0, 40, 2, 0)).toBeGreaterThan(95);
    expect(stargazingScore(100, 90, 80, 95, 12, 80)).toBeLessThan(10);
    expect(moonIlluminationPct(947182440)).toBeLessThan(1);
    expect(moonIlluminationPct(947182440 + 14.765 * 86400)).toBeGreaterThan(99);
  });

  it('computes aurora visibility probability and 15-min precipitation peak rate', () => {
    const [highProb, highMinLat] = auroraVisibilityPct(64.1, 6.0);
    const [lowProb, lowMinLat] = auroraVisibilityPct(40.7, 1.0);
    expect(highProb).toBeGreaterThan(80);
    expect(lowProb).toBeLessThan(5);
    expect(highMinLat).toBeLessThan(lowMinLat);
    expect(minutely15PeakMmH([0, 0.25, 0.8, 0.1])).toBeCloseTo(3.2, 6);
  });

  it('computes sounding thermodynamics, saturation mixing ratio, and multi-var nowcast deltas', () => {
    expect(satMixingRatioGKg(20, 1000)).toBeGreaterThan(14);
    expect(rhFromTempDewpoint(20, 20)).toBeCloseTo(100, 4);
    expect(moistAdiabatDtDlnp(20, 850)).toBeGreaterThan(25);
    const idx = computeSoundingIndices(
      [1000, 925, 850, 700, 500, 300],
      [28, 21, 15, 2, -18, -45],
      [22, 16, 12, -4, -28, -52],
      [110, 780, 1500, 3050, 5650, 9300],
      [4, 8, 12, 16, 24, 34],
      [150, 175, 200, 230, 255, 270]
    );
    expect(idx.cape_j_kg).toBeGreaterThan(500);
    expect(idx.lifted_index).toBeLessThan(0);
    expect(idx.shear_0_6km_ms).toBeGreaterThan(idx.shear_0_1km_ms);
    const d = multiVarNowcastDeltas(12, 9, 8, 6, 6, 3, 1020, 1014, 5, 0, 10, 10);
    expect(d).not.toBeNull();
    expect(d!.appliedTempDeltaC).toBeGreaterThan(2);
    expect(d!.appliedTdDeltaC!).toBeGreaterThan(1);
    expect(d!.appliedWindDeltaMs!).toBeGreaterThan(1.5);
    expect(d!.appliedPressureDeltaHpa!).toBeGreaterThan(3.5);
  });
});
