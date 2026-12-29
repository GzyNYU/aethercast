/* tslint:disable */
/* eslint-disable */

export function wasm_aurora_visibility_pct(lat_deg: number, kp_index: number): Float64Array;

export function wasm_compute_sounding_indices(p_hpa: Float64Array | number[], t_c: Float64Array | number[], td_c: Float64Array | number[], height_m: Float64Array | number[], wind_ms: Float64Array | number[], wind_dir_deg: Float64Array | number[]): Float64Array;

export function wasm_cqr_interval_p10(center: number, raw_p10: number, raw_p90: number, conformal_scale: number, cqr_pad_c: number): number;

export function wasm_cqr_interval_p90(center: number, raw_p10: number, raw_p90: number, conformal_scale: number, cqr_pad_c: number): number;

export function wasm_dew_point_c(temp_c: number, rh_pct: number): number;

export function wasm_empirical_crps(members: Float64Array | number[], y: number): number;

export function wasm_feels_like_c(temp_c: number, rh_pct: number, wind_ms: number): number;

export function wasm_isotonic_calibrate(probs: Float64Array | number[], labels: Float64Array | number[]): Float64Array;

export function wasm_lcl_cloud_base_m(temp_c: number, dew_point_c: number): number;

export function wasm_lead_time_factor(provider_id: string, lead_hours: number): number;

export function wasm_mad_z_scores(vals: Float64Array | number[], mad_floor: number): Float64Array;

export function wasm_median(vals: Float64Array | number[]): number;

export function wasm_minutely15_peak_mm_h(precip_mm: Float64Array | number[]): number;

export function wasm_moist_adiabat_dt_dlnp(temp_c: number, pressure_hpa: number): number;

export function wasm_moon_illumination_pct(unix_ts: number): number;

export function wasm_multi_var_nowcast_deltas(obs_temp_c: number, pred_temp_c: number, obs_td_c: number, pred_td_c: number, obs_wind_ms: number, pred_wind_ms: number, obs_press_hpa: number, pred_press_hpa: number, obs_age_min: number, dist_km: number, station_elev_m: number, city_elev_m: number): Float64Array;

export function wasm_nowcast_nudge_delta(obs_temp_c: number, fused_t0_c: number, obs_age_min: number, station_dist_km: number, station_elev_m: number, city_elev_m: number, lead_hours: number, tau_hours: number): number;

export function wasm_quantile(vals: Float64Array | number[], p: number): number;

export function wasm_rh_from_temp_dewpoint(temp_c: number, dew_point_c: number): number;

export function wasm_sat_mixing_ratio_g_kg(temp_c: number, pressure_hpa: number): number;

export function wasm_stargazing_score(low_cloud_pct: number, mid_cloud_pct: number, high_cloud_pct: number, humidity_pct: number, wind_ms: number, precip_prob_pct: number): number;

export function wasm_wbgt_c(temp_c: number, rh_pct: number, wind_ms: number, uv_index: number): number;

export function wasm_weighted_huber(vals: Float64Array | number[], weights: Float64Array | number[], delta: number): number;

export function wasm_wet_bulb_c(temp_c: number, rh_pct: number): number;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly wasm_aurora_visibility_pct: (a: number, b: number) => [number, number];
    readonly wasm_compute_sounding_indices: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => [number, number];
    readonly wasm_cqr_interval_p10: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly wasm_cqr_interval_p90: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly wasm_dew_point_c: (a: number, b: number) => number;
    readonly wasm_empirical_crps: (a: number, b: number, c: number) => number;
    readonly wasm_feels_like_c: (a: number, b: number, c: number) => number;
    readonly wasm_isotonic_calibrate: (a: number, b: number, c: number, d: number) => [number, number];
    readonly wasm_lcl_cloud_base_m: (a: number, b: number) => number;
    readonly wasm_lead_time_factor: (a: number, b: number, c: number) => number;
    readonly wasm_mad_z_scores: (a: number, b: number, c: number) => [number, number];
    readonly wasm_median: (a: number, b: number) => number;
    readonly wasm_minutely15_peak_mm_h: (a: number, b: number) => number;
    readonly wasm_moist_adiabat_dt_dlnp: (a: number, b: number) => number;
    readonly wasm_moon_illumination_pct: (a: number) => number;
    readonly wasm_multi_var_nowcast_deltas: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => [number, number];
    readonly wasm_nowcast_nudge_delta: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => number;
    readonly wasm_quantile: (a: number, b: number, c: number) => number;
    readonly wasm_rh_from_temp_dewpoint: (a: number, b: number) => number;
    readonly wasm_sat_mixing_ratio_g_kg: (a: number, b: number) => number;
    readonly wasm_stargazing_score: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly wasm_wbgt_c: (a: number, b: number, c: number, d: number) => number;
    readonly wasm_weighted_huber: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly wasm_wet_bulb_c: (a: number, b: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
