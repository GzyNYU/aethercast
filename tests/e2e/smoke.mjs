import { execSync, spawn } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';

const REPO_DIR = process.cwd();
const SERVER_BIN = process.env.SERVER_BIN || path.join(REPO_DIR, 'target/debug/weather-server');
const SERVER_PORT = Number(process.env.E2E_PORT || 19798);
const CDP_PORT = Number(process.env.E2E_CDP_PORT || 19228);
const SERVER_URL = `http://127.0.0.1:${SERVER_PORT}`;
const DB_PATH = path.join(os.tmpdir(), `aethercast-e2e-${Date.now()}.db`);
const CHROME_DIR = path.join(os.tmpdir(), `aethercast-chrome-e2e-${Date.now()}`);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function findChrome() {
  if (process.env.CHROME_BIN) return process.env.CHROME_BIN;
  const candidates = [
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
  ];
  for (const c of candidates) {
    try {
      execSync(`test -x "${c}"`, { stdio: 'ignore' });
      return c;
    } catch {}
  }
  for (const name of ['google-chrome', 'chromium', 'chromium-browser']) {
    try {
      const p = execSync(`which ${name}`, { encoding: 'utf8' }).trim();
      if (p) return p;
    } catch {}
  }
  throw new Error('No Chrome/Chromium binary found (set CHROME_BIN)');
}

async function waitForHttp(url, timeoutMs = 20000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(url);
      if (res.ok) return res;
    } catch {}
    await sleep(250);
  }
  throw new Error(`Timed out waiting for ${url}`);
}

class CDPClient {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.nextId = 1;
    this.pending = new Map();
    this.errors = [];
    this.ready = new Promise((resolve, reject) => {
      this.ws.addEventListener('open', resolve, { once: true });
      this.ws.addEventListener('error', reject, { once: true });
    });
    this.ws.addEventListener('message', (ev) => {
      const msg = JSON.parse(String(ev.data));
      if (msg.method === 'Runtime.exceptionThrown') {
        const desc = msg.params?.exceptionDetails?.exception?.description || msg.params?.exceptionDetails?.text;
        this.errors.push(String(desc));
      }
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) reject(new Error(JSON.stringify(msg.error)));
        else resolve(msg.result);
      }
    });
  }

  async send(method, params = {}) {
    await this.ready;
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  async eval(expression) {
    const r = await this.send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
    return r.result?.value;
  }

  close() {
    try { this.ws.close(); } catch {}
  }
}

async function main() {
  const chromeBin = findChrome();
  console.log('[e2e] Using server:', SERVER_BIN);
  console.log('[e2e] Using chrome:', chromeBin);

  const server = spawn(SERVER_BIN, [], {
    cwd: REPO_DIR,
    env: {
      ...process.env,
      PORT: String(SERVER_PORT),
      AETHERCAST_DB_PATH: DB_PATH,
      AETHERCAST_DISABLE_KEYRING: '1',
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });

  let chrome = null;
  let cdp = null;

  try {
    const healthRes = await waitForHttp(`${SERVER_URL}/api/health`, 20000);
    const health = await healthRes.json();
    console.log('[e2e] /api/health:', JSON.stringify(health));
    if (health.status !== 'ok') throw new Error('Health check failed');

    const citiesRes = await fetch(`${SERVER_URL}/api/cities`);
    const cities = await citiesRes.json();
    console.log('[e2e] /api/cities count:', cities.length);
    if (!Array.isArray(cities) || cities.length < 4) {
      throw new Error(`Expected >= 4 default cities, got ${cities?.length}`);
    }

    // Check v5.0 self-hosted endpoints: E-Ink SVG card, Home Assistant REST, Pro Atmosphere, Prometheus /metrics
    const cardRes = await fetch(`${SERVER_URL}/api/card/city-london.svg?theme=eink`);
    const cardSvg = await cardRes.text();
    if (!cardRes.ok || !cardRes.headers.get('content-type')?.includes('image/svg+xml') || !cardSvg.includes('<svg')) {
      throw new Error(`SVG card endpoint failed: HTTP ${cardRes.status}`);
    }
    const haRes = await fetch(`${SERVER_URL}/api/ha/weather/city-london`);
    const haJson = await haRes.json();
    if (!haRes.ok || !haJson.condition) {
      throw new Error(`HA weather endpoint failed: HTTP ${haRes.status}`);
    }
    const proRes = await fetch(`${SERVER_URL}/api/pro/city/city-london`);
    const proJson = await proRes.json();
    if (!proRes.ok || !Array.isArray(proJson.sounding)) {
      throw new Error(`Pro atmosphere endpoint failed: HTTP ${proRes.status}`);
    }
    const metricsRes = await fetch(`${SERVER_URL}/metrics`);
    const metricsTxt = await metricsRes.text();
    if (!metricsRes.ok || !metricsTxt.includes('aethercast_fused_temp_celsius')) {
      throw new Error(`Prometheus /metrics endpoint failed: HTTP ${metricsRes.status}`);
    }
    const pngRes = await fetch(`${SERVER_URL}/api/card/city-london.png?theme=eink`);
    const pngBuf = Buffer.from(await pngRes.arrayBuffer());
    const isPng = pngBuf.length > 2000 && pngBuf.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]));
    if (!pngRes.ok || !pngRes.headers.get('content-type')?.includes('image/png') || !isPng) {
      throw new Error(`1-bit E-Ink PNG endpoint failed: HTTP ${pngRes.status}, len=${pngBuf.length}`);
    }
    const winRes = await fetch(`${SERVER_URL}/api/window/city-london?activity=hiking&hours=3&days=5`);
    const winJson = await winRes.json();
    if (!winRes.ok || !Array.isArray(winJson.windows) || winJson.windows.length < 1) {
      throw new Error(`Best window endpoint failed: HTTP ${winRes.status}`);
    }
    const specRes = await fetch(`${SERVER_URL}/api/openapi.json`);
    const specJson = await specRes.json();
    if (!specRes.ok || specJson.openapi !== '3.1.0') {
      throw new Error(`OpenAPI endpoint failed: HTTP ${specRes.status}`);
    }
    const docsRes = await fetch(`${SERVER_URL}/api/docs`);
    const docsHtml = await docsRes.text();
    if (!docsRes.ok || !docsRes.headers.get('content-type')?.includes('text/html') || !docsHtml.includes('/api/openapi.json')) {
      throw new Error(`API docs endpoint failed: HTTP ${docsRes.status}`);
    }
    const exportRes = await fetch(`${SERVER_URL}/api/config/export`);
    const exportJson = await exportRes.json();
    if (!exportRes.ok || exportJson.schema_version !== 1 || !Array.isArray(exportJson.cities)) {
      throw new Error(`Config export endpoint failed: HTTP ${exportRes.status}`);
    }
    const hzRes = await fetch(`${SERVER_URL}/healthz`);
    const rzRes = await fetch(`${SERVER_URL}/readyz`);
    if (!hzRes.ok || !rzRes.ok) {
      throw new Error(`Probes failed: /healthz=${hzRes.status} /readyz=${rzRes.status}`);
    }
    const pwsPost = await fetch(`${SERVER_URL}/api/pws/observe`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        city_id: 'city-london',
        station_name: 'E2E-Roof',
        tempf: 60.8,
        humidity: 65,
        windspeedmph: 4.5,
      }),
    });
    const pwsGet = await fetch(`${SERVER_URL}/api/pws/city-london`);
    const pwsJson = await pwsGet.json();
    if (!pwsPost.ok || !pwsGet.ok || pwsJson.observation?.station_name !== 'E2E-Roof') {
      throw new Error(`PWS round-trip failed: POST=${pwsPost.status} GET=${pwsGet.status}`);
    }
    const icsRes = await fetch(`${SERVER_URL}/api/calendar/city-london.ics`);
    const icsTxt = await icsRes.text();
    if (!icsRes.ok || !icsTxt.includes('BEGIN:VCALENDAR')) {
      throw new Error(`Calendar .ics feed failed: HTTP ${icsRes.status}`);
    }
    const atomRes = await fetch(`${SERVER_URL}/api/alerts/city-london.xml`);
    const atomTxt = await atomRes.text();
    if (!atomRes.ok || !atomTxt.includes('<feed xmlns="http://www.w3.org/2005/Atom">')) {
      throw new Error(`Atom alerts feed failed: HTTP ${atomRes.status}`);
    }
    if (proJson.sounding.length < 4) {
      throw new Error(`Pro sounding unexpectedly short: ${proJson.sounding.length}`);
    }
    console.log(`[e2e] v5.2 APIs + Feeds + Probes OK (SVG, 1-bit PNG ${pngBuf.length}B, Window x${winJson.windows.length}, PWS, .ics, Atom .xml, /healthz, /readyz, /metrics, /api/docs)`);

    chrome = spawn(
      chromeBin,
      [
        '--headless=new',
        '--no-sandbox',
        '--disable-dev-shm-usage',
        `--remote-debugging-port=${CDP_PORT}`,
        '--no-first-run',
        '--no-default-browser-check',
        `--user-data-dir=${CHROME_DIR}`,
        'about:blank',
      ],
      { stdio: ['ignore', 'ignore', 'pipe'] }
    );

    await waitForHttp(`http://127.0.0.1:${CDP_PORT}/json/version`, 30000);
    const targets = await (await fetch(`http://127.0.0.1:${CDP_PORT}/json/list`)).json();
    const page = targets.find((t) => t.type === 'page') || targets[0];
    cdp = new CDPClient(page.webSocketDebuggerUrl);
    await cdp.send('Page.enable');
    await cdp.send('Runtime.enable');
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 1440,
      height: 900,
      deviceScaleFactor: 1,
      mobile: false,
    });

    await cdp.send('Page.addScriptToEvaluateOnNewDocument', {
      source: `localStorage.setItem('aethercast-v2-prefs', JSON.stringify({
        state: { unit: 'metric', lang: 'en', theme: 'dark', experienceMode: 'pro', activeCityId: 'city-london' },
        version: 0
      }));`,
    });

    // 1. Check Cockpit view renders cleanly
    await cdp.send('Page.navigate', { url: `${SERVER_URL}/?city=city-london&view=cockpit` });
    let loaded = false;
    for (let i = 0; i < 40; i++) {
      const state = await cdp.eval(`({
        hasNav: document.body.innerText.includes('Backtest Lab'),
        hasCity: document.body.innerText.includes('London'),
        hasTempOrErr: /\\d+(\\.\\d+)?°C|Failed to load/.test(document.body.innerText),
        canvasCount: document.querySelectorAll('canvas').length,
      })`);
      if (state?.hasNav && state?.hasCity && state?.hasTempOrErr) {
        console.log('[e2e] Cockpit OK:', JSON.stringify(state));
        loaded = true;
        break;
      }
      await sleep(500);
    }
    if (!loaded) {
      const snap = await cdp.eval(`document.body?.innerText?.slice(0, 400) || ''`).catch(() => '');
      throw new Error(`Cockpit view failed to render within 20s.\nText: ${snap}\nErrors: ${cdp.errors.join(' | ')}`);
    }

    // 1b. Keyboard shortcuts modal check (? to open, Escape to close)
    await cdp.eval(`window.dispatchEvent(new KeyboardEvent('keydown', { key: '?', bubbles: true }))`);
    await sleep(200);
    const modalOpened = await cdp.eval(`Boolean(document.querySelector('[data-testid="shortcuts-modal"]'))`);
    if (!modalOpened) throw new Error('ShortcutsModal did not open on "?" key');
    await cdp.eval(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
    await sleep(200);
    const modalClosed = await cdp.eval(`!document.querySelector('[data-testid="shortcuts-modal"]')`);
    if (!modalClosed) throw new Error('ShortcutsModal did not close on Escape key');
    console.log('[e2e] ShortcutsModal (? / Esc) OK');

    // 1c. Command Palette (Ctrl/Cmd+K to open, Escape to close)
    await cdp.eval(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }))`);
    await sleep(200);
    const paletteOpened = await cdp.eval(`Boolean(document.querySelector('[data-testid="command-palette"]'))`);
    if (!paletteOpened) throw new Error('Command Palette did not open on Ctrl+K');
    await cdp.eval(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
    await sleep(200);
    const paletteClosed = await cdp.eval(`!document.querySelector('[data-testid="command-palette"]')`);
    if (!paletteClosed) throw new Error('Command Palette did not close on Escape key');
    console.log('[e2e] Command Palette (Ctrl+K / Esc) OK');

    // 2. Navigate across primary tabs and assert each renders with 0 uncaught errors
    const views = [
      { label: 'Radar', expectText: '850 hPa' },
      { label: 'Compare', expectText: 'Compare' },
      { label: 'Backtest Lab', expectText: 'Backtest' },
      { label: 'Trip Planner', expectText: 'Trip' },
      { label: 'Pro Lab', expectText: 'Sounding' },
      { label: 'Telemetry', expectText: 'Active Weather Sentinel' },
    ];
    for (const v of views) {
      const clicked = await cdp.eval(`(() => {
        const btns = Array.from(document.querySelectorAll('aside button'));
        const btn = btns.find(b => b.innerText.trim().includes(${JSON.stringify(v.label)}));
        if (!btn) return false;
        btn.click();
        return true;
      })()`);
      if (!clicked) throw new Error(`Sidebar button not found: ${v.label}`);
      let ok = false;
      for (let i = 0; i < 40; i++) {
        ok = await cdp.eval(`document.body.innerText.includes(${JSON.stringify(v.expectText)}) && document.body.innerText.length > 200`);
        if (ok) break;
        await sleep(250);
      }
      if (!ok) {
        const snap = await cdp.eval(`document.body.innerText.slice(0, 300)`).catch(() => '');
        throw new Error(`View failed to render: ${v.label}\nText: ${snap}`);
      }
      if (v.label === 'Trip Planner') {
        let hasWin = false;
        for (let i = 0; i < 40; i++) {
          hasWin = await cdp.eval(`Boolean(document.querySelector('[data-testid="best-windows-card"]'))`);
          if (hasWin) break;
          await sleep(250);
        }
        if (!hasWin) {
          throw new Error('Trip Planner BestWindowsCard did not render');
        }
        await cdp.eval(`(() => {
          const btn = Array.from(document.querySelectorAll('button')).find(b => b.innerText.includes('Route'));
          if (btn) btn.click();
        })()`);
        await sleep(300);
      }
      if (v.label === 'Radar') {
        await cdp.eval(`(() => {
          const btn = Array.from(document.querySelectorAll('button')).find(b => b.innerText.trim() === '500 hPa');
          if (btn) btn.click();
        })()`);
        await sleep(300);
      }
      if (v.label === 'Pro Lab') {
        let hasDiag = false;
        for (let i = 0; i < 40; i++) {
          hasDiag = await cdp.eval(`Boolean(document.querySelector('[data-testid="skewt-svg"]')) && Boolean(document.querySelector('[data-testid="sounding-indices"]'))`);
          if (hasDiag) break;
          await sleep(250);
        }
        if (!hasDiag) {
          throw new Error('Pro Lab Skew-T diagram or sounding-indices did not render');
        }
      }
      console.log(`[e2e] Desktop View "${v.label}" OK`);
    }

    // 3. Mobile responsive overflow check (390x844)
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 390,
      height: 844,
      deviceScaleFactor: 2,
      mobile: true,
    });
    for (const v of ['cockpit', 'planner']) {
      await cdp.send('Page.navigate', { url: `${SERVER_URL}/?city=city-london&view=${v}` });
      await sleep(900);
      const metrics = await cdp.eval(`({ sw: document.documentElement.scrollWidth, iw: window.innerWidth })`);
      if (metrics.sw > metrics.iw + 4) {
        throw new Error(`Mobile horizontal overflow on ${v}: scrollWidth=${metrics.sw} > innerWidth=${metrics.iw}`);
      }
      console.log(`[e2e] Mobile 390x844 "${v}" OK (${metrics.sw}/${metrics.iw})`);
    }

    if (cdp.errors.length > 0) {
      throw new Error(`Uncaught JS exceptions detected:\n${cdp.errors.join('\n')}`);
    }
    console.log('[e2e] ALL SMOKE CHECKS PASSED (0 uncaught exceptions)');
  } finally {
    if (cdp) cdp.close();
    if (chrome) chrome.kill('SIGTERM');
    server.kill('SIGTERM');
    await sleep(300);
    await fs.rm(DB_PATH, { force: true }).catch(() => {});
    await fs.rm(`${DB_PATH}-wal`, { force: true }).catch(() => {});
    await fs.rm(`${DB_PATH}-shm`, { force: true }).catch(() => {});
    await fs.rm(CHROME_DIR, { recursive: true, force: true }).catch(() => {});
  }
}

main().catch((err) => {
  console.error('[e2e] FAILED:', err);
  process.exit(1);
});
