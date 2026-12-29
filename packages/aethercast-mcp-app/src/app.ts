import {
  App,
  applyDocumentTheme,
  applyHostStyleVariables,
} from '@modelcontextprotocol/ext-apps';

const root = document.getElementById('root')!;
const app = new App({ name: 'AetherCast', version: '5.2.0' }, {});
let canCallTools = false;

function esc(v: unknown): string {
  return String(v ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function renderLoading(msg: string) {
  root.innerHTML = `<div class="card"><div class="loading">${esc(msg)}</div></div>`;
}

function spaghettiSvg(hourly: Array<{ timestamp: number; temp_c: number; p10_c: number; p90_c: number; models?: number[] }>): string {
  if (!hourly || hourly.length < 2) return '';
  const w = 520;
  const h = 136;
  const padX = 34;
  const padY = 14;
  const allVals: number[] = [];
  for (const pt of hourly) {
    allVals.push(pt.p10_c, pt.p90_c, pt.temp_c);
    if (pt.models) allVals.push(...pt.models);
  }
  const minV = Math.min(...allVals) - 0.8;
  const maxV = Math.max(...allVals) + 0.8;
  const span = Math.max(1, maxV - minV);
  const x = (i: number) => padX + (i / (hourly.length - 1)) * (w - padX * 1.4);
  const y = (v: number) => h - padY - ((v - minV) / span) * (h - padY * 2);

  const upper = hourly.map((p, i) => `${x(i).toFixed(1)},${y(p.p90_c).toFixed(1)}`);
  const lower = [...hourly].reverse().map((p, i) => `${x(hourly.length - 1 - i).toFixed(1)},${y(p.p10_c).toFixed(1)}`);
  const bandPath = `M ${upper.join(' L ')} L ${lower.join(' L ')} Z`;
  const mainLine = hourly.map((p, i) => `${i === 0 ? 'M' : 'L'} ${x(i).toFixed(1)},${y(p.temp_c).toFixed(1)}`).join(' ');

  const modelLines: string[] = [];
  const maxModels = Math.max(0, ...hourly.map((p) => p.models?.length ?? 0));
  for (let m = 0; m < Math.min(6, maxModels); m++) {
    const pts = hourly
      .map((p, i) => (typeof p.models?.[m] === 'number' ? `${x(i).toFixed(1)},${y(p.models[m]).toFixed(1)}` : null))
      .filter(Boolean) as string[];
    if (pts.length >= 2) {
      modelLines.push(`<polyline fill="none" stroke="rgba(148,163,184,0.38)" stroke-width="1" points="${pts.join(' ')}" />`);
    }
  }

  return `<svg class="chart" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none">
    <text x="4" y="${padY + 4}" fill="#94a3b8" font-size="9">${maxV.toFixed(0)}°</text>
    <text x="4" y="${h - padY}" fill="#94a3b8" font-size="9">${minV.toFixed(0)}°</text>
    <path d="${bandPath}" fill="rgba(56,189,248,0.18)" />
    ${modelLines.join('')}
    <path d="${mainLine}" fill="none" stroke="#38bdf8" stroke-width="2.4" stroke-linecap="round" />
  </svg>`;
}

function renderForecast(d: Record<string, any>) {
  const cur = d.current ?? {};
  const cons = Math.round(cur.consensus_score ?? 0);
  const consCls = cons >= 82 ? 'good' : cons >= 62 ? 'warn' : 'bad';
  const daily = (d.daily ?? []).slice(0, 5);
  const hourly = d.hourly_preview ?? [];
  const metar = d.metar;

  const presets = ['London', 'New York', 'Tokyo', 'Lhasa', 'Zurich'];
  const cityButtons = canCallTools
    ? `<div class="cities">
        <span class="sub" style="align-self:center;margin-right:4px">Quick switch:</span>
        ${presets.map((c) => `<button class="btn" data-city="${esc(c)}">${esc(c)}</button>`).join('')}
      </div>`
    : '';

  root.innerHTML = `<div class="card">
    <div class="row">
      <div>
        <div class="title">${esc(d.city)} <span class="sub">· ${esc(d.country)} · ${Math.round(d.elevation_m ?? 0)}m</span></div>
        <div class="sub">${esc(cur.condition)} · ${d.active_sources ?? 0} active sources (N_eff=${Number(cur.n_eff ?? 0).toFixed(1)})</div>
      </div>
      <div class="temp">${Number(cur.temp_c ?? 0).toFixed(1)}°C</div>
    </div>
    <div class="badges">
      <span class="badge ${consCls}">Consensus ${cons}%</span>
      <span class="badge">P10–P90: ${Number(cur.p10_c ?? 0).toFixed(1)}° ~ ${Number(cur.p90_c ?? 0).toFixed(1)}°C</span>
      <span class="badge">WBGT ${Number(cur.wbgt_c ?? 0).toFixed(1)}°C</span>
      <span class="badge">Rain ${Math.round(cur.precip_prob_pct ?? 0)}%</span>
      ${metar?.temp_c != null ? `<span class="badge good">METAR ${esc(metar.icao_id)}: ${Number(metar.temp_c).toFixed(1)}°C</span>` : ''}
    </div>
    ${spaghettiSvg(hourly)}
    <div class="strip">
      ${daily
        .map(
          (day: any) => `<div class="tile">
            <div class="d">${esc((day.date ?? '').slice(5))}</div>
            <div class="v">${Number(day.temp_max ?? 0).toFixed(0)}° / ${Number(day.temp_min ?? 0).toFixed(0)}°</div>
            <div class="d">${Math.round(day.precip_prob_max ?? 0)}% rain</div>
          </div>`
        )
        .join('')}
    </div>
    ${cityButtons}
  </div>`;

  root.querySelectorAll<HTMLButtonElement>('button[data-city]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const q = btn.dataset.city;
      if (!q) return;
      renderLoading(`Fetching 7-source fusion for ${q}...`);
      try {
        const res = await app.callServerTool({ name: 'get_weather_forecast', arguments: { query: q, days: 5 } });
        if (res.structuredContent) renderStructured(res.structuredContent as Record<string, any>);
      } catch (e) {
        renderLoading(`Failed to load ${q}: ${String(e)}`);
      }
    });
  });
}

function renderRoute(d: Record<string, any>) {
  const score = Math.round(d.safety_score ?? 0);
  const cls = score >= 80 ? 'good' : score >= 55 ? 'warn' : 'bad';
  const wps = d.waypoints ?? [];
  root.innerHTML = `<div class="card">
    <div class="row">
      <div>
        <div class="title">${esc(d.origin_name)} → ${esc(d.destination_name)}</div>
        <div class="sub">${esc(d.mode)} · ${Number(d.total_distance_km ?? 0).toFixed(1)} km · ${Math.round(d.total_duration_min ?? 0)} min</div>
      </div>
      <span class="badge ${cls}" style="font-size:13px;padding:6px 12px">Safety ${score}/100</span>
    </div>
    <div class="sub" style="color:var(--text)">${esc(d.verdict_en)}</div>
    <div style="display:flex;flex-direction:column;gap:6px">
      ${wps
        .map((w: any) => {
          const rcls = w.risk_level === 'high' ? 'bad' : w.risk_level === 'moderate' ? 'warn' : 'good';
          return `<div class="wp">
            <span class="sub">${Math.round(w.progress_pct ?? 0)}% · ${Number(w.distance_km ?? 0).toFixed(0)}km</span>
            <span><strong>${Number(w.temp_c ?? 0).toFixed(1)}°C</strong> · ${Number(w.precip_mm ?? 0).toFixed(1)}mm (${Math.round(w.precip_prob_pct ?? 0)}%) · ${Number(w.wind_speed_ms ?? 0).toFixed(1)}m/s — ${esc(w.risk_note_en)}</span>
            <span class="badge ${rcls}">${esc(String(w.risk_level ?? 'low').toUpperCase())}</span>
          </div>`;
        })
        .join('')}
    </div>
  </div>`;
}

function renderBacktest(d: Record<string, any>) {
  const ab = d.ablation ?? {};
  const lb = (d.leaderboard ?? []).slice(0, 7);
  const maxMae = Math.max(0.5, ...lb.map((r: any) => Number(r.mae_temp_c ?? 0)));
  const lt = d.lead_time_curves ?? [];
  root.innerHTML = `<div class="card">
    <div class="row">
      <div>
        <div class="title">ERA5 Backtest · ${esc(d.city)}</div>
        <div class="sub">${esc(d.window)} · CQR P10–P90 cov: ${Number(ab.p10_p90_coverage_pct ?? 0).toFixed(1)}% · BSS: ${Number(ab.brier_skill_score_precip ?? 0).toFixed(2)}</div>
      </div>
      <span class="badge good">${Number(ab.improvement_vs_v1_pct ?? 0) >= 0 ? '+' : ''}${Number(ab.improvement_vs_v1_pct ?? 0).toFixed(1)}% vs v1</span>
    </div>
    <div class="strip">
      <div class="tile"><div class="d">v2 Fusion MAE</div><div class="v">${Number(ab.v2_dynamic_mae ?? 0).toFixed(3)}°C</div></div>
      <div class="tile"><div class="d">v1 Median MAE</div><div class="v">${Number(ab.v1_median_mae ?? 0).toFixed(3)}°C</div></div>
      <div class="tile"><div class="d">v2 CRPS</div><div class="v">${Number(ab.v2_crps ?? 0).toFixed(3)}</div></div>
      <div class="tile"><div class="d">Wind MAE</div><div class="v">${Number(ab.v2_wind_mae_ms ?? 0).toFixed(2)} m/s</div></div>
    </div>
    <div style="display:flex;flex-direction:column;gap:6px">
      ${lb
        .map((r: any) => {
          const pct = Math.max(4, Math.round((Number(r.mae_temp_c ?? 0) / maxMae) * 100));
          return `<div class="bar-row">
            <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(r.is_fusion ? (r.model_id === 'fusion_v2_huber' ? 'AetherCast v2 Fusion' : 'v1 Static Median') : r.display_name)}</span>
            <div class="bar-track"><div class="bar-fill" style="width:${pct}%"></div></div>
            <span style="text-align:right">${Number(r.mae_temp_c ?? 0).toFixed(3)}°C</span>
          </div>`;
        })
        .join('')}
    </div>
    ${
      lt.length
        ? `<table><thead><tr><th>Model (AI vs Physics)</th><th>D1</th><th>D2</th><th>D3</th><th>D5</th></tr></thead><tbody>
          ${lt
            .slice(0, 5)
            .map((c: any) => {
              const pt = (day: number) => {
                const found = (c.points ?? []).find((p: any) => p.lead_days === day);
                return found ? `${Number(found.mae_c).toFixed(2)}°` : '—';
              };
              return `<tr><td>${esc(c.display_name)}</td><td>${pt(1)}</td><td>${pt(2)}</td><td>${pt(3)}</td><td>${pt(5)}</td></tr>`;
            })
            .join('')}
        </tbody></table>`
        : ''
    }
  </div>`;
}

function renderBestWindows(d: Record<string, any>) {
  const windows = d.windows ?? [];
  const activities = ['hiking', 'cycling', 'stargazing', 'photography', 'drone_flight', 'sailing'];
  const switcher = canCallTools
    ? `<div class="cities">
        <span class="sub" style="align-self:center;margin-right:4px">Activity:</span>
        ${activities
          .map((act) => `<button class="btn" data-activity="${esc(act)}">${esc(act.replace('_', ' '))}</button>`)
          .join('')}
      </div>`
    : '';
  root.innerHTML = `<div class="card">
    <div class="row">
      <div>
        <div class="title">Best ${esc(String(d.activity ?? 'outdoor').replace('_', ' '))} Windows · ${esc(d.city_name)}</div>
        <div class="sub">${d.duration_hours ?? 3}h slot · Scanning next ${d.days_scanned ?? 5} days · Consensus-weighted</div>
      </div>
      <span class="badge good">Top ${windows.length}</span>
    </div>
    <div style="display:flex;flex-direction:column;gap:8px">
      ${windows
        .map((w: any) => {
          const sc = Math.round(w.score ?? 0);
          const cls = sc >= 80 ? 'good' : sc >= 60 ? 'warn' : 'bad';
          return `<div class="wp">
            <span class="badge ${cls}">#${w.rank} · ${sc}/100</span>
            <span><strong>${esc(w.start_local)}–${esc(w.end_local)}</strong><br/><span class="sub">${esc(w.reason_en)}</span></span>
            <span class="sub">${Math.round(w.avg_consensus_pct ?? 0)}% conf</span>
          </div>`;
        })
        .join('')}
    </div>
    ${switcher}
  </div>`;

  root.querySelectorAll<HTMLButtonElement>('button[data-activity]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const act = btn.dataset.activity;
      if (!act) return;
      renderLoading(`Finding best ${act.replace('_', ' ')} windows for ${d.city_name}...`);
      try {
        const res = await app.callServerTool({
          name: 'find_best_weather_window',
          arguments: { query: d.city_name, activity: act, duration_hours: d.duration_hours ?? 3, days: d.days_scanned ?? 5 },
        });
        if (res.structuredContent) renderStructured(res.structuredContent as Record<string, any>);
      } catch (e) {
        renderLoading(`Failed: ${String(e)}`);
      }
    });
  });
}

function renderCompareCities(d: Record<string, any>) {
  const cities = Array.isArray(d.cities) ? d.cities : [];
  const days = d.days ?? 5;
  root.innerHTML = `<div class="card">
    <div class="row">
      <div>
        <div class="title">Multi-City Weather Comparison</div>
        <div class="sub">${cities.length} cities · ${days}-day fused outlook · Warmest: ${esc(d.warmest_city ?? '—')} · Driest: ${esc(d.driest_city ?? '—')}</div>
      </div>
      <span class="badge good">${cities.length} cities</span>
    </div>
    <table>
      <thead>
        <tr>
          <th>City</th>
          <th>Temp (P10–P90)</th>
          <th>Feels</th>
          <th>Rain</th>
          <th>Wind</th>
          <th>Consensus</th>
        </tr>
      </thead>
      <tbody>
        ${cities
          .map((c: any) => {
            const cons = Math.round(c.consensus_score ?? 0);
            const cls = cons >= 82 ? 'good' : cons >= 62 ? 'warn' : 'bad';
            return `<tr>
              <td><strong>${esc(c.name)}</strong><br/><span class="sub">${esc(c.condition ?? '')}</span></td>
              <td><strong>${Number(c.temp_c ?? 0).toFixed(1)}°C</strong><br/><span class="sub">${Number(c.p10_c ?? 0).toFixed(0)}°~${Number(c.p90_c ?? 0).toFixed(0)}°</span></td>
              <td>${Number(c.feels_like_c ?? 0).toFixed(1)}°C</td>
              <td>${Math.round(c.precip_prob_pct ?? 0)}%</td>
              <td>${Number(c.wind_speed_ms ?? 0).toFixed(1)} m/s</td>
              <td><span class="badge ${cls}">${cons}%</span></td>
            </tr>`;
          })
          .join('')}
      </tbody>
    </table>
    <div class="strip">
      ${cities
        .slice(0, 5)
        .map((c: any) => {
          const d0 = (c.daily ?? []).slice(0, 3);
          return `<div class="tile">
            <div class="v">${esc(c.name)}</div>
            ${d0
              .map(
                (day: any) =>
                  `<div class="d">${esc((day.date ?? '').slice(5))}: ${Number(day.temp_max ?? 0).toFixed(0)}°/${Number(day.temp_min ?? 0).toFixed(0)}° · ${Math.round(day.precip_prob_max ?? 0)}%</div>`
              )
              .join('')}
          </div>`;
        })
        .join('')}
    </div>
  </div>`;
}

function renderStructured(data: Record<string, any>) {
  if (data.kind === 'compare_cities') return renderCompareCities(data);
  if (data.kind === 'best_window') return renderBestWindows(data);
  if (data.kind === 'route') return renderRoute(data);
  if (data.kind === 'backtest') return renderBacktest(data);
  return renderForecast(data);
}

app.ontoolinput = ({ arguments: args }) => {
  const q = (args as Record<string, unknown> | undefined)?.query ?? (args as Record<string, unknown> | undefined)?.destination;
  renderLoading(q ? `Fetching AetherCast data for ${String(q)}...` : 'Fetching AetherCast data...');
};

app.ontoolresult = (result) => {
  if (result.structuredContent) {
    renderStructured(result.structuredContent as Record<string, any>);
    return;
  }
  const text = result.content?.find((c) => c.type === 'text');
  if (text && 'text' in text) {
    try {
      renderStructured(JSON.parse(text.text));
      return;
    } catch {
      renderLoading(text.text.slice(0, 300));
    }
  }
};

app.onhostcontextchanged = (ctx) => {
  if (ctx.theme) applyDocumentTheme(ctx.theme);
  if (ctx.styles?.variables) applyHostStyleVariables(ctx.styles.variables);
};

await app.connect();
canCallTools = Boolean(app.getHostCapabilities()?.serverTools);
const ctx = app.getHostContext();
if (ctx?.theme) applyDocumentTheme(ctx.theme);
if (ctx?.styles?.variables) applyHostStyleVariables(ctx.styles.variables);
