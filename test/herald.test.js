'use strict';
/* The Herald (website lane item 2): the soapbox column — keeper,
   troll, and mask authors; the Round Table's place / restore /
   reject discipline; marks and reports mirroring posts; the standing
   a public column's marks lend; and the served /herald page with its
   three plain sentences and its starter shelf. Setup mirrors
   trolls.test.js exactly: keeper sessions by the test keys, troll
   accounts by the signup + dev-confirm road. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const T = require('../trolls.js');
const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const KNIGHT_KEY = 'knight-test-word';
const DAME_KEY = 'dame-test-word';

let portSeq = 44380;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-herald-'));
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
const KEEPER_ENV = { MACKSIE_KEEPER_KNIGHT_SHA256: sha256(KNIGHT_KEY), MACKSIE_KEEPER_DAME_SHA256: sha256(DAME_KEY) };

async function jpost(base, p, body, headers) {
  const r = await fetch(base + p, { method: 'POST', headers: { 'Content-Type': 'application/json', ...(headers || {}) }, body: JSON.stringify(body || {}) });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
async function jget(base, p, headers) {
  const r = await fetch(base + p, { headers: headers || {} });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
let ipSeq = 0;
async function makeTroll(base, email, name) {
  const ip = `10.9.1.${++ipSeq}`; // the gate rate-limits per IP; each troll knocks from its own
  const r = await jpost(base, '/api/v1/trolls/signup', { email, name, consent: true, password: 'under-the-bridge-9' }, { 'X-Forwarded-For': ip });
  assert.equal(r.status, 201, `signup ${name}: ${JSON.stringify(r.body)}`);
  assert.ok(r.body.devConfirmUrl, 'dev confirm link present without SMTP');
  const conf = await fetch(r.body.devConfirmUrl);
  assert.equal(conf.status, 200);
  const cookies = conf.headers.getSetCookie ? conf.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_troll='));
  assert.ok(cookie, 'confirm sets the troll cookie');
  const token = decodeURIComponent(cookie.split(';')[0].split('=')[1]);
  await conf.text();
  return { token, name, auth: { Authorization: `Bearer ${token}` } };
}
async function keeperCookie(base, key) {
  const r = await fetch(base + '/api/v1/keepers/auth', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key }) });
  assert.equal(r.status, 200, `keeper auth: ${r.status}`);
  const cookies = r.headers.getSetCookie ? r.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_keeper='));
  assert.ok(cookie, 'keeper cookie set');
  await r.json();
  return { Cookie: cookie.split(';')[0] };
}
const BODY = 'The river ran high under the bridge last night, and every stone on the bank had something to say about it.';
const piece = (over) => ({ title: 'Notes from the riverbank', body: BODY, ...(over || {}) });

/* ---------- units: standing is a no-op without columns ---------- */
test('units: reputationFor ignores an absent or empty columns store', () => {
  const bare = { trolls: [{ id: 't1' }], posts: [{ id: 'a', trollId: 't1', status: 'visible', marks: [{}], placements: { plaza: null, commons: null } }] };
  assert.equal(T.reputationFor(bare, 't1'), 1, 'no columns field: the old math, unchanged');
  assert.equal(T.reputationFor({ ...bare, columns: [] }, 't1'), 1, 'empty columns: still the old math');
  const withCols = { ...bare, columns: [
    { id: 'c1', trollId: 't1', status: 'public', marks: [{}, {}] },
    { id: 'c2', trollId: 't1', status: 'held', marks: [{}, {}, {}] },
    { id: 'c3', trollId: 't1', status: 'rejected', marks: [{}] },
    { id: 'c4', trollId: null, status: 'public', marks: [{}, {}, {}, {}] },
  ] };
  assert.equal(T.reputationFor(withCols, 't1'), 3, 'only the public column’s two marks count');
});

/* ---------- the three classes of author ---------- */
test('herald: a keeper column publishes at once and lists, attributed to the seat', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const knight = await keeperCookie(base, KNIGHT_KEY);
    let r = await jpost(base, '/api/v1/trolls/herald', piece(), knight);
    assert.equal(r.status, 201, JSON.stringify(r.body));
    assert.equal(r.body.column.status, 'public');
    assert.equal(r.body.column.authorKind, 'keeper');
    assert.equal(r.body.column.name, 'knight');
    assert.equal(r.body.column.by, 'knight');
    const list = await jget(base, '/api/v1/trolls/herald');
    assert.equal(list.body.columns.length, 1);
    assert.equal(list.body.columns[0].title, 'Notes from the riverbank');
    assert.equal(list.body.columns[0].body, BODY);
    assert.ok(!('reports' in list.body.columns[0]), 'the public view carries no court papers');
    // a keeper has no daily cap: a second piece stands too
    r = await jpost(base, '/api/v1/trolls/herald', piece({ title: 'A second word from the seat' }), knight);
    assert.equal(r.status, 201);
    const list2 = await jget(base, '/api/v1/trolls/herald');
    assert.equal(list2.body.columns.length, 2);
    assert.equal(list2.body.columns[0].title, 'A second word from the seat', 'newest first');
  });
});

test('herald: a troll column publishes at once; the second inside 24h is refused', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const t = await makeTroll(base, 'col@example.com', 'Columnist');
    let r = await jpost(base, '/api/v1/trolls/herald', piece(), t.auth);
    assert.equal(r.status, 201);
    assert.equal(r.body.column.status, 'public');
    assert.equal(r.body.column.authorKind, 'troll');
    assert.equal(r.body.column.name, 'Columnist');
    const list = await jget(base, '/api/v1/trolls/herald');
    assert.equal(list.body.columns.length, 1);
    r = await jpost(base, '/api/v1/trolls/herald', piece({ title: 'Too soon again' }), t.auth);
    assert.equal(r.status, 429, 'one column per rolling day');
    assert.ok(/One column a day/.test(r.body.error), 'the refusal is a plain sentence');
    const mine = await jget(base, '/api/v1/trolls/herald/mine', t.auth);
    assert.equal(mine.body.columns.length, 1);
    assert.equal(mine.body.columns[0].status, 'public');
    const noKey = await jget(base, '/api/v1/trolls/herald/mine');
    assert.equal(noKey.status, 401, 'the author’s shelf needs the key');
  });
});

/* ---------- the mask road and the Table ---------- */
test('herald: a mask column is held and absent; the Table places it with attribution', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    let r = await jpost(base, '/api/v1/trolls/herald', piece({ name: 'Passerby' }), { 'X-Forwarded-For': '10.7.0.1' });
    assert.equal(r.status, 201);
    assert.equal(r.body.column.status, 'held');
    assert.equal(r.body.column.authorKind, 'mask');
    assert.equal(r.body.column.name, 'Passerby');
    const id = r.body.column.id;
    let list = await jget(base, '/api/v1/trolls/herald');
    assert.equal(list.body.columns.length, 0, 'a held mask piece stands nowhere public');
    // keeper-less ruling is refused
    r = await jpost(base, '/api/v1/trolls/keeper/herald', { columnId: id, action: 'place' });
    assert.equal(r.status, 401, 'the Herald chamber needs a keeper');
    const knight = await keeperCookie(base, KNIGHT_KEY);
    const q = await jget(base, '/api/v1/keepers/queue', knight);
    const held = (q.body.columns || []).find((c) => c.id === id);
    assert.ok(held, 'the held piece waits in the keeper queue');
    assert.equal(held.status, 'held');
    assert.equal(held.wasPublic, false);
    assert.equal(held.reportsCount, 0);
    // restore is the wrong word for a piece that never stood
    r = await jpost(base, '/api/v1/trolls/keeper/herald', { columnId: id, action: 'restore' }, knight);
    assert.equal(r.status, 409);
    assert.ok(/place is the word/.test(r.body.error), 'the refusal names the right word');
    r = await jpost(base, '/api/v1/trolls/keeper/herald', { columnId: id, action: 'place' }, knight);
    assert.equal(r.status, 200);
    assert.equal(r.body.column.status, 'public');
    assert.equal(r.body.column.placedBy, 'knight', 'the placing is attributed');
    assert.ok(r.body.column.placedAt);
    list = await jget(base, '/api/v1/trolls/herald');
    assert.equal(list.body.columns.length, 1);
    assert.equal(list.body.columns[0].placedBy, 'knight', 'the public view carries the placement');
    const q2 = await jget(base, '/api/v1/keepers/queue', knight);
    assert.ok(!(q2.body.columns || []).some((c) => c.id === id), 'a placed piece leaves the chamber');
  });
});

test('herald: the Table’s reject is final and attributed', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const r0 = await jpost(base, '/api/v1/trolls/herald', piece({ name: 'Nameless' }), { 'X-Forwarded-For': '10.7.0.2' });
    const id = r0.body.column.id;
    const dame = await keeperCookie(base, DAME_KEY);
    let r = await jpost(base, '/api/v1/trolls/keeper/herald', { columnId: id, action: 'reject' }, dame);
    assert.equal(r.status, 200);
    assert.equal(r.body.column.status, 'rejected');
    assert.equal(r.body.column.rejectedBy, 'dame');
    const list = await jget(base, '/api/v1/trolls/herald');
    assert.equal(list.body.columns.length, 0, 'a rejected piece never stands');
    r = await jpost(base, '/api/v1/trolls/keeper/herald', { columnId: id, action: 'place' }, dame);
    assert.equal(r.status, 409, 'rejected is final — no road back');
    r = await jpost(base, '/api/v1/trolls/keeper/herald', { columnId: id, action: 'reject' }, dame);
    assert.equal(r.status, 409, 'and it cannot be rejected twice');
  });
});

/* ---------- marks, reports, restore ---------- */
test('herald: marks mirror posts — never your own, a change replaces', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const a = await makeTroll(base, 'ha@example.com', 'HeraldAuthor');
    const b = await makeTroll(base, 'hm@example.com', 'HeraldMarker');
    const p = await jpost(base, '/api/v1/trolls/herald', piece(), a.auth);
    const id = p.body.column.id;
    let r = await jpost(base, `/api/v1/trolls/herald/${id}/marks`, { mark: 'blade' }, a.auth);
    assert.equal(r.status, 403, 'never your own');
    r = await jpost(base, `/api/v1/trolls/herald/${id}/marks`, { mark: 'star' }, b.auth);
    assert.equal(r.status, 422, 'unknown mark');
    r = await jpost(base, `/api/v1/trolls/herald/${id}/marks`, { mark: 'blade' }, b.auth);
    assert.equal(r.status, 200);
    assert.equal(r.body.column.markTotal, 1);
    r = await jpost(base, `/api/v1/trolls/herald/${id}/marks`, { mark: 'candle' }, b.auth);
    assert.equal(r.body.column.markTotal, 1, 'changing a mark replaces it');
    assert.equal(r.body.column.marks.candle, 1);
    let me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 1, 'a mark on a public column lends one standing');
  });
});

test('herald: three reports hold a public piece; place refuses it, restore returns it', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const a = await makeTroll(base, 'ra@example.com', 'Reportable');
    const p = await jpost(base, '/api/v1/trolls/herald', piece(), a.auth);
    const id = p.body.column.id;
    const marker = await makeTroll(base, 'rm@example.com', 'Watcher');
    await jpost(base, `/api/v1/trolls/herald/${id}/marks`, { mark: 'blade' }, marker.auth);
    let me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 1);
    let r = await jpost(base, `/api/v1/trolls/herald/${id}/report`, { reason: 'bogus' }, marker.auth);
    assert.equal(r.status, 422, 'unknown reason refused');
    r = await jpost(base, `/api/v1/trolls/herald/${id}/report`, { reason: 'spam' }, a.auth);
    assert.equal(r.status, 403, 'never your own piece');
    const reps = [marker];
    for (let i = 0; i < 2; i++) reps.push(await makeTroll(base, `rr${i}@example.com`, `HeraldRep${i}`));
    r = await jpost(base, `/api/v1/trolls/herald/${id}/report`, { reason: 'spam' }, reps[0].auth);
    assert.equal(r.body.held, false);
    r = await jpost(base, `/api/v1/trolls/herald/${id}/report`, { reason: 'spam' }, reps[0].auth);
    assert.equal(r.status, 409, 'one report per troll');
    await jpost(base, `/api/v1/trolls/herald/${id}/report`, { reason: 'harassment' }, reps[1].auth);
    r = await jpost(base, `/api/v1/trolls/herald/${id}/report`, { reason: 'other' }, reps[2].auth);
    assert.equal(r.body.held, true, 'the third distinct report holds the piece');
    let list = await jget(base, '/api/v1/trolls/herald');
    assert.equal(list.body.columns.length, 0, 'a held piece leaves the column');
    me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 0, 'while held, the column’s marks lend nothing');
    // a held piece takes no new marks
    const late = await makeTroll(base, 'late@example.com', 'Latecomer');
    r = await jpost(base, `/api/v1/trolls/herald/${id}/marks`, { mark: 'skull' }, late.auth);
    assert.equal(r.status, 404, 'no marks on a piece that does not stand');
    const knight = await keeperCookie(base, KNIGHT_KEY);
    const q = await jget(base, '/api/v1/keepers/queue', knight);
    const held = (q.body.columns || []).find((c) => c.id === id);
    assert.ok(held && held.wasPublic === true && held.reportsCount === 3, 'the chamber shows it as report-held');
    // place is the wrong word here
    r = await jpost(base, '/api/v1/trolls/keeper/herald', { columnId: id, action: 'place' }, knight);
    assert.equal(r.status, 409);
    assert.ok(/restore is the word/.test(r.body.error), 'the refusal names the right word');
    r = await jpost(base, '/api/v1/trolls/keeper/herald', { columnId: id, action: 'restore' }, knight);
    assert.equal(r.status, 200);
    assert.equal(r.body.column.status, 'public');
    list = await jget(base, '/api/v1/trolls/herald');
    assert.equal(list.body.columns.length, 1, 'restored: the piece stands again');
    assert.equal(list.body.columns[0].markTotal, 1, 'its marks stand with it');
    me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 1, 'and its standing returns');
    // the reports were cleared: one fresh report does not re-hold it
    r = await jpost(base, `/api/v1/trolls/herald/${id}/report`, { reason: 'spam' }, late.auth);
    assert.equal(r.body.held, false, 'restore cleared the reports');
  });
});

/* ---------- validation ---------- */
test('herald: validation bounds — title, body, mask names', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const t = await makeTroll(base, 'va@example.com', 'Validator');
    let r = await jpost(base, '/api/v1/trolls/herald', piece({ title: 'ab' }), t.auth);
    assert.equal(r.status, 422, 'title under the floor');
    r = await jpost(base, '/api/v1/trolls/herald', piece({ title: 'x'.repeat(91) }), t.auth);
    assert.equal(r.status, 422, 'title over the cap');
    r = await jpost(base, '/api/v1/trolls/herald', piece({ body: 'too short to stand' }), t.auth);
    assert.equal(r.status, 422, 'body under the floor');
    r = await jpost(base, '/api/v1/trolls/herald', piece({ body: 'x'.repeat(6001) }), t.auth);
    assert.equal(r.status, 422, 'body over the cap');
    // the bounds themselves stand
    r = await jpost(base, '/api/v1/trolls/herald', { title: 'abc', body: 'x'.repeat(40) }, t.auth);
    assert.equal(r.status, 201, 'the floor itself is welcome');
    // mask names: the troll-name rules, the reserved names, and no
    // borrowing a claimed troll's name
    const mask = (name, ip) => jpost(base, '/api/v1/trolls/herald', piece({ name }), { 'X-Forwarded-For': ip });
    r = await mask('x', '10.7.1.1');
    assert.equal(r.status, 422, 'mask name too short');
    r = await mask('Knight', '10.7.1.2');
    assert.equal(r.status, 422, 'a reserved name is refused as a mask');
    r = await mask('bad💀name', '10.7.1.3');
    assert.equal(r.status, 422, 'mask name charset');
    r = await mask('validator', '10.7.1.4');
    assert.equal(r.status, 422, 'a mask may not wear a claimed troll name, in any case');
    r = await mask('FreeMask', '10.7.1.5');
    assert.equal(r.status, 201, 'a clean mask writes');
    assert.equal(r.body.column.status, 'held');
  });
});

test('herald: the mask pace — six an hour from one corner, then rest', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const ip = { 'X-Forwarded-For': '10.7.2.1' };
    for (let i = 0; i < 6; i++) {
      const r = await jpost(base, '/api/v1/trolls/herald', piece({ name: `Mask${i}`, title: `Mask piece ${i}` }), ip);
      assert.equal(r.status, 201, `mask piece ${i}`);
    }
    const r = await jpost(base, '/api/v1/trolls/herald', piece({ name: 'MaskSix', title: 'One too many' }), ip);
    assert.equal(r.status, 429, 'the seventh mask piece in the hour rests');
    const other = await jpost(base, '/api/v1/trolls/herald', piece({ name: 'Elsewhere', title: 'From another corner' }), { 'X-Forwarded-For': '10.7.2.2' });
    assert.equal(other.status, 201, 'another corner is another pace');
  });
});

/* ---------- the served page ---------- */
test('herald page: /herald serves the three plain sentences and the starter shelf', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    for (const p of ['/herald', '/herald.html']) {
      const r = await fetch(base + p);
      assert.equal(r.status, 200, p);
      await r.text();
    }
    const html = await (await fetch(base + '/herald')).text();
    assert.ok(html.includes("The Herald is the kingdom's newspaper corner: news from named sources, and a soapbox where anyone may stand and write."), 'the opening sentence stands verbatim');
    assert.ok(html.includes('Every card shows who published it and when they posted it. The Herald does not rank stories and does not promise they are true — it shows the source, and the source answers for it.'), 'the news line stands verbatim');
    assert.ok(html.includes('The Soapbox is a public writing column. Knights, dames, and trolls with accounts publish under their names; a visitor writing under a mask waits for the Round Table to place the piece before it stands here.'), 'the soapbox line stands verbatim');
    assert.ok(html.includes("localStorage") && html.includes('herald-shelf-v1'), 'the shelf lives in the visitor’s browser');
    assert.ok(html.includes('/api/v1/rss?url='), 'feeds travel the one feed road');
    for (const url of ['https://feeds.bbci.co.uk/news/rss.xml', 'https://feeds.npr.org/1001/rss.xml', 'https://www.theguardian.com/world/rss', 'https://www.aljazeera.com/xml/rss/all.xml', 'https://moxie.foxnews.com/google-publisher/latest.xml', 'https://thehill.com/feed/']) {
      assert.ok(html.includes(url), 'starter shelf carries ' + url);
    }
    assert.ok(!/built with AI|AI-built|artificial intelligence/i.test(html), 'no public copy implies the house is AI-built');
  });
});

/* ---------- Lane A3 text box sweep: the shelf fields name themselves ---------- */
test('herald page: the shelf name and address boxes carry visible labels', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const html = await (await fetch(base + '/herald')).text();
    assert.ok(html.includes('<label for="feed-name"'), 'the source name box has a visible label beside it');
    assert.ok(html.includes('<label for="feed-url"'), 'the feed address box has a visible label beside it');
    for (const key of ['heraldFeedNameLabel', 'heraldFeedUrlLabel']) {
      assert.equal(html.split('"' + key + '"').length - 1, 6, key + ' stands on the label and in all five languages');
    }
  });
});
