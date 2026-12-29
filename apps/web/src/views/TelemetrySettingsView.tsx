import React, { useEffect, useState } from 'react';
import {
  Activity,
  Bell,
  BellPlus,
  Check,
  Code2,
  Download,
  KeyRound,
  RefreshCw,
  Send,
  Trash2,
  Upload,
} from 'lucide-react';
import { runtimeKind } from '../lib/platform';
import { transport } from '../lib/transport';
import { isWasmActive } from '../lib/wasmMath';
import type { CustomAlertRule, ProviderTelemetry } from '../lib/types';
import { cityDisplayName, MODEL_COLORS } from '../lib/units';
import { useWeatherStore } from '../store/useWeatherStore';

export const TelemetrySettingsView: React.FC = () => {
  const { cities, activeCityId, lang, theme, refreshActiveCity } = useWeatherStore();
  const [providers, setProviders] = useState<ProviderTelemetry[]>([]);
  const [weightDrafts, setWeightDrafts] = useState<Record<string, number>>({});
  const [keyDrafts, setKeyDrafts] = useState<Record<string, string>>({});
  const [expandedJson, setExpandedJson] = useState<string | null>(null);

  const [rules, setRules] = useState<CustomAlertRule[]>([]);
  const [newRuleCity, setNewRuleCity] = useState(activeCityId);
  const [newRuleMetric, setNewRuleMetric] = useState('temp_drop_24h');
  const [newRuleThreshold, setNewRuleThreshold] = useState('6');
  const [newRuleLabel, setNewRuleLabel] = useState('');

  const [sentinelWebhook, setSentinelWebhook] = useState('');
  const [sentinelNtfy, setSentinelNtfy] = useState('');
  const [sentinelSending, setSentinelSending] = useState(false);

  const [toast, setToast] = useState<string | null>(null);

  const handleTestSentinelPush = async () => {
    const wh = sentinelWebhook.trim();
    const ntfy = sentinelNtfy.trim();
    if (!wh && !ntfy) {
      notify(lang === 'zh' ? '请先填写 Webhook URL 或 ntfy Topic' : 'Enter a Webhook URL or ntfy topic first');
      return;
    }
    if (runtimeKind() === 'web' && !import.meta.env.VITE_DEMO_MODE) {
      setSentinelSending(true);
      try {
        const res = await fetch('/api/alerts/test-webhook', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            webhook_url: wh || undefined,
            ntfy_topic: ntfy || undefined,
          }),
        });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        notify(lang === 'zh' ? '推送测试已送达！' : 'Sentinel test push delivered!');
      } catch (e) {
        notify(lang === 'zh' ? `推送失败: ${String(e)}` : `Push failed: ${String(e)}`);
      } finally {
        setSentinelSending(false);
      }
    } else {
      const args = [
        wh ? `--webhook "${wh}"` : '',
        ntfy ? `--ntfy "${ntfy}"` : '',
      ]
        .filter(Boolean)
        .join(' ');
      const cmd = `aethercast watch London ${args} --once`;
      navigator.clipboard?.writeText(cmd).catch(() => {});
      notify(
        lang === 'zh'
          ? '已复制 CLI 推送命令到剪贴板'
          : 'Copied `aethercast watch` CLI command to clipboard'
      );
    }
  };

  const computeEngineLabel =
    runtimeKind() !== 'web'
      ? 'Native Rust'
      : isWasmActive()
      ? 'Rust / WASM'
      : 'JS Fallback';

  const notify = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast(null), 2600);
  };

  const loadAll = async () => {
    const [tel, alertRules] = await Promise.all([
      transport.getTelemetry(),
      transport.listAlertRules(),
    ]);
    setProviders(tel);
    const wMap: Record<string, number> = {};
    for (const p of tel) wMap[p.provider_id] = p.base_weight;
    setWeightDrafts(wMap);
    setRules(alertRules);
  };

  useEffect(() => {
    loadAll().catch(() => {});
  }, []);

  useEffect(() => {
    setNewRuleCity(activeCityId);
  }, [activeCityId]);

  const handleToggle = async (p: ProviderTelemetry) => {
    const updated = await transport.updateProviderConfig({
      provider_id: p.provider_id,
      enabled: !p.enabled,
    });
    setProviders(updated);
    notify(`${p.display_name} ${!p.enabled ? 'Enabled' : 'Disabled'}`);
  };

  const commitWeight = async (p: ProviderTelemetry) => {
    const w = weightDrafts[p.provider_id] ?? p.base_weight;
    if (Math.abs(w - p.base_weight) < 0.001) return;
    const updated = await transport.updateProviderConfig({
      provider_id: p.provider_id,
      base_weight: w,
    });
    setProviders(updated);
    notify(`${p.display_name} base weight = ${w.toFixed(2)}`);
  };

  const handleSaveKey = async (p: ProviderTelemetry) => {
    const key = keyDrafts[p.provider_id] ?? '';
    const updated = await transport.updateProviderConfig({
      provider_id: p.provider_id,
      api_key: key,
      enabled: key.trim().length > 0,
    });
    setProviders(updated);
    setKeyDrafts((prev) => ({ ...prev, [p.provider_id]: '' }));
    notify(
      lang === 'zh'
        ? `${p.display_name} Key 已加密保存（${p.key_storage_backend}）`
        : `${p.display_name} key saved securely (${p.key_storage_backend})`
    );
  };

  const handleAddRule = async () => {
    const th = Number(newRuleThreshold);
    if (!Number.isFinite(th)) return;
    const updated = await transport.upsertAlertRule({
      id: `rule-${Date.now()}`,
      city_id: newRuleCity,
      metric: newRuleMetric,
      threshold: th,
      enabled: true,
      label: newRuleLabel.trim(),
    });
    setRules(updated);
    setNewRuleLabel('');
    notify(lang === 'zh' ? '已添加自定义预警规则（桌面端将每 30 分钟后台静默巡检）' : 'Custom alert rule saved');
  };

  const handleDeleteRule = async (id: string) => {
    const updated = await transport.deleteAlertRule(id);
    setRules(updated);
  };

  const handleClearCache = async () => {
    await transport.clearCache();
    await refreshActiveCity();
    await loadAll();
    notify(lang === 'zh' ? '已清空 L1 Moka + L2 SQLite 缓存并重新聚合' : 'Cleared L1/L2 caches and refreshed');
  };

  const handleTestNotif = async () => {
    await transport.sendNativeNotification(
      'AetherCast Weather Visualizer v4.1',
      lang === 'zh' ? '系统原生极端天气与自定义规则通知通道测试正常！' : 'Native weather alert notification channel is working!'
    );
    notify(lang === 'zh' ? '已发送系统原生通知测试' : 'Sent test native notification');
  };

  const handleExportBackup = async () => {
    const payload = {
      schema_version: 1,
      exported_at_utc: Math.floor(Date.now() / 1000),
      cities,
      alert_rules: rules,
      prefs: localStorage.getItem('aethercast-v2-prefs'),
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `aethercast-config-${new Date().toISOString().slice(0, 10)}.json`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    notify(lang === 'zh' ? '已导出配置备份 JSON' : 'Exported config backup (JSON)');
  };

  const handleImportBackup = async (ev: React.ChangeEvent<HTMLInputElement>) => {
    const file = ev.target.files?.[0];
    if (!file) return;
    try {
      const parsed = JSON.parse(await file.text());
      if (parsed.prefs) localStorage.setItem('aethercast-v2-prefs', String(parsed.prefs));
      if (runtimeKind() === 'web' && !import.meta.env.VITE_DEMO_MODE) {
        const res = await fetch('/api/config/import', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            schema_version: parsed.schema_version ?? 1,
            exported_at_utc: parsed.exported_at_utc ?? Math.floor(Date.now() / 1000),
            cities: Array.isArray(parsed.cities) ? parsed.cities : [],
            alert_rules: Array.isArray(parsed.alert_rules) ? parsed.alert_rules : [],
          }),
        });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
      } else {
        if (Array.isArray(parsed.alert_rules)) {
          for (const r of parsed.alert_rules) {
            await transport.upsertAlertRule(r);
          }
        }
        if (Array.isArray(parsed.cities)) {
          for (const c of parsed.cities) {
            await transport.addCity(c);
          }
        }
      }
      await loadAll();
      notify(lang === 'zh' ? '配置备份已导入！' : 'Imported config backup!');
    } catch {
      notify(lang === 'zh' ? '备份文件解析或导入失败' : 'Invalid backup JSON or import rejected');
    }
    ev.target.value = '';
  };

  const isLight = theme === 'light';

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold flex items-center gap-2">
            <Activity className="w-5 h-5 text-cyan-400" />
            {lang === 'zh' ? '数据源健康观测台、自定义预警与安全密钥中心' : 'Provider Telemetry, Custom Alerts & Secret Vault'}
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            {lang === 'zh'
              ? '监控 9 大气象源的 5 合 1 合单省流、MET 304 命中、熔断器与令牌桶；所有 API Key 优先托管至系统 Keychain 并强制脱敏'
              : 'Track 5-in-1 batch savings, MET 304 hits, circuit breakers & quotas; API keys stored via OS Keychain & always redacted'}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={loadAll}
            className="px-3 py-1.5 rounded-xl text-xs glass-card hover:border-sky-400/50 flex items-center gap-1.5 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            {lang === 'zh' ? '刷新指标' : 'Refresh'}
          </button>
          <button
            onClick={handleTestNotif}
            className="px-3 py-1.5 rounded-xl text-xs glass-card hover:border-emerald-400/50 flex items-center gap-1.5 cursor-pointer"
          >
            <Bell className="w-3.5 h-3.5 text-emerald-400" />
            {lang === 'zh' ? '测试原生通知' : 'Test Alert'}
          </button>
          <button
            onClick={handleClearCache}
            className="px-3 py-1.5 rounded-xl text-xs bg-rose-500/15 text-rose-300 border border-rose-500/35 hover:bg-rose-500/25 flex items-center gap-1.5 cursor-pointer"
          >
            <Trash2 className="w-3.5 h-3.5" />
            {lang === 'zh' ? '清空二级缓存' : 'Clear Cache'}
          </button>
        </div>
      </div>

      {toast && (
        <div className="fixed bottom-24 lg:bottom-6 right-4 lg:right-6 z-50 px-4 py-2.5 rounded-xl bg-emerald-500 text-slate-950 text-xs font-semibold shadow-xl flex items-center gap-2">
          <Check className="w-4 h-4" /> {toast}
        </div>
      )}

      {/* Active Weather Sentinel (Webhook / Discord / Telegram / ntfy) & Compute Engine Badge */}
      <div className="glass-panel rounded-2xl p-5 space-y-3 border border-cyan-500/25">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Send className="w-4 h-4 text-cyan-400" />
            <h3 className="font-semibold text-sm">
              {lang === 'zh' ? '主动气象哨兵 (Webhook / Discord / Telegram / ntfy)' : 'Active Weather Sentinel (Webhook / Discord / Telegram / ntfy)'}
            </h3>
          </div>
          <span className="px-2.5 py-0.5 rounded-full text-[11px] font-semibold bg-cyan-500/15 text-cyan-300 border border-cyan-400/35">
            {lang === 'zh' ? '计算内核: ' : 'Engine: '}
            {computeEngineLabel}
          </span>
        </div>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5 text-xs">
          <input
            value={sentinelWebhook}
            onChange={(e) => setSentinelWebhook(e.target.value)}
            placeholder={lang === 'zh' ? 'Webhook URL (Discord/Telegram/通用)' : 'Webhook URL (Discord / Telegram / JSON)'}
            className={`px-3 py-2 rounded-xl border outline-none ${
              isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-950/70 border-slate-700 text-slate-100'
            }`}
          />
          <input
            value={sentinelNtfy}
            onChange={(e) => setSentinelNtfy(e.target.value)}
            placeholder={lang === 'zh' ? 'ntfy.sh 主题名 (如 my-weather-alerts)' : 'ntfy.sh topic (e.g. my-weather-alerts)'}
            className={`px-3 py-2 rounded-xl border outline-none ${
              isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-950/70 border-slate-700 text-slate-100'
            }`}
          />
          <button
            onClick={handleTestSentinelPush}
            disabled={sentinelSending}
            className="px-3 py-2 rounded-xl bg-cyan-500/20 text-cyan-300 border border-cyan-400/40 hover:bg-cyan-500/30 font-medium cursor-pointer disabled:opacity-50"
          >
            {runtimeKind() === 'web' && !import.meta.env.VITE_DEMO_MODE
              ? sentinelSending
                ? lang === 'zh' ? '发送中...' : 'Sending...'
                : lang === 'zh' ? '发送测试推送' : 'Test Push'
              : lang === 'zh' ? '复制 Watch CLI 命令' : 'Copy Watch CLI'}
          </button>
        </div>
      </div>

      {/* Config Backup & Developer API */}
      <div className="glass-panel rounded-2xl p-5 space-y-3 border border-emerald-500/25">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Code2 className="w-4 h-4 text-emerald-400" />
            <h3 className="font-semibold text-sm">
              {lang === 'zh' ? '配置备份恢复与开发者 OpenAPI 3.1' : 'Config Backup & Developer API'}
            </h3>
          </div>
          <span className="text-[11px] text-slate-400">
            {lang === 'zh'
              ? `${cities.length} 城市 · ${rules.length} 条规则`
              : `${cities.length} cities · ${rules.length} rules`}
          </span>
        </div>
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <button
            onClick={handleExportBackup}
            className="px-3 py-1.5 rounded-xl bg-emerald-500/15 border border-emerald-400/35 hover:bg-emerald-500/25 text-emerald-300 flex items-center gap-1.5 cursor-pointer font-medium"
          >
            <Download className="w-3.5 h-3.5" />
            {lang === 'zh' ? '导出配置 JSON' : 'Export Config JSON'}
          </button>
          <label className="px-3 py-1.5 rounded-xl bg-cyan-500/15 border border-cyan-400/35 hover:bg-cyan-500/25 text-cyan-300 flex items-center gap-1.5 cursor-pointer font-medium">
            <Upload className="w-3.5 h-3.5" />
            {lang === 'zh' ? '导入配置 JSON' : 'Import Config JSON'}
            <input type="file" accept="application/json" className="hidden" onChange={handleImportBackup} />
          </label>
          <a
            href="/api/docs"
            target="_blank"
            rel="noopener noreferrer"
            className="px-3 py-1.5 rounded-xl glass-card hover:border-sky-400/50 text-sky-300 flex items-center gap-1.5 font-medium"
          >
            <Code2 className="w-3.5 h-3.5" />
            {lang === 'zh' ? '交互式 API 文档 (/api/docs)' : 'Interactive API Docs (/api/docs)'}
          </a>
          <a
            href="/api/openapi.json"
            target="_blank"
            rel="noopener noreferrer"
            className="px-3 py-1.5 rounded-xl glass-card hover:border-violet-400/50 text-violet-300 flex items-center gap-1.5 font-mono"
          >
            /api/openapi.json
          </a>
        </div>
        {(() => {
          const feedCityId = activeCityId || cities[0]?.id || 'city-london';
          const origin =
            typeof window !== 'undefined' ? window.location.origin : 'http://127.0.0.1:8787';
          const icsUrl = `${origin}/api/calendar/${encodeURIComponent(feedCityId)}.ics`;
          const atomUrl = `${origin}/api/alerts/${encodeURIComponent(feedCityId)}.xml`;
          const pwsUrl = `${origin}/api/pws/observe`;
          const copyUrl = (label: string, value: string) => {
            navigator.clipboard?.writeText(value).catch(() => {});
            notify(lang === 'zh' ? `已复制 ${label}` : `Copied ${label}`);
          };
          return (
            <div className="pt-2 border-t border-slate-700/35 space-y-2 text-[11px]">
              <div className="text-slate-400 font-medium">
                {lang === 'zh'
                  ? '订阅链接与本地气象站 (PWS / Ecowitt) 推送端点（点击复制）'
                  : 'Subscription Feeds & Local PWS / Ecowitt Push Endpoint (click to copy)'}
              </div>
              <div className="grid grid-cols-1 md:grid-cols-3 gap-2">
                <button
                  type="button"
                  onClick={() => copyUrl('.ics calendar feed', icsUrl)}
                  className="text-left px-3 py-2 rounded-xl glass-card border border-sky-500/25 hover:border-sky-400/60 cursor-pointer"
                >
                  <div className="text-sky-300 font-semibold">Calendar (.ics)</div>
                  <div className="font-mono text-[10px] text-slate-400 truncate mt-0.5">
                    {icsUrl}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => copyUrl('Atom alerts feed', atomUrl)}
                  className="text-left px-3 py-2 rounded-xl glass-card border border-amber-500/25 hover:border-amber-400/60 cursor-pointer"
                >
                  <div className="text-amber-300 font-semibold">Alerts Atom (.xml)</div>
                  <div className="font-mono text-[10px] text-slate-400 truncate mt-0.5">
                    {atomUrl}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() =>
                    copyUrl(
                      'PWS curl command',
                      `curl -X POST "${pwsUrl}" -H "Content-Type: application/json" -d '{"city_id":"${feedCityId}","station_name":"Roof","temp_c":18.4,"humidity_pct":62}'`
                    )
                  }
                  className="text-left px-3 py-2 rounded-xl glass-card border border-teal-500/25 hover:border-teal-400/60 cursor-pointer"
                >
                  <div className="text-teal-300 font-semibold">POST PWS / Ecowitt</div>
                  <div className="font-mono text-[10px] text-slate-400 truncate mt-0.5">
                    {pwsUrl}
                  </div>
                </button>
              </div>
            </div>
          );
        })()}
      </div>

      {/* Custom Weather Alert Rules Manager */}
      <div className="glass-panel rounded-2xl p-5 space-y-4 border border-violet-500/25">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <BellPlus className="w-5 h-5 text-violet-400" />
            <h3 className="font-semibold text-base">
              {runtimeKind() === 'desktop'
                ? lang === 'zh'
                  ? '自定义气象与分歧预警规则（桌面端每 30 分钟后台巡检）'
                  : 'Custom Alert Rules (30-min Background Patrol)'
                : lang === 'zh'
                ? '自定义气象与分歧预警规则（打开或切回前台时自动检测）'
                : 'Custom Alert Rules (Checked on App Open / Resume)'}
            </h3>
          </div>
          <span className="text-xs text-slate-400">{rules.length} {lang === 'zh' ? '条规则' : 'rules'}</span>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-5 gap-2.5 text-xs">
          <select
            value={newRuleCity}
            onChange={(e) => setNewRuleCity(e.target.value)}
            className={`px-3 py-2 rounded-xl border outline-none ${
              isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-900 border-slate-700 text-slate-100'
            }`}
          >
            {cities.map((c) => (
              <option key={c.id} value={c.id}>
                {cityDisplayName(c, lang)}
              </option>
            ))}
          </select>

          <select
            value={newRuleMetric}
            onChange={(e) => setNewRuleMetric(e.target.value)}
            className={`px-3 py-2 rounded-xl border outline-none ${
              isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-900 border-slate-700 text-slate-100'
            }`}
          >
            <option value="temp_drop_24h">{lang === 'zh' ? '24h 降温幅度 ≥ (°C)' : '24h Temp Drop ≥ (°C)'}</option>
            <option value="precip_prob">{lang === 'zh' ? '24h 降水概率 ≥ (%)' : '24h Precip Prob ≥ (%)'}</option>
            <option value="divergence_spread">{lang === 'zh' ? '48h 模型温差极差 ≥ (°C)' : '48h Model Spread ≥ (°C)'}</option>
            <option value="aqi_high">{lang === 'zh' ? '空气质量 US AQI ≥' : 'US AQI ≥'}</option>
            <option value="temp_below">{lang === 'zh' ? '24h 最低温 ≤ (°C)' : '24h Min Temp ≤ (°C)'}</option>
            <option value="temp_above">{lang === 'zh' ? '24h 最高温 ≥ (°C)' : '24h Max Temp ≥ (°C)'}</option>
          </select>

          <input
            type="number"
            step="0.5"
            value={newRuleThreshold}
            onChange={(e) => setNewRuleThreshold(e.target.value)}
            placeholder="Threshold"
            className={`px-3 py-2 rounded-xl border outline-none tabular-nums ${
              isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-900 border-slate-700 text-slate-100'
            }`}
          />

          <input
            value={newRuleLabel}
            onChange={(e) => setNewRuleLabel(e.target.value)}
            placeholder={lang === 'zh' ? '备注名（如：早晚防寒）' : 'Label (optional)'}
            className={`px-3 py-2 rounded-xl border outline-none ${
              isLight ? 'bg-white border-slate-300 text-slate-900' : 'bg-slate-900 border-slate-700 text-slate-100'
            }`}
          />

          <button
            onClick={handleAddRule}
            className="px-4 py-2 rounded-xl bg-violet-500 hover:bg-violet-400 text-white font-semibold cursor-pointer"
          >
            {lang === 'zh' ? '+ 添加规则' : '+ Add Rule'}
          </button>
        </div>

        {rules.length > 0 && (
          <div className="space-y-1.5">
            {rules.map((r) => {
              const cityObj = cities.find((c) => c.id === r.city_id);
              return (
                <div
                  key={r.id}
                  className="flex items-center justify-between px-3.5 py-2 rounded-xl glass-card text-xs"
                >
                  <div className="flex items-center gap-2.5 flex-wrap">
                    <span className="font-semibold text-sky-400">
                      {cityObj ? cityDisplayName(cityObj, lang) : r.city_id}
                    </span>
                    <span className="px-2 py-0.5 rounded bg-slate-800 text-slate-300 font-mono">{r.metric}</span>
                    <span className="tabular-nums font-semibold">θ = {r.threshold}</span>
                    {r.label && <span className="text-slate-400">· {r.label}</span>}
                  </div>
                  <button
                    onClick={() => handleDeleteRule(r.id)}
                    className="p-1 text-slate-400 hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Providers Grid */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {providers.map((p) => {
          const color = MODEL_COLORS[p.provider_id] || '#94a3b8';
          const quotaPct = Math.min(100, (p.daily_requests / Math.max(1, p.daily_quota_limit)) * 100);
          const draftW = weightDrafts[p.provider_id] ?? p.base_weight;
          const circuitColor =
            p.circuit_state === 'CLOSED'
              ? 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30'
              : p.circuit_state === 'HALF_OPEN'
              ? 'bg-amber-500/15 text-amber-300 border-amber-500/30'
              : 'bg-rose-500/20 text-rose-300 border-rose-500/40';

          return (
            <div key={p.provider_id} className="glass-card rounded-2xl p-4 space-y-3 border border-slate-700/40">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="w-2.5 h-2.5 rounded-full" style={{ backgroundColor: color }} />
                    <span className="font-semibold text-sm">{p.display_name}</span>
                    <span className="text-[10px] px-2 py-0.5 rounded-full bg-slate-800/80 text-slate-300 border border-slate-700">
                      {p.requires_key
                        ? lang === 'zh'
                          ? 'Key 插件源'
                          : 'API Key Plugin'
                        : lang === 'zh'
                        ? '免 Key 默认源'
                        : 'Zero-Key Default'}
                    </span>
                    <span className={`text-[10px] px-2 py-0.5 rounded-full border font-mono ${circuitColor}`}>
                      {p.circuit_state}
                    </span>
                  </div>
                  <p className="text-xs text-slate-400 mt-1">
                    {lang === 'zh' ? p.description_zh : p.description_en}
                  </p>
                </div>

                <button
                  onClick={() => handleToggle(p)}
                  className={`px-3 py-1 rounded-full text-xs font-semibold transition-colors cursor-pointer shrink-0 ${
                    p.enabled
                      ? 'bg-sky-500 text-white'
                      : 'bg-slate-800 text-slate-400 border border-slate-700'
                  }`}
                >
                  {p.enabled ? (lang === 'zh' ? '已启用' : 'ON') : lang === 'zh' ? '已停用' : 'OFF'}
                </button>
              </div>

              <div className="grid grid-cols-3 sm:grid-cols-5 gap-2 text-center bg-slate-950/35 rounded-xl p-2.5 text-[11px] tabular-nums">
                <div>
                  <div className="text-slate-400">{lang === 'zh' ? '成功/错' : 'OK/Err'}</div>
                  <div className="font-semibold mt-0.5">
                    <span className="text-emerald-400">{p.success_count}</span>/
                    <span className={p.failure_count > 0 ? 'text-rose-400' : 'text-slate-400'}>{p.failure_count}</span>
                  </div>
                </div>
                <div>
                  <div className="text-slate-400">{lang === 'zh' ? '缓存' : 'Cache'}</div>
                  <div className="font-semibold text-sky-400 mt-0.5">{p.cache_hits}</div>
                </div>
                <div>
                  <div className="text-slate-400">{lang === 'zh' ? '合单/304' : '5in1/304'}</div>
                  <div className="font-semibold text-cyan-300 mt-0.5">
                    {p.batch_coalesced_hits + p.not_modified_304_hits}
                  </div>
                </div>
                <div>
                  <div className="text-slate-400">Avg/P95</div>
                  <div className="font-semibold mt-0.5">
                    {Math.round(p.avg_latency_ms)}/{p.p95_latency_ms}ms
                  </div>
                </div>
                <div>
                  <div className="text-slate-400">{lang === 'zh' ? '默认权' : 'Weight'}</div>
                  <div className="font-semibold text-violet-300 mt-0.5">{draftW.toFixed(2)}</div>
                </div>
              </div>

              {/* Debounced Weight Slider (commits on release) + Hard Daily Quota */}
              <div className="flex items-center justify-between gap-4 text-[11px]">
                <label className="flex items-center gap-2 flex-1">
                  <span className="text-slate-400 shrink-0">{lang === 'zh' ? '全局基础权' : 'Base W'}</span>
                  <input
                    type="range"
                    min={0.2}
                    max={2.0}
                    step={0.05}
                    value={draftW}
                    onChange={(e) =>
                      setWeightDrafts((prev) => ({ ...prev, [p.provider_id]: Number(e.target.value) }))
                    }
                    onPointerUp={() => commitWeight(p)}
                    onKeyUp={() => commitWeight(p)}
                    className="flex-1 accent-sky-400 cursor-pointer"
                  />
                </label>
                <div className="w-32 shrink-0">
                  <div className="flex justify-between text-[10px] text-slate-400 tabular-nums">
                    <span>{lang === 'zh' ? '日硬配额' : 'Quota'}</span>
                    <span>
                      {p.daily_requests}/{p.daily_quota_limit}
                    </span>
                  </div>
                  <div className="h-1 rounded-full bg-slate-800 mt-0.5 overflow-hidden">
                    <div className="h-full bg-cyan-400" style={{ width: `${quotaPct}%` }} />
                  </div>
                </div>
              </div>

              {p.requires_key && (
                <div className="space-y-1.5 pt-1">
                  <div className="flex items-center gap-2">
                    <KeyRound className="w-4 h-4 text-amber-400 shrink-0" />
                    <input
                      type="password"
                      value={keyDrafts[p.provider_id] ?? ''}
                      onChange={(e) => setKeyDrafts((prev) => ({ ...prev, [p.provider_id]: e.target.value }))}
                      placeholder={
                        p.has_api_key
                          ? `${p.masked_api_key || '••••••'} (${p.key_storage_backend})`
                          : p.provider_id === 'qweather'
                          ? lang === 'zh'
                            ? '输入和风天气 Key（自定义 Host 格式: key@your-host）'
                            : 'Enter QWeather Key (or key@custom-host)'
                          : lang === 'zh'
                          ? `输入 ${p.display_name} API Key 以启用`
                          : `Enter ${p.display_name} API Key to activate`
                      }
                      className={`flex-1 px-3 py-1.5 rounded-lg text-xs border outline-none ${
                        isLight
                          ? 'bg-white border-slate-300 text-slate-900'
                          : 'bg-slate-950/70 border-slate-700 text-slate-100'
                      }`}
                    />
                    <button
                      onClick={() => handleSaveKey(p)}
                      className="px-3 py-1.5 rounded-lg bg-amber-500/20 text-amber-300 border border-amber-500/35 hover:bg-amber-500/30 text-xs font-medium cursor-pointer"
                    >
                      {lang === 'zh' ? '保存' : 'Save'}
                    </button>
                  </div>
                </div>
              )}

              {p.last_error && <div className="text-[11px] text-rose-400 truncate">Last error: {p.last_error}</div>}

              {p.last_raw_sample != null && (
                <div>
                  <button
                    onClick={() => setExpandedJson((cur) => (cur === p.provider_id ? null : p.provider_id))}
                    className="text-[11px] text-sky-400 hover:underline flex items-center gap-1 cursor-pointer"
                  >
                    <Code2 className="w-3.5 h-3.5" />
                    {expandedJson === p.provider_id
                      ? lang === 'zh'
                        ? '隐藏最近原始报文采样'
                        : 'Hide Raw Sample'
                      : lang === 'zh'
                      ? '查看最近原始报文采样 (JSON)'
                      : 'Inspect Raw JSON Sample'}
                  </button>
                  {expandedJson === p.provider_id && (
                    <pre className="mt-2 p-3 rounded-xl bg-slate-950/90 text-[11px] text-cyan-200 overflow-x-auto max-h-48 border border-slate-800">
                      {JSON.stringify(p.last_raw_sample, null, 2)}
                    </pre>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
};
export default TelemetrySettingsView;
