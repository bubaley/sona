import { readFileSync, writeFileSync, mkdirSync, copyFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';

const read = file => readFileSync(file, 'utf8').trim();
const { version } = JSON.parse(read('tauri.conf.json'));
assert.match(version, /^\d+\.\d+\.\d+$/);
assert.equal(version, JSON.parse(read('package.json')).version);
assert.equal(version, read('Cargo.toml').match(/^version = "([^"]+)"/m)[1]);
const base = 'Sona-' + version;
const targets = [
  ['macOS', 'macos', '.app.tar.gz', 'mac-arm64.app.tar.gz', 'darwin-aarch64'],
  ['macOS', 'dmg', '.dmg', 'mac-arm64.dmg'],
  ['Windows', 'nsis', '-setup.exe', 'windows-x64-setup.exe', 'windows-x86_64'],
  ['Linux', 'appimage', '.AppImage', 'linux-x86_64.AppImage', 'linux-x86_64'],
  ['Linux', 'deb', '.deb', 'linux-amd64.deb', 'linux-x86_64-deb']
];
const assets = 'release-assets';
const task = process.argv[2];
if (task === 'collect') {
  const local = targets.filter(([os]) => os === process.env.RUNNER_OS);
  assert(local.length);
  const mac = process.env.RUNNER_OS === 'macOS';
  const bundle = join('target', mac ? process.env.MAC_TARGET || '' : '', 'release', 'bundle');
  if (mac) {
    const app = join(bundle, 'macos', 'Sona.app');
    const binary = join(app, 'Contents', 'MacOS', 'sona');
    assert.equal(execFileSync('lipo', ['-archs', binary], {encoding:'utf8'}).trim(), 'arm64');
    execFileSync('codesign', ['--verify', '--deep', '--strict', app], {stdio:'inherit'});
  }
  mkdirSync(assets, { recursive: true });
  for (const [, folder, ext, name, platform] of local) {
    const dir = join(bundle, folder);
    const matches = readdirSync(dir).filter(f => f.endsWith(ext));
    assert.equal(matches.length, 1, 'Expected one ' + ext + ' in ' + dir);
    const src = join(dir, matches[0]);
    const dest = join(assets, base + '-' + name);
    copyFileSync(src, dest);
    if (platform) copyFileSync(src + '.sig', dest + '.sig');
  }
} else if (task === 'manifest') {
  const platforms = {};
  const root = 'https://github.com/' + process.env.GITHUB_REPOSITORY + '/releases/download/v' + version + '/';
  for (const [, , , name, platform] of targets) {
    const file = base + '-' + name;
    assert(statSync(join(assets, file)).size > 1024);
    if (!platform) continue;
    const signature = read(join(assets, file + '.sig'));
    assert(Buffer.from(signature, 'base64').toString().startsWith('untrusted comment:'));
    platforms[platform] = { url: root + file, signature };
  }
  const manifest = { version, pub_date: new Date().toISOString(), platforms };
  writeFileSync(join(assets, 'latest.json'), JSON.stringify(manifest, null, 2) + '\n');
} else {
  assert.equal(task, 'version');
  console.log(version);
}
