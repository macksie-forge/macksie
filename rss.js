'use strict';
/* The feed road — the Podcast Room's RSS proxy (founder ruling
   2026-11-28 ~18:02; EXPANSION §11: a feed URL is enough for a show to
   be in the player; the member's list is a file they own).

   Browsers refuse most feeds cross-origin, so the entrance fetches
   them. That makes this route the one place the server fetches an
   arbitrary visitor-supplied URL — so it is built like a gate, not a
   pipe: http(s) only; the hostname is resolved first and ANY private,
   loopback, link-local, or reserved answer refuses the fetch;
   redirects are followed by hand (at most 3) and re-validated at
   every hop; the body is capped at 2 MB with a 10 s leash. The list
   of feeds itself never reaches this server — it lives in the
   visitor's browser; this route sees one feed URL at a time and
   remembers nothing. (Known residual, accepted for v1: DNS can in
   principle change between the check and the fetch — rebinding —
   the same class of known debt as the door tunnel's.) */
const http = require('node:http');
const https = require('node:https');
const dns = require('node:dns');
const net = require('node:net');

const MAX_BYTES = 2 * 1024 * 1024;
const TIMEOUT_MS = 10000;
const MAX_HOPS = 3;

function isPrivateAddr(a) {
  if (net.isIPv4(a)) {
    const [o1, o2] = a.split('.').map(Number);
    if (o1 === 0 || o1 === 10 || o1 === 127) return true;
    if (o1 === 172 && o2 >= 16 && o2 <= 31) return true;
    if (o1 === 192 && o2 === 168) return true;
    if (o1 === 169 && o2 === 254) return true;
    if (o1 === 100 && o2 >= 64 && o2 <= 127) return true; // CGNAT
    if (o1 >= 224) return true; // multicast + reserved
    return false;
  }
  if (net.isIPv6(a)) {
    const v = a.toLowerCase();
    if (v === '::1' || v === '::') return true;
    if (v.startsWith('fe8') || v.startsWith('fe9') || v.startsWith('fea') || v.startsWith('feb')) return true; // link-local fe80::/10
    if (v.startsWith('fc') || v.startsWith('fd')) return true; // unique-local fc00::/7
    if (v.startsWith('::ffff:')) return isPrivateAddr(v.slice(7));
    return false;
  }
  return true; // unparseable is not public
}

async function assertPublicHost(hostname) {
  const host = String(hostname || '').toLowerCase().replace(/^\[/, '').replace(/\]$/, '');
  if (!host || host === 'localhost' || host.endsWith('.localhost') || host.endsWith('.local') || host.endsWith('.internal')) throw new Error('closed');
  if (net.isIP(host)) {
    if (isPrivateAddr(host)) throw new Error('closed');
    return;
  }
  const addrs = await dns.promises.lookup(host, { all: true, verbatim: true });
  if (!addrs.length) throw new Error('unresolved');
  for (const a of addrs) if (isPrivateAddr(a.address)) throw new Error('closed');
}

function fetchOnce(u) {
  return new Promise((resolve, reject) => {
    const lib = u.protocol === 'https:' ? https : http;
    const req = lib.get(u, { timeout: TIMEOUT_MS, headers: { 'User-Agent': 'MacksiePodcast/1.0', Accept: 'application/rss+xml, application/atom+xml, application/xml, text/xml, */*' } }, (resp) => {
      if (resp.statusCode >= 300 && resp.statusCode < 400 && resp.headers.location) {
        resp.resume();
        return resolve({ redirect: new URL(resp.headers.location, u) });
      }
      const chunks = []; let size = 0; let over = false;
      resp.on('data', (c) => { size += c.length; if (size > MAX_BYTES) { over = true; req.destroy(); return; } chunks.push(c); });
      resp.on('end', () => (over ? reject(new Error('too-large')) : resolve({ status: resp.statusCode, headers: resp.headers, body: Buffer.concat(chunks) })));
    });
    req.on('timeout', () => req.destroy(new Error('timeout')));
    req.on('error', reject);
  });
}

async function fetchFeed(startUrl) {
  let u = startUrl;
  for (let hop = 0; hop <= MAX_HOPS; hop++) {
    if (u.protocol !== 'http:' && u.protocol !== 'https:') throw new Error('closed');
    await assertPublicHost(u.hostname);
    const r = await fetchOnce(u);
    if (r.redirect) { u = r.redirect; continue; }
    return r;
  }
  throw new Error('too-many-hops');
}

/* The shelf cache (round 2, 2026-12-07). The Herald opens six feeds at
   once and every visitor re-asked the upstream each time, so one slow
   publisher held the page for as long as its 10 s leash. Now: a feed
   answered in the last 5 minutes is served from memory; two askers at
   once share ONE upstream fetch; and when the upstream fails, an answer
   up to 1 hour old stands in rather than an error. Only 200 answers are
   kept, the store is bounded, and it holds feed bytes only (no visitor
   detail — the key is the public feed URL). */
const FRESH_MS = 5 * 60 * 1000;
const STALE_MS = 60 * 60 * 1000;
const MAX_ENTRIES = 64;
const MAX_TOTAL_BYTES = 32 * 1024 * 1024;

function createCache(now = Date.now) {
  const store = new Map(); // key -> { at, status, headers, body }
  const inflight = new Map();
  let total = 0;
  function put(key, r) {
    const old = store.get(key); if (old) { total -= old.body.length; store.delete(key); }
    store.set(key, { at: now(), status: r.status, headers: r.headers, body: r.body }); total += r.body.length;
    for (const [k, v] of store) { // oldest first
      if (store.size <= MAX_ENTRIES && total <= MAX_TOTAL_BYTES) break;
      if (k === key) continue;
      store.delete(k); total -= v.body.length;
    }
  }
  async function get(key, fetcher) {
    const hit = store.get(key);
    if (hit && now() - hit.at < FRESH_MS) return { ...hit, cache: 'hit' };
    if (inflight.has(key)) return inflight.get(key);
    const p = (async () => {
      try {
        const r = await fetcher();
        if (r.status === 200) put(key, r);
        else if (hit && now() - hit.at < STALE_MS) return { ...hit, cache: 'stale' };
        return { ...r, cache: 'miss' };
      } catch (e) {
        if (hit && now() - hit.at < STALE_MS) return { ...hit, cache: 'stale' };
        throw e;
      } finally { inflight.delete(key); }
    })();
    inflight.set(key, p);
    return p;
  }
  return { get, size: () => store.size, bytes: () => total };
}

function createHandlers(ctx) {
  const json = ctx.json;
  const fetcher = ctx.fetchFeed || fetchFeed;
  const cache = createCache(ctx.now || Date.now);
  async function feed(res, url) {
    const raw = url.searchParams.get('url') || '';
    let target;
    try { target = new URL(raw); } catch { return json(res, 422, { ok: false, error: 'That is not an address.' }); }
    if (target.protocol !== 'http:' && target.protocol !== 'https:') return json(res, 422, { ok: false, error: 'Feeds travel by http or https only.' });
    let r;
    try { r = await cache.get(target.href, () => fetcher(target)); }
    catch (e) {
      if (e && e.message === 'closed') return json(res, 403, { ok: false, error: 'That road is closed.' });
      return json(res, 502, { ok: false, error: 'That feed could not be read.' });
    }
    if (r.status !== 200) return json(res, 502, { ok: false, error: 'That feed could not be read.' });
    const ct = String(r.headers['content-type'] || '');
    res.writeHead(200, {
      'Content-Type': /xml|rss|atom|text/.test(ct) ? ct : 'application/rss+xml; charset=utf-8',
      'Cache-Control': 'public, max-age=300',
      'X-Feed-Cache': r.cache,
      'X-Content-Type-Options': 'nosniff',
    });
    return res.end(r.body);
  }
  return { feed, cache };
}

module.exports = { createHandlers, createCache, isPrivateAddr, assertPublicHost, fetchFeed };
