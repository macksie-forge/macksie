import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

/* Round 3 (2026-12-07): the non-room pages' craft, pinned where the page
 * code lives. Source-level, like the contract tests next door. */
const src = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'src');
const read = (...p) => readFileSync(path.join(src, ...p), 'utf8');

test('every page that draws Xu imports him', () => {
  for (const file of readdirSync(path.join(src, 'pages')).filter((f) => f.endsWith('.jsx'))) {
    const text = read('pages', file);
    if (text.includes('<XuEmpty')) assert.match(text, /^import XuEmpty\b/m, `${file} uses <XuEmpty> without importing it`);
    if (text.includes('<XuMark')) assert.match(text, /^import [^\n]*\bXuMark\b[^\n]*components\/XuEmpty/m, `${file} uses <XuMark> without importing it`);
  }
});

test('no page stylesheet paints brass text or an off-system green accent', () => {
  for (const file of readdirSync(path.join(src, 'styles')).filter((f) => f.endsWith('.css'))) {
    const text = read('styles', file);
    if (file === 'LiveDemo.css') continue; // the marketing demo is not a Core page
    assert.doesNotMatch(text, /color:\s*#9A7B24/i, `${file} has brass text`);
  }
  assert.doesNotMatch(read('styles', 'PatronagePage.css'), /#1E7B34/i);
  assert.doesNotMatch(read('styles', 'MeleePage.css'), /#1E7B34/i);
});

test('status green stays a status: the online/verified tokens remain', () => {
  const tokens = read('styles', 'tokens.css');
  assert.match(tokens, /--m-green:\s*#1E7B34/);
  assert.match(tokens, /--m-red:\s*#B3261E/);
});

test('the shared empty state keeps the 4/8/12/16/24 rhythm', () => {
  const css = read('styles', 'room.css');
  assert.match(css, /padding:\s*var\(--m-s5\)/);
  assert.match(css, /gap:\s*var\(--m-s2\)/);
});
