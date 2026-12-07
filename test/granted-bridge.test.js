'use strict';
/* THE GRANTED BRIDGE (2026-11-28): at a grant, the Table's court mints
   a CLAIM — a sealed note the troll carries through the door. The
   payload rides in the open (mask, standing, granter, expiry); the
   seal is HMAC-SHA256 under the bridge word; only the token's
   SHA-256 rests in claims.json; the troll is shown the token exactly
   once. The Core's half (verify + spend) is proven in the Core's own
   suite and the cross-stack E2E; here the entrance half stands on
   its own: minting, the one reveal, revocation, resolution, fading,
   and the honest no-word-no-claim seam. */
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
const BRIDGE_WORD = 'bridge-word-for-tests-33';

let portSeq = 44580;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-bridge-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  delete env.MACKSIE_BRIDGE_SECRET;
  Object.assign(env, extraEnv || {});
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  try {
    for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    await fn(base, dir);
  } finally { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
}
const KEEPER_ENV = { MACKSIE_KEEPER_KNIGHT_SHA256: sha256(KNIGHT_KEY), MACKSIE_KEEPER_DAME_SHA256: sha256(DAME_KEY) };
const BRIDGE_ENV = { ...KEEPER_ENV, MACKSIE_BRIDGE_SECRET: BRIDGE_WORD };

let ipSeq = 0;
const freshIp = () => `10.11.${(ipSeq >> 8) & 255}.${++ipSeq & 255}`;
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
/* The road to a grant, the same recipe the gate's own tests walk:
   three posts, nine markers mark them all (27), the founders place
   one post on both walls (+6) = 33 standing; knock; grant. */
async function grantTroll(base, email, name, stamp) {
  const a = await makeTroll(base, email, name);
  const posts = [];
  for (let i = 0; i < 3; i++) posts.push((await jpost(base, '/api/v1/trolls/posts', { text: `word ${i}` }, a.auth)).body.post.id);
  for (let i = 0; i < 9; i++) {
    const m = await makeTroll(base, `${stamp}m${i}@example.com`, `${name}Mark${i}`);
    for (const id of posts) await jpost(base, `/api/v1/trolls/posts/${id}/marks`, { mark: 'candle' }, m.auth);
  }
  const knight = await keeperCookie(base, KNIGHT_KEY);
  const dame = await keeperCookie(base, DAME_KEY);
  await jpost(base, '/api/v1/keepers/decide', { postId: posts[0], action: 'plaza' }, knight);
  await jpost(base, '/api/v1/keepers/decide', { postId: posts[0], action: 'commons' }, dame);
  const me = await jget(base, '/api/v1/trolls/me', a.auth);
  assert.equal(me.body.reputation, 33, 'standing earned');
  const knock = await jpost(base, '/api/v1/trolls/apply', { answer: 'I swept the bridge. Let me in.' }, a.auth);
  assert.equal(knock.status, 201, 'the knock lands');
  const grant = await jpost(base, '/api/v1/keepers/decide-application', { applicationId: knock.body.application.id, action: 'grant' }, knight);
  assert.equal(grant.status, 200, 'the grant lands');
  return { troll: a, knight, dame, grant: grant.body.application };
}

test('bridge: a grant mints a claim; the reveal shows it once, sealed true', async () => {
  await withServer(BRIDGE_ENV, async (base, dir) => {
    const { troll, grant } = await grantTroll(base, 'climber@example.com', 'Climber', 'a');
    assert.ok(grant.claimId, 'the grant carries a claim id');
    let me = await jget(base, '/api/v1/trolls/me', troll.auth);
    assert.equal(me.body.claim.id, grant.claimId);
    assert.equal(me.body.claim.status, 'minted');
    assert.equal(me.body.claim.revealed, false);

    const reveal = await jpost(base, '/api/v1/trolls/claim/reveal', {}, troll.auth);
    assert.equal(reveal.status, 200, `reveal: ${JSON.stringify(reveal.body)}`);
    const token = reveal.body.claim;
    const parts = token.split('.');
    assert.equal(parts.length, 3);
    assert.equal(parts[0], 'mkc1');
    // the seal verifies against the bridge word, here in the open
    const want = crypto.createHmac('sha256', BRIDGE_WORD).update(`mkc1.${parts[1]}`).digest('base64url');
    assert.equal(parts[2], want, 'the seal is the bridge word over the note');
    const payload = JSON.parse(Buffer.from(parts[1], 'base64url').toString('utf8'));
    assert.equal(payload.id, grant.claimId);
    assert.equal(payload.mask, 'Climber');
    assert.equal(payload.standing, 33);
    assert.equal(payload.by, 'knight');
    assert.ok(payload.exp - payload.at === 33 * 24 * 3600, 'the claim lives 33 days');

    // at rest: the hash of the token, never the token
    const raw = fs.readFileSync(path.join(dir, 'claims.json'), 'utf8');
    const stored = JSON.parse(raw);
    assert.equal(stored.claims.length, 1);
    assert.equal(stored.claims[0].tokenHash, sha256(token), 'only the hash rests');
    assert.ok(!raw.includes(parts[2]), 'the seal itself never rests');
    assert.ok(!raw.includes(token), 'the whole token never rests');

    const again = await jpost(base, '/api/v1/trolls/claim/reveal', {}, troll.auth);
    assert.equal(again.status, 409, 'shown once means once');
    me = await jget(base, '/api/v1/trolls/me', troll.auth);
    assert.equal(me.body.claim.revealed, true);
  });
});

test('bridge: the court queue carries claims; resolve settles one', async () => {
  await withServer(BRIDGE_ENV, async (base) => {
    const { troll, knight, grant } = await grantTroll(base, 'walker@example.com', 'Walker', 'b');
    const q = await jget(base, '/api/v1/keepers/queue', knight);
    assert.equal(q.status, 200);
    const c = (q.body.claims || []).find((x) => x.id === grant.claimId);
    assert.ok(c, 'the claim stands in the queue');
    assert.equal(c.mask, 'Walker');
    assert.equal(c.status, 'minted');
    const resolved = await jpost(base, '/api/v1/keepers/claims/resolve', { claimId: grant.claimId }, knight);
    assert.equal(resolved.status, 200);
    assert.equal(resolved.body.claim.status, 'redeemed');
    const reveal = await jpost(base, '/api/v1/trolls/claim/reveal', {}, troll.auth);
    assert.equal(reveal.status, 409, 'a settled claim shows nothing');
    const twice = await jpost(base, '/api/v1/keepers/claims/resolve', { claimId: grant.claimId }, knight);
    assert.equal(twice.status, 409, 'settled is settled');
  });
});

test('bridge: the Table can take a claim back before it is spent', async () => {
  await withServer(BRIDGE_ENV, async (base) => {
    const { troll, dame, grant } = await grantTroll(base, 'regret@example.com', 'Regret', 'c');
    const revoked = await jpost(base, '/api/v1/keepers/claims/revoke', { claimId: grant.claimId }, dame);
    assert.equal(revoked.status, 200);
    assert.equal(revoked.body.claim.status, 'revoked');
    const me = await jget(base, '/api/v1/trolls/me', troll.auth);
    assert.equal(me.body.claim.status, 'revoked', 'the troll sees the taking-back');
    const reveal = await jpost(base, '/api/v1/trolls/claim/reveal', {}, troll.auth);
    assert.equal(reveal.status, 409, 'a taken-back claim shows nothing');
    const resolve = await jpost(base, '/api/v1/keepers/claims/resolve', { claimId: grant.claimId }, dame);
    assert.equal(resolve.status, 409, 'a revoked claim cannot be settled');
  });
});

test('bridge: a faded claim refuses its reveal', async () => {
  await withServer(BRIDGE_ENV, async (base, dir) => {
    const { troll, grant } = await grantTroll(base, 'faded@example.com', 'Faded', 'd');
    const file = path.join(dir, 'claims.json');
    const stored = JSON.parse(fs.readFileSync(file, 'utf8'));
    stored.claims[0].expiresAt = new Date(Date.now() - 1000).toISOString();
    fs.writeFileSync(file, JSON.stringify(stored));
    assert.equal(stored.claims[0].id, grant.claimId);
    const reveal = await jpost(base, '/api/v1/trolls/claim/reveal', {}, troll.auth);
    assert.equal(reveal.status, 422, 'faded is refused plainly');
  });
});

test('bridge: without the bridge word, a grant mints nothing — the old seam stands', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const { troll, grant } = await grantTroll(base, 'plain@example.com', 'Plain', 'e');
    assert.equal(grant.claimId, null, 'no word, no claim');
    const me = await jget(base, '/api/v1/trolls/me', troll.auth);
    assert.equal(me.body.granted, true, 'the grant itself still stands');
    assert.equal(me.body.claim, null);
    const reveal = await jpost(base, '/api/v1/trolls/claim/reveal', {}, troll.auth);
    assert.equal(reveal.status, 404, 'no claim waits');
  });
});

test('bridge: the ungranted hold no claim', async () => {
  await withServer(BRIDGE_ENV, async (base) => {
    const t = await makeTroll(base, 'nobody@example.com', 'Nobody');
    const me = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.equal(me.body.claim, null);
    const reveal = await jpost(base, '/api/v1/trolls/claim/reveal', {}, t.auth);
    assert.equal(reveal.status, 404);
    const stranger = await jpost(base, '/api/v1/trolls/claim/reveal', {}, {});
    assert.equal(stranger.status, 401, 'no troll key, no reveal');
  });
});
