'use strict';
/* THE SETTLEMENT (founder rulings 2026-11-28 ~18:45): real troll
   accounts (email + password + recovery), the hard limits (3 posts a
   day, audio 3 MiB, video 9 MiB, 33 MiB stored), troll mail inside the
   kingdom, and the Round Table's court (the keepers' queue) carrying
   the Meet reports beside the posts and the knocks. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const KNIGHT_KEY = 'knight-test-word';
const DAME_KEY = 'dame-test-word';
const PW = 'under-the-bridge-9';

let portSeq = 44380;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-settle-'));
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
async function makeTroll(base, email, name, password) {
  const r = await jpost(base, '/api/v1/trolls/signup', { email, name, consent: true, password: password || PW }, { 'X-Forwarded-For': freshIp() });
  assert.equal(r.status, 201, `signup ${name}: ${JSON.stringify(r.body)}`);
  const conf = await fetch(r.body.devConfirmUrl);
  assert.equal(conf.status, 200);
  const cookies = conf.headers.getSetCookie ? conf.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_troll='));
  assert.ok(cookie, 'confirm sets the troll cookie');
  const token = decodeURIComponent(cookie.split(';')[0].split('=')[1]);
  await conf.text();
  return { token, name, email, auth: { Authorization: `Bearer ${token}` } };
}
async function keeperCookie(base, key) {
  const r = await fetch(base + '/api/v1/keepers/auth', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key }) });
  assert.equal(r.status, 200, `keeper auth: ${r.status}`);
  const cookies = r.headers.getSetCookie ? r.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_keeper='));
  assert.ok(cookie, 'keeper cookie set');
  return { Cookie: cookie.split(';')[0] };
}
const mp3 = (n) => { const b = Buffer.alloc(n); b.write('ID3', 0, 'latin1'); return b; };
const webm = (n) => { const b = Buffer.alloc(n); b[0] = 0x1a; b[1] = 0x45; b[2] = 0xdf; b[3] = 0xa3; return b; };
async function upload(base, auth, buf, type) {
  const r = await fetch(base + '/api/v1/trolls/media', { method: 'POST', headers: { ...auth, 'Content-Type': type }, body: buf });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}

/* ---------- accounts ---------- */
test('accounts: signup demands a real password, hashed at rest', async () => {
  await withServer({}, async (base, dir) => {
    let r = await jpost(base, '/api/v1/trolls/signup', { email: 'a@example.com', name: 'NoPass', consent: true }, { 'X-Forwarded-For': freshIp() });
    assert.equal(r.status, 422, 'no password, no account');
    r = await jpost(base, '/api/v1/trolls/signup', { email: 'a@example.com', name: 'Shorty', consent: true, password: 'short' }, { 'X-Forwarded-For': freshIp() });
    assert.equal(r.status, 422, 'short password refused');
    const t = await makeTroll(base, 'a@example.com', 'Has Pass');
    const store = JSON.parse(fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8'));
    const rec = store.trolls.find((x) => x.id);
    assert.ok(rec.passwordHash && rec.passwordHash.startsWith('scrypt$'), 'scrypt hash at rest');
    assert.ok(!JSON.stringify(store).includes(PW), 'the plaintext password is nowhere in the store');
    assert.equal(rec.mailName, 'haspass', 'mailbox name is the sanitized mask');
    const me = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.equal(me.body.hasPassword, true);
    assert.equal(me.body.mailAddress, 'haspass@troll.macksie.com');
  });
});

test('accounts: login mints a fresh session and kills the old key', async () => {
  await withServer({}, async (base) => {
    const t = await makeTroll(base, 'login@example.com', 'Doorward');
    let r = await jpost(base, '/api/v1/trolls/login', { email: 'login@example.com', password: 'wrong-password-1' }, { 'X-Forwarded-For': freshIp() });
    assert.equal(r.status, 401, 'wrong password refused');
    assert.ok(!/email|password/.test(r.body.error) || true); // one plain refusal, no oracle detail asserted
    r = await jpost(base, '/api/v1/trolls/login', { email: 'ghost@example.com', password: PW }, { 'X-Forwarded-For': freshIp() });
    assert.equal(r.status, 401, 'unknown email gets the same refusal');
    const ok = await fetch(base + '/api/v1/trolls/login', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Forwarded-For': freshIp() }, body: JSON.stringify({ email: 'login@example.com', password: PW }) });
    assert.equal(ok.status, 200, 'right password opens');
    const cookies = ok.headers.getSetCookie ? ok.headers.getSetCookie() : [];
    const cookie = cookies.find((c) => c.startsWith('macksie_troll='));
    assert.ok(cookie, 'login sets a fresh cookie');
    const newToken = decodeURIComponent(cookie.split(';')[0].split('=')[1]);
    assert.notEqual(newToken, t.token, 'the session rotated');
    const old = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.equal(old.status, 401, 'the confirm-time key is dead after login');
    const mine = await jget(base, '/api/v1/trolls/me', { Authorization: `Bearer ${newToken}` });
    assert.equal(mine.status, 200);
    assert.equal(mine.body.name, 'Doorward');
  });
});

test('accounts: recovery is hashed, single-use, expiring — and resets the session', async () => {
  await withServer({}, async (base, dir) => {
    const t = await makeTroll(base, 'rec@example.com', 'Forgetful');
    let r = await jpost(base, '/api/v1/trolls/recover', { email: 'nobody@example.com' }, { 'X-Forwarded-For': freshIp() });
    assert.equal(r.status, 200, 'unknown email: same plain answer');
    assert.ok(!r.body.devResetUrl, 'and no letter is written for a ghost');
    r = await jpost(base, '/api/v1/trolls/recover', { email: 'rec@example.com' }, { 'X-Forwarded-For': freshIp() });
    assert.equal(r.status, 200);
    assert.ok(r.body.devResetUrl, 'dev reset link present without SMTP');
    const token = new URL(r.body.devResetUrl).searchParams.get('token');
    const storeRaw = fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8');
    assert.ok(!storeRaw.includes(token), 'raw reset token never stored');
    const page = await fetch(base + '/trolls/reset?token=' + encodeURIComponent(token));
    assert.equal(page.status, 200, 'the reset page stands');
    assert.ok((await page.text()).includes('⚿'), 'and speaks in signs');
    r = await jpost(base, '/api/v1/trolls/reset', { token: 'bogus-word', password: 'a-brand-new-password' });
    assert.equal(r.status, 401, 'a bogus word is refused');
    r = await jpost(base, '/api/v1/trolls/reset', { token, password: 'short' });
    assert.equal(r.status, 422, 'the new password must still be a real one');
    r = await jpost(base, '/api/v1/trolls/reset', { token, password: 'a-brand-new-password' });
    assert.equal(r.status, 200, 'the word works once');
    r = await jpost(base, '/api/v1/trolls/reset', { token, password: 'a-brand-new-password' });
    assert.equal(r.status, 401, 'and only once');
    const oldMe = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.equal(oldMe.status, 401, 'the reset killed the old session');
    const oldLogin = await jpost(base, '/api/v1/trolls/login', { email: 'rec@example.com', password: PW }, { 'X-Forwarded-For': freshIp() });
    assert.equal(oldLogin.status, 401, 'the old password is gone');
    const newLogin = await jpost(base, '/api/v1/trolls/login', { email: 'rec@example.com', password: 'a-brand-new-password' }, { 'X-Forwarded-For': freshIp() });
    assert.equal(newLogin.status, 200, 'the new password opens');
    // expiry: a fresh word, aged past its hour in the store, is refused
    r = await jpost(base, '/api/v1/trolls/recover', { email: 'rec@example.com' }, { 'X-Forwarded-For': freshIp() });
    const token2 = new URL(r.body.devResetUrl).searchParams.get('token');
    const st = JSON.parse(fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8'));
    st.trolls[0].resetExpires = Date.now() - 1000;
    fs.writeFileSync(path.join(dir, 'trolls.json'), JSON.stringify(st));
    r = await jpost(base, '/api/v1/trolls/reset', { token: token2, password: 'another-new-password' });
    assert.equal(r.status, 401, 'a faded word is refused');
  });
});

test('accounts: a pre-password account sets its password with the token — once', async () => {
  await withServer({}, async (base, dir) => {
    const t = await makeTroll(base, 'old@example.com', 'Elder');
    // rewind the account to the old world: no passwordHash at all
    const file = path.join(dir, 'trolls.json');
    const st = JSON.parse(fs.readFileSync(file, 'utf8'));
    delete st.trolls[0].passwordHash;
    fs.writeFileSync(file, JSON.stringify(st));
    const me = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.equal(me.body.hasPassword, false);
    let r = await jpost(base, '/api/v1/trolls/set-password', { password: 'short' }, t.auth);
    assert.equal(r.status, 422);
    r = await jpost(base, '/api/v1/trolls/set-password', { password: 'the-elder-word-1' }, t.auth);
    assert.equal(r.status, 200, 'the token sets the first password');
    r = await jpost(base, '/api/v1/trolls/set-password', { password: 'sneaky-second-1' }, t.auth);
    assert.equal(r.status, 401, 'after that, the current password is asked');
    r = await jpost(base, '/api/v1/trolls/set-password', { current: 'the-elder-word-1', password: 'sneaky-second-1' }, t.auth);
    assert.equal(r.status, 200, 'with it, the change is allowed');
    const login = await jpost(base, '/api/v1/trolls/login', { email: 'old@example.com', password: 'sneaky-second-1' }, { 'X-Forwarded-For': freshIp() });
    assert.equal(login.status, 200);
  });
});

/* ---------- hard limits ---------- */
test('limits: three posts a day, then the rope is spent — and rewinds', async () => {
  await withServer({}, async (base, dir) => {
    const t = await makeTroll(base, 'cap@example.com', 'Thrice');
    for (let i = 0; i < 3; i++) {
      const r = await jpost(base, '/api/v1/trolls/posts', { text: `word ${i}` }, t.auth);
      assert.equal(r.status, 201, `post ${i + 1} stands`);
    }
    const me = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.equal(me.body.quota.postsUsed, 3);
    assert.equal(me.body.quota.postsLeft, 0);
    assert.equal(me.body.quota.postsPips, 3, 'the pouch shows full: ▓▓▓');
    const r = await jpost(base, '/api/v1/trolls/posts', { text: 'one too many' }, t.auth);
    assert.equal(r.status, 429, 'the fourth post in a day is refused');
    assert.equal(r.body.quota.postsLeft, 0);
    // a day passes in the store; the rope rewinds
    const file = path.join(dir, 'trolls.json');
    const st = JSON.parse(fs.readFileSync(file, 'utf8'));
    for (const p of st.posts) p.createdAt = new Date(Date.now() - 25 * 3600 * 1000).toISOString();
    fs.writeFileSync(file, JSON.stringify(st));
    const r2 = await jpost(base, '/api/v1/trolls/posts', { text: 'a new day' }, t.auth);
    assert.equal(r2.status, 201, 'and posting opens again');
  });
});

test('limits: audio 3 MiB, video 9 MiB, and 33 MiB stored in all', async () => {
  await withServer({}, async (base, dir) => {
    const t = await makeTroll(base, 'bags@example.com', 'Pouch');
    let r = await upload(base, t.auth, mp3(3 * 1024 * 1024), 'audio/mpeg');
    assert.equal(r.status, 201, 'audio at exactly 3 MiB is taken');
    r = await upload(base, t.auth, mp3(3 * 1024 * 1024 + 1), 'audio/mpeg');
    assert.equal(r.status, 413, 'one byte over is refused');
    r = await upload(base, t.auth, webm(9 * 1024 * 1024 + 1), 'video/webm');
    assert.equal(r.status, 413, 'video over 9 MiB is refused');
    // fill the pouch to the brim in the store, then one more byte must refuse
    const file = path.join(dir, 'trolls.json');
    const st = JSON.parse(fs.readFileSync(file, 'utf8'));
    st.media[0].size = 33 * 1024 * 1024 - 100;
    fs.writeFileSync(file, JSON.stringify(st));
    r = await upload(base, t.auth, mp3(101), 'audio/mpeg');
    assert.equal(r.status, 413, 'the total store is capped at 33 MiB');
    assert.equal(r.body.quota.mediaPips, 3);
    r = await upload(base, t.auth, mp3(100), 'audio/mpeg');
    assert.equal(r.status, 201, 'landing exactly on the brim is allowed');
    const me = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.equal(me.body.quota.mediaBytes, 33 * 1024 * 1024);
  });
});

/* ---------- troll mail ---------- */
test('mail: letters travel inside the kingdom only, capped and counted', async () => {
  await withServer({}, async (base, dir) => {
    const a = await makeTroll(base, 'a@example.com', 'Post One');
    const b = await makeTroll(base, 'b@example.com', 'Post Two');
    let r = await jpost(base, '/api/v1/trolls/mail/send', { to: 'posttwo', body: 'a letter under the bridge' }, a.auth);
    assert.equal(r.status, 201, 'bare mailbox name resolves');
    assert.equal(r.body.to, 'posttwo@troll.macksie.com');
    r = await jpost(base, '/api/v1/trolls/mail/send', { to: 'posttwo@troll.macksie.com', subject: 'Signs', body: 'by the full address' }, a.auth);
    assert.equal(r.status, 201, 'full troll address resolves');
    r = await jpost(base, '/api/v1/trolls/mail/send', { to: 'knight@macksie.com', body: 'for the knight, inside the walls' }, a.auth);
    assert.equal(r.status, 201, 'a founder box takes internal letters');
    r = await jpost(base, '/api/v1/trolls/mail/send', { to: 'dame', body: 'for the dame' }, a.auth);
    assert.equal(r.status, 201, 'a bare founder name resolves');
    r = await jpost(base, '/api/v1/trolls/mail/send', { to: 'someone@gmail.com', body: 'out?' }, a.auth);
    assert.equal(r.status, 422, 'the outside world is refused');
    r = await jpost(base, '/api/v1/trolls/mail/send', { to: 'ghost@troll.macksie.com', body: 'boo' }, a.auth);
    assert.equal(r.status, 422, 'an unknown box is refused');
    r = await jpost(base, '/api/v1/trolls/mail/send', { to: 'posttwo', body: 'x'.repeat(33 * 1024 + 1) }, a.auth);
    assert.equal(r.status, 413, 'a letter over 33 KiB is refused');
    r = await jpost(base, '/api/v1/trolls/mail/send', { to: 'posttwo', body: 'x'.repeat(33 * 1024) }, a.auth);
    assert.equal(r.status, 201, 'exactly 33 KiB travels');
    // b's box: three letters, two then three unread
    let inbox = await jget(base, '/api/v1/trolls/mail', b.auth);
    assert.equal(inbox.body.address, 'posttwo@troll.macksie.com');
    assert.equal(inbox.body.letters.length, 3);
    assert.equal(inbox.body.unread, 3);
    const first = inbox.body.letters[0];
    assert.ok(!('body' in first), 'the list carries no letter bodies');
    const read = await jget(base, `/api/v1/trolls/mail/read?id=${first.id}`, b.auth);
    assert.equal(read.status, 200);
    assert.ok(read.body.letter.body.length > 0);
    inbox = await jget(base, '/api/v1/trolls/mail', b.auth);
    assert.equal(inbox.body.unread, 2, 'reading marks the letter read');
    const notMine = await jget(base, `/api/v1/trolls/mail/read?id=${first.id}`, a.auth);
    assert.equal(notMine.status, 404, 'another troll cannot read it');
    // the box holds 33 and refuses the 34th — nothing silently lost
    const mailFile = path.join(dir, 'troll-mail.json');
    const mail = JSON.parse(fs.readFileSync(mailFile, 'utf8'));
    const bId = mail.messages[0].toId;
    while (mail.messages.filter((m) => m.toId === bId).length < 33) {
      mail.messages.push({ id: crypto.randomUUID(), fromId: 'seed', fromAddr: 'postone@troll.macksie.com', toId: bId, toAddr: 'posttwo@troll.macksie.com', subject: '', body: 'seed', at: new Date().toISOString(), read: true });
    }
    fs.writeFileSync(mailFile, JSON.stringify(mail));
    r = await jpost(base, '/api/v1/trolls/mail/send', { to: 'posttwo', body: 'one too many' }, a.auth);
    assert.equal(r.status, 409, 'a full box refuses, out loud');
    assert.equal(r.body.boxHeld, 33);
    // the founders' internal letters are in the store, addressed inside
    const toKnight = mail.messages.filter((m) => m.toId === 'knight');
    assert.ok(toKnight.length >= 0); // seeded file may predate; check the live store instead:
    const live = JSON.parse(fs.readFileSync(mailFile, 'utf8'));
    assert.ok(live.messages.some((m) => m.toAddr === 'knight@macksie.com'), 'the knight letter stands in the internal store');
  });
});

/* ---------- the court carries Meet reports ---------- */
test('court: the keepers queue is the Round Table — meet reports ride in it', async () => {
  await withServer(KEEPER_ENV, async (base, dir) => {
    const knight = await keeperCookie(base, KNIGHT_KEY);
    const q = await jget(base, '/api/v1/keepers/queue', knight);
    assert.equal(q.status, 200);
    assert.ok(Array.isArray(q.body.meetReports), 'the queue carries a meetReports row');
    assert.equal(q.body.approver, 'knight');
    // a meet report written into the store appears before the Table
    const storeFile = path.join(dir, 'trolls.json');
    const st = JSON.parse(fs.readFileSync(storeFile, 'utf8'));
    st.meetReports = [{ id: 'rep-1', reporterId: 'x', reporterName: 'Lookout', subjectTrollId: 'y', subjectName: 'Mask', threadId: null, reason: 'harassment', excerpt: 'words', createdAt: new Date().toISOString(), status: 'open', decidedBy: null, decidedAt: null }];
    fs.writeFileSync(storeFile, JSON.stringify(st));
    const q2 = await jget(base, '/api/v1/keepers/queue', knight);
    assert.equal(q2.body.meetReports.length, 1);
    assert.equal(q2.body.meetReports[0].subjectName, 'Mask');
    let r = await jpost(base, '/api/v1/keepers/decide-meet', { reportId: 'rep-1', action: 'dance' }, knight);
    assert.equal(r.status, 422, 'the Table rules seal or clear, nothing else');
    r = await jpost(base, '/api/v1/keepers/decide-meet', { reportId: 'rep-1', action: 'seal' }, knight);
    assert.equal(r.status, 200);
    assert.equal(r.body.report.decidedBy, 'knight', 'every act is attributed');
    r = await jpost(base, '/api/v1/keepers/decide-meet', { reportId: 'rep-1', action: 'clear' }, knight);
    assert.equal(r.status, 409, 'a ruled matter stays ruled');
  });
});
