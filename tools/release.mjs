// Builds the installer for other people: with the licences, and without this PC's folder names.
import { execSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const { version } = JSON.parse(readFileSync('package.json', 'utf8'));
const home = homedir();
const hide = { [process.cwd()]: 'hairpin', [join(home, '.cargo')]: 'cargo', [home]: 'home' };
// Rust uses the last one that fits, so the longest comes last.
const flags = Object.entries(hide).sort(([a], [b]) => a.length - b.length).map(([from, to]) => `--remap-path-prefix=${from}=${to}`);
const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') };

execSync('npm run licences', { stdio: 'inherit' });
execSync('npm run tauri build', { stdio: 'inherit', env });

const program = readFileSync('src-tauri/target/release/hairpin.exe');
for (const path of [home, home.replaceAll('\\', '/')]) {
  if (program.includes(path) || program.includes(Buffer.from(path, 'utf16le'))) throw new Error('This PC’s folder names are still in the program.');
}
const name = `Hairpin_${version}_x64-setup.exe`;
rmSync('release', { recursive: true, force: true });
mkdirSync('release');
copyFileSync(`src-tauri/target/release/bundle/nsis/${name}`, `release/${name}`);
console.log(`release/${name} is ready`);
