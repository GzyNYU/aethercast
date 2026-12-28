import { execSync, spawn } from 'node:child_process';
import fs from 'node:fs/promises';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';

const REPO_DIR = process.cwd();
const WITH_V5 = process.argv.includes('--with-v5');
const SERVER_BIN = process.env.SERVER_BIN || path.join(REPO_DIR, 'target/debug/weather-server');
const SERVER_PORT = 19799;
const CDP_PORT = 19229;
const SERVER_URL = `http://127.0.0.1:${SERVER_PORT}`;
const DB_PATH = path.join(os.tmpdir(), `aethercast-showcase-${Date.now()}.db`);
const CHROME_DIR = path.join(os.tmpdir(), `aethercast-chrome-showcase-${Date.now()}`);
const OUT_DIR = path.join(REPO_DIR, 'docs/assets');

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function findChrome() {
  if (process.env.CHROME_BIN) return process.env.CHROME_BIN;
  const candidates = [
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
  ];
  for (const c of candidates) {
    try {
      execSync(`test -x "${c}"`, { stdio: 'ignore' });
      return c;
    } catch {}
  }
  throw new Error('No Chrome binary found');
}

async function waitForHttp(url, timeoutMs = 25000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(url);
      if (res.ok) return res;
    } catch {}
    await sleep(300);
  }
  throw new Error(`Timed out waiting for ${url}`);
}

class CDPClient {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.nextId = 1;
    this.pending = new Map();
    this.ready = new Promise((resolve, reject) => {
      this.ws.addEventListener('open', resolve, { once: true });
      this.ws.addEventListener('error', reject, { once: true });
    });
    this.ws.addEventListener('message', (ev) => {
      const msg = JSON.parse(String(ev.data));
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

  async screenshot(outFile) {
    const res = await this.send('Page.captureScreenshot', { format: 'png' });
    await fs.writeFile(outFile, Buffer.from(res.data, 'base64'));
    console.log('[showcase] Saved', path.relative(REPO_DIR, outFile));
  }

  close() {
    try { this.ws.close(); } catch {}
  }
}

async function startMcpHostServer(htmlContent, payload) {
  const hostPage = `<!doctype html>
<html>
<head>
<meta charset="utf-8" />
<style>
  html, body { margin: 0; padding: 18px; background: #050a14; display: flex; justify-content: center; align-items: flex-start; font-family: -apple-system, sans-serif; }
  iframe { width: 720px; height: 590px; border: 1px solid rgba(148,163,184,0.2); border-radius: 18px; background: #070d19; box-shadow: 0 24px 60px rgba(0,0,0,0.6); }
</style>
</head>
<body>
  <iframe id="app" src="/weather-card.html"></iframe>
  <script>
    const frame = document.getElementById('app');
    const payload = ${JSON.stringify(payload)};
    window.addEventListener('message', (ev) => {
      const msg = ev.data;
      if (!msg || !msg.method) return;
      if (msg.method === 'ui/initialize' && msg.id != null) {
        frame.contentWindow.postMessage({
          jsonrpc: '2.0',
          id: msg.id,
          result: {
            protocolVersion: '2025-11-21',
            hostInfo: { name: 'AetherCast Showcase', version: '5.0.0' },
            hostCapabilities: {},
            hostContext: { theme: 'dark', platform: 'desktop' }
          }
        }, '*');
        setTimeout(() => {
          frame.contentWindow.postMessage({
            jsonrpc: '2.0',
            method: 'ui/notifications/tool-result',
            params: {
              content: [{ type: 'text', text: 'AetherCast live forecast' }],
              structuredContent: payload
            }
          }, '*');
        }, 120);
      }
    });
  </script>
</body>
</html>`;

  const srv = http.createServer((req, res) => {
    if (req.url === '/weather-card.html') {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end(htmlContent);
    } else {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end(hostPage);
    }
  });
  await new Promise((resolve) => srv.listen(0, '127.0.0.1', resolve));
  const addr = srv.address();
  return { srv, url: `http://127.0.0.1:${addr.port}/` };
}

async function main() {
  await fs.mkdir(OUT_DIR, { recursive: true });
  const chromeBin = findChrome();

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
  let mcpHost = null;

  try {
    await waitForHttp(`${SERVER_URL}/api/health`, 20000);
    // Warm London weather so UI and MCP card have rich live data + METAR assimilation
    const londonRep = await (await fetch(`${SERVER_URL}/api/weather/city/city-london?days=5`)).json();

    chrome = spawn(
      chromeBin,
      [
        '--headless=new',
        '--no-sandbox',
        '--disable-dev-shm-usage',
        '--use-gl=angle',
        '--use-angle=swiftshader-webgl',
        '--enable-webgl',
        '--ignore-gpu-blocklist',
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
      deviceScaleFactor: 2,
      mobile: false,
    });

    await cdp.send('Page.addScriptToEvaluateOnNewDocument', {
      source: `localStorage.setItem('aethercast-v2-prefs', JSON.stringify({
        state: { unit: 'metric', lang: 'en', theme: 'dark', experienceMode: 'pro', activeCityId: 'city-london' },
        version: 0
      }));`,
    });

    // 1. Cockpit + METAR Truth & Nowcast Assimilation
    await cdp.send('Page.navigate', { url: `${SERVER_URL}/?city=city-london&view=cockpit` });
    for (let i = 0; i < 40; i++) {
      const ok = await cdp.eval(`document.body.innerText.includes('London') && document.querySelectorAll('canvas').length > 0 && /\\d+(\\.\\d+)?°C/.test(document.body.innerText)`);
      if (ok) break;
      await sleep(500);
    }
    await sleep(1600);
    await cdp.screenshot(path.join(OUT_DIR, 'cockpit-metar.png'));

    // 2. Radar & Wind Map switched to 850 hPa upper-air WebGL streamlines
    await cdp.eval(`(() => {
      const btn = Array.from(document.querySelectorAll('aside button')).find(b => b.innerText.includes('Radar'));
      if (btn) btn.click();
    })()`);
    for (let i = 0; i < 40; i++) {
      const ok = await cdp.eval(`document.body.innerText.includes('850 hPa') && document.querySelectorAll('canvas').length >= 1`);
      if (ok) break;
      await sleep(400);
    }
    await sleep(2200);
    await cdp.eval(`(() => {
      const btns = Array.from(document.querySelectorAll('button'));
      const b850 = btns.find(b => b.innerText.trim() === '850 hPa');
      if (b850) b850.click();
      const bIso = btns.find(b => b.innerText.trim() === 'Isobars');
      if (bIso) bIso.click();
    })()`);
    await sleep(4500);
    await cdp.screenshot(path.join(OUT_DIR, 'webgl-upper-air.png'));

    // 3. Optional v5 captures: Pro Workbench & E-Ink SVG card
    if (WITH_V5) {
      await cdp.eval(`(() => {
        const btn = Array.from(document.querySelectorAll('aside button')).find(b => b.innerText.includes('Pro Lab'));
        if (btn) btn.click();
      })()`);
      for (let i = 0; i < 40; i++) {
        const ok = await cdp.eval(`document.body.innerText.includes('Sounding') || document.body.innerText.includes('Freezing Level')`);
        if (ok) break;
        await sleep(400);
      }
      await sleep(1800);
      await cdp.screenshot(path.join(OUT_DIR, 'pro-workbench.png'));

      await cdp.send('Emulation.setDeviceMetricsOverride', {
        width: 800,
        height: 480,
        deviceScaleFactor: 2,
        mobile: false,
      });
      await cdp.send('Page.navigate', { url: `${SERVER_URL}/api/card/city-london.svg?theme=eink` });
      await sleep(1000);
      await cdp.screenshot(path.join(OUT_DIR, 'eink-card.png'));
    }

    // 4. Interactive SEP-1865 MCP App card (populated with live London forecast)
    const htmlContent = await fs.readFile(path.join(REPO_DIR, 'crates/weather-mcp/assets/weather-card.html'), 'utf8');
    const hourlyPreview = (londonRep.hourly || []).slice(0, 24).map((h) => ({
      timestamp: h.timestamp,
      temp_c: h.temp_c,
      p10_c: h.temp_p10,
      p90_c: h.temp_p90,
      precip_prob_pct: h.precip_prob_pct,
      models: (h.contributions || []).slice(0, 6).map((c) => c.bias_adjusted_temp_c ?? c.raw_temp_c).filter((v) => typeof v === 'number'),
    }));
    const mcpPayload = {
      kind: 'forecast',
      city: londonRep.city.name,
      country: londonRep.city.country,
      elevation_m: londonRep.city.elevation_m,
      active_sources: londonRep.active_source_count,
      current: {
        temp_c: londonRep.current.temp_c,
        p10_c: londonRep.current.temp_p10,
        p90_c: londonRep.current.temp_p90,
        feels_like_c: londonRep.current.feels_like_c,
        wbgt_c: londonRep.current.wbgt_c,
        humidity_pct: londonRep.current.humidity_pct,
        wind_speed_ms: londonRep.current.wind_speed_ms,
        precip_mm: londonRep.current.precip_mm,
        precip_prob_pct: londonRep.current.precip_prob_pct,
        condition: londonRep.current.condition.label_en,
        consensus_score: londonRep.current.consensus_score,
        n_eff: londonRep.current.effective_independent_sources,
      },
      hourly_preview: hourlyPreview,
      metar: londonRep.metar_observation ? { icao_id: londonRep.metar_observation.icao_id, temp_c: londonRep.metar_observation.temp_c } : null,
      nowcast_assimilation: londonRep.nowcast_assimilation || null,
      ensemble: londonRep.ensemble ? { model: londonRep.ensemble.model, members: londonRep.ensemble.member_count, now: londonRep.ensemble.hourly?.[0] } : null,
      daily: (londonRep.daily || []).slice(0, 5),
      divergence_alerts: londonRep.divergence_alerts || [],
    };
    mcpHost = await startMcpHostServer(htmlContent, mcpPayload);
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 760,
      height: 640,
      deviceScaleFactor: 2,
      mobile: false,
    });
    await cdp.send('Page.navigate', { url: mcpHost.url });
    await sleep(1600);
    await cdp.screenshot(path.join(OUT_DIR, 'mcp-app-card.png'));
  } finally {
    if (mcpHost) mcpHost.srv.close();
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
  console.error('[showcase] FAILED:', err);
  process.exit(1);
});
