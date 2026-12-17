import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const plaza = readFileSync(new URL('../src/pages/PlazaPage.jsx', import.meta.url), 'utf8');
const css = readFileSync(new URL('../src/styles/PlazaPage.css', import.meta.url), 'utf8');

test('every Plaza post can be carried into Proof ("Check this"), inside the desktop shell', () => {
  assert.match(plaza, /isEmbedded\(\) && <a className="plaza-check-this"/);
  assert.match(plaza, /#\/proof\/ask\/\$\{encodeURIComponent\(post\.post_id\)\}/);
  assert.match(plaza, /target="_top"/);
  assert.match(plaza, />Check this</);
});

test('Check this wears purple on white, and no teal', () => {
  const block = css.slice(css.indexOf('.plaza-check-this'));
  assert.match(block, /#5E2B97|var\(--m-gold\)/); // UI v2: the accent is a theme token
  assert.doesNotMatch(block, /teal|#0[0-9a-f]{2}[89a-f][89a-f][0-9a-f]{2}/i);
});
