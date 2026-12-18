'use strict';
/* THE PORCH MUSEUM TESTS — Teddy Quest slice 4, the entrance half.
   The doctrine under test: the museum shows ONLY what the home Core
   cleared. The Core pushes the whole public catalog as one snapshot
   under the bridge word; a wrong or absent word changes nothing;
   the snapshot is the whole truth — a second publish that drops a
   photo drops it here too (its road 404s, the catalog no longer
   names it); before any publish the catalog is the honest empty
   {kinds: []}; and the porch page stands at /museum with its name
   and its explaining sentence in words, and the language stone. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const crypto = require('node:crypto');
const { Readable } = require('node:stream');
const { spawn } = require('node:child_process');
const M = require('../museum.js');

const BRIDGE = 'bridge-word-for-museum-tests';

/* A small real PNG's bytes (1x1) — the exact bytes must come back. */
const PNG_BYTES = Buffer.from('89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000a49444154789c6360000000020001e221bc330000000049454e44ae426082', 'hex');
const KEY = crypto.createHash('sha256').update(PNG_BYTES).digest('hex');

const CATALOG = {
  kinds: [{
    id: 'bears', name: 'Bears', line: 'Soft bears, kept and loved.', parent_id: null, pile: 7,
    specimens: [{ id: 'barnaby', name: 'Barnaby', story: 'A bear from grandmother, kept through every move.', owner: 'scarlett', kind_id: 'bears', photos: [KEY] }],
  }],
  grown_at: '2026-11-30T12:00:00.000Z',
};
const PUBLISH = { catalog: CATALOG, photos: [{ key: KEY, content_type: 'image/png', data: PNG_BYTES.toString('base64') }] };

/* ---------- unit: the publish shape ---------- */
function json(res, code, obj) { res.writeHead(code, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(obj)); }
function readBody(req) {
  return new Promise((resolve, reject) => {
    let s = ''; req.on('data', (c) => { s += c; });
    req.on('end', () => resolve(s)); req.on('error', reject);
  });
}
function fakeReq(body, headers) {
  const r = Readable.from([Buffer.from(typeof body === 'string' ? body : JSON.stringify(body || {}))]);
  r.headers = headers || {};
  return r;
}
function fakeRes() {
  return {
    code: null, body: '', headers: {},
    writeHead(code, headers) { this.code = code; this.headers = headers || {}; return this; },
    end(b) { this.body = b == null ? '' : String(b); return this; },
  };
}
function makeMuseum(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-museum-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return { handlers: M.createHandlers({ dataDir: dir, bridgeSecret: BRIDGE, json, readBody }), dir };
}
async function publishRes(handlers, body, secret) {
  const res = fakeRes();
  await handlers.publish(fakeReq(body, secret === undefined ? {} : { 'x-bridge-secret': secret }), res);
  return res;
}

test('museum: a malformed publish is a 400, never a guess', async (t) => {
  const { handlers, dir } = makeMuseum(t);
  const bad = [
    null, 'a string', {},
    { catalog: { kinds: 'not-a-list' }, photos: [] },
    { catalog: CATALOG, photos: 'not-a-list' },
    { catalog: CATALOG, photos: [{ key: 'not-hex', content_type: 'image/png', data: 'AAAA' }] },
    { catalog: CATALOG, photos: [{ key: KEY.slice(0, 63), content_type: 'image/png', data: 'AAAA' }] },
    { catalog: CATALOG, photos: [{ key: KEY, content_type: 'image/gif', data: 'AAAA' }] },
    { catalog: CATALOG, photos: [{ key: KEY, content_type: 'image/png', data: '' }] },
    { catalog: CATALOG, photos: [{ key: KEY, content_type: 'image/png', data: 'AAAA' }, { key: KEY, content_type: 'image/png', data: 'BBBB' }] },
  ];
  for (const b of bad) {
    const res = await publishRes(handlers, b, BRIDGE);
    assert.equal(res.code, 400, JSON.stringify(b));
  }
  const res = await publishRes(handlers, '{not json', BRIDGE);
  assert.equal(res.code, 400, 'unreadable JSON is a 400');
  assert.ok(!fs.existsSync(path.join(dir, 'museum.json')), 'no store was written');
});

/* ---------- served by the real entrance ---------- */
let portSeq = 48710; // was 44710, shared with channels.test.js
async function withServer(t, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-museum-srv-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test', MACKSIE_BRIDGE_SECRET: BRIDGE };
  delete env.SMTP_HOST;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return fn(base, dir);
}
const publish = (base, body, secret) => fetch(base + '/internal/museum/publish', {
  method: 'POST',
  headers: { 'Content-Type': 'application/json', ...(secret === undefined ? {} : { 'X-Bridge-Secret': secret }) },
  body: JSON.stringify(body),
});

test('museum: publish is refused without the bridge word, and with a wrong one', async (t) => {
  await withServer(t, async (base, dir) => {
    for (const secret of [undefined, 'the-wrong-word', '']) {
      const r = await publish(base, PUBLISH, secret);
      assert.equal(r.status, 401, 'secret: ' + JSON.stringify(secret));
      const body = await r.json();
      assert.equal(body.ok, false);
    }
    assert.ok(!fs.existsSync(path.join(dir, 'museum.json')), 'a refused publish writes nothing');
    const cat = await (await fetch(base + '/api/v1/museum')).json();
    assert.deepEqual(cat.catalog, { kinds: [] }, 'and the museum still stands empty');
  });
});

test('museum: the internal road is POST-only', async (t) => {
  await withServer(t, async (base) => {
    for (const method of ['GET', 'PUT', 'DELETE']) {
      const r = await fetch(base + '/internal/museum/publish', { method });
      assert.equal(r.status, 405, method + ' is refused');
    }
  });
});

test('museum: before any publish the catalog is the honest empty', async (t) => {
  await withServer(t, async (base) => {
    const r = await fetch(base + '/api/v1/museum');
    assert.equal(r.status, 200);
    const body = await r.json();
    assert.equal(body.ok, true);
    assert.deepEqual(body.catalog, { kinds: [] });
    const photo = await fetch(base + '/museum/photo/' + KEY);
    assert.equal(photo.status, 404, 'no photograph stands before any publish');
  });
});

test('museum: publish → the catalog reads back, and a photo serves its exact bytes', async (t) => {
  await withServer(t, async (base, dir) => {
    const r = await publish(base, PUBLISH, BRIDGE);
    assert.equal(r.status, 200);
    assert.equal(fs.statSync(path.join(dir, 'museum.json')).mode & 0o777, 0o600, 'the store rests at 0600');
    assert.ok(fs.existsSync(path.join(dir, 'museum-photos', KEY + '.bin')), 'the photo bytes rest in their file');

    const body = await (await fetch(base + '/api/v1/museum')).json();
    assert.deepEqual(body.catalog, CATALOG, 'the served catalog is the published catalog, no drift');

    const photo = await fetch(base + '/museum/photo/' + KEY);
    assert.equal(photo.status, 200);
    assert.equal(photo.headers.get('content-type'), 'image/png', 'the stored content type rides the road');
    const bytes = Buffer.from(await photo.arrayBuffer());
    assert.ok(bytes.equals(PNG_BYTES), 'the exact bytes the Core sent come back');

    const unknown = await fetch(base + '/museum/photo/' + 'f'.repeat(64));
    assert.equal(unknown.status, 404, 'a key the store does not hold is a 404');
    const junk = await fetch(base + '/museum/photo/not-a-key');
    assert.equal(junk.status, 404, 'a key that is not a key is a 404');
  });
});

test('museum: a second publish without a photo withdraws it, the snapshot is the whole truth', async (t) => {
  await withServer(t, async (base, dir) => {
    assert.equal((await publish(base, PUBLISH, BRIDGE)).status, 200);
    assert.equal((await fetch(base + '/museum/photo/' + KEY)).status, 200);

    const thinner = { catalog: { kinds: [], grown_at: '2026-11-30T13:00:00.000Z' }, photos: [] };
    assert.equal((await publish(base, thinner, BRIDGE)).status, 200);

    const photo = await fetch(base + '/museum/photo/' + KEY);
    assert.equal(photo.status, 404, 'the withdrawn photograph is gone from its road');
    assert.ok(!fs.existsSync(path.join(dir, 'museum-photos', KEY + '.bin')), 'and its file is deleted');
    const body = await (await fetch(base + '/api/v1/museum')).json();
    assert.deepEqual(body.catalog, thinner.catalog);
    assert.ok(!JSON.stringify(body.catalog).includes('Barnaby'), 'the catalog no longer names the withdrawn specimen');
  });
});

/* The portrait bytes: a second, different PNG whose key is its own. */
const PORTRAIT_BYTES = Buffer.from('89504e470d0a1a0a0000000d4948445200000002000000020806000000f478d4fa0000000a49444154789c636001000000ffff03000006000557bfab360000000049454e44ae426082', 'hex');
const PORTRAIT_KEY = crypto.createHash('sha256').update(PORTRAIT_BYTES).digest('hex');
const CATALOG_WITH_PORTRAIT = {
  kinds: [{
    id: 'bears', name: 'Bears', line: 'Soft bears, kept and loved.', parent_id: null, pile: 7,
    specimens: [{ id: 'barnaby', name: 'Barnaby', story: 'A bear from grandmother, kept through every move.', owner: 'scarlett', kind_id: 'bears', photos: [KEY], portrait: PORTRAIT_KEY }],
  }],
  grown_at: '2026-11-30T12:00:00.000Z',
};
const PUBLISH_WITH_PORTRAIT = {
  catalog: CATALOG_WITH_PORTRAIT,
  photos: [
    { key: KEY, content_type: 'image/png', data: PNG_BYTES.toString('base64') },
    { key: PORTRAIT_KEY, content_type: 'image/png', data: PORTRAIT_BYTES.toString('base64') },
  ],
};

test('museum: a portrait named by a non-key is a 400, never a guess', async (t) => {
  const { handlers, dir } = makeMuseum(t);
  for (const portrait of ['not-a-key', 42, {}, ['x']]) {
    const bad = JSON.parse(JSON.stringify(PUBLISH_WITH_PORTRAIT));
    bad.catalog.kinds[0].specimens[0].portrait = portrait;
    const res = await publishRes(handlers, bad, BRIDGE);
    assert.equal(res.code, 400, 'portrait: ' + JSON.stringify(portrait));
  }
  assert.ok(!fs.existsSync(path.join(dir, 'museum.json')), 'no store was written');
  /* And a null portrait — no portrait stands — publishes whole. */
  const fine = JSON.parse(JSON.stringify(PUBLISH_WITH_PORTRAIT));
  fine.catalog.kinds[0].specimens[0].portrait = null;
  const res = await publishRes(handlers, fine, BRIDGE);
  assert.equal(res.code, 200, 'a null portrait is an honest publish');
});

test('museum: a specimen’s portrait rides the same publish and the same road', async (t) => {
  await withServer(t, async (base) => {
    const r = await publish(base, PUBLISH_WITH_PORTRAIT, BRIDGE);
    assert.equal(r.status, 200);
    const body = await (await fetch(base + '/api/v1/museum')).json();
    assert.deepEqual(body.catalog, CATALOG_WITH_PORTRAIT, 'the catalog carries the portrait key as published');
    const photo = await fetch(base + '/museum/photo/' + PORTRAIT_KEY);
    assert.equal(photo.status, 200);
    assert.equal(photo.headers.get('content-type'), 'image/png');
    const bytes = Buffer.from(await photo.arrayBuffer());
    assert.ok(bytes.equals(PORTRAIT_BYTES), 'the portrait’s exact bytes come back');
    /* Withdrawal is the snapshot law too: a publish without
       the portrait drops its bytes from the road. */
    assert.equal((await publish(base, PUBLISH, BRIDGE)).status, 200);
    const gone = await fetch(base + '/museum/photo/' + PORTRAIT_KEY);
    assert.equal(gone.status, 404, 'the withdrawn portrait is gone from its road');
  });
});

test('museum: the porch page stands at /museum and /museum.html, in words, with the stone', async (t) => {
  await withServer(t, async (base) => {
    for (const p of ['/museum', '/museum.html']) {
      const r = await fetch(base + p);
      assert.equal(r.status, 200, p);
      const html = await r.text();
      assert.ok(html.includes('THE MUSEUM'), p + ': the name stands in words');
      assert.ok(html.includes('The Museum shows the public catalog of things that members have photographed and loved.'), p + ': the one plain explaining sentence');
      assert.ok(html.includes("fetch('/api/v1/museum')"), p + ': the catalog arrives as data');
      assert.ok(html.includes('No thing stands in the museum yet. The catalog grows one loved thing at a time.'), p + ': the honest empty sentence stands');
      assert.ok(html.includes('The museum could not be read.'), p + ': a failed read speaks in plain words, "Loading…" never stands forever');
      assert.ok(html.includes('<script src="/lang.js"></script>'), p + ': the language stone stands');
      assert.ok(html.includes('/museum/photo/'), p + ': the cleared photograph road is wired');
      assert.ok(html.includes('Generated portrait'), p + ': the portrait’s label words stand on the page');
      assert.ok(html.includes('sp.portrait'), p + ': the portrait key is rendered beside its original');
    }
    const library = await (await fetch(base + '/library')).text();
    assert.ok(library.includes('href="/museum"'), 'the Library, the museum’s twin, links to it in plain words');
  });
});
