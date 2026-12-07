'use strict';
/* THE CHANNELS — a bring-your-own IPTV player inside Ivy.

   Founder ruling 2026-11-28 19:44, verbatim sense: "No don't put my
   channels live! Those are for me! But make it so somebody can put
   xtream and m3u playlists like any other IPTV player." The founder's
   own catalog stood here for one evening (18:17–19:47) and is GONE:
   no codes, no catalog, no channel list of his exists on this server
   anymore — the data file was removed and the routes with it. If he
   wants his channels in this room he enters his own codes like
   anyone else.

   How the player works, like any other IPTV player: the visitor
   brings their OWN source — an Xtream Codes login (server, username,
   password) or an M3U playlist (address, file, or pasted text). The
   source lives in the visitor's browser (localStorage); a signed-in
   troll may also keep it in their own troll record, where only their
   own /me ever shows it back. Nothing is kept in any shared store,
   nothing is written to disk here, nothing is logged: credentials
   travel in POST bodies (never in a URL this server serves or sees
   in a request line), and playback runs through opaque, short-lived
   tokens on /api/v1/iptv/hls that name an upstream address without
   ever showing it.

   The gate discipline, in the feed road's spirit (rss.js): the
   source address the visitor entered is theirs and is trusted as
   entered — a home server on a private address is a legitimate IPTV
   source — except that link-local and metadata addresses
   (169.254.0.0/16, fe80::/10) are refused ALWAYS, for every fetch,
   no exceptions. Anything that leaves the entered origin — a
   redirect to an edge node, a playlist line pointing elsewhere —
   must pass the same public-host wall as the feed road before it is
   fetched. Pasted/file playlists have no entered origin, so every
   line in them must pass the public wall. (Known residual, the same
   class the feed road carries: DNS can in principle change between
   the check and the fetch.) */
const http = require('node:http');
const https = require('node:https');
const dns = require('node:dns');
const net = require('node:net');
const crypto = require('node:crypto');
const { assertPublicHost } = require('./rss.js');

const UPSTREAM_TIMEOUT_MS = 15000;
const API_MAX_BYTES = 32 * 1024 * 1024;   // a full Xtream stream list is a few MB; 32 is headroom
const M3U_MAX_BYTES = 16 * 1024 * 1024;
const PLAYLIST_MAX_BYTES = 8 * 1024 * 1024;
const TOKEN_TTL_MS = 3600 * 1000;
const TOKEN_MAX = 10000;
const MAX_HOPS = 4;

const XTREAM_ACTIONS = new Set([
  'get_live_categories', 'get_live_streams',
  'get_vod_categories', 'get_vod_streams',
  'get_series_categories', 'get_series', 'get_series_info',
  'get_short_epg', 'get_simple_data_table',
]);

/* ---------- the link-local / metadata wall (the one absolute) ---------- */
function isLinkLocalAddr(a) {
  if (net.isIPv4(a)) {
    const [o1, o2] = a.split('.').map(Number);
    if (o1 === 169 && o2 === 254) return true; // link-local + cloud metadata
    if (o1 === 0) return true;                 // 0.0.0.0/8 "this host" — never a source
    return false;
  }
  if (net.isIPv6(a)) {
    const v = a.toLowerCase();
    if (v.startsWith('fe8') || v.startsWith('fe9') || v.startsWith('fea') || v.startsWith('feb')) return true; // fe80::/10
    if (v.startsWith('::ffff:')) return isLinkLocalAddr(v.slice(7));
    return false;
  }
  return false;
}
async function assertNotLinkLocal(hostname) {
  const host = String(hostname || '').toLowerCase().replace(/^\[/, '').replace(/\]$/, '');
  if (!host) throw new Error('closed');
  if (host === 'metadata.google.internal') throw new Error('closed');
  if (net.isIP(host)) {
    if (isLinkLocalAddr(host)) throw new Error('closed');
    return;
  }
  const addrs = await dns.promises.lookup(host, { all: true, verbatim: true });
  if (!addrs.length) throw new Error('unresolved');
  for (const a of addrs) if (isLinkLocalAddr(a.address)) throw new Error('closed');
}

/* ---------- upstream fetch ----------
   Opens one upstream address under the gate: link-local refused
   always; an address off the entered origin must be a public host.
   Redirects are followed by hand (at most 4) and re-gated at every
   hop. Resolves with the raw response stream; the caller decides
   whether to buffer (playlists, JSON) or pipe (segments). */
function openUpstream(target, home, hops, extraHeaders) {
  return (async () => {
    const u = new URL(target);
    if (u.protocol !== 'http:' && u.protocol !== 'https:') throw new Error('closed');
    await assertNotLinkLocal(u.hostname);
    if (!home || u.origin !== home) await assertPublicHost(u.hostname);
    return await new Promise((resolve, reject) => {
      const lib = u.protocol === 'https:' ? https : http;
      const headers = { 'User-Agent': 'MacksieChannels/2.0', ...(extraHeaders || {}) };
      const req = lib.get(u, { timeout: UPSTREAM_TIMEOUT_MS, headers }, (resp) => {
        if (resp.statusCode >= 300 && resp.statusCode < 400 && resp.headers.location) {
          resp.resume();
          if ((hops || 0) >= MAX_HOPS) return reject(new Error('too-many-hops'));
          const next = new URL(resp.headers.location, u).href;
          return resolve(openUpstream(next, home, (hops || 0) + 1, extraHeaders));
        }
        resolve({ status: resp.statusCode, headers: resp.headers, stream: resp, finalUrl: u.href });
      });
      req.on('timeout', () => req.destroy(new Error('timeout')));
      req.on('error', reject);
    });
  })();
}
function readAll(stream, maxBytes) {
  return new Promise((resolve, reject) => {
    const chunks = []; let size = 0;
    stream.on('data', (c) => {
      size += c.length;
      if (size > maxBytes) { stream.destroy(); return reject(new Error('too-large')); }
      chunks.push(c);
    });
    stream.on('end', () => resolve(Buffer.concat(chunks)));
    stream.on('error', reject);
  });
}

/* ---------- opaque playback tokens ----------
   A token names one upstream address + the entered origin it belongs
   to. The browser holds only the token; the address (which for
   Xtream carries the visitor's own credentials in its path) never
   appears in any served byte or request line. */
const playTokens = new Map(); // token -> { u, home, at }
function tokenFor(u, home) {
  for (const [k, v] of playTokens) if (v.u === u && v.home === home) return k;
  const token = crypto.randomBytes(12).toString('base64url');
  playTokens.set(token, { u, home, at: Date.now() });
  if (playTokens.size > TOKEN_MAX) {
    for (const [k] of playTokens) { playTokens.delete(k); if (playTokens.size <= TOKEN_MAX * 0.9) break; }
  }
  return token;
}
function urlForToken(token) {
  const v = playTokens.get(token);
  if (!v) return null;
  if (Date.now() - v.at > TOKEN_TTL_MS) { playTokens.delete(token); return null; }
  return v;
}
function proxify(u, base, home) {
  let abs;
  try { abs = new URL(u, base); } catch { return u; }
  if (abs.protocol !== 'http:' && abs.protocol !== 'https:') return u;
  return `/api/v1/iptv/hls?t=${tokenFor(abs.href, home)}`;
}
function rewritePlaylist(text, base, home) {
  return String(text).split(/\r?\n/).map((line) => {
    const t = line.trim();
    if (!t) return line;
    if (t.startsWith('#')) {
      if (t.includes('URI="')) return t.replace(/URI="([^"]+)"/g, (m, u) => `URI="${proxify(u, base, home)}"`);
      return line;
    }
    return proxify(t, base, home);
  }).join('\n');
}

/* ---------- the entered-source shape (shared with the troll record) ----------
   One shape, two homes: the browser's localStorage and, for a
   signed-in troll who asks, their own record (trolls.js validates
   with these same rules before it keeps a copy). */
function cleanSource(raw) {
  if (!raw || typeof raw !== 'object') return null;
  if (raw.kind === 'xtream') {
    const server = String(raw.server || '').trim().replace(/\/+$/, '');
    const username = String(raw.username || '');
    const password = String(raw.password || '');
    if (!server || server.length > 300 || !username || username.length > 120 || !password || password.length > 200) return null;
    let u; try { u = new URL(server); } catch { return null; }
    if (u.protocol !== 'http:' && u.protocol !== 'https:') return null;
    if (u.username || u.password) return null; // credentials travel in their own fields, never in the address
    return { kind: 'xtream', server, username, password };
  }
  if (raw.kind === 'm3u') {
    const url = String(raw.url || '').trim();
    if (!url || url.length > 1000) return null;
    let u; try { u = new URL(url); } catch { return null; }
    if (u.protocol !== 'http:' && u.protocol !== 'https:') return null;
    return { kind: 'm3u', url };
  }
  return null;
}

/* ---------- handlers ---------- */
function createHandlers(ctx) {
  const json = ctx.json;
  const readBody = ctx.readBody;
  const closed = (res) => json(res, 403, { ok: false, error: 'That road is closed.' });
  const deaf = (res) => json(res, 502, { ok: false, error: 'The provider did not answer.' });
  async function body(req, res) {
    try { return JSON.parse(await readBody(req) || '{}'); }
    catch { json(res, 400, { ok: false, error: 'That request could not be read.' }); return null; }
  }
  function gateError(res, e) {
    if (e && (e.message === 'closed')) return closed(res);
    return deaf(res);
  }

  /* The Xtream road: the browser names its own provider + codes in
     the POST body; the server asks player_api.php and hands the
     answer back. The codes are never stored, never logged, and the
     built address (which carries them) never leaves this process. */
  async function xtream(req, res) {
    const data = await body(req, res); if (!data) return;
    const src = cleanSource({ kind: 'xtream', server: data.server, username: data.username, password: data.password });
    if (!src) return json(res, 422, { ok: false, error: 'That source could not be read.' });
    const action = String(data.action || '');
    if (!XTREAM_ACTIONS.has(action)) return json(res, 422, { ok: false, error: 'No such asking.' });
    const extra = {};
    for (const k of ['category_id', 'series_id', 'stream_id', 'limit']) {
      if (data[k] != null && data[k] !== '') {
        const v = String(data[k]);
        if (!/^[0-9A-Za-z_-]{1,32}$/.test(v)) return json(res, 422, { ok: false, error: 'No such asking.' });
        extra[k] = v;
      }
    }
    const home = new URL(src.server).origin;
    try { await assertNotLinkLocal(new URL(src.server).hostname); } catch { return closed(res); }
    const q = new URLSearchParams({ username: src.username, password: src.password, action, ...extra });
    let r;
    try { r = await openUpstream(`${src.server}/player_api.php?${q.toString()}`, home, 0); }
    catch (e) { return gateError(res, e); }
    if (r.status !== 200) { r.stream.resume(); return deaf(res); }
    let buf;
    try { buf = await readAll(r.stream, API_MAX_BYTES); } catch { return deaf(res); }
    res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
    return res.end(buf);
  }

  /* The playlist road: the visitor's own M3U address, fetched under
     the same gate (their entered address is trusted as entered;
     link-local refused; a hop off its origin must be public). */
  async function m3u(req, res) {
    const data = await body(req, res); if (!data) return;
    const src = cleanSource({ kind: 'm3u', url: data.url });
    if (!src) return json(res, 422, { ok: false, error: 'That is not an address.' });
    const home = new URL(src.url).origin;
    let r;
    try { r = await openUpstream(src.url, home, 0); }
    catch (e) { return gateError(res, e); }
    if (r.status !== 200) { r.stream.resume(); return deaf(res); }
    let buf;
    try { buf = await readAll(r.stream, M3U_MAX_BYTES); } catch { return deaf(res); }
    res.writeHead(200, { 'Content-Type': 'text/plain; charset=utf-8', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
    return res.end(buf);
  }

  /* Mint a playback token for one stream address. Home (the entered
     origin) travels with the token so the segment gate can tell the
     visitor's own server from the rest of the world. */
  async function play(req, res) {
    const data = await body(req, res); if (!data) return;
    const raw = String(data.url || '');
    if (!raw || raw.length > 2000) return json(res, 422, { ok: false, error: 'That is not an address.' });
    let u; try { u = new URL(raw); } catch { return json(res, 422, { ok: false, error: 'That is not an address.' }); }
    if (u.protocol !== 'http:' && u.protocol !== 'https:') return json(res, 422, { ok: false, error: 'That is not an address.' });
    let home = null;
    if (data.origin) {
      try { const o = new URL(String(data.origin)); if (o.protocol === 'http:' || o.protocol === 'https:') home = o.origin; } catch { home = null; }
    }
    try { await assertNotLinkLocal(u.hostname); } catch { return closed(res); }
    if (!home || u.origin !== home) {
      try { await assertPublicHost(u.hostname); } catch { return closed(res); }
    }
    return json(res, 200, { ok: true, src: `/api/v1/iptv/hls?t=${tokenFor(u.href, home)}` });
  }

  /* The token gate: playlists are rewritten through it line by line;
     everything else streams through. The gate re-checks every fetch:
     link-local always refused, off-home must be public. */
  async function hls(req, res, url) {
    const found = urlForToken(url.searchParams.get('t') || '');
    if (!found) { res.writeHead(404); return res.end('Not found'); }
    let r;
    try {
      const extra = {};
      if (req.headers && req.headers.range) extra.Range = req.headers.range;
      r = await openUpstream(found.u, found.home, 0, extra);
    } catch { res.writeHead(502); return res.end('The provider did not answer.'); }
    const isPlaylist = /\.m3u8($|\?)/.test(new URL(r.finalUrl).pathname) || /mpegurl/i.test(String(r.headers['content-type'] || ''));
    if (isPlaylist) {
      if (r.status !== 200) { r.stream.resume(); res.writeHead(502); return res.end('The provider did not answer.'); }
      let buf;
      try { buf = await readAll(r.stream, PLAYLIST_MAX_BYTES); } catch { res.writeHead(502); return res.end('The provider did not answer.'); }
      res.writeHead(200, { 'Content-Type': 'application/vnd.apple.mpegurl', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
      return res.end(rewritePlaylist(buf.toString('utf8'), r.finalUrl, found.home));
    }
    if (r.status !== 200 && r.status !== 206) { r.stream.resume(); res.writeHead(502); return res.end('The provider did not answer.'); }
    const headers = {
      'Content-Type': r.headers['content-type'] || 'application/octet-stream',
      'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff',
    };
    if (r.headers['content-length']) headers['Content-Length'] = r.headers['content-length'];
    if (r.headers['content-range']) headers['Content-Range'] = r.headers['content-range'];
    if (r.headers['accept-ranges']) headers['Accept-Ranges'] = r.headers['accept-ranges'];
    res.writeHead(r.status, headers);
    r.stream.pipe(res);
  }
  return { xtream, m3u, play, hls };
}

module.exports = { createHandlers, cleanSource, rewritePlaylist, isLinkLocalAddr, assertNotLinkLocal };
