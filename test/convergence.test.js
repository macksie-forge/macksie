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

test('porch: the centre of the lapis butterfly is a plain link to the Round Table', () => {
  // The old porch woke and relit by script. The lapis home
  // (UI-Overhaul, wired 2026-12-22) is static: the centre is a
  // plain link, and the wake machinery is gone for good.
  const html = pub('index.html');
  assert.ok(html.includes('class="bfly-centre" href="/keepers"'), 'the centre opens the Round Table');
  assert.ok(!html.includes('function wake()') && !html.includes('porch-wake-v1') && !html.includes('<script'), 'no wake machinery, no script');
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

test('redesign: the lapis home: signed out first, no form leads, two shapes of one butterfly', () => {
  // The founder's 2026-12-12 order (no surface leads with a form)
  // stands, carried now by the lapis home (2026-12-22): the page
  // opens on the butterfly, sign-in is a button to its own page,
  // and no form or sheet stands on the face at all.
  const html = pub('index.html');
  assert.ok(!html.includes('<form'), 'no form on the front door');
  assert.ok(!html.includes('<dialog'), 'no sheet on the front door');
  assert.ok(!/<dialog[^>]* open/.test(html), 'no sheet is open on arrival');
  assert.ok(html.includes('class="bfly-grid lapis-grid is-wide"') && html.includes('class="bfly-grid lapis-grid is-narrow"'), 'two shapes of one butterfly: wide and narrow');
  assert.ok(html.includes('Pick a space to open it. No account needed.'), 'the home sentence stands verbatim');
  assert.ok(html.indexOf('Welcome to Macksie') < html.indexOf('bfly-grid'), 'the greeting comes first, then the butterfly');
});

test('redesign: the centre opens the Round Table; tiles without a page say so plainly', () => {
  const html = pub('index.html');
  assert.ok(html.includes('class="bfly-centre" href="/keepers"'), 'the centre opens the Round Table');
  assert.ok(html.includes('Open the Round Table'), 'the Table section carries its own door');
  // tiles with no website page ride to /soon.html, which says
  // plainly the room is coming (routes.json, the kit's own table)
  for (const line of ['Vault: Your files', 'Studio: Edit video', 'Office: Documents', 'Lantern: Find your way', 'Market: Shops', 'Dù: Your settings'])
    assert.ok(html.includes(line), 'app tile stands: ' + line);
  assert.equal((html.match(/href="\/soon\.html"/g) || []).length, 12, 'the six app tiles ride to the coming page on both grids');
});

test('round 3: devices, one butterfly rule, no doubled panel padding', () => {
  const html = pub('devices.html');
  assert.ok(/main section > h2:first-child\{margin-top:0\}/.test(html), 'a panel first heading does not stack 30px on the panel padding');
  assert.ok(/#signed-face\.hidden \+ \.bfly-rule\{display:none\}/.test(html), 'the second rule hides while the signed-in face is hidden');
  assert.equal((html.match(/<div class="bfly-rule"/g) || []).length, 2, 'both rules still exist for the signed-in layout');
});

test('round 3: troll, label air and a clean strike, no smudge shadow', () => {
  const html = pub('troll.html');
  assert.ok(/label\.gl\{margin:16px 0 6px\}/.test(html), 'labels have air above them');
  const last = html.slice(html.lastIndexOf('.no::after{'));
  assert.ok(/box-shadow:none/.test(last.slice(0, 120)), 'the strike no longer casts a blurred shadow');
  assert.ok(!/teal/i.test(html), 'no teal');
});

test('round 3: herald, the first story card keeps its top edge', () => {
  const html = pub('herald.html');
  assert.ok(/\.story:first-of-type,\.piece:first-of-type,\.src:first-of-type\{border-top:1px solid var\(--line\)\}/.test(html), 'first card is framed on all four sides');
});
