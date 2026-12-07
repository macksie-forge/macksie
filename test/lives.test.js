'use strict';
/* THE PORCH LIVES TESTS — completion item (h), M2 wave 2, entrance half.
   The doctrine under test: only the bridge word may announce (a wrong
   or absent word changes nothing); the registry persists the house
   way (0600, whole-file); a live is ON AIR only when the relay agrees
   (room present AND someone in it) — and the relay here is ALWAYS a
   stub, never the real one; the truth check is cached so the porch
   does not hammer Twirp; and a guest's watch key is listen-only,
   proven by decoding it. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const http = require('node:http');
const { Readable } = require('node:stream');
const { spawn } = require('node:child_process');
const L = require('../lives.js');

const BRIDGE = 'bridge-word-for-lives-tests';
const KEY = 'APIlivesTestKey';
const SECRET = 'lives-test-secret-word';

/* server.js's own helpers, in miniature (the module receives them by
   injection, exactly as server.js injects them). */
function json(res, code, obj) { res.writeHead(code, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(obj)); }
function readBody(req) {
  return new Promise((resolve, reject) => {
    let s = ''; req.on('data', (c) => { s += c; if (s.length > 16384) reject(new Error('too-large')); });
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

/* The stub relay: a world of rooms -> participant counts, and a call
   log. It MODELS THE REAL RELAY's grant contract (pinned live against
   https://live.macksie.com, 2026-11-29): the presented token is
   decoded (test-only, no signature trust for the grant check — the
   same way the Core's http_lives stub reads it) and
     - ListRooms answers 401 unless video.roomList is true;
     - ListParticipants answers 401 unless video.roomAdmin is true
       AND video.room names the very room being asked about.
   A 401 here is the relay's refusal: the stub throws the way the real
   Twirp road rejects a non-200, so a wrongly-granted token reads as
   not on air in the code under test — exactly as it did live. */
function stubRelay(world) {
  const calls = [];
  const twirp = async (method, body, token) => {
    calls.push({ method, body });
    const d = L.decodeJwt(token);
    assert.ok(d, 'the Twirp road carries a JWT');
    assert.equal(d.payload.iss, KEY, 'the server token is issued by the relay key');
    assert.ok(L.verifyJwt(token, SECRET), 'the server token is sealed with the relay word');
    const video = d.payload.video || {};
    if (method === 'ListRooms') {
      if (video.roomList !== true) throw new Error('relay answered 401');
      return { rooms: Object.keys(world).map((name) => ({ name })) };
    }
    if (method === 'ListParticipants') {
      if (video.roomAdmin !== true || video.room !== body.room) throw new Error('relay answered 401');
      const n = world[body.room] || 0;
      return { participants: Array.from({ length: n }, (_, i) => ({ identity: 'p' + i })) };
    }
    throw new Error('no such method');
  };
  return { twirp, calls };
}

function makeLives(t, extra) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-lives-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const world = {};
  const relay = stubRelay(world);
  const lives = L.createLives({
    dataDir: dir, bridgeSecret: BRIDGE, apiKey: KEY, apiSecret: SECRET,
    twirp: relay.twirp, json, readBody, cacheMs: 0, ...(extra || {}),
  });
  return { lives, dir, world, relay };
}
const announce = (lives, body, secret) =>
  lives.announce(fakeReq(body, secret === undefined ? {} : { 'x-bridge-secret': secret }), fakeRes());
async function announceRes(lives, body, secret) {
  const res = fakeRes();
  await lives.announce(fakeReq(body, secret === undefined ? {} : { 'x-bridge-secret': secret }), res);
  return res;
}
const GOOD = { id: 'show-1', title: 'Songs from the Porch', host: 'maxwell', started_at: '2026-11-29T18:00:00.000Z', ended_at: null, on_air: true };

/* ---------- the announce road ---------- */
test('lives: a wrong or absent bridge word is a 401 and changes nothing', async (t) => {
  const { lives, dir } = makeLives(t);
  for (const secret of ['the-wrong-word', undefined, '']) {
    const res = await announceRes(lives, GOOD, secret);
    assert.equal(res.code, 401, 'secret: ' + JSON.stringify(secret));
  }
  assert.ok(!fs.existsSync(path.join(dir, 'lives.json')), 'no registry was written');
  assert.deepEqual(lives.loadRegistry(lives.ctx).lives, []);
});

test('lives: a malformed announce is a 400, never a guess', async (t) => {
  const { lives } = makeLives(t);
  const bad = [
    { ...GOOD, id: '' }, { ...GOOD, id: 'has space' }, { ...GOOD, id: '../escape' },
    { ...GOOD, title: '' }, { ...GOOD, title: undefined }, { ...GOOD, host: '' },
    { ...GOOD, on_air: undefined }, { ...GOOD, on_air: 'yes' },
    { ...GOOD, started_at: { when: 'now' } }, null, 'a string',
  ];
  for (const b of bad) {
    const res = await announceRes(lives, b, BRIDGE);
    assert.equal(res.code, 400, JSON.stringify(b));
  }
  const res = await announceRes(lives, '{not json', BRIDGE);
  assert.equal(res.code, 400, 'unreadable JSON is a 400');
});

test('lives: announce upserts, persists 0600, and an end announce ends the show', async (t) => {
  const { lives, dir } = makeLives(t);
  let res = await announceRes(lives, GOOD, BRIDGE);
  assert.equal(res.code, 200);
  assert.deepEqual(JSON.parse(res.body), { ok: true, id: 'show-1', on_air: true });
  const file = path.join(dir, 'lives.json');
  assert.equal(fs.statSync(file).mode & 0o777, 0o600, 'the registry rests at 0600');
  let reg = JSON.parse(fs.readFileSync(file, 'utf8'));
  assert.equal(reg.lives.length, 1);
  assert.equal(reg.lives[0].title, 'Songs from the Porch');
  assert.equal(reg.lives[0].ended, false);

  res = await announceRes(lives, { ...GOOD, title: 'Songs from the Porch, Again' }, BRIDGE);
  assert.equal(res.code, 200);
  reg = JSON.parse(fs.readFileSync(file, 'utf8'));
  assert.equal(reg.lives.length, 1, 'upsert, not a second row');
  assert.equal(reg.lives[0].title, 'Songs from the Porch, Again');

  res = await announceRes(lives, { ...GOOD, on_air: false, ended_at: '2026-11-29T19:00:00.000Z' }, BRIDGE);
  assert.deepEqual(JSON.parse(res.body), { ok: true, id: 'show-1', on_air: false });
  reg = JSON.parse(fs.readFileSync(file, 'utf8'));
  assert.equal(reg.lives[0].ended, true);

  // ended_at alone ends a show too, even with on_air left true
  await announceRes(lives, GOOD, BRIDGE);
  res = await announceRes(lives, { ...GOOD, ended_at: '2026-11-29T20:00:00.000Z' }, BRIDGE);
  assert.equal(JSON.parse(res.body).on_air, false);
});

test('lives: the registry survives a fresh module (persistence is the file, not memory)', async (t) => {
  const { lives, dir, world } = makeLives(t);
  await announceRes(lives, GOOD, BRIDGE);
  world['show-1'] = 2;
  const again = L.createLives({ dataDir: dir, bridgeSecret: BRIDGE, apiKey: KEY, apiSecret: SECRET, twirp: stubRelay(world).twirp, json, readBody });
  const list = await again.onAirList();
  assert.equal(list.length, 1);
  assert.equal(list[0].title, 'Songs from the Porch');
});

/* ---------- relay truth ---------- */
test('lives: on air only when the relay agrees — room present AND someone in it', async (t) => {
  const { lives, world } = makeLives(t);
  await announceRes(lives, GOOD, BRIDGE);
  assert.deepEqual(await lives.onAirList(), [], 'no room at the relay: not on air');
  world['show-1'] = 0;
  assert.deepEqual(await lives.onAirList(), [], 'a room with no one in it: not on air, never a fake crowd');
  world['show-1'] = 3;
  const list = await lives.onAirList();
  assert.equal(list.length, 1);
  assert.equal(list[0].people, 3, 'the count is the relay’s own participant count, said plainly');
  assert.equal(list[0].host, 'maxwell');
});

test('lives: an ended show is not listed even if the relay still holds the room', async (t) => {
  const { lives, world } = makeLives(t);
  world['show-1'] = 5;
  await announceRes(lives, GOOD, BRIDGE);
  await announceRes(lives, { ...GOOD, on_air: false, ended_at: '2026-11-29T19:00:00.000Z' }, BRIDGE);
  assert.deepEqual(await lives.onAirList(), []);
});

test('lives: the truth check is cached — the porch does not hammer Twirp', async (t) => {
  let now = 1000000;
  const { lives, world, relay } = makeLives(t, { now: () => now, cacheMs: 15000 });
  world['show-1'] = 1;
  await announceRes(lives, GOOD, BRIDGE);
  await lives.checkTruth('show-1');
  const callsAfterFirst = relay.calls.length;
  assert.ok(callsAfterFirst >= 2, 'ListRooms + ListParticipants');
  await lives.checkTruth('show-1');
  await lives.onAirList();
  assert.equal(relay.calls.length, callsAfterFirst, 'inside the cache window, no new asking');
  now += 15001;
  await lives.checkTruth('show-1');
  assert.ok(relay.calls.length > callsAfterFirst, 'past the window, the relay is asked again');
});

test('lives: a relay that cannot be asked reads as not on air', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-lives-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const lives = L.createLives({
    dataDir: dir, bridgeSecret: BRIDGE, apiKey: KEY, apiSecret: SECRET, json, readBody,
    twirp: async () => { throw new Error('relay down'); },
  });
  await announceRes(lives, GOOD, BRIDGE);
  assert.deepEqual(await lives.onAirList(), []);
  const bare = L.createLives({ dataDir: dir, bridgeSecret: BRIDGE, json, readBody }); // no LiveKit words at all
  assert.deepEqual(await bare.onAirList(), [], 'unconfigured reads as quiet, never as a show');
});

/* ---------- the watch key ---------- */
test('lives: the watch token is listen-only, one room, 30 minutes — proven by decoding', (t) => {
  const { lives } = makeLives(t);
  const minted = lives.mintWatchToken('show-1');
  assert.ok(minted && minted.token);
  const d = L.decodeJwt(minted.token);
  assert.equal(d.header.alg, 'HS256');
  assert.equal(d.payload.iss, KEY);
  assert.match(d.payload.sub, /^porch-[0-9a-f]{16}$/, 'a porch name: porch- plus 16 hex');
  assert.equal(d.payload.sub, minted.identity);
  assert.equal(d.payload.name, 'a guest on the porch');
  assert.deepEqual(d.payload.video, { roomJoin: true, room: 'show-1', canSubscribe: true, canPublish: false, canPublishData: false });
  assert.equal(d.payload.exp - d.payload.iat, 1800, '30 minutes, no more');
  assert.ok(L.verifyJwt(minted.token, SECRET), 'sealed with the relay word');
  assert.ok(!L.verifyJwt(minted.token, 'some-other-word'), 'and with no other');
  const second = lives.mintWatchToken('show-1');
  assert.notEqual(second.identity, minted.identity, 'every guest is their own porch name');
});

test('lives: the server tokens carry the real relay’s proven Twirp shapes', (t) => {
  const { lives } = makeLives(t);
  const rooms = L.decodeJwt(lives.listRoomsToken());
  assert.equal(rooms.payload.iss, KEY);
  assert.deepEqual(rooms.payload.video, { roomList: true }, 'ListRooms is minted with roomList only');
  assert.ok(L.verifyJwt(lives.listRoomsToken(), SECRET));
  const parts = L.decodeJwt(lives.listParticipantsToken('show-1'));
  assert.equal(parts.payload.iss, KEY);
  assert.deepEqual(parts.payload.video, { roomAdmin: true, room: 'show-1' }, 'ListParticipants is minted room-scoped admin');
  const other = L.decodeJwt(lives.listParticipantsToken('show-2'));
  assert.equal(other.payload.video.room, 'show-2', 'each room gets its own token');
});

test('lives: the stub relay models the real grant contract — wrong grants read as not on air', async (t) => {
  const { lives, world } = makeLives(t);
  world['show-1'] = 2;
  // The old shared shape (roomAdmin+roomCreate, no roomList, no room
  // claim) is refused by the stub exactly as the real relay refused it.
  const relay = stubRelay(world);
  await assert.rejects(() => relay.twirp('ListRooms', {}, lives.serverToken({ roomAdmin: true, roomCreate: true })), /401/);
  await assert.rejects(() => relay.twirp('ListParticipants', { room: 'show-1' }, lives.serverToken({ roomAdmin: true, roomCreate: true })), /401/);
  await assert.rejects(() => relay.twirp('ListParticipants', { room: 'show-1' }, lives.listParticipantsToken('some-other-room')), /401/, 'a token for another room does not open this one');
  // And the corrected shapes pass the same stub.
  assert.equal((await relay.twirp('ListRooms', {}, lives.listRoomsToken())).rooms.length, 1);
  assert.equal((await relay.twirp('ListParticipants', { room: 'show-1' }, lives.listParticipantsToken('show-1'))).participants.length, 2);
});

/* ---------- the pages ---------- */
test('lives: the porch page lists true shows with their people, and confesses when quiet', async (t) => {
  const { lives, world } = makeLives(t);
  let res = fakeRes();
  await lives.listPage(fakeReq(''), res);
  assert.equal(res.code, 200);
  assert.ok(res.body.includes('The porch is quiet'), 'an honest empty room');
  assert.ok(res.body.includes('>✶ Home</a>') && res.body.includes('>◉ Live</a>') && res.body.includes('>◉ The Commons</a>'), 'the porch nav carries words beside its signs');
  assert.ok(res.body.includes('nav a{color:var(--gold);text-decoration:none;font-size:.82rem;letter-spacing:.14em}'), 'the porch nav stands at word size, not sign size');
  assert.ok(!res.body.includes('Songs from the Porch'), 'no greyed teases, no fake content');

  await announceRes(lives, GOOD, BRIDGE);
  world['show-1'] = 3;
  res = fakeRes();
  await lives.listPage(fakeReq(''), res);
  assert.ok(res.body.includes('Songs from the Porch'));
  assert.ok(res.body.includes('with maxwell'));
  assert.ok(res.body.includes('3 people in the room'), 'the relay count, labelled plainly');
  assert.ok(res.body.includes('href="/live/show-1"'), 'each show links to its watch page');
});

test('lives: the watch page connects listen-only when on air, and says so plainly when not', async (t) => {
  const { lives, world } = makeLives(t);
  let res = fakeRes();
  await lives.watchPage(fakeReq(''), res, 'show-1');
  assert.ok(res.body.includes('not on air'), 'an unknown show is plainly not on air');
  assert.ok(!res.body.includes('livekit-client.umd.js'), 'no connection is attempted');

  await announceRes(lives, GOOD, BRIDGE);
  res = fakeRes();
  await lives.watchPage(fakeReq(''), res, 'show-1');
  assert.ok(res.body.includes('not on air'), 'registered but relay-empty: still plainly not on air');
  assert.ok(!res.body.includes('LivekitClient'), 'no token, no client');

  world['show-1'] = 2;
  res = fakeRes();
  await lives.watchPage(fakeReq(''), res, 'show-1');
  assert.equal(res.code, 200);
  assert.ok(res.body.includes('/vendor/livekit-client.umd.js'), 'the vendored client, no CDN');
  assert.ok(res.body.includes('wss://live.macksie.com'), 'the page connects to the relay');
  assert.ok(res.body.includes('TrackSubscribed'), 'it renders what the room sends');
  assert.ok(!/publishTrack|setMicrophoneEnabled|setCameraEnabled|createLocal/.test(res.body), 'there is NO publish path in the page at all');
  const m = /eyJ[A-Za-z0-9_-]+\.eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+/.exec(res.body);
  assert.ok(m, 'a watch token rides the page');
  const d = L.decodeJwt(m[0]);
  assert.equal(d.payload.video.canPublish, false);
  assert.equal(d.payload.video.room, 'show-1');
});

/* ---------- served by the real entrance ---------- */
async function withServer(t, extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-lives-srv-'));
  const port = 44620 + Math.floor(Math.random() * 300);
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST; delete env.MACKSIE_BRIDGE_SECRET; delete env.LIVEKIT_API_KEY; delete env.LIVEKIT_API_SECRET; delete env.LIVEKIT_API_BASE;
  Object.assign(env, extraEnv || {});
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return fn(base, dir);
}

/* A stub relay over real HTTP, for the served test: the entrance's own
   Twirp road walks it, and the real relay is never touched. */
async function withStubRelay(t, world, fn) {
  const srv = http.createServer((req, res) => {
    let s = ''; req.on('data', (c) => { s += c; });
    req.on('end', () => {
      const auth = String(req.headers.authorization || '');
      assert.ok(auth.startsWith('Bearer '), 'Twirp rides a bearer token');
      const token = auth.slice(7);
      const d = L.decodeJwt(token);
      assert.ok(d && L.verifyJwt(token, SECRET), 'the served entrance seals its Twirp token with the relay word');
      // The real relay's grant contract, modelled over HTTP: decode
      // the JWT payload (test-only) and 401 a wrongly-granted token.
      const video = (d && d.payload.video) || {};
      let out = {};
      if (req.url.endsWith('/ListRooms')) {
        if (video.roomList !== true) { res.writeHead(401, { 'Content-Type': 'application/json' }); return res.end(JSON.stringify({ code: 'permission_denied', msg: 'permissions denied' })); }
        out = { rooms: Object.keys(world).map((name) => ({ name })) };
      } else if (req.url.endsWith('/ListParticipants')) {
        const room = (JSON.parse(s || '{}').room) || '';
        if (video.roomAdmin !== true || video.room !== room) { res.writeHead(401, { 'Content-Type': 'application/json' }); return res.end(JSON.stringify({ code: 'permission_denied', msg: 'permissions denied' })); }
        out = { participants: Array.from({ length: world[room] || 0 }, (_, i) => ({ identity: 'p' + i })) };
      }
      res.writeHead(200, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(out));
    });
  });
  await new Promise((r) => srv.listen(0, '127.0.0.1', r));
  t.after(() => srv.close());
  return fn(`http://127.0.0.1:${srv.address().port}`);
}

test('lives: served — announce auth, the porch list, the watch page, the vendored client', async (t) => {
  const world = { 'srv-show': 4 };
  await withStubRelay(t, world, async (relayBase) => {
    await withServer(t, { MACKSIE_BRIDGE_SECRET: BRIDGE, LIVEKIT_API_KEY: KEY, LIVEKIT_API_SECRET: SECRET, LIVEKIT_API_BASE: relayBase }, async (base, dir) => {
      const bad = await fetch(base + '/internal/lives/announce', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Bridge-Secret': 'nope' }, body: JSON.stringify(GOOD) });
      assert.equal(bad.status, 401, 'a wrong word is refused at the served door');
      assert.ok(!fs.existsSync(path.join(dir, 'lives.json')), 'and nothing was written');

      const ok = await fetch(base + '/internal/lives/announce', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Bridge-Secret': BRIDGE }, body: JSON.stringify({ ...GOOD, id: 'srv-show' }) });
      assert.equal(ok.status, 200);
      assert.equal(fs.statSync(path.join(dir, 'lives.json')).mode & 0o777, 0o600);

      const list = await (await fetch(base + '/api/v1/lives')).json();
      assert.equal(list.lives.length, 1);
      assert.equal(list.lives[0].people, 4);

      const page = await (await fetch(base + '/live')).text();
      assert.ok(page.includes('Songs from the Porch'));
      assert.ok(page.includes('4 people in the room'));

      const watch = await (await fetch(base + '/live/srv-show')).text();
      assert.ok(watch.includes('livekit-client.umd.js'));
      assert.ok(!/publishTrack|createLocal/.test(watch));

      const bundle = await fetch(base + '/vendor/livekit-client.umd.js');
      assert.equal(bundle.status, 200, 'the vendored client is served by the entrance');
      const bytes = await bundle.arrayBuffer();
      assert.ok(bytes.byteLength > 100000, 'and it is the real bundle, not a stub');

      const end = await fetch(base + '/internal/lives/announce', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Bridge-Secret': BRIDGE }, body: JSON.stringify({ ...GOOD, id: 'srv-show', on_air: false, ended_at: '2026-11-29T19:00:00.000Z' }) });
      assert.equal(end.status, 200);
      const after = await (await fetch(base + '/api/v1/lives')).json();
      assert.deepEqual(after.lives, [], 'an ended show leaves the porch');
    });
  });
});
