import { execFileSync } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';

const REPO_DIR = process.cwd();
const ICON_PATH = path.join(REPO_DIR, 'docs/assets/icon.png');
const OUT_PATH = path.join(REPO_DIR, 'docs/assets/social-preview.png');
const CHROME_CANDIDATES = [
  process.env.CHROME_BIN,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
].filter(Boolean);

async function findChrome() {
  for (const c of CHROME_CANDIDATES) {
    try {
      await fs.access(c);
      return c;
    } catch {}
  }
  throw new Error('No Chrome binary found');
}

async function main() {
  const chrome = await findChrome();
  const iconBuf = await fs.readFile(ICON_PATH);
  const iconDataUri = `data:image/png;base64,${iconBuf.toString('base64')}`;

  const html = `<!doctype html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  html, body {
    width: 1280px;
    height: 640px;
    overflow: hidden;
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Display", "Inter", "Segoe UI", sans-serif;
    color: #f8fafc;
    background: #060b16;
  }
  .canvas {
    position: relative;
    width: 1280px;
    height: 640px;
    padding: 58px 66px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 52px;
    background:
      radial-gradient(640px 440px at 14% 22%, rgba(14, 165, 233, 0.24), transparent 65%),
      radial-gradient(680px 480px at 88% 18%, rgba(99, 102, 241, 0.22), transparent 65%),
      radial-gradient(520px 360px at 78% 88%, rgba(16, 185, 129, 0.14), transparent 65%),
      linear-gradient(135deg, #050a14 0%, #091326 52%, #071020 100%);
  }
  .grid-overlay {
    position: absolute;
    inset: 0;
    background-image:
      linear-gradient(rgba(148, 163, 184, 0.04) 1px, transparent 1px),
      linear-gradient(90deg, rgba(148, 163, 184, 0.04) 1px, transparent 1px);
    background-size: 40px 40px;
    mask-image: radial-gradient(circle at 50% 50%, black 35%, transparent 95%);
    pointer-events: none;
  }
  .left {
    position: relative;
    z-index: 2;
    flex: 0 0 605px;
    display: flex;
    flex-direction: column;
    justify-content: center;
  }
  .brand-row {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-bottom: 22px;
  }
  .icon-wrap {
    width: 68px;
    height: 68px;
    border-radius: 18px;
    overflow: hidden;
    box-shadow: 0 12px 32px rgba(14, 165, 233, 0.3), 0 0 0 1px rgba(148, 163, 184, 0.24);
    flex-shrink: 0;
  }
  .icon-wrap img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 7px 15px;
    border-radius: 999px;
    font-size: 13px;
    font-weight: 700;
    letter-spacing: 0.07em;
    color: #38bdf8;
    background: rgba(14, 165, 233, 0.12);
    border: 1px solid rgba(56, 189, 248, 0.38);
  }
  .badge-dot {
    width: 7px;
    height: 7px;
    border-radius: 999px;
    background: #34d399;
    box-shadow: 0 0 10px #34d399;
  }
  h1 {
    font-size: 68px;
    font-weight: 800;
    letter-spacing: -0.035em;
    line-height: 1.02;
    margin-bottom: 18px;
    background: linear-gradient(180deg, #ffffff 0%, #cbd5e1 100%);
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
  }
  .subtitle {
    font-size: 21px;
    line-height: 1.44;
    color: #cbd5e1;
    font-weight: 400;
    margin-bottom: 28px;
    max-width: 590px;
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-bottom: 28px;
  }
  .pill {
    padding: 7px 14px;
    border-radius: 10px;
    font-size: 13.5px;
    font-weight: 600;
    color: #e2e8f0;
    background: rgba(15, 23, 42, 0.78);
    border: 1px solid rgba(148, 163, 184, 0.24);
  }
  .url {
    font-size: 16px;
    font-weight: 600;
    color: #38bdf8;
    letter-spacing: 0.01em;
  }
  .right {
    position: relative;
    z-index: 2;
    flex: 1;
    background: rgba(11, 19, 36, 0.78);
    border: 1px solid rgba(148, 163, 184, 0.22);
    border-radius: 26px;
    padding: 32px 32px 26px;
    box-shadow: 0 28px 60px -18px rgba(0, 0, 0, 0.75), inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }
  .card-eyebrow {
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.12em;
    color: #94a3b8;
    margin-bottom: 10px;
  }
  .hero-stat {
    font-size: 62px;
    font-weight: 800;
    line-height: 1;
    letter-spacing: -0.03em;
    color: #34d399;
    margin-bottom: 8px;
  }
  .hero-sub {
    font-size: 14px;
    font-weight: 600;
    color: #cbd5e1;
    margin-bottom: 24px;
  }
  .bars { display: flex; flex-direction: column; gap: 13px; margin-bottom: 20px; }
  .bar-row { display: flex; flex-direction: column; gap: 5px; }
  .bar-head {
    display: flex;
    justify-content: space-between;
    font-size: 13px;
    font-weight: 600;
    color: #e2e8f0;
  }
  .bar-val { font-variant-numeric: tabular-nums; color: #f8fafc; }
  .bar-track {
    width: 100%;
    height: 8px;
    border-radius: 999px;
    background: rgba(148, 163, 184, 0.16);
    overflow: hidden;
  }
  .bar-fill { height: 100%; border-radius: 999px; }
  .divider {
    height: 1px;
    background: rgba(148, 163, 184, 0.18);
    margin: 18px 0 14px;
  }
  .verify-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin-bottom: 14px;
  }
  .verify-chip {
    background: rgba(15, 23, 42, 0.9);
    border: 1px solid rgba(52, 211, 153, 0.3);
    border-radius: 12px;
    padding: 9px 12px;
  }
  .verify-label {
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: #94a3b8;
    text-transform: uppercase;
    margin-bottom: 3px;
  }
  .verify-val {
    font-size: 13.5px;
    font-weight: 700;
    color: #34d399;
    font-variant-numeric: tabular-nums;
  }
  .footer-cap {
    font-size: 11.5px;
    color: #94a3b8;
    line-height: 1.4;
  }
</style>
</head>
<body>
  <div class="canvas">
    <div class="grid-overlay"></div>
    <div class="left">
      <div class="brand-row">
        <div class="icon-wrap"><img src="${iconDataUri}" alt="AetherCast" /></div>
        <div class="badge"><span class="badge-dot"></span>v5.0 · OPEN-SOURCE · MIT</div>
      </div>
      <h1>AetherCast</h1>
      <p class="subtitle">Multi-source Rust/WASM weather fusion with 0–6h METAR assimilation, Home Assistant MQTT &amp; E-Ink SVG, Pro Sounding &amp; Official MCP App.</p>
      <div class="pills">
        <span class="pill">Rust + 52KB WASM</span>
        <span class="pill">IFS + AIFS AI + HRRR/AROME</span>
        <span class="pill">Home Assistant &amp; E-Ink</span>
        <span class="pill">Pro Sounding &amp; Marine</span>
        <span class="pill">Official MCP Registry</span>
      </div>
      <div class="url">gzynyu.github.io/aethercast/demo/</div>
    </div>

    <div class="right">
      <div class="card-eyebrow">12-CITY ERA5 BENCHMARK · MEAN MAE</div>
      <div class="hero-stat">0.518°C</div>
      <div class="hero-sub">-37.6% vs Median · -16.2% vs ECMWF IFS</div>

      <div class="bars">
        <div class="bar-row">
          <div class="bar-head"><span>AetherCast Fusion (CQR)</span><span class="bar-val" style="color:#34d399;">0.518°C</span></div>
          <div class="bar-track"><div class="bar-fill" style="width:45%;background:linear-gradient(90deg,#10b981,#34d399);"></div></div>
        </div>
        <div class="bar-row">
          <div class="bar-head"><span>ECMWF IFS</span><span class="bar-val">0.618°C</span></div>
          <div class="bar-track"><div class="bar-fill" style="width:54%;background:linear-gradient(90deg,#38bdf8,#6366f1);"></div></div>
        </div>
        <div class="bar-row">
          <div class="bar-head"><span>Static Median Baseline</span><span class="bar-val">0.830°C</span></div>
          <div class="bar-track"><div class="bar-fill" style="width:72%;background:linear-gradient(90deg,#f59e0b,#fbbf24);"></div></div>
        </div>
        <div class="bar-row">
          <div class="bar-head"><span>ECMWF AIFS (AI, Day 5 Best)</span><span class="bar-val">1.050°C</span></div>
          <div class="bar-track"><div class="bar-fill" style="width:92%;background:linear-gradient(90deg,#a855f7,#ec4899);"></div></div>
        </div>
      </div>

      <div class="divider"></div>
      <div class="verify-grid">
        <div class="verify-chip">
          <div class="verify-label">Live METAR Assim</div>
          <div class="verify-val">1.61°C → 0.67°C (-58%)</div>
        </div>
        <div class="verify-chip">
          <div class="verify-label">Out-of-Sample +6h</div>
          <div class="verify-val">1.07°C MAE</div>
        </div>
      </div>
      <div class="footer-cap">12/12 climate zones · 11/11 airports improved · 76–89% CQR coverage</div>
    </div>
  </div>
</body>
</html>`;

  const tmpHtml = path.join(os.tmpdir(), `aethercast-social-preview-${Date.now()}.html`);
  await fs.writeFile(tmpHtml, html, 'utf8');
  try {
    execFileSync(
      chrome,
      [
        '--headless=new',
        '--disable-gpu',
        '--hide-scrollbars',
        '--force-device-scale-factor=1',
        '--window-size=1280,640',
        `--screenshot=${OUT_PATH}`,
        `file://${tmpHtml}`,
      ],
      { stdio: 'pipe' }
    );
  } finally {
    await fs.rm(tmpHtml, { force: true });
  }
  console.log(`Generated ${OUT_PATH}`);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
