import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

/* Round 6: the framed rooms judged as a set, in the purple system. */
const here = path.dirname(fileURLToPath(import.meta.url));
const styles = path.join(here, '../src/styles');
const room = readFileSync(path.join(styles, 'room.css'), 'utf8');

test('No chrome stylesheet carries a brass tint; brass stays on Xu artwork', () => {
  for (const f of readdirSync(styles).filter((n) => n.endsWith('.css'))) {
    const css = readFileSync(path.join(styles, f), 'utf8');
    assert.doesNotMatch(css, /rgba\(\s*154,\s*123,\s*36/, `${f} has a brass tint`);
    if (f !== 'tokens.css') assert.doesNotMatch(css, /9a7b24/i, `${f} names brass`);
  }
});

test('Plaza: the two post actions sit together; only the first takes the auto margin', () => {
  assert.match(room, /\.plaza-feed article header button \+ button\s*\{[^}]*margin-left: 0/);
});

test('Vault sharing is padded off the window edge and tiled like the other rooms', () => {
  assert.match(room, /\.vault-page \.m-shell-content\s*\{[^}]*padding: 0 var\(--m-s5\)/);
  assert.match(room, /\.vault-card\s*\{[^}]*border-radius: 12px/);
});

test('Melee and Sentinel tiles share the 12px radius', () => {
  assert.match(room, /\.melee-console, \.melee-note, \.sentinel-inbox[^{]*\{[^}]*border-radius: 12px/);
});

test('Herald comments toggle is a secondary pill; Ivy file chooser wears the system', () => {
  assert.match(room, /\.thread-comments__toggle\s*\{[^}]*border-radius: 999px/);
  assert.match(room, /file-selector-button/);
});
