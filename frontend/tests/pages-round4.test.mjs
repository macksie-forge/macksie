import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

/* Round 4 (2026-12-07): Harp's playing state, seen. The player bar has four
 * children (title, audio, speed, close); a three-column grid wrapped Close
 * onto its own row as a full-width purple slab. */
const src = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'src');
const room = readFileSync(path.join(src, 'styles', 'room.css'), 'utf8');
const harp = readFileSync(path.join(src, 'pages', 'HarpPage.jsx'), 'utf8');

test('the Harp player bar lays its four children on four columns', () => {
  const player = harp.match(/<aside className="harp-player">([\s\S]*?)<\/aside>/)[1];
  assert.match(player, /<small>NOW PLAYING/);
  assert.match(player, /<label>Speed/);
  assert.match(player, />Close<\/button>/);
  assert.match(room, /\.harp-player \{ grid-template-columns: minmax\(140px, 1fr\) minmax\(220px, 2fr\) auto auto; \}/);
});

test('Close is a quiet in-system button, not a purple slab; phones stack the bar', () => {
  assert.match(room, /\.harp-player > button \{[^}]*background: (#fff|var\(--m-panel\)); color: (#5E2B97|var\(--m-gold\)); border: 1px solid var\(--m-wash-line\)/);
  assert.match(room, /@media \(max-width: 760px\) \{ \.harp-player \{ grid-template-columns: 1fr; \}/);
  assert.doesNotMatch(room, /0f6657|0b5546|0F766E/i);
});
