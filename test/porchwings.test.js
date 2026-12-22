'use strict';
/* THE PORCH MARK — founder orders stand behind this file. The
   first (2026-11-30 ~22:00) set the hero's proportions and the
   centre's meaning: "the middle circle represents heaven and
   hell." The third (2026-12-03 ~11:51) brought the great wings
   back behind the grid and struck the porch's words.
   SUPERSEDED 2026-12-21/22, the founder's lapis order: the landing
   page becomes a fresh butterfly grid in the lapis finish, the old
   grid stays dead, the greeting headline stands and the centre
   mark is the lapis butterfly. The pins below now hold THAT face:
   the lapis home kit (web/lapis-home, built from the app's own
   parts), wired into the entrance 2026-12-22. The wings are the
   grid's own lobes now, the centre is the Round Table, and the
   centre's meaning stands in its section words: Heaven and Hell. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');

const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
const PRO = fs.readFileSync(path.join(__dirname, '..', 'public', 'pro.css'), 'utf8');

test('porch: the lapis butterfly stands as the grid itself; starfield, lattice and gold stay retired', () => {
  // The wings are drawn as the grid's own four lobes, behind the
  // tiles, in the lapis gradient — not a picture behind a JS grid.
  assert.ok(html.includes('class="lz-wings"'), 'the wings stand in the grid');
  assert.ok(html.indexOf('class="lz-wings"') < html.indexOf('class="bfly-hex lz-tile door"'), 'the wings stand BEHIND the tiles');
  assert.ok(html.includes('--lz-violet: #5E2B97') && html.includes('--lz-lapis: #2B47C4'), 'the lapis tokens stand on the page itself');
  assert.ok(PRO.includes('--bg:#FAFAF7') && PRO.includes('--accent:#5E2B97'), 'the professional tokens stand (pro.css) for the rooms');
  assert.ok(!html.includes('id="stars"') && !html.includes('class="galaxy') && !html.includes('drawStars'), 'no starfield');
  assert.ok(!html.includes('tracery') && !html.includes('penCY') && !html.includes('MOTES'), 'no lattice weave, no pendant, no motes');
  assert.ok(!html.includes('#d9b45b') && !html.includes('#f6dc8f') && !html.includes('Iowan'), 'no gold, no serif');
  assert.ok(!html.includes('id="wings"') && !html.includes('id="grid"') && !html.includes('<script'), 'the old JS porch is dead: no wings layer, no grid script, no script at all');
  assert.ok(html.includes('bfly-centre-ring'), 'the centre disc wears its ring');
  assert.ok(html.includes('id="xu-symbol"'), 'the Xu mark stands at the centre');
});

test('porch: names in words on the tiles, two shapes of one butterfly', () => {
  // The founder's HOME16 lineup (2026-12-18) names the sixteen
  // tiles; each carries its name in words and its one plain line
  // as its label, on a wide grid and a narrow one.
  for (const name of ['Talk', 'Plaza', 'Market', 'Ivy', 'Harp', 'Herald', 'Library',
    'Photos', 'Vault', 'Studio', 'Office', 'Melee', 'Bank', 'Forge', 'Lantern'])
    assert.ok(html.includes('>' + name + '</text>'), 'tile name stands in words: ' + name);
  assert.ok(html.includes('class="bfly-grid lapis-grid is-wide"'), 'the wide grid stands');
  assert.ok(html.includes('class="bfly-grid lapis-grid is-narrow"'), 'the narrow grid stands');
  assert.ok(!html.includes('class="chip"'), 'no door chips below the butterfly');
  assert.ok(!html.includes('id="spaceDetail"'), 'no text block stands under the butterfly');
  // the sign-in form lives on its own page now, not under the grid
  assert.ok(!html.includes('id="loginForm"'), 'no login box on the home page');
  assert.ok(html.includes('href="/signin"'), 'the way to the form stands in the header');
});

test('porch: the centre keeps its meaning in its words, the caption is struck', () => {
  // The centre line stood under the old butterfly in five languages
  // until the founder's verdict of 2026-12-03 struck it. The
  // MEANING is canon and does not move: the centre is the Round
  // Table, and its section is headed Heaven and Hell.
  for (const s of ['The circle in the middle is Heaven and Hell.',
    'El círculo del centro es el Cielo y el Infierno.',
    "Le cercle du milieu, c'est le Ciel et l'Enfer.",
    'Der Kreis in der Mitte ist Himmel und Hölle.',
    'O círculo do meio é o Céu e o Inferno.'])
    assert.ok(!html.includes(s), 'the centre caption is struck from the face: ' + s.slice(0, 24) + '…');
  assert.ok(!html.includes('data-i18n="centreLine"') && !html.includes('centreLine:'), 'no language stone rides the home page');
  assert.ok(html.includes('Heaven and Hell'), 'the centre section is headed with its meaning');
  assert.ok(html.includes('aria-label="The Round Table: reports, holds and appeals, in the open."'), 'the centre itself is labelled with its meaning');
});
