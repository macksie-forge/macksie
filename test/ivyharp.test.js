'use strict';
/* Ivy + Harp + the Podcast Room (2026-11-28):
   the founders' placements sorted by kind, the artist's own tip
   strings, and the gated RSS road. (The Channels live in
   channels.test.js — a bring-your-own player since the
   founder's ruling of 2026-11-28 19:44.) */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const http = require('node:http');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const KNIGHT_KEY = 'knight-test-word';
const KEEPER_ENV = { MACKSIE_KEEPER_KNIGHT_SHA256: sha256(KNIGHT_KEY), MACKSIE_KEEPER_DAME_SHA256: sha256('dame-test-word') };

let portSeq = 44310;
async function withServer(extraEnv, fn, setup) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-ivyharp-'));
  if (setup) setup(dir);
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
  const ip = `10.11.0.${++ipSeq}`;
  const r = await jpost(base, '/api/v1/trolls/signup', { email, name, consent: true, password: 'under-the-bridge-9' }, { 'X-Forwarded-For': ip });
  assert.equal(r.status, 201, `signup ${name}: ${JSON.stringify(r.body)}`);
  const conf = await fetch(r.body.devConfirmUrl);
  assert.equal(conf.status, 200);
  const cookies = conf.headers.getSetCookie ? conf.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_troll='));
  assert.ok(cookie, 'confirm sets the troll cookie');
  const token = decodeURIComponent(cookie.split(';')[0].split('=')[1]);
  await conf.text();
  return { token, name, auth: { Authorization: `Bearer ${token}` } };
}
async function keeperAuth(base) {
  const r = await fetch(base + '/api/v1/keepers/auth', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key: KNIGHT_KEY }) });
  assert.equal(r.status, 200);
  const cookies = r.headers.getSetCookie ? r.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_keeper='));
  assert.ok(cookie, 'keeper cookie set');
  await r.json();
  return { Cookie: cookie.split(';')[0] };
}
async function uploadAndPost(base, troll, buf, mime, text) {
  const up = await fetch(base + '/api/v1/trolls/media', { method: 'POST', headers: { 'Content-Type': mime, ...troll.auth }, body: buf });
  const ub = await up.json().catch(() => ({}));
  assert.equal(up.status, 201, `upload ${mime}: ${JSON.stringify(ub)}`);
  const r = await jpost(base, '/api/v1/trolls/posts', { text, mediaId: ub.id }, troll.auth);
  assert.equal(r.status, 201, `post: ${JSON.stringify(r.body)}`);
  return r.body.post;
}

/* ---------- the pages + the nav ---------- */
test('ivy, harp, podcast pages are served and the nav carries them', async () => {
  // Wordless order 2026-11-28 ~18:31: the nav carries sigils, not word
  // labels — ❧ the Ivy, ♫ the Harp, ◎ the Podcast Room. The words live
  // in <title>s and aria-labels only (invisible text is not site language).
  await withServer({}, async (base) => {
    const home = await (await fetch(base + '/')).text();
    // The homepage's nav IS the butterfly now (founder's orders,
    // 2026-12-02 ~19:24): Ivy and the Harp stand as doors in the
    // grid's table — sign, word, and href — and the grid makes the
    // links. (The sigil chips this once pinned were struck with the
    // rest of the porch's lower sections.)
    assert.ok(home.includes('href="/ivy"') && home.includes('Ivy: Videos') && home.includes('href="/harp"') && home.includes('Harp: Your music'), 'the lapis grid carries ivy + harp as tiles');
    assert.ok(!home.includes('THE IVY?') && !home.includes('THE HARP?'), 'homepage nav carries no word labels');
    const enter = await (await fetch(base + '/enter.html')).text();
    assert.ok(enter.includes('href="/ivy"') && enter.includes('>❧<') && enter.includes('href="/harp"') && enter.includes('>♫<'), 'scroll nav carries ivy + harp as signs');
    const ivy = await (await fetch(base + '/ivy')).text();
    assert.ok(ivy.includes('THE IVY'), 'ivy page stands (its title keeps the words)');
    assert.ok(ivy.includes('viewBox="0 0 46 34"'), 'ivy page: the television stone stands for the channels');
    assert.ok(ivy.includes('▸▸'), 'ivy page: the middle class is two pips');
    // THE WORDS ORDER (founder, 2026-11-30): the rooms speak now —
    // names, sentences, and words beside the signs.
    assert.ok(ivy.includes('The Ivy is the video room'), 'ivy page: the explaining sentence stands');
    // IVY CONTENT (founder's order 2026-12-01 ~14:24 — fill Ivy with real
    // public content): the Library's 22 public-domain films stand on the
    // page with title, creator, source and licence in plain words, each
    // linking to the work's own page at its source (verified 200/206 on
    // 2026-12-01). The shelf arrives baked here as a curated cross-link;
    // the Library itself still serves the same works as data.
    assert.ok(ivy.includes('Films from the Library'), 'ivy page: the Library films section stands');
    assert.ok(ivy.includes('Night of the Living Dead') && ivy.includes('George A. Romero'), 'ivy page: a real film with its creator');
    assert.ok(ivy.includes('A Trip to the Moon') && ivy.includes('Georges Méliès'), 'ivy page: the Méliès film stands');
    assert.equal((ivy.match(/class="watch"/g) || []).length, 22, 'ivy page: exactly 22 watch links, one per Library film');
    assert.equal((ivy.match(/Licence: Public domain/g) || []).length, 22, 'ivy page: every film shows its licence in plain words');
    assert.ok(ivy.includes('Channels'), 'ivy page: the channels are named in words');
    const harp = await (await fetch(base + '/harp')).text();
    assert.ok(harp.includes('THE HARP'), 'harp page stands (its title keeps the words)');
    assert.ok(harp.includes('href="/podcast"') && harp.includes('◎ <span data-i18n="harpPodcastRoom">Podcast Room</span>'), 'harp page links the podcast room by sign and word');
    assert.ok(harp.includes('The Harp is the music room'), 'harp page: the explaining sentence stands');
    // HARP CONTENT (founder's order 2026-12-01 ~14:24 — fill Harp with real
    // public music that actually plays): the Library's 12 music recordings
    // (Musopen performances on Wikimedia Commons, licences read off each
    // recording's own Commons page for the Library shelf, checked
    // 2026-12-01) stand on the page with title, performer, source and
    // licence in plain words. Each Play button is wired to the recording's
    // own stable upload.wikimedia.org file — every URL was range-fetched
    // on 2026-12-01 and answered 206 with audio bytes (OggS / fLaC).
    assert.ok(harp.includes('Music from the Library'), 'harp page: the Library music section stands');
    assert.ok(harp.includes('Moonlight') && harp.includes('Paul Pitman'), 'harp page: a real recording with its performer');
    assert.equal((harp.match(/class="playbtn libplay"/g) || []).length, 12, 'harp page: exactly 12 library play buttons');
    assert.equal((harp.match(/upload\.wikimedia\.org/g) || []).length, 12, 'harp page: every library track points at its stable Wikimedia file');
    assert.ok(harp.includes('Licence: CC0 1.0') && harp.includes('Licence: Public domain'), 'harp page: the licences stand in plain words');
    // Guest-check flag 2 (verdicted 2026-11-30): the honest empty must
    // speak. The page script used to return early on an empty showcase,
    // leaving "♫ Loading…" forever, and the sourceless <audio> wore the
    // browser's "unable to play media" face. Now: an empty answer lands
    // the plain sentence, a failed read lands its own plain sentence,
    // and the player + its row stand hidden until a song is chosen.
    assert.ok(harp.includes('data-i18n="harpEmpty"') && harp.includes('No songs are placed here yet.'), 'harp page: the empty showcase speaks in plain words');
    assert.ok(harp.includes('data-i18n="harpUnreadable"') && harp.includes('The songs could not be read.'), 'harp page: a failed read speaks in plain words');
    assert.ok(harp.includes('id="heart" controls preload="none" hidden'), 'harp page: the player stands hidden until a song gives it a source');
    assert.ok(harp.includes('id="heartrow" hidden'), 'harp page: the last/next row stands hidden until songs stand');
    assert.ok(harp.includes('#heart[hidden],.heartrow[hidden]{display:none}'), 'harp page: the hidden state wins over the row\u2019s flex (an author display rule would otherwise resurrect it)');
    assert.ok(ivy.includes('The films could not be read.'), 'ivy page: a failed showcase read speaks in plain words (same law)');
    assert.ok(ivy.includes('TV_QUIET') && !ivy.includes('TV_DIM'), 'ivy page: the quiet channels sign claims nothing, no "ready" beside "No channels yet."');
    assert.equal((ivy.match(/Channels ready\./g) || []).length, 1, 'ivy page: "Channels ready." is claimed only where channels truly stand');
    const pod = await (await fetch(base + '/podcast')).text();
    assert.ok(pod.includes('THE PODCAST ROOM') && pod.includes('OPML'), 'podcast room with its OPML doors (titles + aria keep the words)');
    const hls = await fetch(base + '/vendor/hls.min.js');
    assert.equal(hls.status, 200, 'the vendored hls player is served');
    await hls.text();
  });
});

/* ---------- the showcase + the strings ---------- */
test('showcase: placed video climbs the ivy, placed audio sounds in the harp, tips ride along', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const artist = await makeTroll(base, 'artist@example.com', 'Lyre');
    const other = await makeTroll(base, 'other@example.com', 'Grub');

    // tips need a key, take honest shapes only, and show on /me
    let r = await jpost(base, '/api/v1/trolls/tips', { lightning: 'lyre@strike.me' });
    assert.equal(r.status, 401, 'no key, no strings');
    r = await jpost(base, '/api/v1/trolls/tips', { lightning: 'not an address' }, artist.auth);
    assert.equal(r.status, 422, 'a malformed lightning string is refused');
    r = await jpost(base, '/api/v1/trolls/tips', { bolt12: 'lnbc1notanoffer' }, artist.auth);
    assert.equal(r.status, 422, 'a non-offer bolt12 is refused');
    r = await jpost(base, '/api/v1/trolls/tips', { lightning: 'lyre@strike.me', onchain: 'bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh' }, artist.auth);
    assert.equal(r.status, 200, `tips set: ${JSON.stringify(r.body)}`);
    assert.equal(r.body.tips.lightning, 'lyre@strike.me');
    const me = await jget(base, '/api/v1/trolls/me', artist.auth);
    assert.equal(me.body.tips.onchain, 'bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh', 'me returns the strings for the form');

    const mp3 = Buffer.concat([Buffer.from('ID3'), Buffer.alloc(2048, 7)]);
    const mp4 = Buffer.concat([Buffer.from('xxxxftypisom'), Buffer.alloc(4096, 3)]);
    const songPost = await uploadAndPost(base, artist, mp3, 'audio/mpeg', 'a song for the bridge');
    const filmPost = await uploadAndPost(base, artist, mp4, 'video/mp4', 'a film for the bridge');
    const strayPost = await uploadAndPost(base, other, mp4, 'video/mp4', 'never hung');
    assert.ok('durationSec' in songPost.media, 'the media view carries a duration field (a number, or honestly null)');

    // nothing placed yet: both houses are empty
    let ivy = await jget(base, '/api/v1/trolls/ivy');
    let harp = await jget(base, '/api/v1/trolls/harp');
    assert.equal(ivy.body.posts.length, 0, 'unplaced video does not climb');
    assert.equal(harp.body.posts.length, 0, 'unplaced audio does not sound');

    const keeper = await keeperAuth(base);
    r = await jpost(base, '/api/v1/keepers/decide', { postId: songPost.id, action: 'commons' }, keeper);
    assert.equal(r.status, 200);
    r = await jpost(base, '/api/v1/keepers/decide', { postId: filmPost.id, action: 'plaza' }, keeper);
    assert.equal(r.status, 200);

    ivy = await jget(base, '/api/v1/trolls/ivy');
    assert.equal(ivy.body.posts.length, 1, 'exactly the placed video climbs');
    assert.equal(ivy.body.posts[0].id, filmPost.id);
    assert.equal(ivy.body.posts[0].media.kind, 'video');
    assert.equal(ivy.body.posts[0].placedBy, 'knight');
    assert.ok(!ivy.body.posts.some((p) => p.id === strayPost.id), 'the unhung film stays under the bridge');

    harp = await jget(base, '/api/v1/trolls/harp');
    assert.equal(harp.body.posts.length, 1, 'exactly the placed audio sounds');
    assert.equal(harp.body.posts[0].id, songPost.id);
    assert.equal(harp.body.posts[0].tips.lightning, 'lyre@strike.me', 'the artist string stands under the work');
    assert.equal(harp.body.posts[0].tips.onchain, 'bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh');
  });
});

/* ---------- the feed road is a gate ---------- */
test('rss proxy: private roads are closed, bad shapes refused', async () => {
  await withServer({}, async (base) => {
    const cases = [
      ['http://127.0.0.1:9/feed', 403],
      ['http://localhost/feed', 403],
      ['http://10.0.0.5/feed', 403],
      ['http://192.168.1.10/feed', 403],
      ['http://[::1]/feed', 403],
      ['ftp://example.com/feed', 422],
      ['not-a-url', 422],
    ];
    for (const [u, want] of cases) {
      const r = await fetch(base + '/api/v1/rss?url=' + encodeURIComponent(u));
      assert.equal(r.status, want, `${u} → ${r.status}, want ${want}`);
      await r.text();
    }
    const r = await fetch(base + '/api/v1/rss');
    assert.equal(r.status, 422, 'no address at all is refused');
    await r.text();
  });
});
