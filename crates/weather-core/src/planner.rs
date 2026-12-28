use crate::types::{
    ActivityWindow, BestWindowReport, FusedHourlyPoint, FusedWeatherReport, PackingItem,
    RankedWeatherWindow, TripHourSlot, TripPeriodBlock, TripPlanReport, TripPlanRequest,
    TripRiskFlag, TripSubScores,
};
use chrono::{TimeZone, Timelike, Utc};
use chrono_tz::Tz;

struct ActivityProfile {
    id: &'static str,
    title_zh: &'static str,
    title_en: &'static str,
    ideal_temp_c: f64,
    temp_tolerance_c: f64,
    wind_comfort_ms: f64,
    rain_sensitivity: f64,
    cloud_pref_photo: bool,
    span_h: usize,
}

fn profile_for(activity: &str) -> ActivityProfile {
    match activity {
        "running_cycling" => ActivityProfile {
            id: "running_cycling",
            title_zh: "户外跑步 / 骑行",
            title_en: "Running & Cycling",
            ideal_temp_c: 14.0,
            temp_tolerance_c: 13.0,
            wind_comfort_ms: 5.5,
            rain_sensitivity: 1.15,
            cloud_pref_photo: false,
            span_h: 2,
        },
        "camping_hiking" => ActivityProfile {
            id: "camping_hiking",
            title_zh: "露营 / 徒步登山",
            title_en: "Camping & Hiking",
            ideal_temp_c: 18.0,
            temp_tolerance_c: 12.0,
            wind_comfort_ms: 5.0,
            rain_sensitivity: 1.35,
            cloud_pref_photo: false,
            span_h: 4,
        },
        "photography" => ActivityProfile {
            id: "photography",
            title_zh: "风光 / 街拍摄影",
            title_en: "Photography",
            ideal_temp_c: 16.0,
            temp_tolerance_c: 20.0,
            wind_comfort_ms: 7.5,
            rain_sensitivity: 1.0,
            cloud_pref_photo: true,
            span_h: 3,
        },
        "commute_drive" => ActivityProfile {
            id: "commute_drive",
            title_zh: "通勤 / 驾车出行",
            title_en: "Commute & Driving",
            ideal_temp_c: 18.0,
            temp_tolerance_c: 28.0,
            wind_comfort_ms: 10.5,
            rain_sensitivity: 0.9,
            cloud_pref_photo: false,
            span_h: 2,
        },
        "outdoor_dining" => ActivityProfile {
            id: "outdoor_dining",
            title_zh: "户外休闲 / 亲子公园",
            title_en: "Leisure & Park",
            ideal_temp_c: 21.0,
            temp_tolerance_c: 11.0,
            wind_comfort_ms: 4.5,
            rain_sensitivity: 1.4,
            cloud_pref_photo: false,
            span_h: 3,
        },
        _ => ActivityProfile {
            id: "city_walk",
            title_zh: "城市漫步 / 逛岛观光",
            title_en: "City Walk & Sightseeing",
            ideal_temp_c: 18.0,
            temp_tolerance_c: 15.0,
            wind_comfort_ms: 6.5,
            rain_sensitivity: 1.2,
            cloud_pref_photo: false,
            span_h: 3,
        },
    }
}

fn time_window_hours(window: &str) -> (u32, u32) {
    match window {
        "morning" => (7, 12),
        "afternoon" => (12, 18),
        "evening" => (18, 23),
        "all_24h" => (0, 23),
        _ => (8, 22), // "daytime" default
    }
}

fn score_hour(h: &FusedHourlyPoint, prof: &ActivityProfile, aqi_val: f64) -> (f64, f64, f64, f64, f64) {
    // 1. Thermal comfort (feels_like_c + wet-bulb heat stress)
    let diff = (h.feels_like_c - prof.ideal_temp_c).abs();
    let heat_stress_pen = if h.wet_bulb_c >= 28.0 {
        (h.wet_bulb_c - 27.0) * 14.0
    } else {
        0.0
    };
    let freeze_pen = if h.feels_like_c <= -8.0 {
        (-8.0 - h.feels_like_c) * 2.2
    } else {
        0.0
    };
    let thermal = (100.0 - (diff / prof.temp_tolerance_c) * 42.0 - heat_stress_pen - freeze_pen).clamp(10.0, 100.0);

    // 2. Precipitation & hazard safety (includes P90 upper tail!)
    let hazard_pen = match h.condition.category.hazard_level() {
        3 => 45.0,
        2 => 14.0,
        _ => 0.0,
    };
    let precip_pen =
        (h.precip_prob_pct * 0.55 + h.precip_mm * 14.0 + h.precip_p90 * 4.5) * prof.rain_sensitivity;
    let precip_safety = (100.0 - precip_pen - hazard_pen).clamp(5.0, 100.0);

    // 3. Wind comfort
    let excess_wind = (h.wind_speed_ms - prof.wind_comfort_ms).max(0.0);
    let chill_extra = if h.temp_c < 8.0 && h.wind_speed_ms > 4.0 {
        (h.wind_speed_ms - 4.0) * 3.0
    } else {
        0.0
    };
    let wind_comfort = (100.0 - excess_wind * 9.5 - chill_extra).clamp(10.0, 100.0);

    // 4. Forecast certainty (direct consensus score minus extreme spread penalty)
    let spread = (h.temp_max - h.temp_min).max(0.0);
    let certainty = (h.consensus_score - (spread - 3.5).max(0.0) * 4.0).clamp(15.0, 100.0);

    // Optional AQI & Photography bonuses
    let aqi_pen = ((aqi_val - 90.0).max(0.0) * 0.16).min(18.0);
    let photo_bonus = if prof.cloud_pref_photo && (15.0..=58.0).contains(&h.cloud_cover_pct) && h.precip_prob_pct < 25.0 {
        7.0
    } else {
        0.0
    };

    let overall = (0.36 * thermal + 0.34 * precip_safety + 0.16 * wind_comfort + 0.14 * certainty
        - aqi_pen
        + photo_bonus)
        .clamp(8.0, 99.0);

    (overall, thermal, precip_safety, wind_comfort, certainty)
}

/// Pure deterministic meteorological trip & activity planner.
/// Evaluates a specific target date, local time window, and activity profile on fused hourly data.
pub fn build_trip_plan(report: &FusedWeatherReport, req: &TripPlanRequest) -> TripPlanReport {
    let tz: Tz = report.city.timezone.parse().unwrap_or(chrono_tz::UTC);
    let prof = profile_for(&req.activity);
    let (h_start, h_end) = time_window_hours(&req.time_window);
    let aqi_val = report.aqi.as_ref().and_then(|a| a.us_aqi).unwrap_or(45.0);

    // Determine target local date (fallback to first available date if out of range)
    let fallback_date = report
        .daily
        .first()
        .map(|d| d.date.clone())
        .unwrap_or_else(|| Utc::now().with_timezone(&tz).format("%Y-%m-%d").to_string());
    let target_date = if req.target_date.trim().is_empty() {
        fallback_date.clone()
    } else {
        req.target_date.trim().to_string()
    };

    // Collect all fused hours belonging to `target_date` in city's local timezone
    let mut day_hours: Vec<(&FusedHourlyPoint, u32)> = report
        .hourly
        .iter()
        .filter_map(|pt| {
            let local = Utc
                .timestamp_opt(pt.timestamp, 0)
                .single()?
                .with_timezone(&tz);
            if local.format("%Y-%m-%d").to_string() == target_date {
                Some((pt, local.hour()))
            } else {
                None
            }
        })
        .collect();

    let resolved_date = if day_hours.is_empty() {
        day_hours = report
            .hourly
            .iter()
            .take(24)
            .map(|pt| {
                let hr = Utc
                    .timestamp_opt(pt.timestamp, 0)
                    .single()
                    .unwrap_or_else(Utc::now)
                    .with_timezone(&tz)
                    .hour();
                (pt, hr)
            })
            .collect();
        fallback_date
    } else {
        target_date
    };

    let selected_hours: Vec<(&FusedHourlyPoint, u32)> = {
        let filtered: Vec<_> = day_hours
            .iter()
            .copied()
            .filter(|(_, hr)| *hr >= h_start && *hr <= h_end)
            .collect();
        if filtered.is_empty() {
            day_hours.clone()
        } else {
            filtered
        }
    };

    // Score every hour in the selected window
    let mut slots = Vec::with_capacity(selected_hours.len());
    let (mut sum_ov, mut sum_th, mut sum_pr, mut sum_wi, mut sum_ce) = (0.0, 0.0, 0.0, 0.0, 0.0);

    for (pt, hr) in &selected_hours {
        let (ov, th, pr, wi, ce) = score_hour(pt, &prof, aqi_val);
        sum_ov += ov;
        sum_th += th;
        sum_pr += pr;
        sum_wi += wi;
        sum_ce += ce;
        slots.push(TripHourSlot {
            timestamp: pt.timestamp,
            local_hour: *hr,
            score: round1(ov),
            temp_c: pt.temp_c,
            feels_like_c: pt.feels_like_c,
            temp_p10: pt.temp_p10,
            temp_p90: pt.temp_p90,
            precip_prob_pct: pt.precip_prob_pct,
            precip_mm: pt.precip_mm,
            wind_speed_ms: pt.wind_speed_ms,
            wind_dir_deg: pt.wind_dir_deg,
            consensus_score: pt.consensus_score,
            condition: pt.condition.clone(),
        });
    }

    let n = slots.len().max(1) as f64;
    let overall_score = round1(sum_ov / n);
    let sub_scores = TripSubScores {
        thermal_comfort: round1(sum_th / n),
        precip_safety: round1(sum_pr / n),
        wind_comfort: round1(sum_wi / n),
        forecast_certainty: round1(sum_ce / n),
    };

    let (verdict_tier, verdict_zh, verdict_en) = if overall_score >= 80.0 {
        ("optimal", "极佳出行条件", "Optimal Conditions")
    } else if overall_score >= 64.0 {
        ("good", "总体适宜 · 注意局部提示", "Good — Minor Precautions")
    } else if overall_score >= 46.0 {
        ("caution", "条件一般 · 建议做好防护或调整时段", "Caution — Plan Around Risks")
    } else {
        ("poor", "不建议进行该活动", "Not Recommended")
    };

    // Find best continuous sub-window within the selected day
    let span = prof.span_h.min(slots.len()).max(1);
    let mut best_win: Option<(f64, usize)> = None;
    for i in 0..=slots.len().saturating_sub(span) {
        let avg = slots[i..i + span].iter().map(|s| s.score).sum::<f64>() / span as f64;
        if best_win.map(|(bs, _)| avg > bs).unwrap_or(true) {
            best_win = Some((avg, i));
        }
    }

    let best_slot_summary = best_win.map(|(b_score, idx)| {
        let sl = &slots[idx..idx + span];
        let avg_t = sl.iter().map(|s| s.temp_c).sum::<f64>() / sl.len() as f64;
        let avg_fl = sl.iter().map(|s| s.feels_like_c).sum::<f64>() / sl.len() as f64;
        let max_pop = sl.iter().map(|s| s.precip_prob_pct).fold(0.0_f64, f64::max);
        let avg_w = sl.iter().map(|s| s.wind_speed_ms).sum::<f64>() / sl.len() as f64;
        let avg_c = sl.iter().map(|s| s.consensus_score).sum::<f64>() / sl.len() as f64;
        let start_h = sl[0].local_hour;
        let end_h = (sl[sl.len() - 1].local_hour + 1).min(24);
        ActivityWindow {
            activity_id: prof.id.to_string(),
            title_zh: format!("当日最佳时段 {:02}:00–{:02}:00", start_h, end_h),
            title_en: format!("Best Window {:02}:00–{:02}:00", start_h, end_h),
            start_utc: sl[0].timestamp,
            end_utc: sl[sl.len() - 1].timestamp + 3600,
            score: round1(b_score),
            avg_temp_c: round1(avg_t),
            max_precip_prob: round1(max_pop),
            avg_wind_ms: round1(avg_w),
            avg_consensus: round1(avg_c),
            reason_zh: format!(
                "{:02}:00–{:02}:00 为当日最优窗口：融合气温 {:.1}°C（体感 {:.1}°C），风速 {:.1} m/s，降水概率 ≤{:.0}%，多源共识度 {:.0}%",
                start_h, end_h, avg_t, avg_fl, avg_w, max_pop, avg_c
            ),
            reason_en: format!(
                "{:02}:00–{:02}:00 is the prime window: fused {:.1}°C (feels {:.1}°C), wind {:.1} m/s, rain prob ≤{:.0}%, consensus {:.0}%",
                start_h, end_h, avg_t, avg_fl, avg_w, max_pop, avg_c
            ),
        }
    });

    // Build Morning (07-11), Afternoon (12-17), Evening (18-22) period cards
    let period_specs = [
        ("morning", "上午 (07:00–12:00)", "Morning (07–12)", 7u32, 11u32),
        ("afternoon", "下午 (12:00–18:00)", "Afternoon (12–18)", 12u32, 17u32),
        ("evening", "晚间 (18:00–23:00)", "Evening (18–23)", 18u32, 22u32),
    ];
    let mut periods = Vec::new();
    for (pid, lzh, len, lo, hi) in period_specs {
        let p_pts: Vec<&FusedHourlyPoint> = day_hours
            .iter()
            .filter(|(_, hr)| *hr >= lo && *hr <= hi)
            .map(|(p, _)| *p)
            .collect();
        if p_pts.is_empty() {
            continue;
        }
        let t_min = p_pts.iter().map(|p| p.temp_c).fold(f64::INFINITY, f64::min);
        let t_max = p_pts.iter().map(|p| p.temp_c).fold(f64::NEG_INFINITY, f64::max);
        let fl_avg = p_pts.iter().map(|p| p.feels_like_c).sum::<f64>() / p_pts.len() as f64;
        let pop_max = p_pts.iter().map(|p| p.precip_prob_pct).fold(0.0_f64, f64::max);
        let precip_sum: f64 = p_pts.iter().map(|p| p.precip_mm).sum();
        let w_max = p_pts.iter().map(|p| p.wind_speed_ms).fold(0.0_f64, f64::max);
        let c_avg = p_pts.iter().map(|p| p.consensus_score).sum::<f64>() / p_pts.len() as f64;
        let sc_avg = p_pts
            .iter()
            .map(|p| score_hour(p, &prof, aqi_val).0)
            .sum::<f64>()
            / p_pts.len() as f64;
        let mid_cond = p_pts[p_pts.len() / 2].condition.clone();

        periods.push(TripPeriodBlock {
            period_id: pid.to_string(),
            label_zh: lzh.to_string(),
            label_en: len.to_string(),
            score: round1(sc_avg),
            temp_min: round1(t_min),
            temp_max: round1(t_max),
            feels_like_avg: round1(fl_avg),
            precip_prob_max: round1(pop_max),
            precip_sum_mm: round1(precip_sum),
            wind_max_ms: round1(w_max),
            consensus_avg: round1(c_avg),
            condition: mid_cond,
        });
    }

    // Physical packing & attire checklist derived strictly from target window weather
    let min_fl = selected_hours.iter().map(|(p, _)| p.feels_like_c).fold(f64::INFINITY, f64::min);
    let max_fl = selected_hours.iter().map(|(p, _)| p.feels_like_c).fold(f64::NEG_INFINITY, f64::max);
    let max_t = selected_hours.iter().map(|(p, _)| p.temp_c).fold(f64::NEG_INFINITY, f64::max);
    let min_t = selected_hours.iter().map(|(p, _)| p.temp_c).fold(f64::INFINITY, f64::min);
    let max_pop = selected_hours.iter().map(|(p, _)| p.precip_prob_pct).fold(0.0_f64, f64::max);
    let max_p90_rain = selected_hours.iter().map(|(p, _)| p.precip_p90).fold(0.0_f64, f64::max);
    let max_wind = selected_hours.iter().map(|(p, _)| p.wind_speed_ms).fold(0.0_f64, f64::max);
    let max_uv = selected_hours.iter().map(|(p, _)| p.uv_index).fold(0.0_f64, f64::max);
    let max_wb = selected_hours.iter().map(|(p, _)| p.wet_bulb_c).fold(f64::NEG_INFINITY, f64::max);
    let max_spread = selected_hours
        .iter()
        .map(|(p, _)| p.temp_max - p.temp_min)
        .fold(0.0_f64, f64::max);

    let mut packing = Vec::new();
    // Attire layer
    if min_fl <= 0.0 {
        packing.push(PackingItem {
            category: "attire".into(),
            priority: "essential".into(),
            title_zh: "防风羽绒服 + 保暖内层 + 手套围巾".into(),
            title_en: "Insulated Down Coat + Windproof Shell + Gloves".into(),
            detail_zh: format!("目标时段最低体感 {:.1}°C，配合 {:.1} m/s 风速有明显风寒效应", min_fl, max_wind),
            detail_en: format!("Lowest feels-like {:.1}°C with {:.1} m/s gusts creates strong wind chill", min_fl, max_wind),
        });
    } else if min_fl <= 10.0 {
        packing.push(PackingItem {
            category: "attire".into(),
            priority: "essential".into(),
            title_zh: "毛衣/抓绒 + 防风夹克或风衣".into(),
            title_en: "Mid-Layer Fleece/Sweater + Windproof Jacket".into(),
            detail_zh: format!("体感区间 {:.1}°C ~ {:.1}°C，洋葱式叠穿便于室内外切换", min_fl, max_fl),
            detail_en: format!("Feels-like {:.1}°C to {:.1}°C; layered clothing adapts well indoors/outdoors", min_fl, max_fl),
        });
    } else if min_fl <= 20.0 {
        packing.push(PackingItem {
            category: "attire".into(),
            priority: "recommended".into(),
            title_zh: "长袖衬衫/卫衣 + 轻薄外搭".into(),
            title_en: "Long Sleeves + Light Outer Layer".into(),
            detail_zh: format!("体感舒适（{:.1}°C ~ {:.1}°C），傍晚降温可添薄外套", min_fl, max_fl),
            detail_en: format!("Comfortable feels-like ({:.1}°C to {:.1}°C); bring a light layer for evening", min_fl, max_fl),
        });
    } else {
        packing.push(PackingItem {
            category: "attire".into(),
            priority: "recommended".into(),
            title_zh: "浅色透气短袖 + 补水饮品".into(),
            title_en: "Breathable Light Attire + Hydration".into(),
            detail_zh: format!("最高体感 {:.1}°C（湿球 {:.1}°C），注意排汗与补水", max_fl, max_wb),
            detail_en: format!("Peak feels-like {:.1}°C (wet-bulb {:.1}°C); stay hydrated", max_fl, max_wb),
        });
    }

    // Rain gear
    if max_pop >= 35.0 || max_p90_rain >= 0.8 {
        packing.push(PackingItem {
            category: "rain".into(),
            priority: if max_pop >= 60.0 { "essential" } else { "recommended" }.into(),
            title_zh: if max_wind >= 8.0 { "防风冲锋衣 / 防水外套（风大慎用雨伞）" } else { "随身折叠伞 / 轻量雨衣" }.into(),
            title_en: if max_wind >= 8.0 { "Waterproof Shell (Too Windy for Umbrella)" } else { "Compact Umbrella / Rain Jacket" }.into(),
            detail_zh: format!("时段最高降水概率 {:.0}%（P90 上限 {:.1} mm/h）", max_pop, max_p90_rain),
            detail_en: format!("Peak precip probability {:.0}% (P90 tail {:.1} mm/h)", max_pop, max_p90_rain),
        });
    }

    // UV protection
    if max_uv >= 4.0 {
        packing.push(PackingItem {
            category: "sun".into(),
            priority: if max_uv >= 7.0 { "essential" } else { "recommended" }.into(),
            title_zh: "墨镜 + SPF 防晒".into(),
            title_en: "Sunglasses + Sunscreen".into(),
            detail_zh: format!("时段紫外线峰值 UV {:.1}", max_uv),
            detail_en: format!("Peak UV index reaches {:.1}", max_uv),
        });
    }

    // Air quality / pollen
    if aqi_val >= 100.0 {
        packing.push(PackingItem {
            category: "health".into(),
            priority: "recommended".into(),
            title_zh: "防颗粒物口罩（KN95）".into(),
            title_en: "Particulate Mask (N95/KN95)".into(),
            detail_zh: format!("当前空气质量 US AQI {:.0}，敏感人群减少长时间高强度户外呼吸", aqi_val),
            detail_en: format!("US AQI currently {:.0}; sensitive groups should reduce strenuous outdoor exposure", aqi_val),
        });
    }

    // Risks & uncertainty advisories
    let mut risks = Vec::new();
    if max_t - min_t >= 9.0 {
        risks.push(TripRiskFlag {
            severity: "moderate".into(),
            title_zh: format!("昼夜温差较大（{:.1}°C）", max_t - min_t),
            title_en: format!("Large Diurnal Swing ({:.1}°C)", max_t - min_t),
            detail_zh: format!("时段气温将在 {:.1}°C 与 {:.1}°C 之间波动，晚归请预留保暖层。", min_t, max_t),
            detail_en: format!("Temperature swings between {:.1}°C and {:.1}°C; keep an extra layer for evening.", min_t, max_t),
        });
    }
    if max_wind >= 7.5 {
        risks.push(TripRiskFlag {
            severity: if max_wind >= 11.0 { "high" } else { "moderate" }.into(),
            title_zh: format!("阵风偏强（峰值 {:.1} m/s）", max_wind),
            title_en: format!("Breezy / Gusty Conditions ({:.1} m/s)", max_wind),
            detail_zh: "河岸、海岛及高楼风道体感温度会显著低于气温预报，建议穿防风外层。".into(),
            detail_en: "Waterfronts, islands, and urban corridors will feel noticeably colder; wear windproof outerwear.".into(),
        });
    }
    if max_spread >= 3.5 {
        risks.push(TripRiskFlag {
            severity: if max_spread >= 5.5 { "high" } else { "moderate" }.into(),
            title_zh: format!("多模型存在明显分歧（极差 {:.1}°C）", max_spread),
            title_en: format!("Elevated Model Divergence ({:.1}°C spread)", max_spread),
            detail_zh: "ECMWF / GFS / ICON 等数值模型对该日预报存在分歧，临近出发前请再次刷新确认。".into(),
            detail_en: "Numerical models disagree on this day; refresh forecast closer to departure.".into(),
        });
    }
    if max_wb >= 28.0 {
        risks.push(TripRiskFlag {
            severity: "high".into(),
            title_zh: format!("湿热应激风险（湿球 {:.1}°C）", max_wb),
            title_en: format!("Humid Heat Stress (Wet-Bulb {:.1}°C)", max_wb),
            detail_zh: "高湿高温削弱人体排汗散热效率，避免正午剧烈运动。".into(),
            detail_en: "High wet-bulb temperature limits evaporative cooling; avoid peak midday exertion.".into(),
        });
    }
    if selected_hours.iter().any(|(p, _)| p.hazard_preserved) {
        risks.push(TripRiskFlag {
            severity: "high".into(),
            title_zh: "高危天气保全提示".into(),
            title_en: "Severe Weather Hazard Preserved".into(),
            detail_zh: "多个高权重气象源提示该时段存在雷暴或冻雨风险，请高度警惕。".into(),
            detail_en: "Multiple weighted models flag thunderstorm or freezing rain risk during this window.".into(),
        });
    }

    let day_summary = report.daily.iter().find(|d| d.date == resolved_date);
    let city_zh = report.city.local_name.as_deref().unwrap_or(&report.city.name);

    let headline_zh = format!(
        "{} {} · {} 适宜度 {:.0}/100（{}）",
        resolved_date, city_zh, prof.title_zh, overall_score, verdict_zh
    );
    let headline_en = format!(
        "{} {} · {} Score {:.0}/100 ({})",
        resolved_date, report.city.name, prof.title_en, overall_score, verdict_en
    );

    TripPlanReport {
        city: report.city.clone(),
        target_date: resolved_date,
        activity_id: prof.id.to_string(),
        activity_title_zh: prof.title_zh.to_string(),
        activity_title_en: prof.title_en.to_string(),
        time_window: req.time_window.clone(),
        overall_score,
        verdict_tier: verdict_tier.to_string(),
        verdict_zh: verdict_zh.to_string(),
        verdict_en: verdict_en.to_string(),
        headline_zh,
        headline_en,
        sub_scores,
        sunrise_utc: day_summary.map(|d| d.sunrise_utc),
        sunset_utc: day_summary.map(|d| d.sunset_utc),
        best_window: best_slot_summary,
        periods,
        hourly_slots: slots,
        packing_checklist: packing,
        risk_flags: risks,
        next_72h_windows: find_72h_activity_windows(report),
        available_dates: report.daily.iter().map(|d| d.date.clone()).collect(),
        generated_at_utc: Utc::now().timestamp(),
    }
}

/// Scan the next 72 hours across 4 core outdoor activities to highlight peak windows.
pub fn find_72h_activity_windows(report: &FusedWeatherReport) -> Vec<ActivityWindow> {
    let tz: Tz = report.city.timezone.parse().unwrap_or(chrono_tz::UTC);
    let hours: Vec<_> = report.hourly.iter().take(72).collect();
    if hours.len() < 3 {
        return vec![];
    }
    let aqi_val = report.aqi.as_ref().and_then(|a| a.us_aqi).unwrap_or(45.0);

    let act_ids = ["city_walk", "running_cycling", "camping_hiking", "photography"];
    let mut out = Vec::new();

    for aid in act_ids {
        let prof = profile_for(aid);
        let span = prof.span_h.min(hours.len());
        let mut best: Option<(f64, usize)> = None;

        for start in 0..=hours.len().saturating_sub(span) {
            let slice = &hours[start..start + span];
            let first_local = Utc
                .timestamp_opt(slice[0].timestamp, 0)
                .single()
                .unwrap_or_else(Utc::now)
                .with_timezone(&tz)
                .hour();
            if !(7..=19).contains(&first_local) {
                continue;
            }
            let avg_sc = slice
                .iter()
                .map(|p| score_hour(p, &prof, aqi_val).0)
                .sum::<f64>()
                / span as f64;
            if best.map(|(bs, _)| avg_sc > bs).unwrap_or(true) {
                best = Some((avg_sc, start));
            }
        }

        if let Some((score, idx)) = best {
            let slice = &hours[idx..idx + span];
            let avg_t = slice.iter().map(|p| p.temp_c).sum::<f64>() / slice.len() as f64;
            let max_pop = slice.iter().map(|p| p.precip_prob_pct).fold(0.0_f64, f64::max);
            let avg_w = slice.iter().map(|p| p.wind_speed_ms).sum::<f64>() / slice.len() as f64;
            let avg_c = slice.iter().map(|p| p.consensus_score).sum::<f64>() / slice.len() as f64;

            let s_local = Utc
                .timestamp_opt(slice[0].timestamp, 0)
                .single()
                .unwrap_or_else(Utc::now)
                .with_timezone(&tz)
                .format("%m-%d %H:00")
                .to_string();
            let e_local = Utc
                .timestamp_opt(slice[slice.len() - 1].timestamp + 3600, 0)
                .single()
                .unwrap_or_else(Utc::now)
                .with_timezone(&tz)
                .format("%H:00")
                .to_string();

            out.push(ActivityWindow {
                activity_id: prof.id.to_string(),
                title_zh: prof.title_zh.to_string(),
                title_en: prof.title_en.to_string(),
                start_utc: slice[0].timestamp,
                end_utc: slice[slice.len() - 1].timestamp + 3600,
                score: round1(score),
                avg_temp_c: round1(avg_t),
                max_precip_prob: round1(max_pop),
                avg_wind_ms: round1(avg_w),
                avg_consensus: round1(avg_c),
                reason_zh: format!(
                    "{}–{} 均温 {:.1}°C，降水概率 ≤{:.0}%，风速 {:.1} m/s，共识度 {:.0}%",
                    s_local, e_local, avg_t, max_pop, avg_w, avg_c
                ),
                reason_en: format!(
                    "{}–{}: avg {:.1}°C, rain prob ≤{:.0}%, wind {:.1} m/s, consensus {:.0}%",
                    s_local, e_local, avg_t, max_pop, avg_w, avg_c
                ),
            });
        }
    }

    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Score and rank the top 3 non-overlapping optimal outdoor weather windows over `days` (1–7).
pub fn find_best_weather_windows(
    report: &FusedWeatherReport,
    activity: &str,
    duration_hours: u8,
    days: u8,
) -> BestWindowReport {
    let norm_act = match activity.trim().to_ascii_lowercase().as_str() {
        "hiking" | "camping_hiking" | "camping" | "trekking" => "hiking",
        "cycling" | "biking" | "bike" | "running_cycling" => "cycling",
        "running" | "run" | "jogging" => "running",
        "stargazing" | "astronomy" | "astrophotography" | "aurora" => "stargazing",
        "photography" | "photo" => "photography",
        "sailing" | "boating" | "surfing" | "marine" => "sailing",
        "drone_flight" | "drone" | "uav" | "flying" => "drone_flight",
        "outdoor_dining" | "dining" | "picnic" | "city_walk" | "walk" => "outdoor_dining",
        _ => "hiking",
    };

    let span = (duration_hours.clamp(1, 8)) as usize;
    let scan_days = days.clamp(1, 7);
    let max_hours = (scan_days as usize) * 24;
    let hours: Vec<&FusedHourlyPoint> = report.hourly.iter().take(max_hours).collect();
    let tz: Tz = report.city.timezone.parse().unwrap_or(chrono_tz::UTC);

    let score_for_hour = |p: &FusedHourlyPoint| -> f64 {
        let local_h = Utc
            .timestamp_opt(p.timestamp, 0)
            .single()
            .unwrap_or_else(Utc::now)
            .with_timezone(&tz)
            .hour();
        let is_night = !p.condition.is_day || !(6..=19).contains(&local_h);
        let rain_pen = p.precip_prob_pct * 0.45 + (p.precip_mm * 18.0).min(40.0);
        let cons_adj = (p.consensus_score - 70.0) * 0.16;

        let raw = match norm_act {
            "stargazing" => {
                let sky_score = 100.0 - p.cloud_cover_pct * 0.85;
                let hum_pen = (p.humidity_pct - 60.0).max(0.0) * 0.35;
                let wind_pen = (p.wind_speed_ms - 4.0).max(0.0) * 2.5;
                let tod_adj = if is_night { 12.0 } else { -55.0 };
                sky_score - hum_pen - wind_pen - rain_pen * 0.9 + tod_adj + cons_adj
            }
            "drone_flight" => {
                let wind_pen = (p.wind_speed_ms - 3.0).max(0.0) * 7.5;
                let temp_pen = (p.temp_c - 18.0).abs() * 0.6;
                let vis_pen = if p.condition.category == crate::types::WeatherCategory::Fog {
                    35.0
                } else {
                    0.0
                };
                let tod_adj = if p.condition.is_day { 6.0 } else { -20.0 };
                98.0 - wind_pen - rain_pen * 1.25 - temp_pen - vis_pen + tod_adj + cons_adj
            }
            "sailing" => {
                let wind_bonus = if (4.0..=11.0).contains(&p.wind_speed_ms) {
                    10.0
                } else if p.wind_speed_ms > 13.0 {
                    -((p.wind_speed_ms - 11.0) * 6.0)
                } else {
                    -((4.0 - p.wind_speed_ms) * 3.0)
                };
                let temp_pen = (p.temp_c - 21.0).abs() * 1.1;
                let tod_adj = if p.condition.is_day { 6.0 } else { -18.0 };
                85.0 + wind_bonus - rain_pen * 0.85 - temp_pen + tod_adj + cons_adj
            }
            "cycling" | "running" => {
                let ideal_t = if norm_act == "running" { 13.0 } else { 17.0 };
                let temp_pen = (p.temp_c - ideal_t).abs() * 2.1;
                let wind_pen = (p.wind_speed_ms - 4.0).max(0.0) * 3.5;
                let tod_adj = if (6..=20).contains(&local_h) { 5.0 } else { -20.0 };
                96.0 - temp_pen - wind_pen - rain_pen * 1.1 + tod_adj + cons_adj
            }
            "photography" => {
                let golden = matches!(local_h, 6..=8 | 16..=19);
                let cloud_score = 100.0 - (p.cloud_cover_pct - 40.0).abs() * 0.55;
                let wind_pen = (p.wind_speed_ms - 5.0).max(0.0) * 2.5;
                cloud_score - rain_pen * 0.9 - wind_pen + if golden { 14.0 } else { 0.0 } + cons_adj
            }
            "outdoor_dining" => {
                let temp_pen = (p.temp_c - 21.0).abs() * 2.8;
                let wind_pen = (p.wind_speed_ms - 3.5).max(0.0) * 4.5;
                let tod_adj = if matches!(local_h, 11..=14 | 17..=21) {
                    8.0
                } else {
                    -10.0
                };
                96.0 - temp_pen - wind_pen - rain_pen * 1.2 + tod_adj + cons_adj
            }
            _ => {
                // hiking
                let temp_pen = (p.temp_c - 17.0).abs() * 2.0;
                let wind_pen = (p.wind_speed_ms - 5.0).max(0.0) * 3.2;
                let tod_adj = if p.condition.is_day { 8.0 } else { -28.0 };
                95.0 - temp_pen - wind_pen - rain_pen * 1.05 + tod_adj + cons_adj
            }
        };
        raw.clamp(0.0, 100.0)
    };

    let mut candidates: Vec<(usize, f64)> = Vec::new();
    if hours.len() >= span {
        for start in 0..=hours.len() - span {
            let avg = hours[start..start + span]
                .iter()
                .map(|p| score_for_hour(p))
                .sum::<f64>()
                / span as f64;
            candidates.push((start, avg));
        }
    }
    candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut chosen: Vec<(usize, f64)> = Vec::new();
    for (idx, sc) in candidates {
        let overlaps = chosen
            .iter()
            .any(|(c_idx, _)| idx < c_idx + span && *c_idx < idx + span);
        if !overlaps {
            chosen.push((idx, sc));
            if chosen.len() >= 3 {
                break;
            }
        }
    }

    let windows = chosen
        .into_iter()
        .enumerate()
        .map(|(i, (idx, score))| {
            let slice = &hours[idx..idx + span];
            let n = slice.len() as f64;
            let avg_t = slice.iter().map(|p| p.temp_c).sum::<f64>() / n;
            let max_pop = slice.iter().map(|p| p.precip_prob_pct).fold(0.0_f64, f64::max);
            let sum_mm = slice.iter().map(|p| p.precip_mm).sum::<f64>();
            let max_w = slice.iter().map(|p| p.wind_speed_ms).fold(0.0_f64, f64::max);
            let avg_cloud = slice.iter().map(|p| p.cloud_cover_pct).sum::<f64>() / n;
            let avg_cons = slice.iter().map(|p| p.consensus_score).sum::<f64>() / n;

            let start_utc = slice[0].timestamp;
            let end_utc = slice[slice.len() - 1].timestamp + 3600;
            let s_local = Utc
                .timestamp_opt(start_utc, 0)
                .single()
                .unwrap_or_else(Utc::now)
                .with_timezone(&tz)
                .format("%Y-%m-%d %H:00")
                .to_string();
            let e_local = Utc
                .timestamp_opt(end_utc, 0)
                .single()
                .unwrap_or_else(Utc::now)
                .with_timezone(&tz)
                .format("%H:00")
                .to_string();

            RankedWeatherWindow {
                rank: (i + 1) as u8,
                score: round1(score),
                start_utc,
                end_utc,
                start_local: s_local.clone(),
                end_local: e_local.clone(),
                avg_temp_c: round1(avg_t),
                max_precip_prob_pct: round1(max_pop),
                total_precip_mm: round1(sum_mm),
                max_wind_ms: round1(max_w),
                avg_cloud_pct: round1(avg_cloud),
                avg_consensus_pct: round1(avg_cons),
                reason_en: format!(
                    "Avg {avg_t:.1}°C, rain ≤{max_pop:.0}% ({sum_mm:.1}mm), wind ≤{max_w:.1} m/s, cloud {avg_cloud:.0}%, consensus {avg_cons:.0}%"
                ),
                reason_zh: format!(
                    "均温 {avg_t:.1}°C，降水概率 ≤{max_pop:.0}%（{sum_mm:.1}mm），最大风速 {max_w:.1} m/s，云量 {avg_cloud:.0}%，共识度 {avg_cons:.0}%"
                ),
            }
        })
        .collect();

    BestWindowReport {
        city_id: report.city.id.clone(),
        city_name: report.city.name.clone(),
        activity: norm_act.to_string(),
        duration_hours: span as u8,
        days_scanned: scan_days,
        generated_at_utc: Utc::now().timestamp(),
        windows,
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
