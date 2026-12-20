import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

/* Ivy, 2026-12-20: the new look and its privacy defaults. */
const read = (rel) => readFileSync(new URL(rel, import.meta.url), 'utf8');
const page = read('../src/pages/IvyPage.jsx');
const feed = read('../src/pages/IvyFeed.jsx');
const marks = read('../src/components/IvyMarks.jsx');
const css = read('../src/styles/IvyPage.css');
const tokens = read('../src/styles/tokens.css');

test('ivy: a new clip starts "Only me" and resets to it after every upload', () => {
  assert.match(page, /const \[audience, setAudience\] = useState\("private"\)/);
  assert.match(page, /setAudience\("private"\); setDuration\(0\)/);
  assert.match(page, /<strong>Only me<\/strong>/);
  assert.match(page, /<strong>Everyone<\/strong>/);
});

test('ivy: the Watch feed is followed makers then the newest public clips, never a ranked feed', () => {
  assert.match(feed, /\/api\/v1\/ivy\/feed\/following/);
  assert.match(feed, /\/api\/v1\/ivy\/feed\/latest/);
  assert.ok(feed.indexOf('feed/following') < feed.indexOf('feed/latest'), 'following comes first');
  assert.doesNotMatch(feed, /foryou/);
});

test('ivy: a heart count shows only on the maker\'s own clips', () => {
  assert.match(feed, /\{mine && <span className="ivy-round-count">/);
  assert.match(page, /<IvyFeed mineIds=\{mineIds\} \/>/);
});

test('ivy: three round buttons; More holds Tip, Share, Captions and the Round Table', () => {
  for (const label of ['aria-label="More"', '"Heart"', 'Comments are off']) assert.ok(feed.includes(label), label);
  for (const words of ['label="Tip" icon={<Coin />}', 'Share', '"Captions on" : "Captions off"', 'Send to the Round Table']) assert.ok(feed.includes(words), words);
  assert.match(feed, /\/mark`, \{/, 'the report still travels the Flag mark road');
});

test('ivy: controls fade after about two idle seconds and come back on input', () => {
  assert.match(feed, /const IDLE_MS = 2000;/);
  assert.match(feed, /"pointermove", "pointerdown", "keydown", "wheel", "touchstart", "focusin"/);
  assert.match(css, /\.ivy-watch\.is-idle \.ivy-fades \{ opacity: 0;/);
});

test('ivy: the maker can turn comments off per clip', () => {
  assert.match(page, /\/api\/v1\/ivy\/mine\/\$\{encodeURIComponent\(video\.video_id\)\}\/comments`/);
  assert.match(page, /Turn comments off/);
});

test('ivy: empty Mine says "Your hall is empty. Make your first Tale."', () => {
  assert.match(page, /Your hall is empty\. Make your first Tale\./);
});

test('ivy: private clips wear a small purple wax seal; the upload bar carries the butterfly', () => {
  assert.match(page, /!isPublic && <span className="ivy-thumb-seal"><WaxSeal \/><\/span>/);
  assert.match(page, /<span className="ivy-progress-edge"[^>]*><Butterfly/);
  assert.match(css, /\.ivy-seal \{ color: var\(--seal\); \}/);
});

test('ivy: no outside addresses, fonts or scripts in Ivy\'s own files', () => {
  for (const [name, src] of [['IvyPage.jsx', page], ['IvyFeed.jsx', feed], ['IvyMarks.jsx', marks], ['IvyPage.css', css]]) {
    assert.doesNotMatch(src, /https?:\/\//, name);
    assert.doesNotMatch(src, /@import|fonts\.googleapis|<script/i, name);
  }
});

test('ivy: the stylesheet uses tokens only (no raw colours, no gold, no Garamond)', () => {
  const body = css.replace(/\/\*[\s\S]*?\*\//g, '');
  assert.doesNotMatch(body, /#[0-9a-fA-F]{3,8}\b/, 'no hex colours');
  assert.doesNotMatch(body, /rgba?\(/, 'no rgb colours');
  // Ivy points the old names at its modes for shared pieces, but never paints with gold or brass.
  assert.doesNotMatch(body, /Garamond|var\(--m-gold\)|var\(--m-brass\)|var\(--brass\)/);
});

test('tokens: the honest aliases stand beside the old names', () => {
  for (const name of ['--canvas', '--ink', '--accent', '--seal', '--brass', '--night-canvas', '--night-ink']) {
    assert.match(tokens, new RegExp(`\\n\\s*${name}:`), name);
  }
  assert.match(tokens, /--accent-deep:\s+#5E2B97;/);
});
