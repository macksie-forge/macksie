'use strict';
/* TROLL BOARDS (founder's word 2026-11-28 ~20:12; built 2026-11-29):
   a troll of standing ≥3 petitions the Round Table for a board (▦);
   the Table opens it; posts join it only when the Table places them;
   a clean streak of 33 placed posts flies it open and deals the host
   +3 honor while it lives; 3 upheld removals fell the host. */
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

let portSeq = 45400;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-boards-'));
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
const freshIp = () => `10.9.${(ipSeq >> 8) & 255}.${++ipSeq & 255}`;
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
/* One post, placed on the Plaza by the Table: +3 standing. */
async function giveStanding(base, keeper, troll, text) {
  const p = await jpost(base, '/api/v1/trolls/posts', { text: text || 'a stone for the road' }, troll.auth);
  assert.equal(p.status, 201, `post: ${JSON.stringify(p.body)}`);
  const d = await jpost(base, '/api/v1/keepers/decide', { postId: p.body.post.id, action: 'plaza' }, keeper);
  assert.equal(d.status, 200, `place: ${JSON.stringify(d.body)}`);
  return p.body.post.id;
}
async function openBoard(base, keeper, host, title) {
  const prop = await jpost(base, '/api/v1/trolls/boards/propose', { title, about: 'a place for stones' }, host.auth);
  assert.equal(prop.status, 201, `propose: ${JSON.stringify(prop.body)}`);
  const dec = await jpost(base, '/api/v1/keepers/boards/decide', { proposalId: prop.body.proposal.id, action: 'open' }, keeper);
  assert.equal(dec.status, 200, `open: ${JSON.stringify(dec.body)}`);
  assert.equal(dec.body.proposal.status, 'opened');
  assert.ok(dec.body.board && dec.body.board.id, 'a board is raised');
  return dec.body.board;
}
async function boardPost(base, troll, boardId, text) {
  const p = await jpost(base, '/api/v1/trolls/posts', { text, boardId }, troll.auth);
  assert.equal(p.status, 201, `board post: ${JSON.stringify(p.body)}`);
  return p.body.post.id;
}
async function placeOnBoard(base, keeper, postId) {
  const d = await jpost(base, '/api/v1/keepers/decide', { postId, action: 'board' }, keeper);
  assert.equal(d.status, 200, `place on board: ${JSON.stringify(d.body)}`);
  return d.body;
}

test('boards: the petition floor is standing 3, one open at a time, and a petition spends no rope', async () => {
  await withServer(KEEPER_ENV, async (base, dir) => {
    const keeper = await keeperCookie(base, KNIGHT_KEY);
    const host = await makeTroll(base, 'host@example.com', 'Petitioner');
    let r = await jpost(base, '/api/v1/trolls/boards/propose', { title: 'The Stone Garden' }, host.auth);
    assert.equal(r.status, 403, 'standing 0 may not petition');
    assert.match(r.body.error, /standing 3/);
    await giveStanding(base, keeper, host);
    const meBefore = await jget(base, '/api/v1/trolls/me', host.auth);
    assert.equal(meBefore.body.reputation, 3);
    assert.equal(meBefore.body.quota.postsUsed, 1);
    r = await jpost(base, '/api/v1/trolls/boards/propose', { title: 'x' }, host.auth);
    assert.equal(r.status, 422, 'a board name is 3 characters at least');
    r = await jpost(base, '/api/v1/trolls/boards/propose', { title: 'The Stone Garden', about: 'for stones' }, host.auth);
    assert.equal(r.status, 201, 'standing 3 petitions');
    assert.equal(r.body.proposal.status, 'open');
    const meAfter = await jget(base, '/api/v1/trolls/me', host.auth);
    assert.equal(meAfter.body.quota.postsUsed, 1, 'the petition spent none of the rope');
    assert.equal(meAfter.body.boards.openProposal.id, r.body.proposal.id);
    const again = await jpost(base, '/api/v1/trolls/boards/propose', { title: 'A Second Garden' }, host.auth);
    assert.equal(again.status, 409, 'one open petition at a time');
    // The store is its own file, kept 0600 like its siblings.
    const st = fs.statSync(path.join(dir, 'boards.json'));
    assert.equal(st.mode & 0o777, 0o600, 'boards.json rests at 0600');
    // Decline lets the petition fall — and the troll may petition again.
    const dec = await jpost(base, '/api/v1/keepers/boards/decide', { proposalId: r.body.proposal.id, action: 'decline' }, keeper);
    assert.equal(dec.status, 200);
    assert.equal(dec.body.proposal.status, 'declined');
    assert.equal(dec.body.proposal.decidedBy, 'knight');
    const re = await jpost(base, '/api/v1/trolls/boards/propose', { title: 'The Stone Garden' }, host.auth);
    assert.equal(re.status, 201, 'after a decline, a fresh petition stands');
  });
});

test('boards: the court requires a keeper; the queue carries petitions and boards', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const keeper = await keeperCookie(base, DAME_KEY);
    const host = await makeTroll(base, 'host2@example.com', 'Second Host');
    await giveStanding(base, keeper, host);
    let r = await jpost(base, '/api/v1/keepers/boards/decide', { proposalId: 'nope', action: 'open' });
    assert.equal(r.status, 401, 'no keeper, no ruling');
    const prop = await jpost(base, '/api/v1/trolls/boards/propose', { title: 'The Moon Shelf' }, host.auth);
    assert.equal(prop.status, 201);
    const q = await jget(base, '/api/v1/keepers/queue', keeper);
    assert.equal(q.status, 200);
    assert.equal(q.body.boardProposals.length, 1);
    assert.equal(q.body.boardProposals[0].title, 'The Moon Shelf');
    assert.equal(q.body.boardProposals[0].authorRep, 3);
    const dec = await jpost(base, '/api/v1/keepers/boards/decide', { proposalId: prop.body.proposal.id, action: 'open' }, keeper);
    assert.equal(dec.status, 200);
    const board = dec.body.board;
    assert.equal(board.status, 'open');
    assert.equal(board.openedBy, 'dame', 'the ruling is attributed');
    await openBoard(base, keeper, host, 'The Second Shelf');
    const shelf = await jget(base, '/api/v1/boards');
    assert.equal(shelf.body.boards.length, 2);
    assert.ok(shelf.body.boards.every((b) => b.status === 'open' && b.streak === 0 && b.streakGoal === 33));
    const mine = await jget(base, '/api/v1/trolls/boards/mine', host.auth);
    assert.equal(mine.body.hosted.length, 2);
    assert.equal(mine.body.canPropose, true);
  });
});

test('boards: placement grows the streak; an upheld removal breaks it; three fell the host', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const keeper = await keeperCookie(base, KNIGHT_KEY);
    const host = await makeTroll(base, 'host3@example.com', 'Third Host');
    const guest = await makeTroll(base, 'guest3@example.com', 'Guest');
    await giveStanding(base, keeper, host);
    const board = await openBoard(base, keeper, host, 'The Falling Garden');
    // A post for a board that does not stand is refused.
    let r = await jpost(base, '/api/v1/trolls/posts', { text: 'nowhere', boardId: 'no-such-board' }, guest.auth);
    assert.equal(r.status, 422);
    // Unplaced board posts do not show on the board's shelf.
    const p1 = await boardPost(base, guest, board.id, 'first stone');
    let shelf = await jget(base, `/api/v1/boards/posts?id=${board.id}`);
    assert.equal(shelf.body.posts.length, 0, 'nothing shows until the Table places it');
    const d1 = await placeOnBoard(base, keeper, p1);
    assert.equal(d1.board.streak, 1);
    shelf = await jget(base, `/api/v1/boards/posts?id=${board.id}`);
    assert.equal(shelf.body.posts.length, 1);
    assert.equal(shelf.body.posts[0].placedBy, 'knight');
    const twice = await jpost(base, '/api/v1/keepers/decide', { postId: p1, action: 'board' }, keeper);
    assert.equal(twice.status, 409, 'a stone is placed once');
    // Second stone placed (streak 2), then removed by the Table: an
    // upheld removal — the streak breaks and the count stands.
    const p2 = await boardPost(base, guest, board.id, 'second stone');
    const d2 = await placeOnBoard(base, keeper, p2);
    assert.equal(d2.board.streak, 2);
    const rej = await jpost(base, '/api/v1/keepers/decide', { postId: p2, action: 'reject' }, keeper);
    assert.equal(rej.status, 200);
    assert.equal(rej.body.board.streak, 0, 'the streak broke');
    assert.equal(rej.body.board.removals, 1);
    assert.equal(rej.body.board.status, 'open', 'one removal does not fell the host');
    // Rejecting a post that was never placed is no removal at all.
    const p3 = await boardPost(base, guest, board.id, 'third stone');
    const rej3 = await jpost(base, '/api/v1/keepers/decide', { postId: p3, action: 'reject' }, keeper);
    assert.equal(rej3.body.board, null, 'an unplaced rejection touches no board');
    // Two more upheld removals fell the host.
    for (const text of ['fourth stone', 'fifth stone']) {
      const p = await boardPost(base, host, board.id, text);
      await placeOnBoard(base, keeper, p);
      const rr = await jpost(base, '/api/v1/keepers/decide', { postId: p, action: 'reject' }, keeper);
      assert.equal(rr.body.board.removals >= 2, true);
    }
    const mine = await jget(base, '/api/v1/trolls/boards/mine', host.auth);
    const fallen = mine.body.hosted.find((b) => b.id === board.id);
    assert.ok(fallen, 'the host still sees their own board in /mine');
    assert.equal(fallen.status, 'fallen', 'and sees that it fell');
    const q = await jget(base, '/api/v1/keepers/queue', keeper);
    const qb = q.body.boards.find((b) => b.id === board.id);
    assert.equal(qb.status, 'fallen');
    assert.equal(qb.removals, 3);
    assert.equal(qb.fallenBy, 'knight');
    const pub = await jget(base, '/api/v1/boards');
    assert.equal(pub.body.boards.find((b) => b.id === board.id), undefined, 'the fallen are not shown to the road');
    const late = await makeTroll(base, 'late3@example.com', 'Latecomer');
    r = await jpost(base, '/api/v1/trolls/posts', { text: 'too late', boardId: board.id }, late.auth);
    assert.equal(r.status, 422, 'a fallen board takes no new posts');
  });
});

test('boards: 33 clean placed posts fly the board open and deal the host +3 honor — which falls with the board', async () => {
  await withServer(KEEPER_ENV, async (base, dir) => {
    const keeper = await keeperCookie(base, KNIGHT_KEY);
    const host = await makeTroll(base, 'host4@example.com', 'Sky Host');
    await giveStanding(base, keeper, host);
    const board = await openBoard(base, keeper, host, 'The High Garden');
    // Eleven guests, three stones each — the rope is three a day for
    // every troll, hosts and guests alike.
    let last = null;
    for (let g = 0; g < 11; g++) {
      const guest = await makeTroll(base, `sky${g}@example.com`, `Sky Guest ${g}`);
      for (let s = 0; s < 3; s++) {
        const p = await boardPost(base, guest, board.id, `stone ${g}-${s}`);
        last = await placeOnBoard(base, keeper, p);
      }
    }
    assert.equal(last.board.streak, 33);
    assert.equal(last.board.status, 'live', 'the board flew open at 33');
    assert.ok(last.board.liveAt, 'the flying is written down');
    const me = await jget(base, '/api/v1/trolls/me', host.auth);
    assert.equal(me.body.reputation, 6, 'the +3 honor stands in the host’s standing (3 placed + 3 honor)');
    assert.equal(me.body.boards.live, 1);
    const store = JSON.parse(fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8'));
    const hostRec = store.trolls.find((t) => t.name === 'Sky Host');
    assert.equal(hostRec.honors.length, 1);
    assert.equal(hostRec.honors[0].amount, 3);
    assert.equal(hostRec.honors[0].boardId, board.id);
    // Three upheld removals fell even a live board — and the honor
    // falls with it.
    for (let g = 0; g < 3; g++) {
      const guest = await makeTroll(base, `fall${g}@example.com`, `Fall Guest ${g}`);
      const p = await boardPost(base, guest, board.id, `loose stone ${g}`);
      await placeOnBoard(base, keeper, p);
      const rr = await jpost(base, '/api/v1/keepers/decide', { postId: p, action: 'reject' }, keeper);
      if (g === 2) {
        assert.equal(rr.body.board.status, 'fallen');
        assert.equal(rr.body.board.removals, 3);
      }
    }
    const meAfter = await jget(base, '/api/v1/trolls/me', host.auth);
    assert.equal(meAfter.body.reputation, 3, 'the honor fell with the board');
    const storeAfter = JSON.parse(fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8'));
    assert.equal(storeAfter.trolls.find((t) => t.name === 'Sky Host').honors.length, 0);
  });
});

/* ---------- the page face ---------- */
test('boards: the page face speaks on empty and on failure (the Harp law)', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'boards.html'), 'utf8');
  assert.ok(html.includes('data-i18n="boardsEmpty"') && html.includes('No boards yet.'), 'an empty board row speaks in plain words');
  assert.ok(html.includes('data-i18n="boardsNoPosts"') && html.includes('No posts yet.'), 'an empty board speaks in plain words');
  assert.ok(html.includes('data-i18n="boardsUnreadable"') && html.includes('The boards could not be read.'), 'a failed board read speaks in plain words — "Loading boards…" never stands forever');
  assert.ok(html.includes('data-i18n="boardsPostsUnreadable"') && html.includes('The posts could not be read.'), 'a failed posts read speaks in plain words');
});
