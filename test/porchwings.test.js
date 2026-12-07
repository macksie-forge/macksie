'use strict';
/* THE PORCH MARK — founder orders stand behind this file. The
   first (2026-11-30 ~22:00, the clean Via Lactea artwork in hand)
   set the hero's proportions (880 across) and the centre's meaning:
   "the middle circle represents heaven and hell." The second
   (~22:23, the same night) retired that artwork's register — flat
   product mark, no background wings, no starfield, no lattice, no
   gold. THE THIRD (2026-12-03 ~11:51) reversed the wings ban and
   struck the porch's words: "there should be a picture of a
   butterfly behind the grid. make it fancy and beautiful totally
   different than this and animated. xu should fly." — and: "too
   many words." These pins now hold THAT face: great layered wings
   behind the grid, breathing and shimmering; Xu flying her own
   circuit; no tagline, no centre caption, no space-detail block
   under the grid. The starfield, the lattice and the gold stay
   retired; the proportions and the centre's meaning (in its label)
   stand. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');

const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
const PRO = fs.readFileSync(path.join(__dirname, '..', 'public', 'pro.css'), 'utf8');

test('porch: the great wings stand behind the grid — the starfield, lattice and gold stay retired', () => {
  // The wings ban of 2026-11-30 ~22:23 is reversed by the founder's
  // verdict of 2026-12-03: a butterfly stands behind the grid, the
  // clusters on her wings, and she MOVES — a slow flap, a breath,
  // a crossing shimmer. The rest of the retired register stays
  // retired: no starfield, no lattice weave, no gold.
  assert.ok(html.includes('id="wings"'), 'the great wings stand on the porch');
  assert.ok(html.indexOf('id="wings"') < html.indexOf('id="grid"'), 'the wings stand BEHIND the grid');
  assert.ok(html.includes('@keyframes wingflap-l') && html.includes('@keyframes wingbreath')
    && html.includes('@keyframes shinepass'), 'the wings move: flap, breath, shimmer');
  assert.ok(html.includes('id: "flyer"') && html.includes('xu-wing') && html.includes('WAYPOINTS'),
    'Xu flies her own circuit of the wings');
  assert.ok(!html.includes('id="stars"') && !html.includes('class="galaxy') && !html.includes('drawStars'), 'no starfield');
  assert.ok(!html.includes('tracery') && !html.includes('penCY') && !html.includes('MOTES'), 'no lattice weave, no pendant, no motes');
  assert.ok(!html.includes('#d9b45b') && !html.includes('#f6dc8f') && !html.includes('Iowan'), 'no gold, no serif');
  assert.ok(PRO.includes('--bg:#FAFAF7') && PRO.includes('--accent:#5E2B97') && html.includes('/pro.css'), 'the professional tokens stand (pro.css)');
  assert.ok(html.includes('@font-face{font-family:"Inter";src:url("/assets/inter-latin.woff2")'), 'Inter is self-hosted');
  assert.ok(html.includes('.hex .shape{'), 'the cells have their dress');
  assert.ok(html.includes('fill:var(--surface);stroke:var(--line)'), 'flat cells, hairline rims');
  assert.ok(html.includes('id: "devaRing"') && html.includes('stroke: "#5E2B97", "stroke-width": 2'), 'the centre disc wears the violet ring');
  assert.ok(html.includes('hexPoints(DEVA.x, DEVA.y)'), 'the centre echoes the cells\' own hexagon');
  assert.ok(html.includes('r: 7, fill: "#5E2B97"'), 'the centre core is a solid point of violet');
  assert.ok(html.includes('stroke: "#5C6862", "stroke-width": 1.5'), 'the antennae are two clean graphite strokes');
});

test('porch: the hero wears the artwork\'s proportions, names in words in the wings', () => {
  // WAVE 1 (2026-12-01, the 33-module order) supersedes the
  // signs-only-in-the-wings rule: every hexagon now carries its
  // canonical space's NAME IN WORDS inside the cell (THIRTY-THREE.md
  // numbering governs), a door cell keeps its sign above the name,
  // and a plain space keeps its number small above the name. Touching
  // a named space stands its one plain sentence under the butterfly.
  assert.ok(html.includes('viewBox="0 0 880 560"'), 'the grid is spread to the artwork\'s width');
  assert.ok(html.includes('"class": "spacename"'), 'every cell carries its space\'s name in words');
  assert.ok(html.includes('"class": "sigil"'), 'a door cell carries its sign above the name');
  assert.ok(html.includes('"class": "spacenum"'), 'a plain cell carries its number small above the name');
  // THE WORDS STRUCK (founder's verdict, 2026-12-03 ~11:51 — "too
  // many words"): the space-detail block that printed a touched
  // space's sentence under the butterfly is gone, with the tagline
  // and the centre caption. Each space's sentence rides in its
  // label now, and the doors explain themselves inside their pages.
  assert.ok(!html.includes('id="spaceDetail"') && !html.includes('data-i18n="line"')
    && !html.includes('data-i18n="spaceHint"'),
    'no text block stands under the butterfly any more');
  assert.ok(html.includes('SPACE_NAMES') && html.includes('SPACE_LINES'),
    'the canonical name and line tables stand in the porch');
  // THE ONE-VIEWPORT PORCH (founder's orders, 2026-12-02 ~19:24 +
  // ~19:25): the chips are struck — the grid is the menu, alone with
  // a login box. The page cannot scroll, Xu's halo breathes, and the
  // connector threads are gone. Charter and Write keep their own
  // pages (/charter.html, the Troll Gate) — reachable, not on the
  // porch. (Until this order the word-labelled doors stood below the
  // butterfly as chips at every width.)
  assert.ok(!html.includes('class="chip"'), 'no door chips below the butterfly any more');
  assert.ok(html.includes('100dvh') && html.includes('overflow:hidden'),
    'the porch stands in one viewport, unscrollable');
  assert.ok(html.includes('id="loginForm"'), 'the login box stands under the butterfly');
  assert.ok(html.includes('xu-halo'), "Xu's halo breathes around the centre");
  assert.ok(!html.includes('threadEls') && !html.includes('"class": "thread"'),
    'the connector lines are struck');
});

test('porch: the centre keeps its meaning in its label — the caption is struck', () => {
  // The centre line stood under the butterfly in five languages
  // until the founder's verdict of 2026-12-03 struck every word
  // from under the grid. The MEANING is canon and does not move:
  // it stands in the centre's own label, where a reader can ask.
  for (const s of ['The circle in the middle is Heaven and Hell.',
    'El círculo del centro es el Cielo y el Infierno.',
    "Le cercle du milieu, c'est le Ciel et l'Enfer.",
    'Der Kreis in der Mitte ist Himmel und Hölle.',
    'O círculo do meio é o Céu e o Inferno.'])
    assert.ok(!html.includes(s), 'the centre caption is struck from the face: ' + s.slice(0, 24) + '…');
  assert.ok(!html.includes('data-i18n="centreLine"') && !html.includes('centreLine:'),
    'the centre line no longer rides the language stone');
  assert.ok(html.includes('The centre — Heaven and Hell.'),
    'the centre itself is labelled with its meaning');
});
