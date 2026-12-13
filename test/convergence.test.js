'use strict';
/* WEBSITE ← DESKTOP CONVERGENCE (2026-12-07). Pins for the guest-check
   fixes and the shared look: the porch's centre circle answers a
   touch with a visible relight; Ivy's channel player stays out of
   sight until a channel is chosen (no empty "Unable to play media"
   box); the runic signs ship their own font so they never draw as
   boxes; Terms/Privacy links wait for real pages; the shared sheet
   wears the app's purple system. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const pub = (f) => fs.readFileSync(path.join(__dirname, '..', 'public', f), 'utf8');

test('porch: touching the centre of an awake butterfly relights the rooms', () => {
  const html = pub('index.html');
  const wake = html.slice(html.indexOf('function wake()'), html.indexOf('/* the entrance wave itself */'));
  assert.ok(wake.includes('bloom()'), 'the halo still blooms');
  assert.ok(/classList\.remove\("lit"\)/.test(wake) && /lightSpace\(n\)/.test(wake), 'awake: rooms rest, then light again one by one');
  assert.ok(html.includes('deva.addEventListener("click"'), 'the centre listens for a click');
});

test('ivy: the channel player is hidden until a channel plays; only fatal errors dim it', () => {
  const html = pub('ivy.html');
  assert.ok(/<video id="tv"[^>]* hidden>/.test(html), 'no empty player box before a channel is chosen');
  assert.ok(html.includes('tv.hidden = false;'), 'choosing a channel shows the player');
  assert.ok(html.includes('data.fatal'), 'a recoverable hls hiccup does not declare the channel dead');
});

test('glyphs: the runic signs ship a self-hosted font and the stray ⤒ is gone', async () => {
  const css = pub('pro.css');
  assert.ok(css.includes('"Macksie Runic"') && css.includes('unicode-range:U+16A0-16FF'), 'runic font face declared for the runic block only');
  assert.ok(fs.statSync(path.join(__dirname, '..', 'public', 'assets', 'noto-sans-runic.ttf')).size > 5000, 'the font file is bundled');
  assert.ok(/--sans:"Inter","Macksie Runic"/.test(css), 'the runic face rides the sans stack');
  for (const f of ['bank.html', 'meet.html', 'podcast.html', 'keepers.html', 'troll.html']) assert.ok(!pub(f).includes('⤒'), f + ' has no ⤒');
});

test('join/enter: Terms/Privacy links only if those pages exist', () => {
  const has = (n) => fs.existsSync(path.join(__dirname, '..', 'public', n + '.html'));
  const enter = pub('enter.html');
  for (const n of ['terms', 'privacy']) {
    if (has(n)) assert.ok(enter.includes('/' + n), 'enter links /' + n);
    else assert.ok(!enter.includes('href="/' + n + '"'), 'no link to a page that does not exist: /' + n);
  }
});

test('shared look: the purple system, lavender wash, 6px controls, focus ring, framed room', () => {
  const css = pub('pro.css');
  for (const s of ['--wash:#F3EEFA', '--wash-line:#DCCFF0', '#5E2B97', 'border-radius:6px', 'rgba(94,43,151,.28)', 'border-radius:12px']) assert.ok(css.includes(s), 'pro.css carries ' + s);
  assert.ok(!/teal|#0[0-9a-f]{2}[89a-f][0-9a-f]{2}\b.*accent/i.test(css.split('CONVERGENCE LAYER')[1]), 'no teal/green accent in the convergence layer');
  assert.ok(/body:not\(:has\(svg#grid\)\) main/.test(css), 'the framed room skips the porch');
});

/* ---------- round 2: page-by-page polish pins ---------- */
test('round 2: Bank and Troll get the doorway hairline; Troll has one frame only', () => {
  const css = pub('pro.css').split('CONVERGENCE ROUND 2')[1];
  assert.ok(css && /main > \.titlerow \+ \.sub:not\(:has\(\+ \.sub\)\)/.test(css) && css.includes('border-bottom:1px solid var(--wash-line)'), 'titlerow pages close the doorway with the wash line');
  const troll = pub('troll.html');
  assert.ok(/\nsection\{margin-top:30px\}/.test(troll), 'troll sections are plain parts of the room');
  assert.ok(!/section\{[^}]*padding:24px/.test(troll) && !/section\{[^}]*border-radius:18px/.test(troll), 'no inner panel frame inside the room frame');
});

test('round 2: Forge and Accords headings share the room treatment', () => {
  const css = pub('pro.css').split('CONVERGENCE ROUND 2')[1];
  assert.ok(/body\.forge main \.article h2\{[^}]*letter-spacing:0;[^}]*text-transform:none/.test(css), 'forge heads: no tracked capitals');
  assert.ok(/\.charter \.charter-h\{[^}]*letter-spacing:0/.test(css), 'accords heads: no tracked heads');
  assert.ok(/\.charter \.foundations[^{]*\{[^}]*margin-left:0/.test(css), 'accords lists stand on the one left edge');
  assert.ok(/\.forge \.article \.body\{margin-left:0/.test(css), 'forge body text stands on the one left edge');
  assert.ok(!/teal|#[0-9a-f]{0,2}9[0-9a-f]{2}\b/i.test(css.replace(/#9A7B24/gi, '')), 'round 2 adds no new accent colour');
});

test('redesign: one screen, signed out first — no sign-in card leads, two shapes of one butterfly', () => {
  // Supersedes round 2's "door first" phone porch: the founder's order of
  // 2026-12-12 says no surface may lead with a form or a sign-in card.
  const html = pub('index.html');
  assert.ok(html.indexOf('<dialog id="signinSheet"') < html.indexOf('id="loginForm"'), 'the sign-in form lives inside a closed sheet');
  assert.ok(html.indexOf('id="grid"') < html.indexOf('<dialog id="signinSheet"'), 'the butterfly comes first');
  assert.ok(!/<dialog[^>]* open/.test(html), 'no sheet is open on arrival');
  assert.ok(html.includes('var PHONE_COLS') && html.includes('max-width:640px'), 'a phone stands the same 16 a side in tall columns');
  assert.ok(html.includes('Macksie is your own place on the internet: keep your files and photos, message your people, and play games, with free books, music, and films to enjoy — no ads, no tracking, and your data stays yours.'), 'run #12 homepage sentence stands verbatim');
  assert.ok(html.includes('viewBox="0 0 880 560"'), 'the authored geometry stays in the markup');
});

test('redesign: the centre lights the rooms and lists the open ones; app rooms explain themselves', () => {
  const html = pub('index.html');
  assert.ok(html.includes('deva.addEventListener("click", touchCentre)'), 'the centre listens');
  assert.ok(/function touchCentre\(\)\{\s*wake\(\);[\s\S]*?roomsSheet\.showModal\(\)/.test(html), 'it wakes, then lists');
  assert.ok(/if \(!door\)\{\s*g\.addEventListener\("click", function\(\)\{ openCard\(c\.n\); \}\)/.test(html), 'a room with no page answers a tap in words');
});

test('round 3: devices — one butterfly rule, no doubled panel padding', () => {
  const html = pub('devices.html');
  assert.ok(/main section > h2:first-child\{margin-top:0\}/.test(html), 'a panel first heading does not stack 30px on the panel padding');
  assert.ok(/#signed-face\.hidden \+ \.bfly-rule\{display:none\}/.test(html), 'the second rule hides while the signed-in face is hidden');
  assert.equal((html.match(/<div class="bfly-rule"/g) || []).length, 2, 'both rules still exist for the signed-in layout');
});

test('round 3: troll — label air and a clean strike, no smudge shadow', () => {
  const html = pub('troll.html');
  assert.ok(/label\.gl\{margin:16px 0 6px\}/.test(html), 'labels have air above them');
  const last = html.slice(html.lastIndexOf('.no::after{'));
  assert.ok(/box-shadow:none/.test(last.slice(0, 120)), 'the strike no longer casts a blurred shadow');
  assert.ok(!/teal/i.test(html), 'no teal');
});

test('round 3: herald — the first story card keeps its top edge', () => {
  const html = pub('herald.html');
  assert.ok(/\.story:first-of-type,\.piece:first-of-type,\.src:first-of-type\{border-top:1px solid var\(--line\)\}/.test(html), 'first card is framed on all four sides');
});
