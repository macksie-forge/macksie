'use strict';
/* CLEAN PATHS — every public room answers at its clean road as well
   as its .html form. The Charter and the Scroll were the two rooms
   missing from CLEAN_PATHS (system sweep, 2026-11-30 night): /charter
   and /enter 404'd while /charter.html and /enter.html stood. These
   pins hold the whole map honest: each clean road serves 200 and
   serves the very page its .html form serves. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');

let portSeq = 44910;
async function withServer(t, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-cleanpaths-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return fn(base);
}

const CLEAN = {
  '/plaza': '/plaza.html', '/commons': '/commons.html', '/troll': '/troll.html',
  '/forge': '/forge.html', '/ivy': '/ivy.html', '/harp': '/harp.html',
  '/podcast': '/podcast.html', '/meet': '/meet.html', '/library': '/library.html',
  '/museum': '/museum.html', '/bank': '/bank.html', '/boards': '/boards.html',
  '/herald': '/herald.html', '/devices': '/devices.html',
  '/charter': '/charter.html', '/enter': '/enter.html',
  '/commons/directory': '/directory.html', '/gifts': '/gifts.html', '/wall': '/wall.html',
  '/photos': '/photos.html', '/accords': '/accords.html', '/keepers': '/keepers.html',
};

test('clean paths: /charter and /enter serve their pages (the 2026-11-30 sweep fix)', async (t) => {
  await withServer(t, async (base) => {
    const charter = await fetch(base + '/charter');
    assert.equal(charter.status, 200, '/charter answers');
    assert.ok((await charter.text()).includes('<title>THE CHARTER · MACKSIE</title>'), '/charter is the Charter');

    const enter = await fetch(base + '/enter');
    assert.equal(enter.status, 200, '/enter answers');
    const enterBody = await enter.text();
    assert.ok(enterBody.includes('<title>THE SCROLL · MACKSIE</title>'), '/enter is the Scroll');
    assert.ok(enterBody.includes('Joining the list is asking, not joining — we write only if a place opens, and your address is never sold or shared.'), 'the honest line rides the clean road byte-verbatim (the simplified Scroll, live since 2026-12-07)');
  });
});

test('clean paths: every clean road serves the same bytes as its .html form', async (t) => {
  await withServer(t, async (base) => {
    for (const [clean, form] of Object.entries(CLEAN)) {
      const a = await fetch(base + clean);
      assert.equal(a.status, 200, clean + ' answers 200');
      const b = await fetch(base + form);
      assert.equal(b.status, 200, form + ' answers 200');
      assert.equal(await a.text(), await b.text(), clean + ' serves ' + form + ' exactly');
    }
  });
});

test('/accords serves the real Accords page, not the custom 404 (guest check 2026-12-07)', async (t) => {
  await withServer(t, async (base) => {
    const clean = await fetch(base + '/accords');
    assert.equal(clean.status, 200, '/accords answers 200');
    const html = await clean.text();
    assert.equal(html, await (await fetch(base + '/accords.html')).text(), '/accords serves accords.html');
    assert.ok(/The Accords/i.test(html) && !/Not written/i.test(html), 'it is the real Accords page');
  });
});

test('forge host: forge.<domain>/ opens the Forge; the main host keeps the porch (lane W1)', async (t) => {
  const http = require('node:http');
  const get = (base, host, p) => new Promise((resolve, reject) => {
    const u = new URL(base);
    http.get({ hostname: u.hostname, port: u.port, path: p, headers: { Host: host } }, (res) => {
      let body = ''; res.setEncoding('utf8'); res.on('data', (c) => { body += c; }); res.on('end', () => resolve({ status: res.statusCode, body }));
    }).on('error', reject);
  });
  await withServer(t, async (base) => {
    const forge = await get(base, 'forge.macksie.com', '/');
    assert.equal(forge.status, 200);
    assert.ok(forge.body.includes('<title>THE FORGE · MACKSIE</title>'), 'forge.macksie.com/ is the Forge');
    const porch = await get(base, 'macksie.com', '/');
    assert.ok(!porch.body.includes('<title>THE FORGE · MACKSIE</title>'), 'macksie.com/ is still the porch');
    const plaza = await get(base, 'forge.macksie.com', '/plaza');
    assert.equal(plaza.status, 200, 'other roads still answer on the forge host');
  });
});
