import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = (rel) => readFileSync(new URL(rel, import.meta.url), 'utf8');
const feed = read('../src/pages/IvyFeed.jsx');
const page = read('../src/pages/IvyPage.jsx');

test('captions: the feed carries a captions track that is off until the viewer turns it on', () => {
  const tag = feed.match(/<track [^>]*\/>/)?.[0] || '';
  assert.match(tag, /kind="captions"/);
  assert.doesNotMatch(tag, /\bdefault\b/);
  assert.match(feed, /const \[captionsOn, setCaptionsOn\] = useState\(false\)/);
  assert.match(feed, /track\.mode = on \? "showing" : "disabled"/);
  assert.match(feed, /"Captions on" : "Captions off"/);
});

test('captions: the file is fetched with the shared auth helper, and only once asked for', () => {
  assert.match(feed, /coreBlobRequest\(`\/api\/v1\/ivy\/videos\/\$\{encodeURIComponent\(videoId\)\}\/captions`\)/);
  assert.match(feed, /if \(!wanted\) return undefined;/);
  assert.match(feed, /URL\.createObjectURL/);
  assert.doesNotMatch(feed, /src=\{[^}]*\/captions/, 'no element asks for the file without the Core header');
});

test('captions: the full player shows the same track, and the owner can add or remove the file', () => {
  assert.match(page, /<CaptionTrack /);
  assert.match(page, /accept="\.vtt,text\/vtt"/);
  assert.match(page, /method: "DELETE"/);
  assert.match(page, /Captions must be a WebVTT file, up to 256 KB\./);
});
