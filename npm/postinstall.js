const { createHash } = require('crypto');
const { spawnSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const version = require('./package.json').version;
const base =
  process.env.AMCP_RELEASE_BASE ||
  `https://github.com/farrashaykar/AnywhereMCP/releases/download/v${version}`;
const assets = {
  'linux-x64': `AnywhereMCP-${version}-linux-x86_64.tar.gz`,
  'linux-arm64': `AnywhereMCP-${version}-linux-aarch64`,
  'darwin-arm64': `AnywhereMCP-${version}-macos-arm64`,
  'darwin-x64': `AnywhereMCP-${version}-macos-x86_64`,
  'win32-x64': `AnywhereMCP-${version}-windows-x86_64.exe`,
};
const key = `${process.platform}-${process.arch}`;
const asset = assets[key];
if (!asset) {
  console.error(
    `No packaged binary for ${key}. Build from source: https://github.com/farrashaykar/AnywhereMCP#build-from-source`,
  );
  process.exit(1);
}
const vendor = path.join(__dirname, 'vendor');
const target = path.join(vendor, process.platform === 'win32' ? 'anywheremcp.exe' : 'anywheremcp');

async function main() {
  const sums = await (await fetch(`${base}/AnywhereMCP-${version}-SHA256SUMS.txt`)).text();
  const line = sums.split('\n').find((l) => l.endsWith('  ' + asset));
  if (!line) throw new Error('asset missing from SHA256SUMS');
  const reply = await fetch(`${base}/${asset}`);
  if (!reply.ok) throw new Error(`download failed: HTTP ${reply.status}`);
  const buffer = Buffer.from(await reply.arrayBuffer());
  const hash = createHash('sha256').update(buffer).digest('hex');
  if (hash !== line.split(' ')[0]) throw new Error('checksum verification failed');
  fs.mkdirSync(vendor, { recursive: true });
  if (asset.endsWith('.tar.gz')) {
    const archive = path.join(os.tmpdir(), `anywheremcp-${version}.tar.gz`);
    fs.writeFileSync(archive, buffer);
    const extracted = fs.mkdtempSync(path.join(os.tmpdir(), 'anywheremcp-'));
    const tar = spawnSync('tar', ['-xzf', archive, '-C', extracted], { stdio: 'inherit' });
    if (tar.status !== 0) throw new Error('bundle extraction failed');
    fs.copyFileSync(
      path.join(extracted, `AnywhereMCP-${version}-linux-x86_64`, 'anywheremcp'),
      target,
    );
    fs.rmSync(extracted, { recursive: true, force: true });
    fs.rmSync(archive, { force: true });
  } else {
    fs.writeFileSync(target, buffer);
  }
  fs.chmodSync(target, 0o755);
  console.log(`anywheremcp ${version} installed for ${key}`);
}

main().catch((error) => {
  console.error(error.message);
  process.exit(1);
});
