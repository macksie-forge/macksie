'use strict';
/* THE WORDLESS TEST — born of the founder's order 2026-11-28 ~18:31
   (the site speaks one language of signs), and REBORN of his WORDS
   ORDER 2026-11-30 ~09:03: he walked the live site on his phone and
   found the signs-only pages unusable — "None of this is usable and
   doesn't make any sense. I originally said no words or language but
   please add words and language." The settlement now:
     - the PORCH, the SCROLL, and the CHARTER keep their standing
       contracts (the landing's plain sentences, the one verbatim
       consent line, the law written whole) — those tests below are
       unchanged in force;
     - EVERY OTHER public page must SPEAK: its name in words, one
       plain explaining sentence, and a word beside every control —
       with the signs KEPT as frame and companions. The tests below
       pin the words present and the signs unremoved, so a regression
       in either direction fails.
   This test extracts VISIBLE text from each page — tags, attributes
   (aria-labels, titles), scripts, styles, and visually-hidden
   screen-reader spans removed — and asserts against it. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');

const PUB = path.join(__dirname, '..', 'public');
const read = (f) => fs.readFileSync(path.join(PUB, f), 'utf8');

/* ---------- visible-text extraction ---------- */
function visibleText(html) {
  let s = html
    .replace(/<!DOCTYPE[^>]*>/gi, ' ')
    .replace(/<!--[\s\S]*?-->/g, ' ')
    .replace(/<script[\s\S]*?<\/script>/gi, ' ')
    .replace(/<style[\s\S]*?<\/style>/gi, ' ')
    .replace(/<title[\s\S]*?<\/title>/gi, ' ');
  const tagRe = /<\/?([a-zA-Z][a-zA-Z0-9]*)((?:[^>"']|"[^"]*"|'[^']*')*)>/g;
  const voidEls = new Set(['br', 'img', 'input', 'meta', 'link', 'hr', 'source', 'path', 'circle', 'rect', 'line', 'use']);
  let out = '', last = 0, skip = 0, m;
  while ((m = tagRe.exec(s))) {
    if (skip === 0) out += s.slice(last, m.index) + ' ';
    last = tagRe.lastIndex;
    const full = m[0], name = m[1].toLowerCase(), attrs = m[2] || '';
    const closing = full.startsWith('</');
    const selfClose = full.endsWith('/>') || voidEls.has(name);
    const hidden = /class="[^"]*\bvh\b/.test(attrs) || /aria-hidden="true"/.test(attrs);
    if (closing) { if (skip > 0) skip--; }
    else if (!selfClose && (skip > 0 || hidden)) skip++;
  }
  if (skip === 0) out += s.slice(last);
  return out.replace(/&[a-z]+;|&#\d+;/g, ' ').replace(/\s+/g, ' ').trim();
}
const wordsOf = (text) => [...new Set(text.match(/[A-Za-zÀ-ÿ]{2,}/g) || [])];
function assertWordless(page, html, allow) {
  const extra = wordsOf(visibleText(html)).filter((w) => !allow.includes(w));
  assert.deepEqual(extra, [], page + ' shows words beyond its allowlist: ' + extra.join(', '));
}

/* ---------- the static pages ---------- */
test('the landing speaks plain words, the plan\'s sentences and no others', () => {
  // The landing is no longer wordless BY THE FOUNDER'S OWN LATER ORDERS:
  // the language law 2026-11-29 ~14:19 (simple words ride beside the
  // signs), the homepage plan ~16:00 ("symbol first, simple word beside
  // it" + one plain line under the butterfly), and the presentation law
  // ~20:07 (every page explains itself in one plain sentence first).
  // The porch may therefore speak exactly the plan's English sentences —
  // the artwork's caption, the one-liner, the hint, the post invitation,
  // the Scroll's words, the form labels, the door words, the verbatim
  // consent — and no others. (The other four languages live in the
  // page's script, which is not its face; the consent is never
  // translated.)
  const line = 'Macksie is a place on the internet owned by the people who live here, no ads, no tracking, and your data stays yours.';
  // The hint was rewritten 2026-12-01 (clarity overhaul): the centre is
  // a ringed disc now, not a star, and the words say so.
  const hint = 'Touch the ringed circle in the middle. The butterfly wakes, and every room lights up.';
  const postText = 'Anyone can write here. You do not need an account. The Round Table reads each post before it appears.';
  const postBtn = 'Write a post';
  const scrollText = 'Macksie opens by invitation only. Leave your email here. If a place opens, we will write to you.';
  const consent = 'Record my interest in an invitation, a petition, not a promise. ' +
    'It is not membership, and it may never be called. Your address is never sold or shared.';
  const notes = 'Also send me occasional progress notes. A separate choice. We email a confirmation link first, and nothing is confirmed until you click it. Unsubscribe at any time.';
  // The centre line (founder's order, 2026-11-30 ~22:00): the middle
  // circle represents heaven and hell, said in plain words under the
  // butterfly. One more of the plan's sentences, and no others.
  const centreLine = 'The circle in the middle is Heaven and Hell.';
  const allow = ['MACKSIE', 'VIA', 'LACTEA', 'EN',
    ...wordsOf(line), ...wordsOf(hint), ...wordsOf(centreLine), ...wordsOf(postText), ...wordsOf(postBtn),
    // The zero-friction loop item: the porch's own composer — the Write
    // door no longer lands on the gate; writing happens on the porch,
    // so its labels and the claim link stand on the face.
    ...wordsOf('A mask name'), ...wordsOf('Your post'),
    ...wordsOf('Sound or a short film, if you like'),
    ...wordsOf('Claim the name at the Troll Gate'),
    ...wordsOf(scrollText), ...wordsOf('The Scroll'),
    ...wordsOf('Email'), ...wordsOf('Name, if you wish'), ...wordsOf('Add my name'),
    ...wordsOf(consent), ...wordsOf(notes),
    ...wordsOf('Charter Library Bank Plaza Forge Write Live Commons Games Ivy Harp Museum Herald'),
    // WAVE 1 (2026-12-01): the chips now also carry the new canonical
    // doors (Invite, Know, Table, Shops, Meet) and the Play name, and
    // the space-detail line under the butterfly speaks its hint.
    // Photos joined the chips when space 7 became a door (2026-12-01).
    ...wordsOf('Invite Know Table Shops Meet Play Photos'),
    ...wordsOf('Every space on the butterfly has its name in words. Touch a named space to read what it is. A door opens its room; the other spaces live in the app for members.'),
    // The clarity overhaul (founder's verdict 2026-12-01 ~07:34 — "it's
    // all confusing"): the porch now also carries a Start here block,
    // a How this works section, and one line after the Scroll's text.
    // These sentences, in plain words, and no others.
    ...wordsOf('Start here'),
    ...wordsOf('Look around. These rooms are open to everyone:'),
    ...wordsOf('Play the door game, the road to the password that unlocks the app.'),
    ...wordsOf('Play the game'),
    ...wordsOf('Or ask for an invitation. Leave your email on the Scroll, lower on this page.'),
    ...wordsOf('Go to the Scroll'),
    ...wordsOf('The Play door leads to the door game, the road to the password for the app download.'),
    ...wordsOf('How this works'),
    ...wordsOf('Macksie opens by invitation only, and members own their data. There are no ads and no tracking. The butterfly has 33 spaces, and each space is a room. Every door is labelled in words, on the butterfly and on the buttons below it, so you always know where a door leads.'),
    ...wordsOf('After you add your name, we will email you only if a place opens. Nothing else.'),
    // THE ONE-VIEWPORT PORCH (founder's orders, 2026-12-02 ~19:24 +
    // ~19:25): the porch's face is now the title, the grid, the one
    // plain line, the centre line, and the LOGIN BOX with its invite
    // line — these words, and no others. (The composer, the chips,
    // the Start-here and How sections and the Scroll form have left
    // the face; their words above stay allowed only where other
    // pages still speak them — the face itself is pinned by the
    // includes() checks below and the porch contract in api.test.js.)
    ...wordsOf('Member sign-in'), ...wordsOf('Password'), ...wordsOf('Sign in'),
    // RUN 12 (homepage sense pass): the porch once again carries ONE
    // plain sentence saying what Macksie is (the founder's Dec 6 order
    // — "i want everything to make sense" — supersedes the Dec 3
    // striking of the old line, whose exact text stays struck below),
    // the signed-in button says where it goes, and the invite link
    // names the waiting list instead of only the Scroll's lore name.
    ...wordsOf('Macksie is your own place on the internet: keep your files and photos, message your people, and play games, with free books, music, and films to enjoy. No ads, no tracking, and your data stays yours.'),
    ...wordsOf('Continue to your account'),
    // Lane W1 (open doors, live 2026-12-14): the invite line says come in,
    // no invitation needed, and links to saving a name (optional).
    ...wordsOf('New here? Come in. No invitation needed.'),
    ...wordsOf('Save a name to keep your things (optional)'),
    ...wordsOf('Name or email'),
    // RUN 12, second pass (the audit's residuals): the language button
    // names itself, the centre's label also says what the centre IS,
    // Dù's greeting label says who she is, and three door lines that
    // still spoke lore now speak plainly.
    ...wordsOf('Language: EN'),
    ...wordsOf('The centre, Heaven and Hell. It is where reported posts are judged in public. Touch the circle and the butterfly lights up.'),
    ...wordsOf('Dù, the Macksie fairy, says hello in signs, tap to see her next sign.'),
    ...wordsOf('The games room: kart racing, fighting, and adventure games you can play right here in your browser.'),
    ...wordsOf('Where software is made and published · Macksie\'s own workshop and shop window.'),
    ...wordsOf('The Harp: music and podcasts. Members can leave a tip address here, so listeners who enjoyed their work can tip them.'),
    // THE REDESIGN (founder's order, 2026-12-12: one screen, usable
    // signed out, plain words): one how-to line, the two-colour key,
    // the footer links, Du's name, and the three sheets.
    ...wordsOf('Tap a purple room to open it. No account needed. Tap the middle to see the list.'),
    ...wordsOf('Open now'), ...wordsOf('In the app, for members'),
    ...wordsOf('Write under a troll name'), ...wordsOf('Read the Charter'),
    ...wordsOf('You do not need this to look around.'),
    ...wordsOf('Rooms you can open now'),
    ...wordsOf('No account needed to look around. The other rooms are in the Macksie app, for members.'),
    ...wordsOf('Close'), ...wordsOf('Dù, your guide'),
    // THE LAPIS HOME (UI-Overhaul, wired 2026-12-22): the landing is
    // the kit page now. Its face speaks exactly these sentences and
    // tile names, and no others.
    ...wordsOf('Welcome to Macksie'),
    ...wordsOf('Pick a space to open it. No account needed.'),
    ...wordsOf('Start without an account'), ...wordsOf('Sign in'),
    ...wordsOf('Talk Plaza Market Ivy Harp Herald Library Photos Vault Studio Office Melee Bank Forge Lantern'),
    ...wordsOf('Every tile opens. Sign in later and what you made comes with you.'),
    ...wordsOf('Heaven and Hell'), ...wordsOf('The Round Table'),
    ...wordsOf('The Round Table keeps Macksie fair: reports, holds and appeals, in the open.'),
    ...wordsOf('Open the Round Table'),
    ...wordsOf('The Commons Tally Proof The Charter The Accords Source code')];
  const html = read('index.html');
  assertWordless('index.html', html, allow);
  // THE WORDS STRUCK (founder's verdict, 2026-12-03 ~11:51 — "too
  // many words"): the one plain line and the centre line no longer
  // stand on the porch's face at all. The face is the title, the
  // butterfly, the login box and the invite line — the allowlist
  // above still bounds every word the face may show.
  assert.ok(!visibleText(html).includes(line), 'the OLD plain line stays struck from the face');
  assert.ok(visibleText(html).includes('Welcome to Macksie'), 'the lapis greeting stands on the face');
  assert.ok(visibleText(html).includes('Pick a space to open it. No account needed.'), 'the home sentence stands on the face');
  assert.ok(!visibleText(html).includes(centreLine), 'the centre line is struck from the face');
  // The consent stood on the porch until the founder's one-viewport
  // order (2026-12-02 ~19:24) struck the porch's Scroll form: the
  // sentence lives on the Scroll's own page now (pinned there
  // below), and the porch speaks its invite line instead.
  assert.ok(!visibleText(html).includes('Come in'), 'the gate text is gone from the face (no Come in modal, founder order 2026-12-21)');
  assert.ok(!visibleText(html).includes('opens by invitation'), 'no invitation talk on the porch (open doors)');
});

test('words: the Scroll speaks plainly, and the honest line stands byte-verbatim', () => {
  // The wordless Scroll was retired by the founder's clarity verdict
  // (2026-12-01 ~07:34): a stranger must be able to read what the
  // Scroll is and what it asks. The page was then SIMPLIFIED in the
  // Scroll simplification (live on production 2026-12-07, reconciled
  // into this tree 2026-12-12): it asks for an email only — no name,
  // place or come-as fields, no tick boxes — and in place of the old
  // consent sentence it carries one honest line, byte-verbatim.
  const honest = 'Joining the list is asking, not joining — we write only if a place opens, and your address is never sold or shared.';
  const devicesLine = 'Already a member? Join this device, or see your devices';
  const allow = ['MACKSIE', ...wordsOf(honest), ...wordsOf(devicesLine),
    ...wordsOf('The Scroll is Macksie\'s letter list. You do not need it to come in: Macksie is open to everyone at the Troll Gate.'),
    ...wordsOf('The Scroll'), ...wordsOf('Email'),
    ...wordsOf('Add my name'),
    ...wordsOf('Home The Gate The Charter The Plaza The Commons The Forge The Ivy The Harp you are here')];
  const html = read('enter.html');
  assertWordless('enter.html', html, allow);
  assert.ok(visibleText(html).includes('Joining the list is asking, not joining'), 'the honest line stands verbatim');
  assert.ok(!html.includes('id="place"') && !html.includes('id="identity"'), 'the simplified Scroll asks for an email only');
});

test('words: the media rooms speak, name, one sentence, labelled controls; the signs stay', () => {
  const ivy = read('ivy.html'), harp = read('harp.html'), pod = read('podcast.html');
  for (const [page, src, name] of [['ivy', ivy, 'The Ivy'], ['harp', harp, 'The Harp'], ['podcast', pod, 'The Podcast Room']])
    assert.ok(visibleText(src).includes(name), page + ': the name stands in words');
  assert.ok(visibleText(ivy).includes('The Ivy is the video room'), 'ivy: the explaining sentence');
  assert.ok(visibleText(harp).includes('The Harp is the music room'), 'harp: the explaining sentence');
  assert.ok(visibleText(pod).includes('The Podcast Room is where you shelve podcast feeds'), 'podcast: the explaining sentence');
  for (const s of ['Add feed', 'Podcast feed address', 'Take your shelf (OPML)', 'Bring a shelf (OPML)', 'Unshelve', 'Hear it'])
    assert.ok(visibleText(pod).includes(s) || pod.includes(s), 'podcast control speaks: ' + s);
  for (const s of ['Server', 'Username', 'Password', 'Playlist address'])
    assert.ok(visibleText(ivy).includes(s) || ivy.includes(s), 'ivy field speaks: ' + s);
  // the signs stay, as frame and companions; counts are still tallies
  assert.ok(ivy.includes('❧') && harp.includes('♫') && pod.includes('◎'), 'the room signs stay');
  for (const [page, src] of [['ivy', ivy], ['harp', harp], ['podcast', pod]])
    assert.ok(src.includes('const tally'), page + ': counts are still tallies beside their words');
});

test('words: the library speaks, and the works still arrive as data', () => {
  // The room speaks now (words order). The shelf itself is still
  // CONTENT — titles, authors, license lines — and arrives as data
  // from /api/v1/library, never as words baked into the page.
  const lib = read('library.html');
  const vis = visibleText(lib);
  assert.ok(vis.includes('The Library'), 'the name stands in words');
  assert.ok(vis.includes('The Library holds books, music, and films that are free for everyone.'), 'the explaining sentence names all three kinds (clarity overhaul 2026-12-01)');
  assert.ok(vis.includes('public domain or freely licensed'), 'the shelf note says why the works are free');
  assert.ok(vis.includes('Loading'), 'the loading state speaks');
  assert.ok(lib.includes('♞'), 'library: the knight\'s sign keeps the shelf');
  assert.ok(lib.includes("fetch('/api/v1/library')"), 'library: the shelf arrives as data');
  assert.ok(!lib.includes('Alice') && !lib.includes('Gutenberg'), 'library: no work is baked into the page');
});

test('words: the troll gate speaks, and its truth still stands in signs', () => {
  const html = read('troll.html');
  const vis = visibleText(html);
  assert.ok(vis.includes('The Troll Gate'), 'the name stands in words');
  assert.ok(vis.includes('The Troll Gate is where anyone may write under a made-up name.'), 'the explaining sentence');
  for (const s of ['Email address', 'Troll name', 'Password', 'Troll name or email', 'Your post'])
    assert.ok(vis.includes(s), 'the form speaks: ' + s);
  // the lesser key: a lit row of what it opens, a struck row of what it
  // cannot — the sentence itself rides the row's aria-label only.
  // THE SETTLEMENT (2026-11-28 ~18:45, later than the wordless order)
  // overrides one sign: trolls hold a mailbox inside the kingdom now,
  // so ✉ stands LIT beside ♡ (the room that opened to them); the
  // struck row keeps the number and member-Talk only.
  assert.ok(html.includes('ᚨ ⚔ ᛟ ∩ ✉ ♡'), 'the lit row stands, mail and the room among its signs');
  assert.ok(!html.includes('<span class="no">✉</span>'), 'mail is no longer struck');
  assert.ok(html.includes('<span class="no">☎</span>'), 'no number, struck');
  assert.ok(html.includes('<span class="no">ᚨ</span>'), 'no member-Talk, struck');
  // standing is a row of 33 sockets; counts are tallies; the rope of a
  // post is a gauge of pips — no digit is ever the chrome's voice
  assert.ok(html.includes('sockets'), 'the 33-socket standing row is wired');
  assert.ok(html.includes('const tally'), 'counts are piles, never digits');
  assert.ok(html.includes('id="rope"'), 'the rope gauge is wired');
  // report reasons are signs; the flag is the button
  for (const s of ['≋', '✷', '⚖', '⋯', '⚑']) assert.ok(html.includes(s), 'report sign stands: ' + s);
});

test('words: plaza, commons, forge, soon speak, signs kept', () => {
  const plaza = read('plaza.html'), commons = read('commons.html');
  for (const [page, src, name, sentence] of [
    ['plaza', plaza, 'The Plaza', 'The Plaza is Macksie\'s front page for public posts.'],
    ['commons', commons, 'The Commons', 'The Commons is where troll posts stand in the open.']]) {
    const vis = visibleText(src);
    assert.ok(vis.includes(name), page + ': the name stands in words');
    assert.ok(vis.includes(sentence), page + ': the explaining sentence');
    assert.ok(vis.includes('Nothing stands here yet.'), page + ': the empty state speaks');
    assert.ok(src.includes('const tally'), page + ': marks are still tallies beside their words');
  }
  const forge = read('forge.html');
  // The founder's verdict (2026-12-01 ~14:05) rebuilt the Forge: the
  // explaining sentence now says what the Forge is and what a visitor
  // can do, in plain words; the unverifiable lore tiles (✎∞ the
  // founders' invites, ☾ the wake) are CUT, and the mirror ⧉ stands
  // alone, opening on the code's new GitHub home.
  assert.ok(visibleText(forge).includes("The Forge is Macksie's app store"), 'forge: the explaining sentence');
  assert.ok(forge.includes('⧉') && forge.includes('href="https://github.com/macksie-forge/macksie"'), 'the mirror stands, on the new home');
  assert.ok(!forge.includes('✎∞') && !forge.includes('☾'), 'the lore tiles are cut');
  const soonVis = visibleText(read('soon.html'));
  assert.ok(soonVis.includes('◔') && soonVis.includes('Soon') && soonVis.includes('not built yet'), 'soon speaks: sign, name, one sentence');
});

test('words: atrium, kart, realm, soon speak, name, one plain sentence, a way out (run 10, lane D)', () => {
  // Run 9 judged these four orphan pages against the words law and
  // they failed: no plain what-it-is sentence at the top (all four),
  // and realm + soon had no way out. Run 10 (lane D) brought them up
  // to the law in the existing Midnight Garden idiom and promoted
  // them to the served set (world.test.js pins them serving). These
  // pins hold the law on their faces: the name in words, the exact
  // plain sentence at the top, and a labelled link back to the
  // entrance (href="/") on every one.
  const cases = [
    ['atrium.html', 'THE ATRIUM',
      'The Atrium is a walkable observatory room. Walk around, meet the characters, and use the doors to visit other Macksie rooms.'],
    ['kart.html', 'TUKTUKKART',
      'TukTukKart is a small kart racing game. Drive one lap around the track, pass the gates in order, and finish as fast as you can.'],
    ['realm.html', 'The Manor',
      "The Manor is Macksie's member room, join or sign in here, then use your rooms to ask questions, share words, and send private messages."],
    ['soon.html', 'Soon',
      'This Macksie room is not built yet. There is nothing to do here for now, so head back to the entrance.'],
  ];
  for (const [page, name, sentence] of cases) {
    const html = read(page), vis = visibleText(html);
    assert.ok(vis.includes(name), page + ': the name stands in words');
    assert.ok(vis.includes(sentence), page + ': the plain sentence stands at the top');
    assert.ok(html.includes('href="/"'), page + ': a way out to the entrance stands');
  }
  // the way out is labelled in words on each page, never a bare sign
  assert.ok(visibleText(read('atrium.html')).includes('The entrance'), 'atrium: the way out is labelled');
  assert.ok(visibleText(read('kart.html')).includes('The entrance'), 'kart: the way out is labelled');
  assert.ok(visibleText(read('realm.html')).includes('Back to the entrance'), 'realm: the way out is labelled');
  assert.ok(visibleText(read('soon.html')).includes('Return to the entrance'), 'soon: the way out is labelled');
  // every button on the four pages carries words — visible text or an
  // aria-label (the kart's touch steer buttons keep their signs as
  // decoration beside their word labels, never instead of them)
  for (const [page] of cases) {
    const html = read(page);
    for (const m of html.matchAll(/<button\b([^>]*)>([\s\S]*?)<\/button>/g)) {
      const label = (m[1].match(/aria-label="([^"]+)"/) || [])[1] || '';
      const text = m[2].replace(/<[^>]*>/g, '').replace(/&[a-z]+;/g, ' ').trim();
      assert.ok(/[A-Za-z]{2,}/.test(text) || /[A-Za-z]{2,}/.test(label),
        page + ': a button speaks in words (text or aria-label)');
    }
  }
});

test('words: the Charter keeps its law; its nav signs now carry words', () => {
  // The clarity verdict (2026-12-01) retired the sign-only nav: every
  // link in the Charter's chrome now carries its word beside its sign.
  // The Charter text itself is untouched (pinned elsewhere, verbatim).
  const html = read('charter.html');
  const nav = html.slice(0, html.indexOf('</header>'));
  assertWordless('charter nav', nav, ['MACKSIE',
    ...wordsOf('Home The Gate The Scroll The Plaza The Commons The Ivy The Harp The Charter you are here')]);
  assert.ok(html.includes('The Amendment Ledger'), 'the law itself stays written, whole');
});

test('words: the restored prose stays restored, untouched pages keep their shed prose', () => {
  // The words order restored plain labels to the media rooms; the net
  // now pins them PRESENT. Pages outside the words pass (the landing,
  // the Scroll) keep the prose they shed in the wordless conversion.
  const restored = {
    'podcast.html': ['Shelve a feed', 'Unshelve'],
    'ivy.html': ['Channels'],
    'harp.html': ['Podcast Room'],
  };
  for (const [page, strs] of Object.entries(restored)) {
    const src = read(page), vis = visibleText(src);
    for (const s of strs) assert.ok(vis.includes(s) || src.includes(s), page + ' speaks again: ' + s);
  }
  const gone = {
    'index.html': ['WHAT WAS', 'WHAT MAY BE', 'You held the sun', 'a scribe passed this way'],
    'enter.html': ['The world opens by invitation', 'Leave your name', 'Already hold a key?'],
  };
  for (const [page, strs] of Object.entries(gone)) {
    const vis = visibleText(read(page));
    for (const s of strs) assert.ok(!vis.includes(s), page + ' has shed: ' + s);
  }
});

/* ---------- the served pages: 404 + the troll gate ---------- */
async function withServer(t, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-wordless-'));
  const port = 44210 + Math.floor(Math.random() * 400);
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')],
    { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return fn(base);
}

test('words: the 404 stone speaks', async (t) => {
  await withServer(t, async (base) => {
    const r = await fetch(base + '/no-such-space');
    assert.equal(r.status, 404);
    const html = await r.text();
    assert.ok(html.includes('NOT WRITTEN'), 'the title keeps its words');
    const vis = visibleText(html);
    assert.ok(html.includes('▢'), 'the stone shows (aria-hidden now, the words carry it)');
    assert.ok(vis.includes('Not written'), 'the stone speaks its name');
    assert.ok(vis.includes('There is no page at this address.'), 'the stone explains itself');
    assert.ok(vis.includes('Home') && vis.includes('The Scroll'), 'the doors are named');
  });
});

test('words: the troll gate answers in words', async (t) => {
  await withServer(t, async (base) => {
    // a bad word at the gate: the refusal sign, and the reason in words
    const bad = await (await fetch(base + '/trolls/confirm?token=junk')).text();
    assert.ok(bad.includes('THE WORD IS NOT KNOWN'), 'the refusal title keeps its words');
    const badVis = visibleText(bad);
    assert.ok(badVis.includes('✕'), 'the refusal sign stands');
    assert.ok(badVis.includes('This link is not known.'), 'the refusal explains itself in words');
    assert.ok(badVis.includes('Troll Gate'), 'the way back is named');
    // a true word: the gate opens — the troll's own name, the key sign,
    // and the safekeeping words standing on the page beside it
    const su = await fetch(base + '/api/v1/trolls/signup', {
      method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Forwarded-For': '10.9.0.1' },
      body: JSON.stringify({ email: 'grub@example.com', name: 'Grub', consent: true, password: 'under-the-bridge-9' }), // the settlement: real accounts carry passwords
    });
    assert.equal(su.status, 201);
    const { devConfirmUrl } = await su.json();
    assert.ok(devConfirmUrl, 'dev confirm link present without SMTP');
    const open = await (await fetch(devConfirmUrl)).text();
    const cred = (open.match(/<code>([^<]+)<\/code>/) || [])[1] || '';
    assert.ok(cred.length >= 20, 'the credential is shown');
    const vis = visibleText(open);
    assert.ok(vis.includes('ᚦ') && vis.includes('⚿') && vis.includes('∩'), 'mask, key, and bridge signs stand');
    assert.ok(vis.includes('This is your troll key.'), 'the key is explained in words');
    assert.ok(vis.includes('Grub'), 'the troll\'s own name stands');
  });
});

test('words: run 10 language sweep, errors and boxes say what to do (lane A2)', () => {
  const fs2 = require('node:fs');
  const path2 = require('node:path');
  const pub = (f) => fs2.readFileSync(path2.join(__dirname, '..', 'public', f), 'utf8');
  // no bare "Refused." fallback anywhere a member can hit it
  for (const f of ['devices.html', 'keepers.html', 'meet.html']) {
    assert.ok(!pub(f).includes("'Refused.'"), f + ' has no bare Refused. fallback');
    assert.ok(pub(f).includes('That did not work. Check what you typed and try again.'), f + ' error says what to do next');
  }
  const trolls = fs2.readFileSync(path2.join(__dirname, '..', 'trolls.js'), 'utf8');
  assert.ok(!trolls.includes("'Refused.'") && !trolls.includes('"Refused."'), 'trolls.js has no bare Refused.');
  // the password gates name their button action in words
  for (const f of ['grid.html', 'triangle.html', 'black-gate.html']) {
    assert.ok(pub(f).includes('aria-label="Enter with this password"'), f + ' gate button names its action');
  }
  // boxes give a real example or a plain instruction, never a bare lore word
  assert.ok(pub('keepers.html').includes('keepersKeyPh: "Type the keeper key"'), 'keeper key box says what to type');
  assert.ok(pub('directory.html').includes('placeholder="For example: a hair salon"'), 'directory name box gives an example');
  assert.ok(pub('ivy.html').includes('ivySeekChannel: "Search for a channel"'), 'channel box says Search, not Seek');
  assert.ok(pub('realm.html').includes('placeholder="For example: dame, knight, troll"'), 'seals box marks its example as an example');
});
