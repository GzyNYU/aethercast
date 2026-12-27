import fs from 'node:fs/promises';
import path from 'node:path';

const dir = process.argv[2] || 'release-flat';
const rawTag = process.argv[3] || process.env.RELEASE_TAG || 'v2.4.0';
const version = rawTag.replace(/^v/, '');
const repo = process.env.GITHUB_REPOSITORY || 'GzyNYU/aethercast';
const baseUrl = `https://github.com/${repo}/releases/download/${rawTag}`;

const files = await fs.readdir(dir);
const platforms = {};

async function readSig(filename) {
  try {
    return (await fs.readFile(path.join(dir, `${filename}.sig`), 'utf8')).trim();
  } catch {
    return null;
  }
}

const matchers = [
  { key: 'darwin-aarch64', re: /aarch64\.app\.tar\.gz$/ },
  { key: 'darwin-x86_64', re: /x64\.app\.tar\.gz$/ },
  { key: 'windows-x86_64', re: /x64-setup\.exe$/ },
  { key: 'windows-x86_64-msi', re: /x64_en-US\.msi$/ },
  { key: 'linux-x86_64', re: /amd64\.AppImage$/ },
];

for (const m of matchers) {
  const file = files.find((f) => m.re.test(f));
  if (!file) continue;
  const sig = await readSig(file);
  if (!sig) continue;
  if (m.key === 'windows-x86_64-msi' && platforms['windows-x86_64']) continue;
  const platformKey = m.key === 'windows-x86_64-msi' ? 'windows-x86_64' : m.key;
  platforms[platformKey] = {
    signature: sig,
    url: `${baseUrl}/${file}`,
  };
}

if (Object.keys(platforms).length === 0) {
  console.log('No signed updater artifacts found; skipping latest.json generation.');
  process.exit(0);
}

const manifest = {
  version,
  notes: `AetherCast ${rawTag} — see https://github.com/${repo}/releases/tag/${rawTag} for full release notes.`,
  pub_date: new Date().toISOString(),
  platforms,
};

const outPath = path.join(dir, 'latest.json');
await fs.writeFile(outPath, JSON.stringify(manifest, null, 2) + '\n');
console.log(`Generated ${outPath} with platforms:`, Object.keys(platforms).join(', '));
