import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { isEmbedded, wardStateLabel, OPEN_ROOMS } from '../src/embedded.js';
import { WARDS } from '../src/data/wards.js';

const here = path.dirname(fileURLToPath(import.meta.url));
const read = (...p) => readFileSync(path.join(here, '../src', ...p), 'utf8');
const shell = read('components', 'MacksieShell.jsx');

test('embedded: a window whose top is another window is framed; its own top is standalone', () => {
  const top = {};
  const frame = { top };
  frame.self = frame;
  assert.equal(isEmbedded(frame), true);
  const alone = {}; alone.top = alone;
  assert.equal(isEmbedded(alone), false);
  assert.equal(isEmbedded(undefined), false);
});

test('embedded: a cross-origin parent (top access throws) still counts as a frame', () => {
  const win = { get top() { throw new DOMException('blocked', 'SecurityError'); } };
  assert.equal(isEmbedded(win), true);
});

test('embedded: the shell returns early with no rail, topbar or dock when framed', () => {
  const i = shell.indexOf('if (isEmbedded())');
  assert.ok(i > 0, 'MacksieShell checks isEmbedded()');
  const block = shell.slice(i, shell.indexOf('return (', i + 40) + 400);
  assert.match(block, /m-embedded/);
  assert.doesNotMatch(block.split('m-shell-content')[0], /WardRail|ShellTopbar|MobileDock/);
  // standalone path keeps all three
  const standalone = shell.slice(shell.indexOf('<WardRail activeWard={activeWard} />'));
  assert.match(standalone, /ShellTopbar/);
  assert.match(standalone, /MobileDock/);
});

test('embedded: ward state — rooms that exist are Open in the shell, never "In development"', () => {
  const open = WARDS.filter((w) => OPEN_ROOMS.includes(w.slug));
  assert.ok(open.length >= 13);
  for (const w of open) assert.equal(wardStateLabel(w, true), 'Open');
  // standalone rendering is unchanged
  for (const w of WARDS) assert.notEqual(wardStateLabel(w, false), 'Open');
  assert.equal(wardStateLabel({ slug: 'progress-x', status: 'progress' }, false), 'In development');
  assert.equal(wardStateLabel({ slug: 'faire', status: 'foretold' }, true), 'Planned');
});

test('embedded: the topbar/dock heights collapse to zero and the purple law holds', () => {
  const css = read('styles', 'MacksieShell.css');
  const block = css.slice(css.indexOf('.m-shell.m-embedded'));
  assert.match(block, /--m-topbar-height:\s*0px/);
  assert.doesNotMatch(block, /teal|9a7b24/i);
});
