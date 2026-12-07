import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

/* Round 5: the podcast-episode row. The trailing span holds Play (round mark)
 * and Download (labelled). A blanket 50% radius at a fixed 42px clipped the
 * word "Download" to "Dov"; Download is now an auto-width pill. */
const here = path.dirname(fileURLToPath(import.meta.url));
const room = readFileSync(path.join(here, '../src/styles/room.css'), 'utf8');

test('Harp episode row: Download is an auto-width pill beside the round Play mark', () => {
  assert.match(room, /\.harp-episode button:not\(\[aria-label\]\)\s*\{[^}]*width: auto/);
  assert.match(room, /\.harp-episode > span\s*\{[^}]*display: flex/);
});
