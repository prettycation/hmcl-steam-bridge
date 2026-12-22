'use strict';
const assert = require('node:assert/strict');
const { authenticate, cache } = require('./auth.cjs');
const { EAuthSessionGuardType: G } = require('steam-session');
const fs = require('node:fs');
const { randomUUID } = require('node:crypto');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
async function verify() {
  const signal = new AbortController().signal;
  for (const type of [
    G.EmailCode,
    G.DeviceCode,
    G.DeviceConfirmation,
    G.EmailConfirmation,
    G.None,
  ]) {
    const prompts = [];
    let submitted;
    const session = {
      async startWithCredentials(input) {
        assert.deepEqual(input, { accountName: 'user', password: 'pass ' });
        return { actionRequired: type !== G.None, validActions: [{ type }] };
      },
      async submitSteamGuardCode(code) {
        submitted = code;
      },
    };
    await authenticate(
      session,
      '1',
      async (_, secret) => {
        prompts.push(secret);
        return ['user', 'pass ', 'ABCDE'][prompts.length - 1];
      },
      signal,
    );
    const needsCode = [G.EmailCode, G.DeviceCode].includes(type);
    assert.deepEqual(
      prompts,
      needsCode ? [undefined, true, true] : [undefined, true],
    );
    assert.equal(submitted, needsCode ? 'ABCDE' : undefined);
  }
  let url;
  await authenticate(
    {
      async startWithQR() {
        return { qrChallengeUrl: 'mock' };
      },
    },
    '2',
    null,
    signal,
    (value) => (url = value),
  );
  assert.equal(url, 'mock');
  console.log('AUTH MOCK PASS');
  if (process.platform !== 'win32') return;
  const root = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'probe-'));
  try {
    const store = cache(root);
    assert.equal(store.read(), null);
    for (let i = 0; i < 2; i++) {
      const value = randomUUID();
      store.write(value);
      assert(!fs.readFileSync(store.file).includes(value));
      assert.equal(store.read(), value);
    }
    fs.writeFileSync(store.file, 'invalid');
    assert.throws(() => store.read());
    execFileSync(process.execPath, ['probe.cjs', 'logout'], {
      env: { ...process.env, LOCALAPPDATA: root },
      timeout: 30000,
    });
    assert.equal(store.read(), null);
    console.log('DPAPI PASS');
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
}
verify().catch((e) => {
  console.error(e);
  process.exit(1);
});
