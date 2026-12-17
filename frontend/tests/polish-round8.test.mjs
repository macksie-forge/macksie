import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const here = path.dirname(fileURLToPath(import.meta.url));
const read = (...p) => readFileSync(path.join(here, '../src', ...p), 'utf8');

test('Patronage update form and refund terms carry placeholder text', () => {
  const src = read('pages', 'PatronagePage.jsx');
  assert.match(src, /name="title"[^>]*placeholder=/);
  assert.match(src, /name="body"[^>]*placeholder=/);
  assert.match(src, /refund_terms"\)\}[^>]*placeholder=/);
});

test('Portrait album-share row gives selects room (no 160px columns)', () => {
  assert.doesNotMatch(read('styles', 'room.css'), /portrait-album-share \{ grid-template-columns: repeat\(auto-fit, minmax\(160px/);
});

test('Court and Sanctuary headings align with their card grids', () => {
  assert.doesNotMatch(read('styles', 'CourtPage.css'), /padding: 34px clamp/);
  assert.doesNotMatch(read('styles', 'SanctuaryPage.css'), /sanctuary-heading \{ padding: 30px clamp/);
});

test('Charter parchment is a white tile, not a text-colour slab; no red in preamble', () => {
  const css = read('styles', 'CharterPage.css');
  assert.match(css, /\.parchment\{[^}]*background:(#FFFFFF|var\(--m-panel\))/);
  assert.doesNotMatch(css, /\.flourish\{color:var\(--c-red\)/);
});

test('Com thread avatar stays a centred square', () => {
  assert.match(read('styles', 'room.css'), /com-thread > header > \.com-contact-mark[^}]*place-items: center/);
});
