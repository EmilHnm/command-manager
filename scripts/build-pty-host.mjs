// Builds the cm-pty-host sidecar and copies it to
// src-tauri/binaries/cm-pty-host-<target-triple>[.exe], where Tauri's
// `bundle.externalBin` expects it. Usage: node scripts/build-pty-host.mjs [--release]
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, chmodSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const tauriDir = resolve(root, 'src-tauri');
const release = process.argv.includes('--release');
const targetDir = process.env.CARGO_TARGET_DIR
  ? resolve(process.env.CARGO_TARGET_DIR)
  : resolve(tauriDir, 'target');

const rustc = spawnSync('rustc', ['-vV'], { encoding: 'utf8' });
if (rustc.error || rustc.status !== 0) {
  console.error('Failed to run `rustc -vV`');
  process.exit(1);
}
const triple = /^host:\s*(\S+)/m.exec(rustc.stdout)?.[1];
if (!triple) {
  console.error('Could not determine host target triple');
  process.exit(1);
}
const ext = triple.includes('windows') ? '.exe' : '';

const args = ['build', '--bin', 'cm-pty-host', '--target-dir', targetDir];
if (release) args.push('--release');
const build = spawnSync('cargo', args, { cwd: tauriDir, stdio: 'inherit' });
if (build.error || build.status !== 0) process.exit(build.status ?? 1);

const built = resolve(targetDir, release ? 'release' : 'debug', `cm-pty-host${ext}`);
const outDir = resolve(tauriDir, 'binaries');
const dest = resolve(outDir, `cm-pty-host-${triple}${ext}`);
mkdirSync(outDir, { recursive: true });
copyFileSync(built, dest);
if (!ext) chmodSync(dest, 0o755);
console.log(`cm-pty-host -> ${dest}`);
