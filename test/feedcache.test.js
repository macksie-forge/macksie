'use strict';
/* Boards/Herald slowness (round 2): the Herald asked six feeds one after
   another with no memory; now the shelf is asked at once and the feed
   road remembers. Pins the cache and the page. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const rss = require('../rss.js');

function fakeRes() {
  return { code: 0, headers: {}, body: null, writeHead(c, h) { this.code = c; this.headers = h; }, end(b) { this.body = b; } };
}
const json = (res, code, obj) => { res.writeHead(code, {}); res.end(JSON.stringify(obj)); };
const ok = (txt) => ({ status: 200, headers: { 'content-type': 'application/rss+xml' }, body: Buffer.from(txt) });
const ask = (h, u) => { const res = fakeRes(); return h.feed(res, new URL('http://x/api/v1/rss?url=' + encodeURIComponent(u))).then(() => res); };

test('feed road: a second ask inside five minutes does not reach the upstream', async () => {
  let calls = 0, t = 1000;
  const h = rss.createHandlers({ json, now: () => t, fetchFeed: async () => { calls++; return ok('<rss/>'); } });
  const a = await ask(h, 'https://example.com/f.xml');
  t += 60 * 1000;
  const b = await ask(h, 'https://example.com/f.xml');
  assert.equal(calls, 1);
  assert.equal(a.headers['X-Feed-Cache'], 'miss');
  assert.equal(b.headers['X-Feed-Cache'], 'hit');
  assert.equal(String(b.body), '<rss/>');
  t += 5 * 60 * 1000;
  await ask(h, 'https://example.com/f.xml');
  assert.equal(calls, 2, 'after the fresh window the upstream is asked again');
});

test('feed road: two askers at once share one upstream fetch', async () => {
  let calls = 0;
  const h = rss.createHandlers({ json, fetchFeed: async () => { calls++; await new Promise((r) => setTimeout(r, 30)); return ok('<rss/>'); } });
  const [a, b] = await Promise.all([ask(h, 'https://example.com/g.xml'), ask(h, 'https://example.com/g.xml')]);
  assert.equal(calls, 1);
  assert.equal(a.code, 200); assert.equal(b.code, 200);
});

test('feed road: a failing upstream is covered by an answer under an hour old, then errors plainly', async () => {
  let t = 0, up = true;
  const h = rss.createHandlers({ json, now: () => t, fetchFeed: async () => { if (!up) throw new Error('timeout'); return ok('<rss>old</rss>'); } });
  await ask(h, 'https://example.com/s.xml');
  up = false; t += 10 * 60 * 1000;
  const s = await ask(h, 'https://example.com/s.xml');
  assert.equal(s.code, 200); assert.equal(s.headers['X-Feed-Cache'], 'stale'); assert.equal(String(s.body), '<rss>old</rss>');
  t += 61 * 60 * 1000;
  const e = await ask(h, 'https://example.com/s.xml');
  assert.equal(e.code, 502, 'past an hour the failure is told plainly');
  const never = await ask(h, 'https://example.com/never.xml');
  assert.equal(never.code, 502);
});

test('feed road: only 200 answers are kept, and the store is bounded', async () => {
  const c = rss.createCache();
  await c.get('bad', async () => ({ status: 500, headers: {}, body: Buffer.from('no') }));
  assert.equal(c.size(), 0);
  for (let i = 0; i < 100; i++) await c.get('k' + i, async () => ok('x'.repeat(10)));
  assert.ok(c.size() <= 64);
  const big = rss.createCache();
  for (let i = 0; i < 20; i++) await big.get('b' + i, async () => ({ status: 200, headers: {}, body: Buffer.alloc(2 * 1024 * 1024) }));
  assert.ok(big.bytes() <= 32 * 1024 * 1024);
});

test('herald page: the shelf is read all at once, not one feed after another', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'herald.html'), 'utf8');
  assert.ok(/Promise\.all\(shelf\.map/.test(html), 'feeds are asked in parallel');
  assert.ok(!/for \(const f of shelf\) \{\s*try \{ all\.push\(\.\.\.await loadFeed/.test(html), 'the serial await loop is gone');
});
