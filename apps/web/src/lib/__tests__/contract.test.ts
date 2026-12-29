import { describe, expect, it } from 'vitest';
import type {
  BestWindowReport,
  ClimateAnomaly,
  FusedWeatherReport,
  ProAtmosphereReport,
  PwsObservation,
  SoundingIndices,
} from '../types';

describe('Rust↔TypeScript schema contract', () => {
  it('validates canonical FusedWeatherReport, ClimateAnomaly, and PwsObservation shapes', () => {
    const anomaly: ClimateAnomaly = {
      normal_mean_c: 11.4,
      delta_c: 2.3,
      percentile: 82.0,
      baseline_years: 30,
      label_en: 'Warmer than 30y norm',
      label_zh: '较30年常年偏暖',
    };

    const pws: PwsObservation = {
      city_id: 'city-london',
      station_name: 'Roof-1',
      observed_at_utc: 1760000000,
      temp_c: 13.7,
      dew_point_c: 8.2,
      humidity_pct: 69.0,
      wind_speed_ms: 2.8,
      pressure_hpa: 1016.4,
      source: 'ecowitt',
    };

    const report: FusedWeatherReport = {
      city: {
        id: 'city-london',
        name: 'London',
        local_name: '伦敦',
        country: 'United Kingdom',
        country_code: 'GB',
        admin1: 'England',
        lat: 51.5072,
        lon: -0.1276,
        elevation_m: 11,
        timezone: 'Europe/London',
        group_tag: 'Global',
        sort_order: 0,
      },
      fetched_at_utc: 1760000000,
      is_partial: false,
      active_source_count: 6,
      total_enabled_sources: 6,
      used_offline_fallback: false,
      has_learned_priors: true,
      current: {
        timestamp: 1760000000,
        temp_c: 13.7,
        temp_p10: 12.1,
        temp_p25: 12.9,
        temp_p75: 14.5,
        temp_p90: 15.2,
        temp_min: 11.8,
        temp_max: 15.6,
        temp_spread_std: 0.9,
        temp_baseline_median: 13.5,
        temp_simple_mean: 13.6,
        conformal_scale_applied: 1.05,
        feels_like_c: 12.8,
        dew_point_c: 8.2,
        wet_bulb_c: 10.6,
        wbgt_c: 11.8,
        vpd_kpa: 0.48,
        humidity_pct: 69,
        pressure_hpa: 1016.4,
        wind_speed_ms: 2.8,
        wind_p10_ms: 1.9,
        wind_p90_ms: 4.3,
        wind_dir_deg: 225,
        wind_dir_consensus: 0.91,
        precip_mm: 0,
        precip_p10: 0,
        precip_p90: 0.1,
        precip_prob_pct: 10,
        uv_index: 2.4,
        cloud_cover_pct: 40,
        condition: {
          category: 'partly_cloudy',
          intensity: 1,
          is_day: true,
          label_zh: '多云',
          label_en: 'Partly Cloudy',
        },
        hazard_preserved: false,
        consensus_score: 91,
        consensus_tier: 'high',
        outlier_count: 0,
        active_sources: 6,
        effective_independent_sources: 5.4,
        contributions: [],
      },
      hourly: [],
      daily: [],
      aqi: null,
      alerts: [],
      custom_alerts: [],
      divergence_alerts: [],
      provider_statuses: [],
      metar_observation: {
        icao_id: `PWS:${pws.station_name}`,
        station_name: pws.station_name,
        observed_at_utc: pws.observed_at_utc,
        temp_c: pws.temp_c,
        dew_point_c: pws.dew_point_c ?? null,
        wind_speed_ms: pws.wind_speed_ms ?? null,
        wind_dir_deg: null,
        altimeter_hpa: pws.pressure_hpa ?? null,
        raw_ob: null,
        lat: 51.5072,
        lon: -0.1276,
        elevation_m: 11,
        distance_km: 0,
        flight_category: null,
        visibility_m: null,
      },
      nowcast_assimilation: {
        applied: true,
        station_icao: 'PWS:Roof-1',
        distance_km: 0,
        obs_age_min: 5,
        raw_delta_c: 0.9,
        applied_t0_delta_c: 0.8,
        confidence: 0.92,
        decay_tau_hours: 3.0,
        pre_assimilation_temp_c: 12.9,
        applied_dew_point_delta_c: 0.4,
        applied_wind_delta_ms: -0.3,
        applied_pressure_delta_hpa: 1.2,
      },
      climate_anomaly: anomaly,
    };

    expect(report.current.wind_p10_ms ?? 0).toBeLessThanOrEqual(report.current.wind_speed_ms);
    expect(report.current.wind_speed_ms).toBeLessThanOrEqual(report.current.wind_p90_ms ?? 0);
    expect(report.climate_anomaly?.baseline_years).toBe(30);
    expect(report.metar_observation?.icao_id.startsWith('PWS:')).toBe(true);
    expect(report.nowcast_assimilation?.applied_pressure_delta_hpa).toBe(1.2);
  });

  it('validates SoundingIndices, ProAtmosphereReport, and BestWindowReport shapes', () => {
    const indices: SoundingIndices = {
      cape_j_kg: 420,
      cin_j_kg: -35,
      lfc_hpa: 820,
      el_hpa: 340,
      lifted_index: -1.8,
      k_index: 27,
      shear_0_1km_ms: 6.2,
      shear_0_6km_ms: 14.5,
      srh_0_3km_m2s2: 118,
    };

    const pro: ProAtmosphereReport = {
      city_id: 'city-london',
      city_name: 'London',
      lat: 51.5072,
      lon: -0.1276,
      elevation_m: 11,
      generated_at_utc: 1760000000,
      surface_temp_c: 18,
      surface_dew_point_c: 11,
      lcl_cloud_base_m: 875,
      freezing_level_m: 2800,
      cape_j_kg: 420,
      visibility_m: 10000,
      flight_category: 'VFR',
      cloud_low_pct: 20,
      cloud_mid_pct: 15,
      cloud_high_pct: 10,
      stargazing_score: 78,
      moon_illumination_pct: 12,
      sounding: [],
      marine: null,
      space_weather: null,
      sounding_indices: indices,
    };

    const windows: BestWindowReport = {
      city_id: 'city-london',
      city_name: 'London',
      activity: 'hiking',
      duration_hours: 3,
      days_scanned: 5,
      generated_at_utc: 1760000000,
      windows: [
        {
          rank: 1,
          score: 91,
          start_utc: 1760010000,
          end_utc: 1760020800,
          start_local: 'Dec 29 10:00',
          end_local: 'Dec 29 13:00',
          avg_temp_c: 17.5,
          max_precip_prob_pct: 5,
          total_precip_mm: 0,
          max_wind_ms: 3.1,
          avg_cloud_pct: 25,
          avg_consensus_pct: 92,
          reason_en: 'Clear and mild with high model agreement.',
          reason_zh: '晴朗温和且模型高度一致。',
        },
      ],
    };

    expect(pro.sounding_indices?.cape_j_kg).toBe(420);
    expect(pro.sounding_indices?.srh_0_3km_m2s2).toBe(118);
    expect(windows.windows[0].rank).toBe(1);
    expect(windows.windows[0].end_utc - windows.windows[0].start_utc).toBe(3 * 3600);
  });
});
