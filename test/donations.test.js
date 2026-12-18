'use strict';
/* DONATE SLOTS + TIP LINES — the founder's orders 2026-12-01 ~14:44
   and the approved Modules Plan Part 3 (~14:55). The founder's
   Bitcoin wallet does not exist yet, so every slot points at /bank,
   which says so in plain words; when the bc1q address lands, each
   page's single href="/bank" in the slot is the one-place change.
   Two shapes, one pattern everywhere:
     - THE SLOT: <p class="donate"> … data-i18n donateLink/donateWords
       on every free-content module page;
     - THE TIP LINE: <p class="tipline"> "Free, from <source>. If it
       made your day, tip the house in Bitcoin →" under EVERY free
       item (Ivy films, Harp tracks, Library works, directory
       businesses, Wall kits). */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const PUB = path.join(__dirname, '..', 'public');
const read = (f) => fs.readFileSync(path.join(PUB, f), 'utf8');

test('donations: every free-content module page carries the slot to /bank', () => {
  for (const f of ['ivy.html', 'harp.html', 'library.html', 'forge.html', 'commons.html', 'directory.html', 'gifts.html', 'wall.html', 'photos.html']) {
    const html = read(f);
    assert.ok(html.includes('class="donate"'), f + ' carries the donate slot');
    assert.ok(html.includes('data-i18n="donateLink">Donate to support Macksie'), f + ' slot link speaks plainly');
    assert.ok(html.includes('href="/bank"'), f + ' slot points at the Bank');
  }
});

test('donations: the tip line stands under every free item', () => {
  const ivy = read('ivy.html');
  assert.equal((ivy.match(/class="tipline"/g) || []).length, 22, 'one tip line per Ivy film');
  assert.ok(ivy.includes('Free, from</span> Internet Archive'), 'the tip line names the item’s source');
  const harp = read('harp.html');
  assert.equal((harp.match(/class="tipline"/g) || []).length, 12, 'one tip line per Harp track');
  const library = read('library.html');
  assert.ok(library.includes('class="tipline"') && library.includes('w.sourceName'), 'library works render the tip line with their source');
  const directory = read('directory.html');
  assert.ok(directory.includes('class="tipline"') && directory.includes('Overture Maps Places'), 'directory businesses carry the tip line');
  const wall = read('wall.html');
  assert.equal((wall.match(/class="tipline"/g) || []).length, 7, 'one tip line per kit on the Wall');
  for (const f of ['ivy.html', 'harp.html', 'library.html', 'directory.html', 'wall.html', 'photos.html']) {
    const html = read(f);
    assert.ok(html.includes('data-i18n="tipWords">If it made your day, tip the house in Bitcoin'), f + ' tip line speaks the one pattern');
  }
});
