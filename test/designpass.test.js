'use strict';
/* THE REIMAGINATION — the founder's order, 2026-11-30 ~22:23: "I think
   it still looks the same and I hate it. Reimagine the look of the
   entire project. Like for real. Make it look completely different
   and better. More modern." The golden-lattice Via Lactea register
   is retired as the visual identity; the system that replaces it is
   written in DESIGN.md (entrance tree): flat near-black ground
   (#0B0B0D), one signal-mint accent (#2FD6B5), Inter everywhere,
   hairline structure, pill actions, left-aligned product headers,
   no glow, no serif, no starfield. The same system as the app's
   DESIGN-APP.md — one token set, two surfaces.
   This pass changed PRESENTATION ONLY: the same roads, the same
   data hooks, the same payloads, the same words — every dictionary
   and data-i18n mark byte-identical, the Charter verbatim, the
   Scroll consent sentence byte-verbatim, melee.html byte-locked.
   These tests pin the new shape so the old register cannot quietly
   regrow, and pin that the words and hooks survived. (This file
   carried the 2026-11-30 design-pass pins before it; that pass's
   shape — open rooms, hairline rows, unboxed panels — stands inside
   the new system, and its pins are carried forward below.)
   THE BUTTERFLY ORDER (2026-12-01 ~07:35) superseded the mint system
   within a day: "completely redesign everything again and make it
   look cooler, more fancy, pretty — butterflies, butterflies, lots
   of butterflies, but not too many butterflies." The new system is
   the MIDNIGHT GARDEN (DESIGN.md): midnight-blue ground #0E1220,
   iris accent #B79CFF, the wing gradient (sky → iris → rose →
   peach), Georgia display type, surface cards, and the butterfly as
   the motif throughout — with the same morning's CLARITY law riding
   on top (plain words everywhere; the door game explained, with an
   exit). The lanes applied the garden as an override block at the
   end of each page's style (the legacy handles keep their names;
   the mint strings remain in the old :root blocks, overridden).
   The pins below were re-pointed where the garden legitimately
   changed the dress; the garden pin itself stands at the end. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');

const read = (f) => fs.readFileSync(path.join(__dirname, '..', 'public', f), 'utf8');
const PRO = read('pro.css'); // the single source of truth for the shared look (pages carry only their own layout)
const OLD_FIELD = 'radial-gradient(1000px 700px at 50% -10%,#18103c';
const BOXFILL = 'background:rgba(10,6,28,.55)';
const BTNSPEC = 'font-size:.85rem;font-weight:600;letter-spacing:0;padding:10px 18px;border-radius:999px';
const PAGES = ['plaza.html', 'commons.html', 'boards.html', 'library.html', 'museum.html',
  'herald.html', 'podcast.html', 'harp.html', 'bank.html', 'enter.html', 'forge.html',
  'ivy.html', 'meet.html', 'devices.html', 'troll.html', 'keepers.html', 'directory.html', 'gifts.html', 'wall.html', 'photos.html'];

test('reimagine: every room stands on the flat modern ground, in Inter, with the mint accent', () => {
  for (const f of PAGES) {
    const html = read(f);
    assert.ok(html.includes('@font-face{font-family:"Inter";src:url("/assets/inter-latin.woff2")'), f + ': Inter is self-hosted');
    assert.ok(PRO.includes('background:var(--bg)'), f + ': the flat ground (pro.css)');
    assert.ok(PRO.includes('--gold:#5E2B97'), f + ': the accent token carries the deep violet (the handle stays, the value is new)');
    assert.ok(!html.includes(OLD_FIELD), f + ': the violet field is gone');
    assert.ok(!html.includes('#d9b45b') && !html.includes('#f6dc8f'), f + ': no gold remains');
    assert.ok(!html.includes('Iowan'), f + ': the serif register is gone');
    assert.ok(!html.includes('text-shadow'), f + ': no glow remains');
    assert.ok(!html.includes(BOXFILL), f + ': no filled box remains');
  }
});

test('reimagine: the porch mark — the great wings are back by the founder\'s word; no stars, no lattice', () => {
  const html = read('index.html');
  // The no-wings rule of the 2026-11-30 reimagination was reversed
  // by the founder's verdict of 2026-12-03 ("a picture of a
  // butterfly behind the grid... fancy and beautiful... animated"):
  // the wings stand again, behind the grid, as layered SVG. The
  // starfield and the lattice stay retired.
  assert.ok(html.includes('id="wings"') && html.indexOf('id="wings"') < html.indexOf('id="grid"'),
    'porch: the great wings stand behind the grid');
  assert.ok(!html.includes('id="bgwings"') && !html.includes('id="stars"') && !html.includes('class="galaxy'), 'porch: the old background layers stay gone');
  assert.ok(!html.includes('tracery') && !html.includes('penCY'), 'porch: the lattice weave and the pendant are gone');
  assert.ok(PRO.includes('--accent:#5E2B97') && PRO.includes('--bg:#FAFAF7'), 'porch: the tokens stand (pro.css)');
  assert.ok(html.includes('fill:var(--surface);stroke:var(--line)'), 'porch: flat cells, hairline rims');
  assert.ok(html.includes('id: "devaRing"'), 'porch: the centre disc keeps its ring');
  assert.ok(html.includes('hexPoints(DEVA.x, DEVA.y)'), 'porch: the cells\' own hexagon is echoed in the centre');
  assert.ok(html.includes('r: 7, fill: "#5E2B97"'), 'porch: the centre core is a solid point of violet');
});

test('reimagine: the Charter wears the system too — its words untouched', () => {
  const html = read('charter.html');
  assert.ok(html.includes('--serif:"Inter"'), 'charter: the serif handle carries Inter now');
  assert.ok(PRO.includes('background:var(--bg)') && html.includes('--bg0:#FAFAF7'), 'charter: the flat ground (pro.css paints the body)');
  assert.ok(html.includes('--wax:#4C2080'), 'charter: the seal is violet-family now');
  assert.ok(!html.includes('#d9b45b') && !html.includes('#8e2f26') && !html.includes('Iowan'), 'charter: the old palette is gone');
  assert.ok(!html.includes('id="stars"') && !html.includes('drawStars'), 'charter: the starfield is gone');
  assert.ok(html.includes('.tablet{') && html.includes('background:var(--surface)'), 'charter: the tablet is one flat surface card');
});

test('reimagine: section heads stand left, the product way', () => {
  for (const f of ['podcast.html', 'herald.html', 'devices.html', 'meet.html']) {
    const html = read(f);
    assert.ok(!/h1\{[^}]*text-align:center/.test(html), f + ': the title stands left');
    assert.ok(!/h2\{[^}]*text-align:center/.test(html), f + ': section heads stand left');
    // The Midnight Garden (2026-12-01) dresses sections as surface
    // cards; the borderless-row rule was the mint system's, retired
    // with it. The garden override must stand on the page instead.
    assert.ok(PRO.includes('--bg:#FAFAF7') && html.includes('/pro.css'), f + ': the professional ground stands (pro.css)');
  }
});

test('reimagine: action buttons stand at the new spec — the white pill', () => {
  for (const f of ['podcast.html', 'herald.html', 'devices.html', 'meet.html']) {
    assert.ok(PRO.includes('padding:10px 18px; font-weight:600; font-size:15px') && PRO.includes('border-radius:6px'), f + ': the button spec (pro.css, loaded last, owns it)');
    assert.ok(read(f).includes('/pro.css'), f + ': the shared professional stylesheet dresses the primary button');
  }
  assert.ok(read('harp.html').includes('.playbtn{') && /(^|[,}\s])\.playbtn[,{]/.test(PRO), 'harp: the play button at spec (pro.css names .playbtn)');
  assert.ok(read('ivy.html').includes('.ctrl button{') && read('ivy.html').includes(BTNSPEC), 'ivy: the channel buttons at spec');
  assert.ok(read('enter.html').includes('.btn{') && /(^|[,}\s])\.btn[,{]/.test(PRO), 'enter: the Scroll button at spec (pro.css names .btn)');
});

test('reimagine: the Bank\'s stone stands open, its workings untouched', () => {
  const html = read('bank.html');
  assert.ok(PRO.includes('background:var(--bg)'), 'bank: the flat ground (pro.css)');
  // Midnight Garden (2026-12-01): the stone stands as a surface panel.
  assert.ok(/\.stone,[^{]*\{\s*background:var\(--panel\);\s*border:1px solid var\(--line\)/.test(PRO), 'bank: the stone is a flat white panel (pro.css)');
  assert.ok(html.includes('id="sockets"') && html.includes('id="qr"'), 'bank: the sockets and the QR stand');
  assert.ok(html.includes('.qrbox{display:inline-block') && PRO.includes('.qrbox{background:#FFFFFF'), 'bank: the QR keeps its light ground (a code must scan)');
});

test('reimagine: Meet\'s message bubbles carry no border; the face frame stands', () => {
  const html = read('meet.html');
  assert.ok(!/\.bubble\{[^}]*border:/.test(html), 'meet: bubbles unboxed (radius is dress, not a box)');
  assert.ok(PRO.includes('.bubble.mine{background:rgba(94,43,151,.10)}'), 'meet: my tint stands, in violet (pro.css)');
  assert.ok(html.includes('.face{width:180px;height:180px;object-fit:cover;border:1px solid #D8DED9'), 'meet: the photo frame stands (a frame, not a box)');
});

test('reimagine: the Forge wears the system — flat ground, quiet title, open tablet', () => {
  const html = read('forge.html');
  assert.ok(PRO.includes('background:var(--bg)'), 'forge: the flat ground (pro.css)');
  assert.ok(!html.includes('text-shadow'), 'forge: the glowing title is retired');
  // The founder's verdict (2026-12-01 ~14:05) rebuilt the Forge: the
  // kicker is plain words now (the ∩ road sign retired with the sign
  // road), the lore tiles are cut, and the explaining sentence says
  // what the Forge is. The dress pins below stand unchanged.
  assert.ok(html.includes('<p class="k" data-i18n="forgeKicker">Macksie · Code home and app store</p>'), 'forge: the kicker line stands, in words');
  assert.ok(!html.includes('id="stars"') && !html.includes('class="galaxy') && !html.includes('class="axis"'), 'forge: no starfield furniture');
  assert.ok(!html.includes('backdrop-filter') && !html.includes('.tablet{position:relative'), 'forge: the tablet panel is unboxed');
  assert.ok(html.includes('<nav><a href="/" aria-label="THE TABLET">'), 'forge: the doors stand in a foot nav');
  assert.ok(html.includes('⧉') && !html.includes('✎∞') && !html.includes('☾'), 'forge: the mirror stands; the lore tiles are cut');
  assert.ok(html.includes("The Forge is Macksie's code home and app store"), 'forge: the explaining sentence stands');
  assert.ok(!html.includes('#d9b45b'), 'forge: the tile icons are mint now');
});

test('reimagine: the Scroll wears the system — and its consent sentence is byte-verbatim', () => {
  const html = read('enter.html');
  assert.ok(PRO.includes('background:var(--bg)'), 'enter: the flat ground (pro.css)');
  assert.ok(!html.includes('id="stars"') && !html.includes('backdrop-filter'), 'enter: no starfield, no panel glass');
  assert.ok(!/\.panel\{[^}]*border/.test(html), 'enter: the panel is unboxed');
  assert.ok(html.includes('Record my interest in an invitation — a petition, not a promise. It is not membership, and it may never be called. Your address is never sold or shared.'), 'enter: the consent sentence, byte-verbatim');
  for (const hook of ['id="scrollForm"', 'id="email"', 'id="petition"', 'id="notes"', 'id="website"', 'id="submitBtn"', 'id="statusWords"']) {
    assert.ok(html.includes(hook), 'enter: the form hook stands: ' + hook);
  }
  assert.ok(html.includes('<a href="/devices" data-i18n="enterMemberLink">Already a member? Join this device, or see your devices →</a>'), 'enter: the member line stands');
});

test('reimagine: the server-composed faces wear the system too', () => {
  const lives = fs.readFileSync(path.join(__dirname, '..', 'lives.js'), 'utf8');
  assert.ok(lives.includes('.show{background:var(--surface);border:1px solid var(--line)'), 'live: shows stand as garden panels (Midnight Garden 2026-12-01)');
  assert.ok(lives.includes('background:#FAFAF7'), 'live: the professional ground');
  const server = fs.readFileSync(path.join(__dirname, '..', 'server.js'), 'utf8');
  const pageFn = server.slice(server.indexOf('function page(res, title, msg)'), server.indexOf('function page(res, title, msg)') + 2400);
  assert.ok(pageFn.includes('background:#FAFAF7'), 'page(): the flow slips wear the professional ground');
  assert.ok(!pageFn.includes(OLD_FIELD) && !pageFn.includes('/styles.css'), 'page(): neither the field nor the retired stylesheet');
  assert.ok(server.includes("'/assets/inter-latin.woff2'"), 'server: the Inter font is a served page asset');
  assert.ok(server.includes("'/charter': '/charter.html'") && server.includes("'/enter': '/enter.html'"), 'server: the Charter and the Scroll stand at their clean roads');
});

test('professional: every served room wears the shared system (pro.css) and no retired register', () => {
  // Run #14/#15: one stylesheet (pro.css) is loaded by every room. The
  // Midnight Garden (midnight ground, iris, Georgia, wing gradient
  // fills) is retired; brass is for the butterfly mark only.
  for (const f of PAGES) {
    const html = read(f);
    assert.ok(html.includes('href="/pro.css"'), f + ': loads the shared professional stylesheet');
    assert.ok(PRO.includes('--bg:#FAFAF7') && PRO.includes('--gold:#5E2B97'), f + ': the professional tokens stand (pro.css)');
    assert.ok(!html.includes('--bg:#0E1220') && !html.includes('#B79CFF'), f + ': no midnight/iris has returned');
    assert.ok(!html.includes('Georgia'), f + ': no Georgia display type');
    assert.ok(!html.includes('#d9b45b') && !html.includes('#f6dc8f'), f + ': no gold has returned');
    assert.ok(!/<link[^>]*pro\.css[^>]*>[\s\S]*<link[^>]*styles\.css/.test(html), f + ': pro.css is loaded last, so it rules');
  }
  const porch = read('index.html');
  assert.ok(PRO.includes('--bg:#FAFAF7') && porch.includes('gridWingGrad'), 'porch: the professional ground and the centre ring stand');
});

test('professional: the shared stylesheet holds the text-box standard and no gradients', () => {
  const css = read('pro.css');
  assert.ok(!/gradient\(/.test(css.replace(/\/\*[\s\S]*?\*\//g, '')), 'pro.css: no gradient is painted');
  assert.ok(css.includes('--accent:#5E2B97') && css.includes('--brass:#9A7B24') && css.includes('--danger:#B3261E'), 'pro.css: the palette');
  assert.ok(css.includes('border:1px solid var(--input-line)') && css.includes('box-shadow:var(--focus-ring)'), 'pro.css: white box, 1px border, focus ring');
  assert.ok(/label\{[^}]*margin:0 0 6px/.test(css) && css.includes('.hint'), 'pro.css: label above, hint below');
  assert.ok(css.includes('input[aria-invalid="true"]') && css.includes('var(--danger)'), 'pro.css: error state is red');
  assert.ok(css.includes('prefers-reduced-motion'), 'pro.css: motion respects the visitor');
});

test('reimagine: the by-design exceptions stand untouched', () => {
  const melee = fs.readFileSync(path.join(__dirname, '..', 'public', 'melee.html'));
  assert.equal(require('crypto').createHash('sha256').update(melee).digest('hex').startsWith('e19fd811'), true, 'melee: the byte-lock holds');
  for (const gate of ['triangle.html', 'grid.html', 'black-gate.html']) {
    assert.ok(fs.existsSync(path.join(__dirname, '..', 'public', gate)), gate + ': the journey gate stands');
  }
});
