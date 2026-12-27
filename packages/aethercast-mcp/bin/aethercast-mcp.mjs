#!/usr/bin/env node
import { spawn } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { homedir, platform, arch } from 'node:os';
import { join } from 'node:path';

const VERSION = '4.1.0';
const REPO = 'GzyNYU/aethercast';

function resolveTarget() {
  const p = platform();
  const a = arch();
  if (p === 'darwin' && a === 'arm64') {
    return { archive: 'aethercast-cli-mcp-macos-arm64.tar.gz', bin: 'aethercast-mcp', tar: true };
  }
  if (p === 'linux' && a === 'x64') {
    return { archive: 'aethercast-cli-mcp-linux-x64.tar.gz', bin: 'aethercast-mcp', tar: true };
  }
  if (p === 'win32' && a === 'x64') {
    return { archive: 'aethercast-cli-mcp-windows-x64.zip', bin: 'aethercast-mcp.exe', tar: false };
  }
  throw new Error(`Unsupported platform/arch for prebuilt binary: ${p}/${a}. Build from source: cargo install --git https://github.com/${REPO} weather-mcp`);
}

async function ensureBinary() {
  const spec = resolveTarget();
  const cacheDir = join(homedir(), '.cache', 'aethercast-mcp', `v${VERSION}`);
  const binPath = join(cacheDir, spec.bin);
  if (existsSync(binPath)) return binPath;

  mkdirSync(cacheDir, { recursive: true });
  const url = `https://github.com/${REPO}/releases/download/v${VERSION}/${spec.archive}`;
  process.stderr.write(`[aethercast-mcp] Downloading ${url}...\n`);
  const res = await fetch(url);
  if (!res.ok) {
    throw new Error(`Failed to download ${url}: HTTP ${res.status}`);
  }
  const buf = Buffer.from(await res.arrayBuffer());
  const tmpArchive = join(cacheDir, spec.archive);
  writeFileSync(tmpArchive, buf);

  await new Promise((resolve, reject) => {
    const cmd = spec.tar ? 'tar' : 'powershell';
    const args = spec.tar
      ? ['-xzf', tmpArchive, '-C', cacheDir]
      : ['-NoProfile', '-Command', `Expand-Archive -Force '${tmpArchive}' '${cacheDir}'`];
    const p = spawn(cmd, args, { stdio: ['ignore', 'ignore', 'inherit'] });
    p.on('close', (code) => (code === 0 ? resolve() : reject(new Error(`${cmd} exited ${code}`))));
    p.on('error', reject);
  });

  if (spec.tar) chmodSync(binPath, 0o755);
  return binPath;
}

const bin = await ensureBinary();
const child = spawn(bin, process.argv.slice(2), { stdio: 'inherit' });
child.on('exit', (code) => process.exit(code ?? 0));
child.on('error', (err) => {
  process.stderr.write(`[aethercast-mcp] ${err.message}\n`);
  process.exit(1);
});
