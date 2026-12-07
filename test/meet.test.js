'use strict';
/* MEET — the dating room on the troll road: the oath (logged), the
   anonymous mask (three signs + one blurred face), the match (a ♡ from
   both sides), writing only inside a match, the face clearing after 33
   messages EACH way, either side sealing the thread, and reports that
   land before the Round Table. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const KNIGHT_KEY = 'knight-test-word';
const PW = 'under-the-bridge-9';

let portSeq = 47200;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-meet-'));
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
const KEEPER_ENV = { MACKSIE_KEEPER_KNIGHT_SHA256: sha256(KNIGHT_KEY) };

let ipSeq = 0;
const freshIp = () => `10.6.${(ipSeq >> 8) & 255}.${++ipSeq & 255}`;
async function jpost(base, p, body, headers) {
  const r = await fetch(base + p, { method: 'POST', headers: { 'Content-Type': 'application/json', ...(headers || {}) }, body: JSON.stringify(body || {}) });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
async function jget(base, p, headers) {
  const r = await fetch(base + p, { headers: headers || {} });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
async function makeTroll(base, email, name) {
  const r = await jpost(base, '/api/v1/trolls/signup', { email, name, consent: true, password: PW }, { 'X-Forwarded-For': freshIp() });
  assert.equal(r.status, 201, `signup ${name}`);
  const conf = await fetch(r.body.devConfirmUrl);
  const cookies = conf.headers.getSetCookie ? conf.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_troll='));
  const token = decodeURIComponent(cookie.split(';')[0].split('=')[1]);
  await conf.text();
  return { token, name, auth: { Authorization: `Bearer ${token}` } };
}
const png = (n) => { const b = Buffer.alloc(Math.max(n, 8)); b.write('\x89PNG\r\n\x1a\n', 0, 'latin1'); return b; };
async function enterRoom(base, t) {
  const r = await jpost(base, '/api/v1/meet/enter', { oath: true }, t.auth);
  assert.equal(r.status, 200, 'the oath opens the room');
}
async function masked(base, t, symbols) {
  await enterRoom(base, t);
  const up = await fetch(base + '/api/v1/meet/photo', { method: 'POST', headers: { ...t.auth, 'Content-Type': 'image/png' }, body: png(64) });
  assert.equal(up.status, 201, 'face accepted');
  const photo = await up.json();
  const r = await jpost(base, '/api/v1/meet/profile', { symbols, photoId: photo.id }, t.auth);
  assert.equal(r.status, 200, 'mask set');
  return photo.id;
}
async function keeperCookie(base, key) {
  const r = await fetch(base + '/api/v1/keepers/auth', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key }) });
  assert.equal(r.status, 200);
  const cookies = r.headers.getSetCookie ? r.headers.getSetCookie() : [];
  return { Cookie: cookies.find((c) => c.startsWith('macksie_keeper=')).split(';')[0] };
}

test('meet: the oath is the door, and it is logged', async () => {
  await withServer({}, async (base, dir) => {
    const t = await makeTroll(base, 'oath@example.com', 'Sworn');
    let r = await jget(base, '/api/v1/meet/cards', t.auth);
    assert.equal(r.status, 403, 'no oath, no room');
    assert.equal(r.body.oathRequired, true);
    r = await jpost(base, '/api/v1/meet/enter', { oath: false }, t.auth);
    assert.equal(r.status, 422, 'the oath must be sworn, not waved at');
    r = await jpost(base, '/api/v1/meet/enter', {}, t.auth);
    assert.equal(r.status, 422);
    await enterRoom(base, t);
    const meet = JSON.parse(fs.readFileSync(path.join(dir, 'meet.json'), 'utf8'));
    assert.equal(meet.oaths.length, 1, 'the oath is on the record');
    assert.equal(meet.oaths[0].name, 'Sworn');
    r = await jget(base, '/api/v1/meet/cards', t.auth);
    assert.equal(r.status, 200, 'inside, the room answers');
    const anon = await jget(base, '/api/v1/meet/cards');
    assert.equal(anon.status, 401, 'no key at all, no room');
  });
});

test('meet: a mask is three signs and one face — nothing else shows', async () => {
  await withServer({}, async (base) => {
    const a = await makeTroll(base, 'a@example.com', 'Mask One');
    const b = await makeTroll(base, 'b@example.com', 'Mask Two');
    await enterRoom(base, a);
    let r = await jpost(base, '/api/v1/meet/profile', { symbols: ['✶', '☾'], photoId: 'x' }, a.auth);
    assert.equal(r.status, 422, 'two signs are not a mask');
    r = await jpost(base, '/api/v1/meet/profile', { symbols: ['✶', '✶', '☾'], photoId: 'x' }, a.auth);
    assert.equal(r.status, 422, 'the three must differ');
    r = await jpost(base, '/api/v1/meet/profile', { symbols: ['✶', '☾', 'Z'], photoId: 'x' }, a.auth);
    assert.equal(r.status, 422, 'only the house signs speak');
    r = await jpost(base, '/api/v1/meet/profile', { symbols: ['✶', '☾', '☼'], photoId: 'not-mine' }, a.auth);
    assert.equal(r.status, 422, 'a face must be brought first');
    const bad = await fetch(base + '/api/v1/meet/photo', { method: 'POST', headers: { ...a.auth, 'Content-Type': 'image/png' }, body: Buffer.from('not a picture at all') });
    assert.equal(bad.status, 415, 'a face must be what it claims to be');
    await masked(base, a, ['✶', '☾', '❧']);
    await masked(base, b, ['⚒', '◎', 'ᚦ']);
    const cards = await jget(base, '/api/v1/meet/cards', b.auth);
    assert.equal(cards.body.cards.length, 1, 'one mask across the room');
    const card = cards.body.cards[0];
    assert.equal(card.name, 'Mask One');
    assert.deepEqual(card.symbols, ['✶', '☾', '❧']);
    assert.equal(card.photoBlurred, true, 'the face is blurred on the card');
    assert.ok(!('email' in card) && !('reputation' in card), 'nothing else about the troll shows');
    const own = await jget(base, '/api/v1/meet/cards', a.auth);
    assert.equal(own.body.cards.length, 1);
    assert.equal(own.body.cards[0].name, 'Mask Two', 'never your own mask');
  });
});

test('meet: only a match may write; the face clears at 33 each way; either side seals', async () => {
  await withServer({}, async (base) => {
    const a = await makeTroll(base, 'a@example.com', 'First');
    const b = await makeTroll(base, 'b@example.com', 'Second');
    await masked(base, a, ['✶', '☾', '❧']);
    await masked(base, b, ['⚒', '◎', 'ᚦ']);
    const bCard = (await jget(base, '/api/v1/meet/cards', a.auth)).body.cards[0];
    // no thread exists: writing is impossible, not merely impolite
    let r = await jpost(base, '/api/v1/meet/thread/send', { threadId: 'nope', text: 'hello?' }, a.auth);
    assert.equal(r.status, 404, 'no match, no writing');
    r = await jpost(base, '/api/v1/meet/like', { profileId: bCard.profileId }, a.auth);
    assert.equal(r.body.matched, false, 'one heart is not a match');
    const aCard = (await jget(base, '/api/v1/meet/cards', b.auth)).body.cards[0];
    r = await jpost(base, '/api/v1/meet/like', { profileId: aCard.profileId }, b.auth);
    assert.equal(r.body.matched, true, 'two hearts are');
    const threadId = r.body.threadId;
    assert.ok(threadId);
    // climb the ladder: 32 each way — still blurred
    for (let i = 0; i < 32; i++) {
      assert.equal((await jpost(base, '/api/v1/meet/thread/send', { threadId, text: `a${i}` }, a.auth)).status, 201);
      assert.equal((await jpost(base, '/api/v1/meet/thread/send', { threadId, text: `b${i}` }, b.auth)).status, 201);
    }
    let view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, a.auth);
    assert.equal(view.body.thread.counts.mine, 32);
    assert.equal(view.body.thread.photoClear, false, '32 is not 33');
    assert.equal(view.body.thread.partner.photoBlurred, true);
    await jpost(base, '/api/v1/meet/thread/send', { threadId, text: 'a32' }, a.auth);
    view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, a.auth);
    assert.equal(view.body.thread.photoClear, false, 'one side at 33 is not both');
    await jpost(base, '/api/v1/meet/thread/send', { threadId, text: 'b32' }, b.auth);
    view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, b.auth);
    assert.equal(view.body.thread.photoClear, true, '33 each way: the face clears');
    assert.equal(view.body.thread.partner.photoBlurred, false);
    assert.equal(view.body.messages.length, 66);
    // a stranger to the thread can neither read nor write it
    const c = await makeTroll(base, 'c@example.com', 'Third');
    await enterRoom(base, c);
    const peek = await jget(base, `/api/v1/meet/thread?id=${threadId}`, c.auth);
    assert.equal(peek.status, 404, 'the thread belongs to its two');
    // either side may end it; a sealed thread takes no more words
    r = await jpost(base, '/api/v1/meet/thread/end', { threadId }, b.auth);
    assert.equal(r.status, 200);
    r = await jpost(base, '/api/v1/meet/thread/send', { threadId, text: 'still here?' }, a.auth);
    assert.equal(r.status, 409, 'sealed is sealed');
  });
});

test('meet: reports go before the Table; three hide a mask; the court rules', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const knight = await keeperCookie(base, KNIGHT_KEY);
    const bad = await makeTroll(base, 'bad@example.com', 'Bad Mask');
    await masked(base, bad, ['💀', '⚔', '≋']);
    const reporters = [];
    for (let i = 0; i < 3; i++) {
      const t = await makeTroll(base, `r${i}@example.com`, `Lookout${i}`);
      await enterRoom(base, t);
      reporters.push(t);
    }
    const cardOf = async (t) => (await jget(base, '/api/v1/meet/cards', t.auth)).body.cards.find((c) => c.name === 'Bad Mask');
    let card = await cardOf(reporters[0]);
    assert.ok(card, 'the mask stands in the room');
    for (let i = 0; i < 2; i++) {
      const r = await jpost(base, '/api/v1/meet/report', { profileId: card.profileId, reason: 'harassment' }, reporters[i].auth);
      assert.equal(r.status, 200);
    }
    card = await cardOf(reporters[0]);
    assert.ok(card, 'two reports do not hide a mask');
    const dup = await jpost(base, '/api/v1/meet/report', { profileId: card.profileId, reason: 'harassment' }, reporters[0].auth);
    assert.equal(dup.status, 409, 'one troll, one open report on a mask');
    const third = await jpost(base, '/api/v1/meet/report', { profileId: card.profileId, reason: 'spam' }, reporters[2].auth);
    assert.equal(third.status, 200);
    card = await cardOf(reporters[0]);
    assert.ok(!card, 'three distinct reports hide the mask pending the Table');
    // the court sees all three, attributed to their masks
    let q = await jget(base, '/api/v1/keepers/queue', knight);
    assert.equal(q.body.meetReports.length, 3);
    assert.equal(q.body.meetReports[0].subjectName, 'Bad Mask');
    // the Table clears one: the count falls below three, the mask stands again
    const one = q.body.meetReports[0];
    let r = await jpost(base, '/api/v1/keepers/decide-meet', { reportId: one.id, action: 'clear' }, knight);
    assert.equal(r.status, 200);
    card = await cardOf(reporters[0]);
    assert.ok(card, 'cleared below three, the mask returns');
    // the Table seals another: the mask is hidden by the court's own word
    q = await jget(base, '/api/v1/keepers/queue', knight);
    const open = q.body.meetReports.find((x) => x.status === 'open');
    r = await jpost(base, '/api/v1/keepers/decide-meet', { reportId: open.id, action: 'seal' }, knight);
    assert.equal(r.status, 200);
    assert.equal(r.body.report.decidedBy, 'knight');
    card = await cardOf(reporters[0]);
    assert.ok(!card, 'sealed by the Table, the mask is gone from the room');
    const badState = await jget(base, '/api/v1/meet/state', bad.auth);
    assert.equal(badState.body.profile.hidden, true);
  });
});
