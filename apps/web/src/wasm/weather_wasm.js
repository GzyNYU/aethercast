/* @ts-self-types="./weather_wasm.d.ts" */

/**
 * @param {number} lat_deg
 * @param {number} kp_index
 * @returns {Float64Array}
 */
export function wasm_aurora_visibility_pct(lat_deg, kp_index) {
    const ret = wasm.wasm_aurora_visibility_pct(lat_deg, kp_index);
    var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
    return v1;
}

/**
 * @param {Float64Array | number[]} p_hpa
 * @param {Float64Array | number[]} t_c
 * @param {Float64Array | number[]} td_c
 * @param {Float64Array | number[]} height_m
 * @param {Float64Array | number[]} wind_ms
 * @param {Float64Array | number[]} wind_dir_deg
 * @returns {Float64Array}
 */
export function wasm_compute_sounding_indices(p_hpa, t_c, td_c, height_m, wind_ms, wind_dir_deg) {
    let ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3, ptr4, len4, ptr5, len5;
    try {
        ptr0 = passArrayF64ToWasm0(p_hpa, wasm.__wbindgen_malloc);
        len0 = WASM_VECTOR_LEN;
        ptr1 = passArrayF64ToWasm0(t_c, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
        ptr2 = passArrayF64ToWasm0(td_c, wasm.__wbindgen_malloc);
        len2 = WASM_VECTOR_LEN;
        ptr3 = passArrayF64ToWasm0(height_m, wasm.__wbindgen_malloc);
        len3 = WASM_VECTOR_LEN;
        ptr4 = passArrayF64ToWasm0(wind_ms, wasm.__wbindgen_malloc);
        len4 = WASM_VECTOR_LEN;
        ptr5 = passArrayF64ToWasm0(wind_dir_deg, wasm.__wbindgen_malloc);
        len5 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr5) { wasm.__wbindgen_free(ptr5, len5 * 8, 8); }
        if (ptr4) { wasm.__wbindgen_free(ptr4, len4 * 8, 8); }
        if (ptr3) { wasm.__wbindgen_free(ptr3, len3 * 8, 8); }
        if (ptr2) { wasm.__wbindgen_free(ptr2, len2 * 8, 8); }
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 8, 8); }
        if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 8, 8); }
        throw e;
    }
    const ret = wasm.wasm_compute_sounding_indices(ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3, ptr4, len4, ptr5, len5);
    var v7 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
    return v7;
}

/**
 * @param {number} center
 * @param {number} raw_p10
 * @param {number} raw_p90
 * @param {number} conformal_scale
 * @param {number} cqr_pad_c
 * @returns {number}
 */
export function wasm_cqr_interval_p10(center, raw_p10, raw_p90, conformal_scale, cqr_pad_c) {
    const ret = wasm.wasm_cqr_interval_p10(center, raw_p10, raw_p90, conformal_scale, cqr_pad_c);
    return ret;
}

/**
 * @param {number} center
 * @param {number} raw_p10
 * @param {number} raw_p90
 * @param {number} conformal_scale
 * @param {number} cqr_pad_c
 * @returns {number}
 */
export function wasm_cqr_interval_p90(center, raw_p10, raw_p90, conformal_scale, cqr_pad_c) {
    const ret = wasm.wasm_cqr_interval_p90(center, raw_p10, raw_p90, conformal_scale, cqr_pad_c);
    return ret;
}

/**
 * @param {number} temp_c
 * @param {number} rh_pct
 * @returns {number}
 */
export function wasm_dew_point_c(temp_c, rh_pct) {
    const ret = wasm.wasm_dew_point_c(temp_c, rh_pct);
    return ret;
}

/**
 * @param {Float64Array | number[]} members
 * @param {number} y
 * @returns {number}
 */
export function wasm_empirical_crps(members, y) {
    const val2 = +y;
    const ptr0 = passArrayF64ToWasm0(members, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.wasm_empirical_crps(ptr0, len0, val2);
    return ret;
}

/**
 * @param {number} temp_c
 * @param {number} rh_pct
 * @param {number} wind_ms
 * @returns {number}
 */
export function wasm_feels_like_c(temp_c, rh_pct, wind_ms) {
    const ret = wasm.wasm_feels_like_c(temp_c, rh_pct, wind_ms);
    return ret;
}

/**
 * @param {Float64Array | number[]} probs
 * @param {Float64Array | number[]} labels
 * @returns {Float64Array}
 */
export function wasm_isotonic_calibrate(probs, labels) {
    let ptr0, len0, ptr1, len1;
    try {
        ptr0 = passArrayF64ToWasm0(probs, wasm.__wbindgen_malloc);
        len0 = WASM_VECTOR_LEN;
        ptr1 = passArrayF64ToWasm0(labels, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 8, 8); }
        if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 8, 8); }
        throw e;
    }
    const ret = wasm.wasm_isotonic_calibrate(ptr0, len0, ptr1, len1);
    var v3 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
    return v3;
}

/**
 * @param {number} temp_c
 * @param {number} dew_point_c
 * @returns {number}
 */
export function wasm_lcl_cloud_base_m(temp_c, dew_point_c) {
    const ret = wasm.wasm_lcl_cloud_base_m(temp_c, dew_point_c);
    return ret;
}

/**
 * @param {string} provider_id
 * @param {number} lead_hours
 * @returns {number}
 */
export function wasm_lead_time_factor(provider_id, lead_hours) {
    const val2 = +lead_hours;
    const ptr0 = passStringToWasm0(provider_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.wasm_lead_time_factor(ptr0, len0, val2);
    return ret;
}

/**
 * @param {Float64Array | number[]} vals
 * @param {number} mad_floor
 * @returns {Float64Array}
 */
export function wasm_mad_z_scores(vals, mad_floor) {
    const val2 = +mad_floor;
    const ptr0 = passArrayF64ToWasm0(vals, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.wasm_mad_z_scores(ptr0, len0, val2);
    var v3 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
    return v3;
}

/**
 * @param {Float64Array | number[]} vals
 * @returns {number}
 */
export function wasm_median(vals) {
    const ptr0 = passArrayF64ToWasm0(vals, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.wasm_median(ptr0, len0);
    return ret;
}

/**
 * @param {Float64Array | number[]} precip_mm
 * @returns {number}
 */
export function wasm_minutely15_peak_mm_h(precip_mm) {
    const ptr0 = passArrayF64ToWasm0(precip_mm, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.wasm_minutely15_peak_mm_h(ptr0, len0);
    return ret;
}

/**
 * @param {number} temp_c
 * @param {number} pressure_hpa
 * @returns {number}
 */
export function wasm_moist_adiabat_dt_dlnp(temp_c, pressure_hpa) {
    const ret = wasm.wasm_moist_adiabat_dt_dlnp(temp_c, pressure_hpa);
    return ret;
}

/**
 * @param {number} unix_ts
 * @returns {number}
 */
export function wasm_moon_illumination_pct(unix_ts) {
    const ret = wasm.wasm_moon_illumination_pct(unix_ts);
    return ret;
}

/**
 * @param {number} obs_temp_c
 * @param {number} pred_temp_c
 * @param {number} obs_td_c
 * @param {number} pred_td_c
 * @param {number} obs_wind_ms
 * @param {number} pred_wind_ms
 * @param {number} obs_press_hpa
 * @param {number} pred_press_hpa
 * @param {number} obs_age_min
 * @param {number} dist_km
 * @param {number} station_elev_m
 * @param {number} city_elev_m
 * @returns {Float64Array}
 */
export function wasm_multi_var_nowcast_deltas(obs_temp_c, pred_temp_c, obs_td_c, pred_td_c, obs_wind_ms, pred_wind_ms, obs_press_hpa, pred_press_hpa, obs_age_min, dist_km, station_elev_m, city_elev_m) {
    const ret = wasm.wasm_multi_var_nowcast_deltas(obs_temp_c, pred_temp_c, obs_td_c, pred_td_c, obs_wind_ms, pred_wind_ms, obs_press_hpa, pred_press_hpa, obs_age_min, dist_km, station_elev_m, city_elev_m);
    var v1 = getArrayF64FromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 8, 8);
    return v1;
}

/**
 * @param {number} obs_temp_c
 * @param {number} fused_t0_c
 * @param {number} obs_age_min
 * @param {number} station_dist_km
 * @param {number} station_elev_m
 * @param {number} city_elev_m
 * @param {number} lead_hours
 * @param {number} tau_hours
 * @returns {number}
 */
export function wasm_nowcast_nudge_delta(obs_temp_c, fused_t0_c, obs_age_min, station_dist_km, station_elev_m, city_elev_m, lead_hours, tau_hours) {
    const ret = wasm.wasm_nowcast_nudge_delta(obs_temp_c, fused_t0_c, obs_age_min, station_dist_km, station_elev_m, city_elev_m, lead_hours, tau_hours);
    return ret;
}

/**
 * @param {Float64Array | number[]} vals
 * @param {number} p
 * @returns {number}
 */
export function wasm_quantile(vals, p) {
    const val2 = +p;
    const ptr0 = passArrayF64ToWasm0(vals, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.wasm_quantile(ptr0, len0, val2);
    return ret;
}

/**
 * @param {number} temp_c
 * @param {number} dew_point_c
 * @returns {number}
 */
export function wasm_rh_from_temp_dewpoint(temp_c, dew_point_c) {
    const ret = wasm.wasm_rh_from_temp_dewpoint(temp_c, dew_point_c);
    return ret;
}

/**
 * @param {number} temp_c
 * @param {number} pressure_hpa
 * @returns {number}
 */
export function wasm_sat_mixing_ratio_g_kg(temp_c, pressure_hpa) {
    const ret = wasm.wasm_sat_mixing_ratio_g_kg(temp_c, pressure_hpa);
    return ret;
}

/**
 * @param {number} low_cloud_pct
 * @param {number} mid_cloud_pct
 * @param {number} high_cloud_pct
 * @param {number} humidity_pct
 * @param {number} wind_ms
 * @param {number} precip_prob_pct
 * @returns {number}
 */
export function wasm_stargazing_score(low_cloud_pct, mid_cloud_pct, high_cloud_pct, humidity_pct, wind_ms, precip_prob_pct) {
    const ret = wasm.wasm_stargazing_score(low_cloud_pct, mid_cloud_pct, high_cloud_pct, humidity_pct, wind_ms, precip_prob_pct);
    return ret;
}

/**
 * @param {number} temp_c
 * @param {number} rh_pct
 * @param {number} wind_ms
 * @param {number} uv_index
 * @returns {number}
 */
export function wasm_wbgt_c(temp_c, rh_pct, wind_ms, uv_index) {
    const ret = wasm.wasm_wbgt_c(temp_c, rh_pct, wind_ms, uv_index);
    return ret;
}

/**
 * @param {Float64Array | number[]} vals
 * @param {Float64Array | number[]} weights
 * @param {number} delta
 * @returns {number}
 */
export function wasm_weighted_huber(vals, weights, delta) {
    const val3 = +delta;
    let ptr0, len0, ptr1, len1;
    try {
        ptr0 = passArrayF64ToWasm0(vals, wasm.__wbindgen_malloc);
        len0 = WASM_VECTOR_LEN;
        ptr1 = passArrayF64ToWasm0(weights, wasm.__wbindgen_malloc);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_free(ptr1, len1 * 8, 8); }
        if (ptr0) { wasm.__wbindgen_free(ptr0, len0 * 8, 8); }
        throw e;
    }
    const ret = wasm.wasm_weighted_huber(ptr0, len0, ptr1, len1, val3);
    return ret;
}

/**
 * @param {number} temp_c
 * @param {number} rh_pct
 * @returns {number}
 */
export function wasm_wet_bulb_c(temp_c, rh_pct) {
    const ret = wasm.wasm_wet_bulb_c(temp_c, rh_pct);
    return ret;
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./weather_wasm_bg.js": import0,
    };
}

function getArrayF64FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat64ArrayMemory0().subarray(ptr / 8, ptr / 8 + len);
}

let cachedFloat64ArrayMemory0 = null;
function getFloat64ArrayMemory0() {
    if (cachedFloat64ArrayMemory0 === null || cachedFloat64ArrayMemory0.byteLength === 0) {
        cachedFloat64ArrayMemory0 = new Float64Array(wasm.memory.buffer);
    }
    return cachedFloat64ArrayMemory0;
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function passArrayF64ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 8, 8) >>> 0;
    getFloat64ArrayMemory0().set(arg, ptr / 8);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedFloat64ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('weather_wasm_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
