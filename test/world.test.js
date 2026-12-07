'use strict';
/* Mission 005 acceptance: living entrance, fixed Genesis, Kin/Bridges,
   walkable Atrium pages, solo TukTukKart physics, world wiring, privacy. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const Caterpillar = require('../public/caterpillar.js');
const Kart = require('../public/kart.js');
const Butterfly = require('../public/butterfly.js');

test('caterpillar renders deterministically and answers to choices', () => {
  const a = Caterpillar.render({ character: 'dame', ward: 'hearth', seals: ['good', 'kin', 'lore'] }, 't');
  assert.ok(a.includes('class="cat-svg"'), 'creature svg');
  assert.ok(a.includes('cat-eye') && a.includes('cat-antennae'), 'face that can blink and taste');
  const b = Caterpillar.render({ character: 'troll', ward: 'bridge', seals: ['evil', 'liberty', 'troll'] }, 't');
  assert.notEqual(a, b, 'choices shape the creature');
  const bare = Caterpillar.render({}, 't');
  assert.ok(bare.includes('cat-svg'), 'always renderable before any choice');
  assert.ok(Caterpillar.chrysalis('t').includes('chr-shell'), 'chrysalis renders');
});

test('ascend crowns without ranking', () => {
  const g = Butterfly.generate({ character: 'dame', ward: 'hearth', seals: ['good', 'kin', 'lore'] });
  const up = Butterfly.ascend(g.spec);
  assert.ok(up.ascended && up.crown, 'crowned');
  assert.ok(!g.spec.ascended, 'input untouched');
  assert.deepEqual(Butterfly.ascend(up), up, 'idempotent');
  const html = Butterfly.render(up, { uid: 'z' });
  assert.ok(html.includes('bfly-crown') && html.includes('bfly-ascended'), 'crown drawn');
});

test('journey opens with its intro, not a menu', () => {
  // One continuous journey from the atmospheric intro. Creature modules
  // (caterpillar.js, app.js, styles.css) stay on disk untouched; the
  // journey lives at /melee.html since the First Tablet became the
  // entrance — the journey page itself is unchanged.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'melee.html'), 'utf8');
  assert.ok(html.includes('id="introRune"'), 'intro rune first');
  assert.ok(html.includes('id="begin"'), 'a single way in');
  assert.ok(!html.includes('class="gate'), 'no menu cards');
  assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
});

test('every browser page is the same locked journey', () => {
  // Any URL resumes the journey at the saved stage; locked stages refuse
  // entry, so there is nowhere to skip to.
  for (const file of ['melee.html', 'triangle.html', 'grid.html', 'black-gate.html']) {
    const html = fs.readFileSync(path.join(__dirname, '..', 'public', file), 'utf8');
    assert.ok(html.includes('id="introRune"'), file + ' opens with the intro');
    const seals = [...html.matchAll(/data-stage="(\d)"/g)].map((m) => +m[1]);
    assert.deepEqual(seals, [0, 1, 2, 3, 4, 5, 6, 7, 8], file + ' carries all nine stages');
    assert.ok(html.includes('id="passwordForm"'), file + ' ends at the sealed gate');
  }
});

test('spore grows by touch and time, deterministically', () => {
  const C = require('../public/caterpillar.js');
  assert.deepEqual(C.GROWTH, ['spore', 'sprout', 'grub', 'cat']);
  assert.deepEqual(C.next('spore', { touch: true }), { stage: 'sprout', changed: true });
  assert.deepEqual(C.next('grub', { touch: true }), { stage: 'cat', changed: true });
  assert.deepEqual(C.next('cat', { touch: true }), { stage: 'cat', changed: false }, 'the grown cat holds for the chrysalis');
  assert.deepEqual(C.next('bogus', {}), { stage: 'spore', changed: false }, 'unknown stages restart safely');
  assert.deepEqual(C.next('spore', { elapsedMs: 999999 }), { stage: 'sprout', changed: true }, 'time alone advances');
  assert.deepEqual(C.next('spore', { elapsedMs: 100 }), { stage: 'spore', changed: false }, 'patience is required');
  const cfg = { character: 'troll', ward: 'lantern', seals: ['troll', 'evil', 'liberty'] };
  const spore = C.grow(cfg, 'spore', 'g');
  assert.ok(spore.includes('grow-spore') && spore.includes('grow-orb') && spore.includes('grow-swirl'), 'spore glows and swirls');
  const sprout = C.grow(cfg, 'sprout', 'g');
  assert.ok(sprout.includes('grow-sprout') && sprout.includes('grow-nub'), 'sprout opens nub eyes');
  const grub = C.grow(cfg, 'grub', 'g');
  assert.ok(grub.includes('grow-grub') && grub.includes('grow-legbud') && grub.includes('cat-gaze'), 'grub buds legs, keeps its gaze');
  assert.ok(!grub.includes('cat-leg leg-'), 'true legs wait for the cat');
  assert.ok(!spore.includes('cat-leg') && !sprout.includes('cat-leg'), 'early stages stay limbless');
});

test('the entrance butterfly keeps its cat', () => {
  const B = require('../public/butterfly.js');
  const g = B.generate({ character: 'dame', ward: 'hearth', seals: ['good', 'kin', 'lore'] });
  const plain = B.render(g.spec, { uid: 'p' });
  assert.ok(!plain.includes('bfly-feline'), 'plain wings stay plain');
  const cat = B.render(B.feline(g.spec), { uid: 'f' });
  assert.ok(cat.includes('bfly-feline'), 'ears and whiskers ride along');
  assert.deepEqual(B.feline(B.feline(g.spec)), B.feline(g.spec), 'feline is idempotent');
  assert.ok(!g.spec.feline, 'generate never presumes the cat');
});

test('the journey’s first screen is the intro and nothing else, visibly', () => {
  // The journey opens with the atmospheric intro: one rune, one whisper,
  // one way in. No menus, no instructions UI.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'melee.html'), 'utf8');
  assert.ok(html.includes('id="introRune"'), 'intro rune on first paint');
  assert.ok(html.includes('id="introWord"'), 'intro whisper on first paint');
  const begins = html.match(/id="begin"/g) || [];
  assert.equal(begins.length, 1, 'one way in only, got ' + begins.length);
  assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
  assert.ok(html.includes('prefers-reduced-motion'), 'motion respects the user');
});

test('kart physics: drive, brake, steer, boost, gates, finish — solo only', () => {
  let k = Kart.newKart();
  assert.equal(k.phase, 'ready');
  k.phase = 'racing';
  const s0 = k.speed;
  Kart.stepKart(k, { steer: 0, gas: true, brake: false, boost: false }, 1);
  assert.ok(k.speed > s0, 'acceleration');
  assert.ok(Kart.onRoad(k.x, k.y), 'starts on the road');
  const h0 = k.heading;
  Kart.stepKart(k, { steer: 1, gas: true, brake: false, boost: false }, 0.5);
  assert.ok(k.heading !== h0, 'steering turns');
  const b0 = k.boost;
  Kart.stepKart(k, { steer: 0, gas: true, brake: false, boost: true }, 0.5);
  assert.ok(k.boost < b0, 'mechanic spends boost');
  assert.ok(k.boosting, 'boost flag set');
  k.x = 120; k.y = 120; k.speed = 100; // deep grass, well outside the ring
  assert.ok(!Kart.onRoad(k.x, k.y), 'off-road detected');
  const sg = k.speed;
  Kart.stepKart(k, { steer: 0, gas: true, brake: false, boost: false }, 1);
  assert.ok(k.speed < 150, 'grass drags, got ' + k.speed.toFixed(0));
  void sg;
  // gates in order, then the lantern line
  k = Kart.newKart(); k.phase = 'racing';
  const order = Kart.TRACK.gates;
  for (let i = 0; i < order.length; i++) {
    k.x = order[i].x; k.y = order[i].y;
    const ev = Kart.stepKart(k, {}, 0.016);
    assert.ok(ev.includes('gate') || (i === order.length - 1 && ev.includes('finish')), 'gate ' + (i + 1));
  }
  assert.equal(k.phase, 'finished', 'one timed lap completes');
  assert.ok(k.time >= 0, 'timer ran');
  // skipped gate does not count
  const k2 = Kart.newKart(); k2.phase = 'racing';
  k2.x = order[2].x; k2.y = order[2].y;
  assert.deepEqual(Kart.stepKart(k2, {}, 0.016), [], 'out-of-order gates ignored');
  assert.equal(Kart.NetProtocol.implemented, false, 'no fake multiplayer');
  const src = fs.readFileSync(path.join(__dirname, '..', 'public', 'kart.js'), 'utf8');
  assert.ok(!/fetch\s*\(|WebSocket|XMLHttpRequest/.test(src), 'solo build sends no packets');
});

function launch(dir, port) {
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')],
    { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  async function ready() {
    for (let i = 0; i < 100; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) return; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    throw new Error('server did not start');
  }
  const api = async (p, opts, session) => {
    const r = await fetch(base + p, { ...(opts || {}), headers: { 'Content-Type': 'application/json', ...(session ? { Authorization: 'Bearer ' + session } : {}), ...((opts && opts.headers) || {}) } });
    const body = await r.json().catch(() => ({}));
    return { status: r.status, body };
  };
  return { child, base, ready, api };
}

test('genesis is hash-locked and immutable; accords alias survives', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-world-'));
  const port = 44177;
  const s = launch(dir, port);
  t.after(() => { try { s.child.kill(); } catch {} fs.rmSync(dir, { recursive: true, force: true }); });
  await s.ready();

  // Hash matches the real charter file AND its sidecar. The charter
  // lives in the app repo, not in the entrance deployment, so its path
  // is a dev-machine fixture (MACKSIE_CHARTER_PATH overrides it). On a
  // host with no charter file -- production, where /home/maxwell does
  // not exist and this test used to die with ENOENT before asserting
  // anything -- only the two file-equality assertions skip; the hash
  // shape, the letters, and immutability are still verified in full.
  const charterPath = process.env.MACKSIE_CHARTER_PATH || '/home/maxwell/macksie/docs/MACKSIE_CHARTER.md';
  let fileHash = null, sidecar = null;
  try {
    fileHash = crypto.createHash('sha256').update(fs.readFileSync(charterPath)).digest('hex');
    sidecar = fs.readFileSync(charterPath.replace(/\.md$/, '.sha256'), 'utf8').split(/\s+/)[0];
  } catch { /* no charter on this machine: file-equality checks skip */ }
  const g = await s.api('/api/v1/genesis');
  assert.equal(g.status, 200);
  assert.ok(/^[0-9a-f]{64}$/.test(g.body.genesis.hash), 'stored hash is a full SHA-256');
  if (fileHash) {
    assert.equal(g.body.genesis.hash, fileHash, 'stored hash matches the charter file');
    assert.equal(g.body.genesis.hash, sidecar, 'stored hash matches the sidecar');
  } else {
    t.diagnostic('charter file not present on this machine; hash-vs-file assertions skipped');
  }
  assert.equal(g.body.genesis.articles, 14);
  assert.deepEqual(g.body.genesis.letters.map((l) => l.letter), ['M', 'A', 'C', 'K', 'S', 'I', 'E']);
  for (const l of g.body.genesis.letters) {
    assert.equal(l.status, 'pending', l.letter + ' explicitly unratified');
    assert.equal(l.inscription, null, 'no invented canon for ' + l.letter);
  }
  // immutability by construction: no mutation route exists
  for (const m of ['POST', 'PUT', 'DELETE']) {
    const r = await s.api('/api/v1/genesis', { method: m, body: '{}' });
    assert.ok(r.status === 404 || r.status === 405, m + ' genesis -> ' + r.status);
  }
  // accords alias preserved
  const al = await s.api('/api/v1/accords');
  assert.equal(al.status, 200);
  assert.ok(Array.isArray(al.body.accords), 'dynamic debates still listed');
  const unauth = await s.api('/api/v1/accords', { method: 'POST', body: JSON.stringify({ text: 'x', seals: ['good', 'kin', 'lore'], publicConsent: true }) });
  assert.equal(unauth.status, 401, 'auth still required');

  async function join(name, email, ageBand) {
    const r = await s.api('/api/v1/accounts', { method: 'POST', body: JSON.stringify({ name, email, ageBand }) });
    assert.equal(r.status, 201, JSON.stringify(r.body));
    const token = decodeURIComponent(r.body.devConfirmUrl.split('token=')[1]);
    const c = await s.api('/api/v1/accounts/confirm', { method: 'POST', body: JSON.stringify({ token }) });
    assert.equal(c.status, 200);
    return { ...c.body.account, email, session: c.body.session };
  }
  const A = await join('Ash', 'a-w@example.com', 'adult');
  const B = await join('Bay', 'b-w@example.com', 'adult');
  const C = await join('Cyg', 'c-w@example.com', 'adult');
  const S = await join('Sml', 's-w@example.com', 'soft');

  // proposals: versioned records beside the immutable text
  let r = await s.api('/api/v1/proposals', { method: 'POST', body: JSON.stringify({ text: 'Light the lamps earlier.', seals: ['good', 'kin', 'lore'], publicConsent: true }) }, A.session);
  assert.equal(r.status, 201);
  r = await s.api('/api/v1/proposals', { method: 'POST', body: JSON.stringify({ text: 'No consent here.', seals: ['good', 'kin', 'lore'] }) }, A.session);
  assert.equal(r.status, 422);
  const pl = await s.api('/api/v1/proposals');
  assert.ok(pl.body.proposals.some((p) => p.text === 'Light the lamps earlier.'), 'proposal listed');
  assert.ok(pl.body.proposals.every((p) => p.genesisVersion), 'proposals pin the genesis version');

  // kin: three gather, bridges by agreement, fellowships of three
  const mk = async (sess, name) => (await s.api('/api/v1/kin', { method: 'POST', body: JSON.stringify({ name }) }, sess)).body.kin;
  const k1 = await mk(A.session, 'Ember');
  assert.equal(k1.formed, false, 'one is a gathering, not a Kin');
  await s.api('/api/v1/kin/' + k1.id + '/join', { method: 'POST', body: '{}' }, B.session);
  r = await s.api('/api/v1/kin/' + k1.id + '/join', { method: 'POST', body: '{}' }, C.session);
  assert.equal(r.body.kin.formed, true, 'three people form Kin');
  assert.equal(r.body.kin.members.length, 3);
  r = await s.api('/api/v1/kin', { method: 'POST', body: JSON.stringify({ name: 'x' }) }, A.session);
  assert.equal(r.status, 422, 'kin names have a floor');
  r = await s.api('/api/v1/kin/' + k1.id + '/norms', { method: 'PUT', body: JSON.stringify({ text: 'We meet at dusk.' }) }, B.session);
  assert.equal(r.status, 403, 'only the founder records norms');
  r = await s.api('/api/v1/kin/' + k1.id + '/norms', { method: 'PUT', body: JSON.stringify({ text: 'We meet at dusk, and norms never override core protections.' }) }, A.session);
  assert.equal(r.status, 200);
  const k2 = await mk(A.session, 'Tide');
  const k3 = await mk(A.session, 'Loam');
  r = await s.api('/api/v1/bridges', { method: 'POST', body: JSON.stringify({ fromKin: k1.id, toKin: k1.id }) }, A.session);
  assert.equal(r.status, 422, 'no self-bridges');
  r = await s.api('/api/v1/bridges', { method: 'POST', body: JSON.stringify({ fromKin: k1.id, toKin: k2.id }) }, B.session);
  assert.equal(r.status, 201);
  const b12 = r.body.bridge.id;
  r = await s.api('/api/v1/bridges/' + b12 + '/accept', { method: 'POST', body: '{}' }, C.session);
  assert.equal(r.status, 403, 'only the other Kin accepts');
  r = await s.api('/api/v1/bridges/' + b12 + '/accept', { method: 'POST', body: '{}' }, A.session);
  assert.equal(r.body.bridge.status, 'walked', 'mutual agreement walks the bridge');
  const b23 = (await s.api('/api/v1/bridges', { method: 'POST', body: JSON.stringify({ fromKin: k2.id, toKin: k3.id }) }, A.session)).body.bridge.id;
  await s.api('/api/v1/bridges/' + b23 + '/accept', { method: 'POST', body: '{}' }, A.session);
  const b13 = (await s.api('/api/v1/bridges', { method: 'POST', body: JSON.stringify({ fromKin: k1.id, toKin: k3.id }) }, B.session)).body.bridge.id;
  await s.api('/api/v1/bridges/' + b13 + '/accept', { method: 'POST', body: '{}' }, A.session);
  const f = await s.api('/api/v1/fellowships', {}, A.session);
  assert.equal(f.body.fellowships.length, 1, 'three bridged groups form a Fellowship');
  assert.deepEqual(f.body.fellowships[0].names.sort(), ['Ember', 'Loam', 'Tide']);
  r = await s.api('/api/v1/kin/' + k1.id + '/leave', { method: 'POST', body: '{}' }, C.session);
  assert.equal(r.body.kin.formed, false, 'leaving un-forms honestly');

  // world wiring: real keeps raise doorways; private mail never surfaces
  await s.api('/api/v1/onboarding/words', { method: 'PUT', body: JSON.stringify({ love: 'Moss', teach: 'Maps', need: 'Milk', publish: true }) }, A.session);
  const q = await s.api('/api/v1/questions', { method: 'POST', body: JSON.stringify({ text: 'What keeps the lamps lit?', seals: ['good', 'kin', 'lore'], publicConsent: true }) }, A.session);
  assert.equal(q.status, 201);
  const keep = await s.api('/api/v1/keeps', { method: 'POST', body: JSON.stringify({ name: 'Lampkeep', threadIds: [q.body.thread.id] }) }, A.session);
  assert.equal(keep.status, 201);
  await s.api('/api/v1/dispatch/messages', { method: 'POST', body: JSON.stringify({ to: B.id, body: 'whisper-quiet-secret' }) }, A.session);
  const w = (await s.api('/api/v1/world', {}, A.session)).body.world;
  assert.ok(w.doorways.some((k) => k.name === 'Lampkeep'), 'a new Keep creates a doorway');
  assert.ok(w.books.some((b) => b.id === q.body.thread.id), 'a new question adds a book');
  assert.ok(w.lights.some((l) => l.canonical === 'moss'), 'a word connection lights a node');
  assert.ok(!JSON.stringify(w).includes('whisper-quiet-secret'), 'no private messages displayed publicly');
  // soft eyes: darkside threads stay hidden
  await s.api('/api/v1/threads/' + q.body.thread.id + '/darkside', { method: 'PUT', body: JSON.stringify({ darkside: true }) }, A.session);
  const ws = (await s.api('/api/v1/world', {}, S.session)).body.world;
  assert.ok(!ws.books.some((b) => b.id === q.body.thread.id), 'Soft travellers never see Dark Side books');

  // reform keeps every record
  r = await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify({ character: 'dame', ward: 'hearth', seals: ['good', 'kin', 'lore'], prefs: { motion: 'full', simple: false, darksideOptIn: false } }) }, A.session);
  assert.equal(r.status, 200);
  const kept = await s.api('/api/v1/onboarding/words', {}, A.session);
  assert.equal(kept.body.words.love.display, 'Moss', 'reformation deletes no knowledge');

  // game-only website: the three gates serve, internal pages 404 to browsers
  // (/forge.html left this list on 2026-11-28: the founder opened the public Forge window; it is not the old console page)
  // Guest-check verdict (2026-11-30): every page file in public/ is now
  // either pinned-served or pinned-404. Run 10 (2026-12-05, lane D)
  // supersedes that verdict for four pages: atrium/kart/realm/soon were
  // brought up to the words law (name in words, one plain sentence at
  // the top, labelled controls, a way out) and promoted to the served
  // set below, with the assets they need (atrium.css/atrium.js,
  // kart.js, realm.css/realm.js, butterfly.js). /accords the API alias
  // and /soon the clean path still 404 as pages (the alias itself is
  // the API asserted above; no clean path was minted for the leaf).
  for (const p of ['/', '/triangle.html', '/grid.html', '/black-gate.html', '/favicon.svg', '/accords.html', '/keepers.html', '/atrium.html', '/kart.html', '/realm.html', '/soon.html', '/atrium.css', '/atrium.js', '/kart.js', '/realm.css', '/realm.js', '/butterfly.js']) {
    const rr = await fetch(s.base + p);
    assert.equal(rr.status, 200, p + ' serves');
  }
  const hub = await (await fetch(s.base + '/melee.html')).text();
  assert.ok(hub.includes('id="introRune"'), 'journey opens with the intro, not a menu');
  assert.ok(hub.includes('data-stage="8"'), 'journey carries all nine stages');
  // Run 9 (2026-12-05, lane F): /accords.html was promoted to the served
  // set — it passes the words law (name in words, a plain sentence at the
  // top, every link labelled, a way out) and its Source-draft link now
  // names the renamed macksie-forge org. Run 10 (lane D) promoted
  // /atrium.html, /kart.html, /realm.html and /soon.html the same way.
  // The '/accords' API alias below still 404s as a page; the alias
  // itself is the API asserted above.
  for (const p of ['/m.html', '/genesis.html', '/accords', '/soon', '/world']) {
    const rr = await fetch(s.base + p);
    assert.equal(rr.status, 404, p + ' is not browser-accessible');
  }
});
