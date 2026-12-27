import esbuild from 'esbuild';
import fs from 'node:fs';
import path from 'node:path';

const outDir = path.resolve('../../crates/weather-mcp/assets');
fs.mkdirSync(outDir, { recursive: true });

const built = await esbuild.build({
  entryPoints: ['src/app.ts'],
  bundle: true,
  format: 'esm',
  minify: true,
  write: false,
  target: 'es2022',
});

const js = built.outputFiles[0].text.replace(/<\/script/gi, '<\\/script');

const html = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>AetherCast Weather Card</title>
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  :root {
    --bg: var(--color-background-primary, #070d19);
    --surface: var(--color-background-secondary, #0f172a);
    --surface-2: var(--color-background-tertiary, #172033);
    --text: var(--color-text-primary, #f1f5f9);
    --muted: var(--color-text-secondary, #94a3b8);
    --border: var(--color-border-primary, rgba(148,163,184,0.2));
    --accent: #38bdf8;
    --good: #34d399;
    --warn: #f59e0b;
    --bad: #fb7185;
  }
  body {
    background: var(--bg);
    color: var(--text);
    font-family: var(--font-sans, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif);
    padding: 14px;
    line-height: 1.4;
    font-size: 13px;
  }
  .card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 16px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
  .title { font-size: 17px; font-weight: 700; letter-spacing: -0.01em; }
  .sub { font-size: 11px; color: var(--muted); }
  .temp { font-size: 32px; font-weight: 800; font-variant-numeric: tabular-nums; }
  .badges { display: flex; gap: 6px; flex-wrap: wrap; }
  .badge {
    font-size: 11px; font-weight: 600; padding: 3px 9px; border-radius: 999px;
    background: rgba(56,189,248,0.14); color: var(--accent); border: 1px solid rgba(56,189,248,0.3);
  }
  .badge.good { background: rgba(52,211,153,0.14); color: var(--good); border-color: rgba(52,211,153,0.3); }
  .badge.warn { background: rgba(245,158,11,0.14); color: var(--warn); border-color: rgba(245,158,11,0.3); }
  .badge.bad { background: rgba(251,113,133,0.14); color: var(--bad); border-color: rgba(251,113,133,0.3); }
  .chart { width: 100%; height: 150px; background: var(--surface-2); border-radius: 12px; border: 1px solid var(--border); padding: 6px; }
  .strip { display: grid; grid-template-columns: repeat(auto-fit, minmax(76px, 1fr)); gap: 6px; }
  .tile {
    background: var(--surface-2); border: 1px solid var(--border); border-radius: 10px;
    padding: 7px 8px; text-align: center; font-variant-numeric: tabular-nums;
  }
  .tile .d { font-size: 10px; color: var(--muted); }
  .tile .v { font-size: 13px; font-weight: 700; margin-top: 2px; }
  .cities { display: flex; gap: 6px; flex-wrap: wrap; padding-top: 4px; border-top: 1px solid var(--border); }
  .btn {
    background: var(--surface-2); color: var(--text); border: 1px solid var(--border);
    border-radius: 8px; padding: 4px 9px; font-size: 11px; font-weight: 600; cursor: pointer;
  }
  .btn:hover { border-color: var(--accent); color: var(--accent); }
  .btn:disabled { opacity: 0.45; cursor: default; }
  .bar-row { display: grid; grid-template-columns: 140px 1fr 56px; align-items: center; gap: 8px; font-size: 11px; font-variant-numeric: tabular-nums; }
  .bar-track { height: 8px; border-radius: 999px; background: rgba(148,163,184,0.16); overflow: hidden; }
  .bar-fill { height: 100%; border-radius: 999px; background: linear-gradient(90deg, #38bdf8, #34d399); }
  .wp { display: grid; grid-template-columns: 54px 1fr auto; gap: 8px; align-items: center; padding: 6px 8px; background: var(--surface-2); border-radius: 10px; border: 1px solid var(--border); font-size: 11px; font-variant-numeric: tabular-nums; }
  .loading { color: var(--muted); font-size: 12px; padding: 20px; text-align: center; }
  table { width: 100%; border-collapse: collapse; font-size: 11px; font-variant-numeric: tabular-nums; }
  th, td { text-align: left; padding: 4px 6px; border-bottom: 1px solid var(--border); }
  th { color: var(--muted); font-weight: 600; }
</style>
</head>
<body>
<div id="root"><div class="card"><div class="loading">Connecting to AetherCast MCP Server...</div></div></div>
<script type="module">${js}</script>
</body>
</html>
`;

const outPath = path.join(outDir, 'weather-card.html');
fs.writeFileSync(outPath, html);
console.log(`Built ${outPath} (${Math.round(Buffer.byteLength(html) / 1024)} KB)`);
