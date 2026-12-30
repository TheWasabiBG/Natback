// Writes THIRD-PARTY-LICENCES.txt: the licence of everything that ends up in the program.
// Run `npm run licences` after changing dependencies.
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const cargo = (...args) => execFileSync('cargo', args, { cwd: 'src-tauri', encoding: 'utf8', maxBuffer: 1 << 28 });
const target = 'x86_64-pc-windows-msvc';
const used = new Set(cargo('tree', '-e', 'normal', '--target', target, '--prefix', 'none', '-f', '{p}').split(/\r?\n/).map((l) => l.split(' ').slice(0, 2).join(' ')));
const parts = JSON.parse(cargo('metadata', '--format-version', '1', '--filter-platform', target)).packages
  .filter((p) => p.name !== 'natback' && used.has(`${p.name} v${p.version}`))
  .map((p) => ({ name: `${p.name} ${p.version}`, licence: p.license ?? 'see below', dir: dirname(p.manifest_path), own: `tools/licences/${p.name}.txt` }));
for (const name of ['svelte', '@tauri-apps/api', '@fontsource-variable/geist', '@fontsource-variable/geist-mono']) {
  const dir = join('node_modules', name);
  const p = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'));
  parts.push({ name: `${name} ${p.version}`, licence: p.license, dir });
}

const texts = new Map();
const bare = [];
for (const p of parts) {
  const files = existsSync(p.dir) ? readdirSync(p.dir).filter((f) => /^(licen[cs]e|copying|notice)/i.test(f) && statSync(join(p.dir, f)).isFile()).map((f) => join(p.dir, f)) : [];
  // Some leave it out of their package; those texts come from their projects' pages.
  if (!files.length && existsSync(p.own ?? '')) files.push(p.own);
  if (!files.length) bare.push(p.name);
  for (const f of files) {
    const text = readFileSync(f, 'utf8').replace(/\r/g, '').trim();
    texts.set(text, [...(texts.get(text) ?? []), p.name]);
  }
}
if (bare.length) throw new Error(`Add the licence text to tools/licences for: ${bare.join(', ')}`);
const line = '='.repeat(80);
writeFileSync('THIRD-PARTY-LICENCES.txt', [
  'Natback contains these parts, made by other people. Thank you.',
  'None of them is changed. Their source code is on crates.io and npmjs.com, under the names below.', '',
  ...parts.map((p) => `${p.name}: ${p.licence}`),
  ...[...texts].map(([text, names]) => `\n${line}\n${names.join(', ')}\n${line}\n\n${text}`), '',
].join('\n'));
console.log(`${parts.length} parts, ${texts.size} licence texts`);
