'use strict';
const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const { randomUUID } = require('node:crypto');
const { EAuthSessionGuardType: G } = require('steam-session');
const qr = require('qrcode-terminal');

function dpapi(operation, input) {
  if (process.platform !== 'win32') throw Error('Windows required');
  const shell = path.join(
    process.env.SystemRoot,
    'System32',
    'WindowsPowerShell',
    'v1.0',
    'powershell.exe',
  );
  const command = [
    "$ErrorActionPreference='Stop'",
    'Add-Type -AssemblyName System.Security',
    '[byte[]]$data=[Convert]::FromBase64String([Console]::In.ReadToEnd())',
    '[byte[]]$result=[System.Security.Cryptography.ProtectedData]::' +
      operation +
      '($data,$null,[System.Security.Cryptography.DataProtectionScope]::CurrentUser)',
    '[Console]::Out.Write([Convert]::ToBase64String($result))',
  ].join(';');
  const result = spawnSync(
    shell,
    ['-NoLogo', '-NoProfile', '-NonInteractive', '-Command', command],
    {
      windowsHide: true,
      encoding: 'ascii',
      timeout: 20000,
      input: input.toString('base64'),
    },
  );
  if (result.status !== 0 || !result.stdout.trim()) throw Error('DPAPI failed');
  return Buffer.from(result.stdout.trim(), 'base64');
}
function cache(root = process.env.LOCALAPPDATA) {
  if (!root || !path.isAbsolute(root)) throw Error('No local profile');
  const dir = path.join(root, 'HMCL-Steam-Bridge', 'PresenceProbe');
  const file = path.join(dir, 'session.dpapi');
  return {
    file,
    remove() {
      fs.rmSync(file, { force: true });
    },
    read() {
      if (!fs.existsSync(file)) return null;
      return dpapi('Unprotect', fs.readFileSync(file)).toString('utf8');
    },
    write(value) {
      if (!value) throw Error('Empty session');
      const protectedBytes = dpapi('Protect', Buffer.from(value, 'utf8'));
      fs.mkdirSync(dir, { recursive: true });
      const tmp = file + '.' + randomUUID();
      try {
        fs.writeFileSync(tmp, protectedBytes, { flag: 'wx' });
        fs.renameSync(tmp, file);
      } finally {
        fs.rmSync(tmp, { force: true });
      }
    },
  };
}
async function authenticate(
  session,
  method,
  ask,
  signal,
  show = (url) => qr.generate(url, { small: true }),
) {
  if (method === '2') {
    const { qrChallengeUrl } = await session.startWithQR();
    if (!signal.aborted) show(qrChallengeUrl);
    return;
  }
  if (method !== '1') throw Error('Invalid method');
  const accountName = (await ask('Steam 登录账号：')).trim();
  const password = await ask('密码（不回显）：', true);
  if (!accountName || !password) throw Error('Missing credentials');
  const result = await session.startWithCredentials({ accountName, password });
  if (signal.aborted || !result.actionRequired) return;
  const types = result.validActions.map((x) => x.type);
  const approve =
    types.includes(G.DeviceConfirmation) || types.includes(G.EmailConfirmation);
  if (approve) console.log('请在 Steam 手机应用或邮件中确认本次登录。');
  if (types.includes(G.DeviceCode) || types.includes(G.EmailCode)) {
    const code = (
      await ask(
        (approve ? '也可输入' : '请输入') + ' Steam Guard 验证码（不回显）：',
        true,
        signal,
      )
    ).trim();
    if (!signal.aborted && code) await session.submitSteamGuardCode(code);
    else if (!approve && !signal.aborted) throw Error('Missing Guard code');
  } else if (!approve) throw Error('Unsupported guard action');
}
module.exports = { authenticate, cache };
