#!/usr/bin/env node
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, unlinkSync, writeFileSync } from 'node:fs';
import { homedir, platform, arch } from 'node:os';
import { join } from 'node:path';

const VERSION = '4.2.0';
const REPO = 'GzyNYU/aethercast';

function resolveTarget() {
  const p = platform();
  const a = arch();
  if (p === 'darwin' && a === 'arm64') {
    return { archive: 'aethercast-cli-mcp-macos-arm64.tar.gz', bin: 'aethercast-mcp', tar: true };
  }
  if (p === 'darwin' && a === 'x64') {
    return { archive: 'aethercast-cli-mcp-macos-x64.tar.gz', bin: 'aethercast-mcp', tar: true };
  }
  if (p === 'linux' && a === 'x64') {
    return { archive: 'aethercast-cli-mcp-linux-x64.tar.gz', bin: 'aethercast-mcp', tar: true };
  }
  if (p === 'win32' && a === 'x64') {
    return { archive: 'aethercast-cli-mcp-windows-x64.zip', bin: 'aethercast-mcp.exe', tar: false };
  }
  throw new Error(`Unsupported platform/arch for prebuilt binary: ${p}/${a}. Build from source: cargo install --git https://github.com/${REPO} weather-mcp`);
}

async function verifySha256(archiveName, buf) {
  if (process.env.AETHERCAST_SKIP_SHA256 === '1') {
    process.stderr.write('[aethercast-mcp] WARNING: Skipping SHA-256 verification (AETHERCAST_SKIP_SHA256=1)\n');
    return;
  }
  const sumsUrl = `https://github.com/${REPO}/releases/download/v${VERSION}/SHA256SUMS.txt`;
  const res = await fetch(sumsUrl);
  if (!res.ok) {
    throw new Error(`Failed to fetch ${sumsUrl}: HTTP ${res.status}`);
  }
  const text = await res.text();
  let expected = null;
  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) continue;
    const match = line.match(/^([a-fA-F0-9]{64})\s+\*?(.+)$/);
    if (!match) continue;
    const name = match[2].trim().split('/').pop();
    if (name === archiveName) {
      expected = match[1].toLowerCase();
      break;
    }
  }
  if (!expected) {
    throw new Error(`Checksum entry for ${archiveName} not found in SHA256SUMS.txt`);
  }
  const actual = createHash('sha256').update(buf).digest('hex').toLowerCase();
  if (actual !== expected) {
    throw new Error(`SHA-256 mismatch for ${archiveName}: expected ${expected}, got ${actual}`);
  }
  process.stderr.write(`[aethercast-mcp] Verified SHA-256 (${actual.slice(0, 12)}...)\n`);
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
  await verifySha256(spec.archive, buf);

  const tmpArchive = join(cacheDir, spec.archive);
  writeFileSync(tmpArchive, buf);

  try {
    await new Promise((resolve, reject) => {
      const cmd = spec.tar ? 'tar' : 'powershell';
      const args = spec.tar
        ? ['-xzf', tmpArchive, '-C', cacheDir]
        : ['-NoProfile', '-Command', `Expand-Archive -Force '${tmpArchive}' '${cacheDir}'`];
      const p = spawn(cmd, args, { stdio: ['ignore', 'ignore', 'inherit'] });
      p.on('close', (code) => (code === 0 ? resolve() : reject(new Error(`${cmd} exited ${code}`))));
      p.on('error', reject);
    });
  } finally {
    try { unlinkSync(tmpArchive); } catch { /* ignore */ }
  }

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
