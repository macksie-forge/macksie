'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');

// isolate DB: copy server with temp cwd is complex; instead test against live server module with env DB override not supported.
// We test validEmail unit + HTTP flow against a spawned server using a temp copy of data dir via env.
// Simpler: spawn server.js with PORT and rely on data/subscribers.json, cleaning test emails after.
const { validEmail } = require('../server.js');

test('validEmail accepts normal and rejects junk', () => {
  assert.equal(validEmail('a@example.com'), true);
  assert.equal(validEmail('first.last+tag@sub.example.co.uk'), true);
  assert.equal(validEmail('not-an-email'), false);
  assert.equal(validEmail('a@b'), false);
  assert.equal(validEmail(''), false);
  assert.equal(validEmail('a b@example.com'), false);
});

const { validateInterest, validIdentity } = require('../server.js');
test('validIdentity accepts the three identities and rejects others', () => {
  assert.equal(validIdentity('knight').identity, 'knight');
  assert.equal(validIdentity('Dame').identity, 'dame');
  assert.equal(validIdentity('troll').identity, 'troll');
  assert.equal(validIdentity('').identity, null);
  assert.equal(validIdentity(undefined).identity, null);
  assert.ok(validIdentity('wizard').error);
});

test('homepage assets are entrance-served, never proxied to the Rust app', async (t) => {
  // Regression: with APP_ORIGIN set (as in production), any homepage
  // asset missing from the entrance allowlist proxies to Rust and 404s.
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44174;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, MACKSIE_APP_ORIGIN: 'http://127.0.0.1:9' }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  const refs = [...html.matchAll(/(?:src|href)="([^"#]+)"/g)].map((m) => m[1])
    .filter((p) => !p.startsWith('/api/') && !p.startsWith('http') && !p.startsWith('data:'))
    .map((p) => (p.startsWith('/') ? p : '/' + p)); // page uses a relative backdrop path
  assert.ok(refs.length > 0, 'homepage references local assets');
  for (const p of refs) {
    const r = await fetch(base + p);
    assert.equal(r.status, 200, p + ' must be entrance-served, not proxied');
    await r.arrayBuffer();
  }
});
test('the door paths: tablet at the root, scroll for login and join', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44175;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  const root = await fetch(base + '/');
  assert.equal(root.status, 200);
  assert.ok((await root.text()).includes('MACKSIE · VIA LACTEA'), 'the Via Lactea porch is the entrance');
  for (const p of ['/login', '/join']) {
    const r = await fetch(base + p, { redirect: 'manual' });
    assert.equal(r.status, 302, p + ' redirects');
    assert.equal(r.headers.get('location'), '/enter.html', p + ' lands on the Scroll');
    await r.arrayBuffer();
  }
  const scroll = await fetch(base + '/enter.html');
  assert.equal(scroll.status, 200);
  assert.ok((await scroll.text()).includes('THE SCROLL'), 'the Scroll page serves');
  const gate = await fetch(base + '/melee.html');
  assert.equal(gate.status, 200);
  assert.ok((await gate.text()).includes('id="introRune"'), 'the journey still opens at the Gate');
  const lost = await fetch(base + '/no-such-space');
  assert.equal(lost.status, 404);
  assert.ok((await lost.text()).includes('NOT WRITTEN'), 'a wrong turn gets the written 404');
});

test('the landing is the porch: the butterfly of doors and the login box, in one viewport', () => {
  // Founder's homepage plan 2026-11-29 ~16:00 + sharpening ~16:01, and
  // the presentation law ~20:07. The reality audit classified the old
  // stone-matching round GOOFY — FOUNDER-FAILED ("too confusing — I
  // didn't understand even how to beat the game") with a FULL REDESIGN
  // LICENSE: keep only Dù's greeting, the room doors, the Scroll, and
  // the Via Lactea heart. The round-era game assertions are therefore
  // replaced by the porch contract at full strength: the page opens on
  // the butterfly itself, the butterfly IS the menu (eleven doors, real
  // links from the first second, never locked), the only game is waking
  // it, POST is the porch's main verb, the Scroll stands at the foot,
  // and one language stone translates the plain words.
  //
  // SUPERSEDED IN PART, founder's orders 2026-12-02 ~19:24 + ~19:25:
  // "this looks dumb with the lines and shit and i don't really want
  // it scrollable. i kinda want just the grid and a login box of
  // sorts. very simple." — and: make it look cooler, with animations
  // like there was at one point. The porch contract is now: NO
  // connector lines, NO scrolling (one viewport), the grid + one
  // plain sentence + a working login box + one invite link, and calm
  // animation (fluttering butterflies, Xu's breathing halo, the
  // entrance wave). The composer, the chips, the Start-here and How
  // sections and the porch Scroll form have left the face; every one
  // of their roads lives on at its own URL (the Scroll at /enter,
  // the mayfly road in the API, the doors in the grid).
  //
  // SUPERSEDED IN PART AGAIN, founder's verdict 2026-12-03 ~11:51:
  // "i hate this, too many words and looks stupid. there should be
  // a picture of a butterfly behind the grid. make it fancy and
  // beautiful totally different than this and animated. xu should
  // fly." The porch contract is now: the title, VIA LACTEA, the
  // great animated wings behind the grid, the named grid, Xu flying
  // her circuit, the login box, and the one small Scroll line —
  // and NO other words: the one plain sentence, the centre caption
  // and the space-detail block are struck from the face.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  // the butterfly stands: canonical grid, centre star, the wake's key
  for (const s of ['id="grid"', 'id: "deva"', 'role: "button"', '"data-door": String(c.n)', 'porch-wake-v1', 'VIA LACTEA'])
    assert.ok(html.includes(s), 'porch keeps: ' + s);
  // WAVE 1 (2026-12-01): the doors stand on their CANONICAL
  // spaces (THIRTY-THREE.md) — space, sigil, word, href — in the
  // butterfly's door table. (Until 2026-12-02 the same hrefs stood
  // again as phone chips below the hero; the founder's one-viewport
  // order struck the chips, so a door's href now stands once, in the
  // table, and the grid's renderer makes the link of it — pinned
  // just below.) Every one of the 32 hexagons carries its canonical
  // name. (Gifts and the Wall are pinned in giftswall.test.js;
  // Photos — space 7 — joined the doors with its public shelf,
  // 2026-12-01.)
  for (const [n, sigil, word, href] of [[3, '△', 'Melee', '/game.html'],
    [4, '≡', 'Lantern', '/boards'], [6, '✉', 'Invite', '/troll'] /* lane W1: open doors, Invite leads to the Troll Gate */,
    [7, '◎', 'Photos', '/photos'],
    [8, '✦', 'Herald', '/herald'], [9, '¶', 'Library', '/library'],
    [11, '❧', 'Ivy', '/ivy'], [12, '⬡', 'Plaza', '/plaza'],
    [13, '⚖', 'Table', '/the-keepers'], [14, '◉', 'Commons', '/commons'],
    [15, '▣', 'Shops', '/troll.html'], [16, '▶', 'Meetings', '/live'],
    [17, '⚒', 'Forge', '/forge.html'], [19, '●', 'Bank', '/bank'],
    [20, '♫', 'Harp', '/harp'], [29, '♡', 'Meet', '/meet']]) {
    const row = new RegExp('(^|\\n)\\s*' + n + ':\\s*\\{ sigil: "' + sigil + '", word: "' + word + '",\\s+href: "' + href + '"');
    assert.ok(row.test(html), 'door stands in the table: ' + n + ' ' + sigil + ' ' + word + ' ' + href);
  }
  assert.ok(html.includes('href: door.href'), 'the grid renderer makes each door a link by its table href');
  // the old mis-keyed doors are gone: no door stands on Dù's post
  // (22), Sentry's post (27), or any other wrong cell
  for (const n of [1, 10, 22, 23, 26, 27, 30]) {
    const row = new RegExp('(^|\\n)\\s*' + n + ':\\s*\\{ sigil:');
    assert.ok(!row.test(html), 'no door stands on cell ' + n);
  }
  // all 32 canonical names stand in the grid's name table. Charter
  // and Write are not spaces and no longer stand on the porch at
  // all: their own pages carry them (/charter.html, the Troll Gate).
  for (const name of ['"Talk"', '"Mail"', '"Melee"', '"Lantern"', '"Gifts"', '"Invite"',
    '"Photos"', '"Herald"', '"Library"', '"Rooms"', '"Ivy"', '"Plaza"',
    '"Table"', '"Commons"', '"Shops"', '"Meetings"', '"Forge"',
    '"Workbench"', '"Bank"', '"Harp"', '"Fair"', '"Dù"',
    '"Field"', '"Watchpost"', '"Beacon"', '"Wake"', '"Sentry"',
    '"Road"', '"Meet"', '"All Apps"', '"Wall"', '"Files"'])
    assert.ok(html.includes(name), 'canonical name stands on the grid: ' + name);
  assert.ok(!html.includes('class="chip"'), 'the door chips are struck from the porch');
  // every sentence has left the face — the last of them, the one
  // plain line, was struck by the founder's verdict of 2026-12-03
  // ("too many words"), with the centre caption and the space
  // detail. The porch shows no sentence under the butterfly now.
  for (const s of [
    'Macksie is a place on the internet owned by the people who live here, no ads, no tracking, and your data stays yours.',
    'The circle in the middle is Heaven and Hell.',
    'Touch the ringed circle in the middle. The butterfly wakes, and every room lights up.',
    'Anyone can write here. You do not need an account. The Round Table reads each post before it appears.',
    'Macksie opens by invitation only. Leave your email here. If a place opens, we will write to you.'])
    assert.ok(!html.includes(s), 'porch has shed the sentence: ' + s.slice(0, 32) + '…');
  // and the butterfly herself stands behind the grid, moving
  for (const s of ['id="wings"', 'wingflap-l', 'WAYPOINTS', 'xu-wing'])
    assert.ok(html.includes(s), 'the living butterfly stands: ' + s);
  // THE LOGIN BOX (2026-12-02): the porch's one form. It signs a
  // member in by the website's real account road — the same
  // /api/v1/trolls/login the Troll Gate uses — and a visitor already
  // signed in is known by /api/v1/trolls/me. One small link under
  // the box leads newcomers to the Scroll's own page.
  for (const s of ['id="loginForm"', 'id="loginEmail"', 'id="loginPassword"', 'id="loginBtn"',
    '/api/v1/trolls/login', '/api/v1/trolls/me', 'href="/troll"', 'data-i18n="loginTitle"'])
    assert.ok(html.includes(s), 'the login box stands: ' + s);
  assert.ok(!html.includes('id="postBtn"'), 'the post button has left the porch');
  assert.ok(!html.includes('id="mayflyForm"'), 'the porch composer has left the porch');
  // ONE VIEWPORT, NO LINES, ALIVE (2026-12-02): the page stands in a
  // single viewport and cannot scroll; the connector threads are
  // struck; Xu's halo breathes and the hexes are born dimmed for
  // the entrance wave.
  for (const s of ['100dvh', 'overflow:hidden', 'xu-halo', '"hex door pre"', '"hex space pre"'])
    assert.ok(html.includes(s), 'the living one-viewport porch keeps: ' + s);
  assert.ok(!html.includes('threadEls'), 'the connector threads are struck');
  assert.ok(!html.includes('"class": "thread"'), 'no thread is drawn');
  // the language stone and its five tongues (the samples ride the
  // grid's own name table now — the porch's dictionaries carry only
  // the porch's lines)
  for (const s of ['id="langStone"', 'porch-lang-v1', 'Biblioteca', 'La Fragua',
    'La Bibliothèque', 'Die Schmiede', 'A Biblioteca'])
    assert.ok(html.includes(s), 'language stone carries: ' + s);
  // the Scroll stands at its own page now (/enter): the porch keeps
  // only the one small link to it — no Scroll form, no consent line,
  // and no identity select on the homepage
  for (const s of ['id="scroll"', 'id="scrollForm"', 'id="website"', '/api/v1/signup',
    'source: "the-scroll"',
    'Record my interest in an invitation — a petition, not a promise. It is not membership, and it may never be called. Your address is never sold or shared.'])
    assert.ok(!html.includes(s), 'the porch has shed the Scroll piece: ' + s.slice(0, 40));
  assert.ok(!html.includes('id="identity"'), 'no identity select on the homepage form');
  // the founder-failed round is gone, whole
  for (const s of ['id="beginAgain"', 'id="roundDone"', 'id="scribeStar"', 'id="whisper"',
    'first-tablet-marks-v1', 'first-tablet-secret-v1', 'first-tablet-scribe-v1',
    'first-tablet-order-v1', 'class="stone"', 'THE FIRST TABLET', '>DEVA<'])
    assert.ok(!html.includes(s), 'porch has shed: ' + s);
  assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
});

test('Dù greets the first visitor, three signs, then her post', () => {
  // Founder's order 2026-11-28 ~18:25 made Dù the landing's host; the
  // wordless order (~18:31) supersedes her spoken lines: she signs now.
  // The corpus names her: Dù, the Macksie Fairy (Du Fairy APPROVED v1;
  // Codex of Three — she flies one slow arc around the butterfly, and
  // her first lesson is also the first question: "are you coming?").
  // Her three beats keep that order as pure gesture: her sunflower
  // sign ✿ as she wakes; the slow arc — follow me; and the bare
  // question mark, her lesson with the words taken away. She greets a
  // first visitor only, then flies home to hexagon 22, the guide's post.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  // her sign-line stands on the tablet, with a way to let her wait
  for (const s of ['id="duLine"', 'id="duText"', 'id="duSkip"', 'aria-live="polite"'])
    assert.ok(html.includes(s), 'Dù’s line keeps: ' + s);
  // her own key, apart from the marks and the secrets
  assert.ok(html.includes('first-tablet-intro-v1'), 'the greeting has its own key');
  assert.ok(html.includes('INTRO_KEY, "met"'), 'the greeting is remembered under its own key');
  // the beats, enforced: signs only, no letters, no numerals
  const m = html.match(/var DU_BEATS = \[([\s\S]*?)\];/);
  assert.ok(m, 'her beats are written on the page');
  const beats = [...m[1].matchAll(/"([^"]*)"/g)].map((x) => x[1]);
  assert.ok(beats.length >= 1 && beats.length <= 3, 'she signs at most three beats, signed ' + beats.length);
  for (const beat of beats) {
    assert.ok(!/[A-Za-zÀ-ÿ]/.test(beat), 'no letters in her signs: "' + beat + '"');
    assert.ok(!/\d/.test(beat), 'no numerals in her signs: "' + beat + '"');
  }
  assert.ok(beats[0].includes('✿'), 'she wakes with her sunflower sign');
  assert.ok(beats[beats.length - 1].includes('?'), 'her last beat is the question');
  // the slow arc: her middle beat sweeps out and back around the round
  assert.ok(html.includes('introStep === 1'), 'her middle beat is the arc');
  assert.ok(html.includes('HOME.y - 88'), 'the arc rises over the round');
  // the guide's post: she flies to hexagon 22 and it pulses
  assert.ok(html.includes('centreByNum[22]'), 'she flies home to hexagon 22');
  assert.ok(html.includes('classList.add("guide")'), 'her post is lit for the first touch');
  assert.ok(html.includes('.hex.guide'), 'the guided pulse is styled');
  // the ways out: the ✕, Escape, and never twice
  assert.ok(html.includes('ev.key === "Escape"'), 'Escape lets her wait');
  assert.ok(html.includes('function endIntro'), 'the greeting can end');
  // The porch plan (2026-11-29) supersedes the round-era trigger and
  // Deva's dream: she greets only when the intro key is unset, and the
  // first touch anywhere on the page ends the greeting — she flies home.
  assert.ok(html.includes('if (!introSeen) startIntro();'), 'she greets only when the intro key is unset');
  assert.ok(html.includes('addEventListener("pointerdown"'), 'a touch is listened for from the first second');
  assert.ok(html.includes('if (introActive) endIntro(false);'), 'the first touch ends the greeting');
});

test('the charter stands on the site: whole, numbered, and kept', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44178;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  const r = await fetch(base + '/charter.html');
  assert.equal(r.status, 200, 'the Charter is served by the entrance');
  const html = await r.text();
  assert.ok(html.includes('THE CHARTER'), 'the Charter page stands');
  // the whole law, not an excerpt: preamble, all fourteen articles, the rule, the ledger
  for (const s of ['The Preamble', 'The Sovereignty of the Person', 'The Right to Own Thy Stuff', 'Speech, Attention, and Association', 'The Sanctity of the Private Chamber', 'The Liberation of the Code', 'Small Crowns and Local Rule', 'Blocks, Courts, and Due Process', "The Troll's Mask", 'The Right of Exit, Fork, and Federation', 'The Lantern in Hard Places', 'No Empire in the Machine', 'The Shield of the Vulnerable', 'The Voluntary Commons', 'The Amendment Ledger', 'Genesis Ratification Rule', 'No amendments have been ratified', 'First proclaimed by Maxwell']) assert.ok(html.includes(s), 'charter carries: ' + s);
  for (const n of ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X', 'XI', 'XII', 'XIII', 'XIV']) assert.ok(html.includes('>' + n + '<'), 'article ' + n + ' is numbered');
  assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
});

test('the forge is the app store: one plain sentence, real software, how to get it, no changelog, no invitation talk', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44179;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  for (const p of ['/forge.html', '/forge']) {
    const r = await fetch(base + p);
    assert.equal(r.status, 200, p + ' is served by the entrance');
    const html = await r.text();
    assert.ok(html.includes('THE FORGE'), 'the Forge page stands (its title keeps the words)');
    // Lane W1 (founder order 2026-12-17: "simplicity is key"): the Forge
    // says what it is in one sentence at the top, then shows real
    // open-source software (from the content pack's Forge listing) with
    // name, one plain sentence, what it runs on, and a link to its makers.
    // The changelog, the bench and the invitation road are gone.
    for (const s of ["The Forge is Macksie's app store: free, open-source software you can get today.",
      'Apps for everyday use', 'Run at home, on your own server', 'For people who make software',
      'href="https://www.libreoffice.org/"', 'href="https://godotengine.org/"', 'href="https://nextcloud.com/"',
      'Runs on', 'not by Macksie',
      '⧉', 'href="https://github.com/macksie-forge/macksie"'])
      assert.ok(html.includes(s), 'forge carries: ' + s);
    assert.ok((html.match(/<li><strong><a href="https?:\/\//g) || []).length >= 25, 'forge lists real software, each linked to its makers');
    for (const s of ['Finished recently', 'Being worked on now', 'How to get in', 'December 1, 2026',
      'invitation', 'Sign the Scroll', 'still being built', 'MacksieOS', 'ᚦ', '⚜', '\u2014'])
      assert.ok(!html.includes(s), 'forge has shed: ' + s);
    assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
  }
});

test('journey page: intro first, nine locked stages, no menu', () => {
  // One continuous journey: /melee.html opens with the atmospheric
  // intro, never a selection menu. (The root is the First Tablet now;
  // the journey moved, unchanged.) Signup stays API-only
  // (/api/v1/signup) and is covered by the v1 signup test below.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'melee.html'), 'utf8');
  assert.ok(html.includes('id="introRune"'), 'intro rune first');
  assert.ok(html.includes('id="introWord"'), 'intro whisper present');
  const seals = [...html.matchAll(/data-stage="(\d)"/g)].map((m) => +m[1]);
  assert.deepEqual(seals, [0, 1, 2, 3, 4, 5, 6, 7, 8], 'nine stages, in order');
  assert.ok(!html.includes('class="gate'), 'no menu cards');
  assert.ok(html.includes('prefers-reduced-motion'), 'reduced-motion respected');
  assert.ok(!html.includes('name="username"'), 'no signup form on the public homepage');
  assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
});

const { spawn } = require('node:child_process');
test('v1 signup: consent, duplicate, fellowship separation, persistence', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44173;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  const post = (body) => fetch(base + '/api/v1/signup', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  let r = await post({ email: 'junk', consent: true });
  assert.equal(r.status, 422);
  r = await post({ email: 'a@example.com', consent: false, fellowshipInterest: false });
  assert.equal(r.status, 422); // neither chosen
  r = await post({ email: 'a@example.com', consent: true, identity: 'troll' });
  assert.equal(r.status, 201);
  let subs = JSON.parse(fs.readFileSync(path.join(dir, 'subscribers.json'), 'utf8')).subscribers;
  assert.equal(subs.length, 1); assert.equal(subs[0].identity, 'troll'); assert.equal(subs[0].status, 'pending');
  // fellowship-only: no mailing-list consent, separate store
  r = await post({ email: 'b@example.com', fellowshipInterest: true, identity: 'knight', consent: false });
  assert.equal(r.status, 201);
  subs = JSON.parse(fs.readFileSync(path.join(dir, 'subscribers.json'), 'utf8')).subscribers;
  assert.equal(subs.length, 1); // unchanged: fellowship did not join the list
  const apps = JSON.parse(fs.readFileSync(path.join(dir, 'applications.json'), 'utf8')).applications;
  assert.equal(apps.length, 1); assert.equal(apps[0].interest, 'fellowship');
  r = await post({ email: 'b@example.com', fellowshipInterest: true });
  const dup = await r.json(); assert.equal(dup.fellowship, 'already-recorded');
});
test('troll room frontend: dispatch client intact, chamber off the homepage', () => {
  // Approved Mission 035 homepage carries no chamber UI; the dispatch
  // client itself is unchanged and covered here.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  const js = fs.readFileSync(path.join(__dirname, '..', 'public', 'app.js'), 'utf8');
  assert.ok(!html.includes('data-dispatch-open'), 'no chamber markup on the public homepage');
  assert.ok(!/members online|active now|users joined/i.test(html + js));
  // chat client: authed-only fetch with credentials, history + post + report + ws
  for (const s of ['credentials', 'api/v1/trollroom', '/messages', '/report', 'WebSocket', 'sessionAlive', 'data-enter-chamber']) assert.ok(js.includes(s), s);
});

test('validateInterest accepts roundtable/architect and rejects junk', () => {
  assert.equal(validateInterest({ name: 'Sam', email: 'sam@example.com', interest: 'roundtable', message: 'hi' }).interest, 'roundtable');
  assert.equal(validateInterest({ name: 'Sam', email: 'sam@example.com', interest: 'architect' }).interest, 'architect');
  assert.ok(validateInterest({ name: '', email: 'sam@example.com', interest: 'roundtable' }).error);
  assert.ok(validateInterest({ name: 'Sam', email: 'junk', interest: 'roundtable' }).error);
  assert.ok(validateInterest({ name: 'Sam', email: 'sam@example.com', interest: 'vip' }).error);
  assert.ok(validateInterest({ name: 'Sam', email: 'sam@example.com', interest: 'roundtable', message: 'x'.repeat(1001) }).error);
});
