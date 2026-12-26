#!/usr/bin/env node
const { spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const exe = path.join(
  __dirname,
  'vendor',
  process.platform === 'win32' ? 'anywheremcp.exe' : 'anywheremcp',
);
if (!fs.existsSync(exe)) {
  console.error('anywheremcp binary missing. Reinstall with: npm i -g anywheremcp');
  process.exit(1);
}
const result = spawnSync(exe, process.argv.slice(2), { stdio: 'inherit' });
process.exit(result.status === null ? 1 : result.status);
