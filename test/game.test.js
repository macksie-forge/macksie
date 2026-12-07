'use strict';
/* Macksie is one continuous journey: atmospheric intro first (never a menu),
   then nine locked stages (△ 1-3, ⬡ 4-6, ◉ 7-9), then the Black Gate ending
   and the password gate. Progress persists in one localStorage key.
   The journey lives at /melee.html since the First Tablet became the
   entrance (/); its three aliases serve the same bytes, untouched. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');

const pub = (f) => fs.readFileSync(path.join(__dirname, '..', 'public', f), 'utf8');
const journey = () => pub('melee.html');
const FILES = ['melee.html', 'triangle.html', 'grid.html', 'black-gate.html'];

test('no selection menu: intro first on every browser page', () => {
  for (const f of FILES) {
    const html = pub(f);
    assert.ok(html.includes('id="introRune"'), f + ' opens with the intro rune');
    assert.ok(html.includes('id="introWord"'), f + ' carries the intro whisper');
    assert.ok(html.includes('id="begin"'), f + ' has a single way in');
    assert.ok(!html.includes('class="gate'), f + ' has no menu cards');
    assert.ok(!html.includes('/triangle.html') && !html.includes('/grid.html') && !html.includes('/black-gate.html'), f + ' links nowhere sideways');
  }
});

test('nine locked stages in three chapters', () => {
  const html = journey();
  const seals = [...html.matchAll(/data-stage="(\d)"/g)].map((m) => +m[1]);
  assert.deepEqual(seals, [0, 1, 2, 3, 4, 5, 6, 7, 8], 'exactly stages 1-9, in order');
  for (const s of ['△', '⬡', '◉']) assert.ok(html.includes('<span>' + s + '</span>'), 'chapter ' + s + ' marked');
  assert.ok(html.includes("GAME_START=0") && html.includes("GAME_END=8"), 'stages 0-8');
  assert.ok(html.includes('CHAPTERS'), 'chapter table for future content');
  assert.ok(html.includes('if(i<GAME_START||i>GAME_END||i>unlocked)return'), 'locked stages refuse entry');
});

test('one saved journey, legacy standalone progress migrates', () => {
  const html = journey();
  assert.ok(html.includes("GAME_KEY='macksie-journey-unlocked'"), 'single journey key');
  assert.ok(html.includes('macksie-standalone-triangle-unlocked'), 'triangle progress migrates');
  assert.ok(html.includes('macksie-standalone-grid-unlocked'), 'grid progress migrates');
  assert.ok(html.includes('macksie-standalone-black_gate-unlocked'), 'black gate progress migrates');
  assert.ok(html.includes('localStorage.setItem(GAME_KEY'), 'wins persist');
});

test('intro plays its beats then game one begins on its own', () => {
  const html = journey();
  assert.ok(html.includes('INTRO_BEATS'), 'timed intro beats');
  assert.ok(html.includes('finishIntro'), 'intro resolves into the journey');
  assert.ok(html.includes('updateIntro(dt)'), 'beats advance every frame');
});

test('black gate ending preserved for the ninth win only', () => {
  const html = journey();
  assert.ok(html.includes('YOU ARE A CHOSEN ONE'), 'chosen-one reveal kept');
  assert.ok(html.includes('id="passwordForm"'), 'password gate kept');
  assert.ok(html.includes('id="matrix"'), 'matrix reveal kept');
  assert.ok(!html.includes('VIA LACTEA'), 'no generic launcher copy in the ending');
});
