'use strict';
/* The website device face (website lane item 4 — entrance half):
   public/devices.html, served at /devices. The browser itself is the
   device client for login-once device authorization: it holds an
   ECDSA P-256 key in IndexedDB, joins by a code a trusted device
   approves, and calls the home Core at the door directly — the
   entrance serves ONLY the page (no new server roads, no proxying).
   This file pins the served face: its five plain sentences verbatim,
   the door-base literal exactly once, every road string the face
   calls, the signed-bytes string, the class signs, the inbound link
   from the Scroll, and the static allowlist's 404 discipline. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { spawn } = require('node:child_process');

let portSeq = 44360;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-devicesface-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  Object.assign(env, extraEnv || {});
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  try {
    for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    await fn(base, dir);
  } finally { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
}

const COPY = [
  'This page joins this browser to your Macksie account, and shows every device that can sign in as you.',
  'A new device joins only when a device you already trust says yes. This browser will show a code; you say yes to the code in the app, on a device already signed in.',
  'These are the devices that can sign in as you. Take one back and every session on it ends at once.',
  'A device asking to join shows a code. Only say yes to a code you are looking at, on a device in your hands.',
  'No device is waiting to join.',
];
const ROADS = [
  '/api/v1/door/device-join',
  '/api/v1/door/device-join/poll',
  '/api/v1/accounts/refresh/challenge',
  '/api/v1/accounts/refresh',
  '/api/v1/accounts/me',
  '/api/v1/accounts/devices',
  '/api/v1/accounts/devices/pending',
  '/api/v1/accounts/devices/approve',
  '/api/v1/accounts/devices/deny',
  '/api/v1/accounts/devices/revoke',
  '/api/v1/accounts/logout',
];

test('devices page: /devices and /devices.html serve the face with its five sentences verbatim', async () => {
  await withServer({}, async (base) => {
    for (const p of ['/devices', '/devices.html']) {
      const r = await fetch(base + p);
      assert.equal(r.status, 200, p);
      await r.text();
    }
    const html = await (await fetch(base + '/devices')).text();
    for (const s of COPY) assert.ok(html.includes(s), 'the sentence stands verbatim: ' + s.slice(0, 48) + '…');
    assert.ok(!/built with AI|AI-built|artificial intelligence/i.test(html), 'no public copy implies the house is AI-built');
  });
});

test('devices page: the door base is one literal, once; every road the face calls stands on it', async () => {
  await withServer({}, async (base) => {
    const html = await (await fetch(base + '/devices.html')).text();
    assert.equal(html.split('https://door.macksie.com').length - 1, 1, 'the door base literal appears exactly once');
    for (const road of ROADS) assert.ok(html.includes(road), 'the face wires the road: ' + road);
    assert.ok(html.includes('macksie-device-join-v1'), 'the signed-bytes string stands on the page');
    // the browser is the device client: its key is born here and kept here
    assert.ok(html.includes("indexedDB.open('macksie-device'"), 'the key lives in IndexedDB');
    assert.ok(html.includes("'device-key-v1'"), 'under its pinned id');
    assert.ok(html.includes("generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, false, ['sign'])"), 'the P-256 keypair is generated non-extractable');
    assert.ok(html.includes("'macksie-device-session-v1'"), 'the session keeps under its pinned localStorage key');
    // class signs, pinned: the app sources were not reachable from this
    // tree, so the face carries the simple signs
    for (const sign of ['▯', '▭', '▣', '◌']) assert.ok(html.includes(sign), 'the class sign stands: ' + sign);
    for (const word of ['This computer', 'This phone', 'This TV']) assert.ok(html.includes(word), 'the class button stands: ' + word);
    assert.ok(html.includes('Browser on this computer'), 'the name field is prefilled');
    assert.ok(html.includes('Type this code in the app: MY DEVICES → ADD A DEVICE. The code lives for ten minutes.'), 'the code words stand verbatim');
    assert.ok(html.includes('That code was refused on the other device.'), 'the denied words stand');
    assert.ok(html.includes("The code's ten minutes ran out."), 'the expired words stand');
    assert.ok(html.includes("This device's session has ended. Join again to come back."), 'the ended-session words stand');
    assert.ok(html.includes('No device is waiting with that code — codes live ten minutes.'), 'the no-such-code words stand');
    assert.ok(html.includes('not seen since it joined'), 'the never-seen words stand');
    assert.ok(html.includes('Signed out. This browser keeps its device key, but no session — joining again needs a fresh yes from a signed-in device.'), 'the sign-out words stand');
  });
});

test('devices page: grant and refresh signatures are made with the private half of the device key pair', async () => {
  await withServer({}, async (base) => {
    const html = await (await fetch(base + '/devices.html')).text();
    // loadDeviceKey returns the CryptoKeyPair; WebCrypto signs with a
    // CryptoKey. The staging walk caught signBytes receiving the pair
    // itself (every grant would have failed "could not sign"). Pin the
    // unwrap so a rewrite cannot silently re-break signing.
    const at = html.indexOf('async function signBytes');
    assert.ok(at >= 0, 'signBytes stands on the page');
    assert.ok(/key\.privateKey/.test(html.slice(at, at + 400)), 'signBytes unwraps the private half before signing');
  });
});

test('devices page: the Scroll links to it in one plain line', async () => {
  await withServer({}, async (base) => {
    const html = await (await fetch(base + '/enter.html')).text();
    assert.ok(html.includes('<a href="/devices" data-i18n="enterMemberLink">Already a member? Join this device, or see your devices →</a>'), 'the one inbound link stands on the Scroll');
  });
});

test('devices page: the static allowlist still 404s an unknown path', async () => {
  await withServer({}, async (base) => {
    const r = await fetch(base + '/devices-secret.html');
    assert.equal(r.status, 404, 'an unlisted page is not served');
    const r2 = await fetch(base + '/no-such-page');
    assert.equal(r2.status, 404, 'an unknown clean path is not served');
  });
});
