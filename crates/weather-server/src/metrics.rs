use weather_core::types::{FusedWeatherReport, ProviderTelemetry};

fn esc_label(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', " ")
}

/// Export OpenMetrics / Prometheus text format for self-hosted Grafana dashboards.
pub fn render_prometheus_metrics(
    reports: &[FusedWeatherReport],
    telemetry: &[ProviderTelemetry],
) -> String {
    let mut out = String::with_capacity(2048);

    out.push_str("# HELP aethercast_fused_temp_celsius Fused current temperature in Celsius.\n");
    out.push_str("# TYPE aethercast_fused_temp_celsius gauge\n");
    for r in reports {
        let city = esc_label(&r.city.name);
        let id = esc_label(&r.city.id);
        out.push_str(&format!(
            "aethercast_fused_temp_celsius{{city=\"{city}\",city_id=\"{id}\"}} {:.2}\n",
            r.current.temp_c
        ));
    }

    out.push_str("# HELP aethercast_temp_p10_celsius Calibrated P10 temperature lower bound in Celsius.\n");
    out.push_str("# TYPE aethercast_temp_p10_celsius gauge\n");
    for r in reports {
        let city = esc_label(&r.city.name);
        let id = esc_label(&r.city.id);
        out.push_str(&format!(
            "aethercast_temp_p10_celsius{{city=\"{city}\",city_id=\"{id}\"}} {:.2}\n",
            r.current.temp_p10
        ));
    }

    out.push_str("# HELP aethercast_temp_p90_celsius Calibrated P90 temperature upper bound in Celsius.\n");
    out.push_str("# TYPE aethercast_temp_p90_celsius gauge\n");
    for r in reports {
        let city = esc_label(&r.city.name);
        let id = esc_label(&r.city.id);
        out.push_str(&format!(
            "aethercast_temp_p90_celsius{{city=\"{city}\",city_id=\"{id}\"}} {:.2}\n",
            r.current.temp_p90
        ));
    }

    out.push_str("# HELP aethercast_model_divergence_celsius Max-minus-min inter-model temperature spread in Celsius.\n");
    out.push_str("# TYPE aethercast_model_divergence_celsius gauge\n");
    for r in reports {
        let city = esc_label(&r.city.name);
        let id = esc_label(&r.city.id);
        let spread = (r.current.temp_max - r.current.temp_min).max(0.0);
        out.push_str(&format!(
            "aethercast_model_divergence_celsius{{city=\"{city}\",city_id=\"{id}\"}} {:.2}\n",
            spread
        ));
    }

    out.push_str("# HELP aethercast_consensus_ratio Multi-model consensus ratio (0..1).\n");
    out.push_str("# TYPE aethercast_consensus_ratio gauge\n");
    for r in reports {
        let city = esc_label(&r.city.name);
        let id = esc_label(&r.city.id);
        out.push_str(&format!(
            "aethercast_consensus_ratio{{city=\"{city}\",city_id=\"{id}\"}} {:.4}\n",
            (r.current.consensus_score / 100.0).clamp(0.0, 1.0)
        ));
    }

    out.push_str("# HELP aethercast_precip_prob_ratio Current precipitation probability ratio (0..1).\n");
    out.push_str("# TYPE aethercast_precip_prob_ratio gauge\n");
    for r in reports {
        let city = esc_label(&r.city.name);
        let id = esc_label(&r.city.id);
        out.push_str(&format!(
            "aethercast_precip_prob_ratio{{city=\"{city}\",city_id=\"{id}\"}} {:.4}\n",
            (r.current.precip_prob_pct / 100.0).clamp(0.0, 1.0)
        ));
    }

    out.push_str("# HELP aethercast_metar_assimilation_delta_celsius Applied t=0 METAR nowcast assimilation delta in Celsius.\n");
    out.push_str("# TYPE aethercast_metar_assimilation_delta_celsius gauge\n");
    for r in reports {
        let city = esc_label(&r.city.name);
        let id = esc_label(&r.city.id);
        let delta = r
            .nowcast_assimilation
            .as_ref()
            .filter(|a| a.applied)
            .map(|a| a.applied_t0_delta_c)
            .unwrap_or(0.0);
        out.push_str(&format!(
            "aethercast_metar_assimilation_delta_celsius{{city=\"{city}\",city_id=\"{id}\"}} {:.2}\n",
            delta
        ));
    }

    out.push_str("# HELP aethercast_provider_latency_ms Average provider latency in milliseconds.\n");
    out.push_str("# TYPE aethercast_provider_latency_ms gauge\n");
    for t in telemetry {
        let p = esc_label(&t.provider_id);
        out.push_str(&format!(
            "aethercast_provider_latency_ms{{provider=\"{p}\"}} {:.1}\n",
            t.avg_latency_ms
        ));
    }

    out.push_str("# HELP aethercast_provider_requests_total Cumulative provider request counts.\n");
    out.push_str("# TYPE aethercast_provider_requests_total counter\n");
    for t in telemetry {
        let p = esc_label(&t.provider_id);
        out.push_str(&format!(
            "aethercast_provider_requests_total{{provider=\"{p}\",status=\"ok\"}} {}\n",
            t.success_count
        ));
        out.push_str(&format!(
            "aethercast_provider_requests_total{{provider=\"{p}\",status=\"error\"}} {}\n",
            t.failure_count
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prometheus_label_escaping() {
        assert_eq!(esc_label("New \"York\"\\1"), "New \\\"York\\\"\\\\1");
        let txt = render_prometheus_metrics(&[], &[]);
        assert!(txt.contains("# TYPE aethercast_fused_temp_celsius gauge"));
        assert!(txt.contains("# TYPE aethercast_provider_requests_total counter"));
    }
}
