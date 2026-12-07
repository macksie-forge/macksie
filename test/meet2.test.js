'use strict';
/* MEET, COMPLETE (MEET-COURTING-PROPOSAL §§2–5) — the entrance half:
   the member pass (good / forged / expired), member identities apart
   from troll ids, the two shelves (courting / kindred) and same-shelf
   matching, voice messages in threads, rung 3 (video by two yeses),
   and rung 4 (names after three calls, shown only when revealed). */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const BRIDGE = 'lab-bridge-word';
const PW = 'under-the-bridge-9';

let portSeq = 44780;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-meet2-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test', MACKSIE_BRIDGE_SECRET: BRIDGE };
  delete env.SMTP_HOST;
  Object.assign(env, extraEnv || {});
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  try {
    for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    await fn(base, dir);
  } finally { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
}

/* Mint a member pass exactly as the Core does (§2): mkp1.<b64url
   payload>.<b64url HMAC-SHA256 over the literal note, bridge word>. */
function mintPass(member, opts = {}) {
  const now = Math.floor(Date.now() / 1000);
  const payload = { v: 1, member, bond: opts.bond !== undefined ? opts.bond : null, iat: now, exp: opts.exp !== undefined ? opts.exp : now + 900 };
  const body = Buffer.from(JSON.stringify(payload), 'utf8').toString('base64url');
  const seal = crypto.createHmac('sha256', opts.secret || BRIDGE).update(`mkp1.${body}`).digest('base64url');
  return `mkp1.${body}.${seal}`;
}
const passAuth = (pass) => ({ Authorization: `Bearer ${pass}` });

let ipSeq = 0;
const freshIp = () => `10.7.${(ipSeq >> 8) & 255}.${++ipSeq & 255}`;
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
const ogg = (n) => { const b = Buffer.alloc(Math.max(n || 64, 4)); b.write('OggS', 0, 'latin1'); return b; };

async function enterRoom(base, auth, extra) {
  const r = await jpost(base, '/api/v1/meet/enter', { oath: true, ...(extra || {}) }, auth);
  assert.equal(r.status, 200, 'the oath opens the room');
  return r;
}
async function masked(base, auth, symbols, mode) {
  const up = await fetch(base + '/api/v1/meet/photo', { method: 'POST', headers: { ...auth, 'Content-Type': 'image/png' }, body: png(64) });
  assert.equal(up.status, 201, 'face accepted');
  const photo = await up.json();
  const body = { symbols, photoId: photo.id };
  if (mode) body.mode = mode;
  const r = await jpost(base, '/api/v1/meet/profile', body, auth);
  assert.equal(r.status, 200, 'mask set');
  return r.body.profile;
}
/* Two masked callers who like each other into a thread. */
async function matchedPair(base, aAuth, bAuth) {
  const bCard = (await jget(base, '/api/v1/meet/cards', aAuth)).body.cards[0];
  assert.ok(bCard, 'a card stands across the room');
  let r = await jpost(base, '/api/v1/meet/like', { profileId: bCard.profileId }, aAuth);
  assert.equal(r.body.matched, false);
  const aCard = (await jget(base, '/api/v1/meet/cards', bAuth)).body.cards[0];
  r = await jpost(base, '/api/v1/meet/like', { profileId: aCard.profileId }, bAuth);
  assert.equal(r.body.matched, true, 'two hearts, one shelf: a match');
  return r.body.threadId;
}
async function fill(base, threadId, aAuth, bAuth, n) {
  for (let i = 0; i < n; i++) {
    assert.equal((await jpost(base, '/api/v1/meet/thread/send', { threadId, text: `a${i}` }, aAuth)).status, 201);
    assert.equal((await jpost(base, '/api/v1/meet/thread/send', { threadId, text: `b${i}` }, bAuth)).status, 201);
  }
}

test('meet pass: a good pass opens the room as member:<name>; forged and expired passes are refused', async () => {
  await withServer({}, async (base, dir) => {
    const pass = mintPass('ada');
    // no oath yet: the room asks, as it does for trolls
    let r = await jget(base, '/api/v1/meet/cards', passAuth(pass));
    assert.equal(r.status, 403);
    assert.equal(r.body.oathRequired, true);
    // the pass may also ride in the enter body
    r = await jpost(base, '/api/v1/meet/enter', { oath: true, pass });
    assert.equal(r.status, 200);
    assert.equal(r.body.kind, 'member');
    const meet = JSON.parse(fs.readFileSync(path.join(dir, 'meet.json'), 'utf8'));
    assert.equal(meet.oaths[0].id, 'member:ada', 'the member oath is logged under the member identity');
    r = await jget(base, '/api/v1/meet/state', passAuth(pass));
    assert.equal(r.status, 200);
    assert.equal(r.body.kind, 'member');
    assert.equal(r.body.entered, true);
    // forged: sealed under another word
    const forged = mintPass('ada', { secret: 'not-the-bridge-word' });
    r = await jget(base, '/api/v1/meet/state', passAuth(forged));
    assert.equal(r.status, 401, 'a forged seal does not open the room');
    // forged: a payload swapped under a real seal
    const good = mintPass('ada');
    const swappedBody = Buffer.from(JSON.stringify({ v: 1, member: 'mallory', bond: null, iat: 1, exp: 9999999999 }), 'utf8').toString('base64url');
    const swapped = `mkp1.${swappedBody}.${good.split('.')[2]}`;
    r = await jget(base, '/api/v1/meet/state', passAuth(swapped));
    assert.equal(r.status, 401, 'a swapped payload does not open the room');
    // expired: honestly sealed, honestly over
    const expired = mintPass('ada', { exp: Math.floor(Date.now() / 1000) - 60 });
    r = await jpost(base, '/api/v1/meet/enter', { oath: true }, passAuth(expired));
    assert.equal(r.status, 401, 'an expired pass does not open the room');
    // wrong version
    const v2Body = Buffer.from(JSON.stringify({ v: 2, member: 'ada', bond: null, iat: 1, exp: 9999999999 }), 'utf8').toString('base64url');
    const v2Seal = crypto.createHmac('sha256', BRIDGE).update(`mkp1.${v2Body}`).digest('base64url');
    r = await jget(base, '/api/v1/meet/state', passAuth(`mkp1.${v2Body}.${v2Seal}`));
    assert.equal(r.status, 401, 'only v=1 passes open the room');
  });
});

test('meet pass: with no bridge word in the house, no pass opens the room', async () => {
  await withServer({ MACKSIE_BRIDGE_SECRET: '' }, async (base) => {
    const r = await jget(base, '/api/v1/meet/state', passAuth(mintPass('ada')));
    assert.equal(r.status, 401);
  });
});

test('meet modes: member and troll records stay apart; shelves are separate; the bond badge rides the card', async () => {
  await withServer({}, async (base) => {
    const troll = await makeTroll(base, 't@example.com', 'Bridge Troll');
    await enterRoom(base, troll.auth);
    await masked(base, troll.auth, ['✶', '☾', '❧']); // no mode given: courting, as v1 was
    const adaPass = mintPass('ada', { bond: { with: 'knight', state: 'courting' } });
    await enterRoom(base, passAuth(adaPass));
    const adaProfile = await masked(base, passAuth(adaPass), ['⚒', '◎', 'ᚦ'], 'kindred');
    assert.equal(adaProfile.mode, 'kindred');
    assert.deepEqual(adaProfile.bond, { with: 'knight', state: 'courting' }, 'the pass bond snapshot lands on the member profile');
    // the troll stands on the courting shelf: ada's kindred card is not there
    let cards = await jget(base, '/api/v1/meet/cards', troll.auth);
    assert.equal(cards.body.mode, 'courting');
    assert.equal(cards.body.cards.length, 0, 'the kindred shelf is not the courting shelf');
    // a caller with no mask yet browses the shelf they ask for
    const newTroll = await makeTroll(base, 'n@example.com', 'New Mask');
    await enterRoom(base, newTroll.auth);
    cards = await jget(base, '/api/v1/meet/cards?mode=kindred', newTroll.auth);
    assert.equal(cards.body.cards.length, 1);
    const card = cards.body.cards[0];
    assert.equal(card.mode, 'kindred');
    assert.equal(card.member, true);
    assert.equal(card.name, 'ᚦ', "a member's account name is not the room's to show");
    assert.deepEqual(card.bond, { with: 'knight', state: 'courting' }, 'the bond badge stands on the card, in the open');
    // ada, on the kindred shelf, sees the courting troll not at all
    cards = await jget(base, '/api/v1/meet/cards', passAuth(adaPass));
    assert.equal(cards.body.cards.length, 0);
    // the member's own state is hers, apart from every troll record
    const st = await jget(base, '/api/v1/meet/state', passAuth(adaPass));
    assert.equal(st.body.profile.mode, 'kindred');
    const trollState = await jget(base, '/api/v1/meet/state', troll.auth);
    assert.equal(trollState.body.profile.mode, 'courting', 'an old profile reads as courting');
  });
});

test('meet modes: a heart across shelves is recorded but can never match; the same shelf can', async () => {
  await withServer({}, async (base) => {
    const a = await makeTroll(base, 'a@example.com', 'Courting One');
    const b = await makeTroll(base, 'b@example.com', 'Kindred One');
    await enterRoom(base, a.auth); await enterRoom(base, b.auth);
    await masked(base, a.auth, ['✶', '☾', '❧'], 'courting');
    await masked(base, b.auth, ['⚒', '◎', 'ᚦ'], 'kindred');
    // find each other's profile ids from the store-facing shelves of a third mask
    const scout = await makeTroll(base, 's@example.com', 'Scout');
    await enterRoom(base, scout.auth);
    const kindredCard = (await jget(base, '/api/v1/meet/cards?mode=kindred', scout.auth)).body.cards[0];
    const courtingCard = (await jget(base, '/api/v1/meet/cards?mode=courting', scout.auth)).body.cards[0];
    let r = await jpost(base, '/api/v1/meet/like', { profileId: kindredCard.profileId }, a.auth);
    assert.equal(r.body.matched, false);
    r = await jpost(base, '/api/v1/meet/like', { profileId: courtingCard.profileId }, b.auth);
    assert.equal(r.body.matched, false, 'two hearts across shelves: no match, ever');
    assert.equal(r.body.threadId, null);
    const threads = await jget(base, '/api/v1/meet/threads', a.auth);
    assert.equal(threads.body.threads.length, 0, 'no thread was made');
    // b moves to the courting shelf; the standing hearts now complete
    const st = await jget(base, '/api/v1/meet/state', b.auth);
    r = await jpost(base, '/api/v1/meet/profile', { symbols: ['⚒', '◎', 'ᚦ'], photoId: st.body.profile.photoId, mode: 'courting' }, b.auth);
    assert.equal(r.status, 200);
    r = await jpost(base, '/api/v1/meet/like', { profileId: courtingCard.profileId }, b.auth);
    assert.equal(r.body.matched, true, 'same shelf at the second heart: a match');
    assert.ok(r.body.threadId);
  });
});

test('meet voice: a voice rides the thread, counts toward the 33, and is served to its two only', async () => {
  await withServer({}, async (base) => {
    const a = await makeTroll(base, 'a@example.com', 'Voice One');
    const b = await makeTroll(base, 'b@example.com', 'Voice Two');
    await enterRoom(base, a.auth); await enterRoom(base, b.auth);
    await masked(base, a.auth, ['✶', '☾', '❧']);
    await masked(base, b.auth, ['⚒', '◎', 'ᚦ']);
    const threadId = await matchedPair(base, a.auth, b.auth);
    // bad bytes are refused; a lie about the kind is refused
    let up = await fetch(base + `/api/v1/meet/thread/voice?thread=${threadId}`, { method: 'POST', headers: { ...a.auth, 'Content-Type': 'audio/ogg' }, body: Buffer.from('not a sound at all') });
    assert.equal(up.status, 415, 'magic bytes or nothing');
    up = await fetch(base + `/api/v1/meet/thread/voice?thread=${threadId}`, { method: 'POST', headers: { ...a.auth, 'Content-Type': 'audio/mpeg' }, body: ogg() });
    assert.equal(up.status, 415, 'the sound must be what it claims to be');
    // too large is refused
    up = await fetch(base + `/api/v1/meet/thread/voice?thread=${threadId}`, { method: 'POST', headers: { ...a.auth, 'Content-Type': 'audio/ogg' }, body: ogg(3 * 1024 * 1024 + 16) });
    assert.equal(up.status, 413, 'a voice is 3 MB at most');
    // a true voice lands, and reads back as a voice, never as bytes
    up = await fetch(base + `/api/v1/meet/thread/voice?thread=${threadId}`, { method: 'POST', headers: { ...a.auth, 'Content-Type': 'audio/ogg' }, body: ogg() });
    assert.equal(up.status, 201);
    const voice = await up.json();
    let view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, b.auth);
    const vm = view.body.messages.find((m) => m.kind === 'voice');
    assert.ok(vm, 'the voice stands in the thread');
    assert.equal(vm.media, voice.media);
    assert.equal(vm.mime, 'audio/ogg');
    assert.equal(vm.text, null);
    // its bytes are served to the other side of the thread…
    let got = await fetch(base + `/api/v1/meet/thread/media?id=${voice.media}`, { headers: b.auth });
    assert.equal(got.status, 200);
    assert.equal(got.headers.get('content-type'), 'audio/ogg');
    assert.equal((await got.arrayBuffer()).byteLength, 64);
    // …and to no one else
    const c = await makeTroll(base, 'c@example.com', 'Voice Three');
    await enterRoom(base, c.auth);
    got = await fetch(base + `/api/v1/meet/thread/media?id=${voice.media}`, { headers: c.auth });
    assert.equal(got.status, 404, 'a voice belongs to its two');
    got = await fetch(base + `/api/v1/meet/thread/media?id=${voice.media}`);
    assert.equal(got.status, 401, 'no key, no voice');
    // the voice counts toward the 33 exactly as text: 1 voice + 32 texts each way clears the faces
    await fill(base, threadId, a.auth, b.auth, 32);
    up = await fetch(base + `/api/v1/meet/thread/voice?thread=${threadId}`, { method: 'POST', headers: { ...b.auth, 'Content-Type': 'audio/ogg' }, body: ogg() });
    assert.equal(up.status, 201);
    view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, a.auth);
    assert.equal(view.body.thread.counts.mine, 33);
    assert.equal(view.body.thread.counts.theirs, 33);
    assert.equal(view.body.thread.photoClear, true, 'a voice is more sustained, not less');
    // a sealed thread takes no voice either
    await jpost(base, '/api/v1/meet/thread/end', { threadId }, a.auth);
    up = await fetch(base + `/api/v1/meet/thread/voice?thread=${threadId}`, { method: 'POST', headers: { ...a.auth, 'Content-Type': 'audio/ogg' }, body: ogg() });
    assert.equal(up.status, 409, 'sealed is sealed, for voice too');
  });
});

test('meet rung 3: video waits for clear faces, opens on two yeses, and closes when a yes is taken back', async () => {
  await withServer({}, async (base) => {
    const a = await makeTroll(base, 'a@example.com', 'Rung One');
    const b = await makeTroll(base, 'b@example.com', 'Rung Two');
    await enterRoom(base, a.auth); await enterRoom(base, b.auth);
    await masked(base, a.auth, ['✶', '☾', '❧']);
    await masked(base, b.auth, ['⚒', '◎', 'ᚦ']);
    const threadId = await matchedPair(base, a.auth, b.auth);
    let r = await jpost(base, '/api/v1/meet/thread/video', { thread: threadId, yes: true }, a.auth);
    assert.equal(r.status, 422, 'video before the faces clear is refused, in plain words');
    assert.match(r.body.error, /faces clear/);
    await fill(base, threadId, a.auth, b.auth, 33);
    r = await jpost(base, '/api/v1/meet/thread/video', { thread: threadId, yes: true }, a.auth);
    assert.equal(r.status, 200);
    assert.equal(r.body.thread.video.open, false, 'one yes is not two');
    assert.equal(r.body.thread.video.mine, true);
    r = await jpost(base, '/api/v1/meet/thread/video', { thread: threadId, yes: true }, b.auth);
    assert.equal(r.body.thread.video.open, true, 'two yeses open the rung');
    assert.equal(r.body.thread.videoNote, 'Video calls need both people as members. Your yeses are kept.', 'a troll pair is told the honest limit');
    r = await jpost(base, '/api/v1/meet/thread/video', { thread: threadId, yes: false }, a.auth);
    assert.equal(r.body.thread.video.open, false, 'a yes taken back closes the rung');
    const view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, b.auth);
    assert.equal(view.body.thread.video.theirs, false);
    assert.equal(view.body.thread.video.mine, true, "the other side's yes still stands");
  });
});

test('meet rung 4: calls count once per call id; names open at three; a name shows only when its owner reveals it', async () => {
  await withServer({}, async (base) => {
    const adaPass = mintPass('ada');
    const bobPass = mintPass('bob');
    await enterRoom(base, passAuth(adaPass)); await enterRoom(base, passAuth(bobPass));
    await masked(base, passAuth(adaPass), ['✶', '☾', '❧']);
    await masked(base, passAuth(bobPass), ['⚒', '◎', 'ᚦ']);
    const threadId = await matchedPair(base, passAuth(adaPass), passAuth(bobPass));
    // before any reveal, the other side's name is not in the room
    let view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, passAuth(adaPass));
    assert.equal(view.body.thread.partner.name, 'ᚦ');
    assert.equal(view.body.thread.partner.revealedName, null);
    assert.equal(view.body.thread.names.open, false);
    // reveal before three calls is refused
    let r = await jpost(base, '/api/v1/meet/thread/reveal', { thread: threadId }, passAuth(adaPass));
    assert.equal(r.status, 422);
    assert.match(r.body.error, /three video calls/);
    // a call id counts once, from either side
    r = await jpost(base, '/api/v1/meet/thread/call-done', { thread: threadId, callId: 'call-1' }, passAuth(adaPass));
    assert.equal(r.body.counted, true);
    assert.equal(r.body.videoCalls, 1);
    r = await jpost(base, '/api/v1/meet/thread/call-done', { thread: threadId, callId: 'call-1' }, passAuth(bobPass));
    assert.equal(r.body.counted, false, 'the same call, reported by the other side, is still one call');
    assert.equal(r.body.videoCalls, 1);
    r = await jpost(base, '/api/v1/meet/thread/call-done', { thread: threadId, callId: 'call-1' }, passAuth(adaPass));
    assert.equal(r.body.videoCalls, 1, 'and again: still one');
    await jpost(base, '/api/v1/meet/thread/call-done', { thread: threadId, callId: 'call-2' }, passAuth(bobPass));
    r = await jpost(base, '/api/v1/meet/thread/call-done', { thread: threadId, callId: 'call-3' }, passAuth(adaPass));
    assert.equal(r.body.videoCalls, 3);
    assert.equal(r.body.thread.names.open, true);
    // ada reveals: bob sees her name; bob has not revealed, so ada still sees no name
    r = await jpost(base, '/api/v1/meet/thread/reveal', { thread: threadId }, passAuth(adaPass));
    assert.equal(r.status, 200);
    assert.equal(r.body.thread.names.mine, true);
    view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, passAuth(bobPass));
    assert.equal(view.body.thread.partner.revealedName, 'ada', 'a revealed member name is the account name');
    view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, passAuth(adaPass));
    assert.equal(view.body.thread.partner.revealedName, null, 'an unrevealed name stays unrevealed');
    r = await jpost(base, '/api/v1/meet/thread/reveal', { thread: threadId }, passAuth(bobPass));
    assert.equal(r.status, 200);
    view = await jget(base, `/api/v1/meet/thread?id=${threadId}`, passAuth(adaPass));
    assert.equal(view.body.thread.partner.revealedName, 'bob', 'both revealed: names known');
    // a stranger can neither report calls nor reveal into the thread
    const evePass = mintPass('eve');
    await enterRoom(base, passAuth(evePass));
    r = await jpost(base, '/api/v1/meet/thread/call-done', { thread: threadId, callId: 'call-x' }, passAuth(evePass));
    assert.equal(r.status, 404);
    r = await jpost(base, '/api/v1/meet/thread/reveal', { thread: threadId }, passAuth(evePass));
    assert.equal(r.status, 404);
  });
});
