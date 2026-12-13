'use strict';
/* THE PORCH LIVES — public live shows on the porch (completion item
   (h), slice M2 wave 2, the entrance half).

   The home Core is the only voice that may say a public live exists:
   when a PUBLIC live starts or ends it POSTs
   {id, title, host, started_at, ended_at, on_air} to
   /internal/lives/announce under the bridge word (the accounts bridge
   secret, MACKSIE_BRIDGE_SECRET — the same word that seals the mkc1
   claims and the mkp1 Meet passes). Announces land in a registry in
   the data dir (lives.json, 0600, tmp+rename — the house store shape).

   The registry alone never puts a show on the porch. RELAY TRUTH:
   a registered live is ON AIR only if the relay agrees — its room is
   in the relay's ListRooms AND ListParticipants shows at least one
   person in it. The check is cached for at most 15 seconds so the
   porch never hammers the relay's Twirp door, and any failure to ask
   reads as NOT on air: the porch never fakes a crowd. The number on
   the porch is the relay's own participant count, said plainly —
   "N people in the room". There is no watchers figure, because the
   relay does not hand us one we could swear by.

   Watching is subscribe-only, by construction twice over: the porch
   token the server mints carries canPublish:false (and no data), and
   the watch page holds no publish path at all — it only ever
   attaches tracks the room sends it. A guest's name here is a porch
   name ("porch-<16 hex>", shown as "a guest on the porch"), good for
   30 minutes, then gone.

   The LiveKit server word (LIVEKIT_API_SECRET) mints two token kinds
   and never leaves this module: a short server token for the Twirp
   truth checks, and the guest watch tokens. Neither word — bridge or
   LiveKit — is ever printed, stored in the registry, or sent to a
   page. (The watch token itself is a guest's 30-minute key to one
   room; it rides the watch page the way a session key rides a page,
   and it can do nothing but listen.)

   CORRECTION (2026-11-29, coordinator's live porch proof): the first
   truth check minted ONE server token with video
   {roomAdmin:true, roomCreate:true} for both Twirp calls — and the
   REAL relay refuses that shape: ListRooms demands the roomList
   grant (401 permissions denied without it) and ListParticipants
   demands a room-scoped admin grant, video {roomAdmin:true,
   room:<the room>} (401 without the room claim). roomCreate is only
   DeleteRoom's demand and is not minted here. The truth check now
   mints each call's token with exactly the grant that call needs. */
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const https = require('node:https');
const http = require('node:http');

const RELAY_BASE_DEFAULT = 'https://live.macksie.com';
const RELAY_WS_DEFAULT = 'wss://live.macksie.com';
const TRUTH_CACHE_MS = 15 * 1000;   // the porch asks the relay at most this often per room
const WATCH_TOKEN_TTL_S = 30 * 60;  // a guest's porch key: 30 minutes
const SERVER_TOKEN_TTL_S = 10 * 60; // the Twirp truth-check key
const REGISTRY_CAP = 500;           // ended shows fall off the back; the porch is not an archive

const ID_RE = /^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$/;

/* ---------- small JWT (HS256) — the house has no JWT library and
   gains none; LiveKit tokens are one header, one payload, one seal. */
function b64url(buf) { return Buffer.from(buf).toString('base64url'); }
function signJwt(payload, secret) {
  const head = b64url(JSON.stringify({ alg: 'HS256', typ: 'JWT' }));
  const body = b64url(JSON.stringify(payload));
  const sig = crypto.createHmac('sha256', String(secret)).update(`${head}.${body}`).digest('base64url');
  return `${head}.${body}.${sig}`;
}
function decodeJwt(token) {
  const parts = String(token || '').split('.');
  if (parts.length !== 3) return null;
  try {
    return {
      header: JSON.parse(Buffer.from(parts[0], 'base64url').toString('utf8')),
      payload: JSON.parse(Buffer.from(parts[1], 'base64url').toString('utf8')),
      signature: parts[2],
    };
  } catch { return null; }
}
function verifyJwt(token, secret) {
  const parts = String(token || '').split('.');
  if (parts.length !== 3) return false;
  const expect = crypto.createHmac('sha256', String(secret)).update(`${parts[0]}.${parts[1]}`).digest('base64url');
  const a = Buffer.from(expect, 'utf8'); const b = Buffer.from(parts[2], 'utf8');
  return a.length === b.length && crypto.timingSafeEqual(a, b);
}

function secretEqual(got, want) {
  if (!got || !want) return false;
  const a = Buffer.from(String(got), 'utf8'); const b = Buffer.from(String(want), 'utf8');
  return a.length === b.length && crypto.timingSafeEqual(a, b);
}

/* ---------- the registry ---------- */
function registryFile(ctx) { return path.join(ctx.dataDir, 'lives.json'); }
function loadRegistry(ctx) {
  try {
    const s = JSON.parse(fs.readFileSync(registryFile(ctx), 'utf8'));
    if (s && Array.isArray(s.lives)) return { lives: s.lives };
  } catch {}
  return { lives: [] };
}
function saveRegistry(ctx, reg) {
  const tmp = registryFile(ctx) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(reg, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, registryFile(ctx));
}

/* The announce shape, sworn: every field the Core promises, checked
   the way the Core sends it. Anything else is a 400, not a guess. */
function validateAnnounce(d) {
  if (!d || typeof d !== 'object' || Array.isArray(d)) return { error: 'That announce could not be read.' };
  if (typeof d.id !== 'string' || !ID_RE.test(d.id)) return { error: 'A live needs a plain id.' };
  if (typeof d.title !== 'string' || !d.title.trim() || d.title.length > 200) return { error: 'A live needs a title.' };
  if (typeof d.host !== 'string' || !d.host.trim() || d.host.length > 120) return { error: 'A live needs a host.' };
  if (typeof d.on_air !== 'boolean') return { error: 'A live must say whether it is on air.' };
  const when = (v) => v === null || v === undefined || typeof v === 'string' || (typeof v === 'number' && Number.isFinite(v));
  if (!when(d.started_at) || !when(d.ended_at)) return { error: 'The times must be words, numbers, or nothing.' };
  return {
    rec: {
      id: d.id,
      title: d.title.trim(),
      host: d.host.trim(),
      started_at: d.started_at == null ? null : d.started_at,
      ended_at: d.ended_at == null ? null : d.ended_at,
      on_air: d.on_air,
    },
  };
}

/* The default Twirp road: one HTTPS POST of JSON, bearer-sealed, with
   a short fuse. Tests inject their own road and never touch the real
   relay; the porch's own calls are the only ones that ride this. */
function defaultTwirp(base, secret) {
  return function twirp(method, body, serverToken) {
    return new Promise((resolve, reject) => {
      const u = new URL(`${base}/twirp/livekit.RoomService/${method}`);
      const data = JSON.stringify(body || {});
      const req = (u.protocol === 'http:' ? http : https).request({
        hostname: u.hostname, port: u.port || (u.protocol === 'http:' ? 80 : 443), path: u.pathname, method: 'POST',
        headers: { 'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(data), Authorization: `Bearer ${serverToken}` },
        timeout: 5000,
      }, (res) => {
        let s = '';
        res.on('data', (c) => { s += c; if (s.length > 1024 * 1024) req.destroy(new Error('relay answer too large')); });
        res.on('end', () => {
          if (res.statusCode !== 200) return reject(new Error('relay answered ' + res.statusCode));
          try { resolve(JSON.parse(s || '{}')); } catch { reject(new Error('relay answer unreadable')); }
        });
      });
      req.on('timeout', () => req.destroy(new Error('relay timed out')));
      req.on('error', reject);
      req.write(data); req.end();
    });
  };
}

function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}
function sinceText(startedAt) {
  if (startedAt == null) return '';
  const t = typeof startedAt === 'number' ? startedAt : Date.parse(String(startedAt));
  if (!Number.isFinite(t)) return '';
  const d = new Date(t);
  const hh = String(d.getHours()).padStart(2, '0'); const mm = String(d.getMinutes()).padStart(2, '0');
  return `on air since ${hh}:${mm}`;
}
function pageShell(title, inner) {
  return '<!doctype html><html lang="en"><head><meta charset="utf-8">' +
    '<meta name="viewport" content="width=device-width,initial-scale=1">' +
    '<link rel="icon" href="/favicon.svg" type="image/svg+xml"><title>' + esc(title) + ' · MACKSIE</title>' +
    '<style>:root{color-scheme:light;--gold:#5E2B97;--gold2:#5E2B97;--ink:#1D2521;--dim:#5C6862;--surface:#FFFFFF;--line:#D8DED9}' +
    '*{box-sizing:border-box;margin:0}body{min-height:100vh;background:#FAFAF7;background-image:rgba(0,0,0,0),rgba(0,0,0,0);' +
    'color:var(--ink);font-family:"Inter",system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;padding:48px 20px 96px;-webkit-font-smoothing:antialiased}' +
    'main{max-width:680px;margin:0 auto}.bfly{pointer-events:none}.k{font-size:.72rem;font-weight:600;letter-spacing:.14em;color:var(--gold);text-transform:uppercase}' +
    'h1{font-family:system-ui,\'Times New Roman\',serif;font-size:clamp(1.9rem,6vw,3rem);font-weight:600;letter-spacing:0;margin:.25em 0 .4em}' +
    '.quiet{color:var(--dim);font-size:1.15rem;line-height:1.8;margin-top:34px}' +
    '.show{background:var(--surface);border:1px solid var(--line);border-radius:18px;padding:18px 20px;margin-top:12px}' +
    '.show h2{font-weight:600;font-size:1.6rem;letter-spacing:.03em}.show h2 a{color:var(--ink);text-decoration:none}.show h2 a:hover{color:var(--gold2)}' +
    '.meta{color:var(--dim);margin-top:8px;line-height:1.7}.meta .people{color:var(--gold2)}' +
    '.watch{display:inline-block;margin-top:16px;color:var(--gold);text-decoration:none;letter-spacing:.02em;font-weight:600}' +
    '.watch:hover{color:var(--gold2)}' +
    'nav{margin-top:44px;display:flex;gap:28px;flex-wrap:wrap}nav a{color:var(--gold);text-decoration:none;font-size:.82rem;letter-spacing:.14em}nav a:hover{color:var(--gold2)}a:focus-visible{outline:2px solid #5E2B97;outline-offset:2px}' +
    '#stage{display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:14px;margin-top:26px}' +
    '#stage .tile{background:var(--surface);border:1px solid var(--line);border-radius:12px;overflow:hidden}#stage video{width:100%;height:100%;display:block;object-fit:cover}' +
    '.status{color:var(--dim);margin-top:22px;line-height:1.7}</style><link rel="stylesheet" href="/pro.css"></head><body><main>' +
    '<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs><linearGradient id="wingGrad" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#9A7B24"/><stop offset=".45" stop-color="#5E2B97"/><stop offset=".8" stop-color="#9A7B24"/><stop offset="1" stop-color="#9A7B24"/></linearGradient></defs></svg>' +
    '<svg class="bfly" width="36" height="36" viewBox="0 0 100 100" aria-hidden="true"><g fill="url(#wingGrad)"><path d="M47 42C33 16 10 10 6 26c-3 13 14 20 41 24Z"/><path d="M47 56C29 54 12 60 14 72c2 11 22 10 33-4Z"/><path d="M53 42c14-26 37-32 41-16 3 13-14 20-41 24Z"/><path d="M53 56c18-2 35 4 33 16-2 11-22 10-33-4Z"/></g><ellipse cx="50" cy="54" rx="3.4" ry="17" fill="#9A7B24"/><path d="M48 38C44 28 38 22 31 19M52 38c4-10 10-16 17-19" stroke="#9A7B24" stroke-width="2.4" fill="none" stroke-linecap="round"/></svg>' + inner + '</main><script src="/lang.js"></script></body></html>';
}
const PORCH_NAV = '<nav><a href="/" aria-label="The First Tablet">✶ Home</a><a href="/live" aria-label="Live on the porch">◉ Live</a><a href="/commons" aria-label="The Commons">◉ The Commons</a></nav>';

function createLives(opts = {}) {
  const ctx = {
    dataDir: opts.dataDir,
    bridgeSecret: opts.bridgeSecret || '',
    apiKey: opts.apiKey || '',
    apiSecret: opts.apiSecret || '',
    relayBase: String(opts.relayBase || RELAY_BASE_DEFAULT).replace(/\/$/, ''),
    relayWs: String(opts.relayWs || RELAY_WS_DEFAULT).replace(/\/$/, ''),
    cacheMs: opts.cacheMs == null ? TRUTH_CACHE_MS : opts.cacheMs,
    now: opts.now || (() => Date.now()),
  };
  const twirp = opts.twirp || defaultTwirp(ctx.relayBase, ctx.apiSecret);
  const truthCache = new Map(); // id -> {at, onAir, people}

  /* The Twirp truth keys: one shape per call, each with exactly the
     grant the real relay demands for that call (proven live against
     https://live.macksie.com, 2026-11-29):
       ListRooms        — video { roomList: true }
       ListParticipants — video { roomAdmin: true, room: <the room> }
     A shared roomAdmin+roomCreate token is refused by both (401);
     roomCreate belongs to DeleteRoom, which the porch never calls. */
  function serverToken(video) {
    const nowS = Math.floor(ctx.now() / 1000);
    return signJwt({
      iss: ctx.apiKey, sub: 'macksie-entrance', name: 'the porch', iat: nowS, nbf: nowS, exp: nowS + SERVER_TOKEN_TTL_S,
      jti: crypto.randomBytes(8).toString('hex'),
      video,
    }, ctx.apiSecret);
  }
  function listRoomsToken() { return serverToken({ roomList: true }); }
  function listParticipantsToken(room) { return serverToken({ roomAdmin: true, room }); }

  /* Relay truth for one room: the room exists AND someone is in it.
     Any doubt — no keys, a refused call, a strange answer — reads as
     not on air. The porch would rather be quiet than wrong. */
  async function checkTruth(id) {
    const hit = truthCache.get(id);
    if (hit && ctx.now() - hit.at < ctx.cacheMs) return hit;
    let out = { at: ctx.now(), onAir: false, people: 0 };
    if (ctx.apiKey && ctx.apiSecret) {
      try {
        const rooms = await twirp('ListRooms', {}, listRoomsToken());
        const list = rooms && Array.isArray(rooms.rooms) ? rooms.rooms : null;
        if (list && list.some((r) => r && r.name === id)) {
          const parts = await twirp('ListParticipants', { room: id }, listParticipantsToken(id));
          const people = parts && Array.isArray(parts.participants) ? parts.participants.length : 0;
          out = { at: ctx.now(), onAir: people >= 1, people };
        }
      } catch { /* the relay could not be asked: not on air, never a guess */ }
    }
    truthCache.set(id, out);
    return out;
  }

  /* A guest's watch key: one room, listen only, 30 minutes. */
  function mintWatchToken(id) {
    if (!ctx.apiKey || !ctx.apiSecret) return null;
    const nowS = Math.floor(ctx.now() / 1000);
    const identity = 'porch-' + crypto.randomBytes(8).toString('hex'); // 16 hex chars
    const token = signJwt({
      iss: ctx.apiKey, sub: identity, name: 'a guest on the porch', iat: nowS, nbf: nowS, exp: nowS + WATCH_TOKEN_TTL_S, jti: identity,
      video: { roomJoin: true, room: id, canSubscribe: true, canPublish: false, canPublishData: false },
    }, ctx.apiSecret);
    return { token, identity, expiresIn: WATCH_TOKEN_TTL_S };
  }

  function findLive(id) {
    return loadRegistry(ctx).lives.find((l) => l.id === id) || null;
  }
  const isEnded = (l) => !l || l.on_air !== true || l.ended_at != null;

  /* The porch list: every registered live that has not ended, kept
     only where the relay agrees it is on air right now. */
  async function onAirList() {
    const reg = loadRegistry(ctx);
    const out = [];
    for (const l of reg.lives) {
      if (isEnded(l)) continue;
      const t = await checkTruth(l.id);
      if (t.onAir) out.push({ id: l.id, title: l.title, host: l.host, started_at: l.started_at, people: t.people });
    }
    return out;
  }

  async function announce(req, res) {
    const json = opts.json;
    if (!secretEqual(req.headers['x-bridge-secret'], ctx.bridgeSecret)) {
      return json(res, 401, { ok: false, error: 'That word does not open this door.' });
    }
    let data;
    try { data = JSON.parse(await opts.readBody(req) || '{}'); }
    catch { return json(res, 400, { ok: false, error: 'That announce could not be read.' }); }
    const v = validateAnnounce(data);
    if (v.error) return json(res, 400, { ok: false, error: v.error });
    const reg = loadRegistry(ctx);
    const ended = v.rec.on_air === false || v.rec.ended_at != null;
    const rec = { ...v.rec, ended, announced_at: new Date(ctx.now()).toISOString() };
    const ix = reg.lives.findIndex((l) => l.id === rec.id);
    if (ix >= 0) reg.lives[ix] = rec; else reg.lives.push(rec);
    // The porch is not an archive: past the cap, the oldest ended
    // shows fall off first; a live show is never dropped to make room.
    while (reg.lives.length > REGISTRY_CAP) {
      const drop = reg.lives.findIndex((l) => l.ended);
      if (drop < 0) break;
      reg.lives.splice(drop, 1);
    }
    saveRegistry(ctx, reg);
    truthCache.delete(rec.id); // a fresh announce earns a fresh asking of the relay
    return json(res, 200, { ok: true, id: rec.id, on_air: !ended });
  }

  async function listJson(req, res) {
    const lives = await onAirList();
    return opts.json(res, 200, { ok: true, lives });
  }

  async function listPage(req, res) {
    const lives = await onAirList();
    let inner = '<p class="k">◉ · ◉ · ◉</p><h1>Live on the Porch</h1>';
    if (!lives.length) {
      inner += '<p class="quiet">The porch is quiet just now.<br>No one is live. When a friend goes live, their show will stand here, and you can watch.</p>';
    } else {
      for (const l of lives) {
        const since = sinceText(l.started_at);
        inner += '<section class="show"><h2><a href="/live/' + encodeURIComponent(l.id) + '">' + esc(l.title) + '</a></h2>' +
          '<p class="meta">with ' + esc(l.host) + (since ? ' · ' + since : '') + '<br><span class="people">' + l.people + (l.people === 1 ? ' person' : ' people') + ' in the room</span></p>' +
          '<a class="watch" href="/live/' + encodeURIComponent(l.id) + '">Watch</a></section>';
      }
    }
    inner += PORCH_NAV;
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-cache', 'X-Content-Type-Options': 'nosniff' });
    return res.end(pageShell('Live on the Porch', inner));
  }

  async function watchPage(req, res, id) {
    const live = findLive(id);
    const head = '<p class="k">◉ · ◉ · ◉</p>';
    if (!live || isEnded(live)) {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-cache', 'X-Content-Type-Options': 'nosniff' });
      return res.end(pageShell('Not on air', head + '<h1>Not on air</h1><p class="quiet">This show is not on air. It may have ended, or it has not begun.<br>The porch keeps the door open — see who is live now.</p>' + PORCH_NAV));
    }
    const truth = await checkTruth(id);
    if (!truth.onAir) {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-cache', 'X-Content-Type-Options': 'nosniff' });
      return res.end(pageShell('Not on air', head + '<h1>' + esc(live.title) + '</h1><p class="quiet">This show is not on air right now. The room stands empty.<br>When it begins, you can watch it here.</p>' + PORCH_NAV));
    }
    const minted = mintWatchToken(id);
    if (!minted) {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-cache', 'X-Content-Type-Options': 'nosniff' });
      return res.end(pageShell('Not on air', head + '<h1>' + esc(live.title) + '</h1><p class="quiet">The porch cannot open this room just now. Please come back soon.</p>' + PORCH_NAV));
    }
    const since = sinceText(live.started_at);
    const inner = head + '<h1>' + esc(live.title) + '</h1>' +
      '<p class="quiet">with ' + esc(live.host) + (since ? ' · ' + since : '') + ' · <span id="people">' + truth.people + (truth.people === 1 ? ' person' : ' people') + ' in the room</span></p>' +
      '<div id="stage"></div><p class="status" id="status">Joining the room…</p>' + PORCH_NAV +
      '<script src="/vendor/livekit-client.umd.js"></script>' +
      '<script>const LK = window.LivekitClient;' +
      'const stage = document.getElementById("stage"); const status = document.getElementById("status");' +
      'const cfg = ' + JSON.stringify({ url: ctx.relayWs, token: minted.token }) + ';' +
      'const room = new LK.Room({ adaptiveStream: true, dynacast: true });' +
      'function attach(track) { const el = track.attach(); const tile = document.createElement("div"); tile.className = "tile"; tile.appendChild(el); stage.appendChild(tile); }' +
      'room.on(LK.RoomEvent.TrackSubscribed, (track) => { attach(track); status.textContent = "You are on the porch. Watch and listen."; });' +
      'room.on(LK.RoomEvent.TrackUnsubscribed, (track) => { track.detach().forEach((el) => { const t = el.closest(".tile"); if (t) t.remove(); }); });' +
      'room.on(LK.RoomEvent.ParticipantConnected, () => {});' +
      'room.on(LK.RoomEvent.Disconnected, () => { status.textContent = "The show has ended, or the room closed. Thank you for watching."; });' +
      'room.connect(cfg.url, cfg.token).then(() => { room.remoteParticipants.forEach((p) => { p.trackPublications.forEach((pub) => { if (pub.track) attach(pub.track); }); }); if (!stage.children.length) status.textContent = "You are in the room. The show will appear here."; })' +
      '.catch(() => { status.textContent = "The porch could not reach the room. Please try again soon."; });' +
      '</script>';
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
    return res.end(pageShell(live.title, inner));
  }

  return { announce, listJson, listPage, watchPage, onAirList, checkTruth, mintWatchToken, serverToken, listRoomsToken, listParticipantsToken, findLive, loadRegistry, ctx };
}

function createHandlers(opts) {
  const lives = createLives(opts);
  return {
    announce: (req, res) => lives.announce(req, res),
    listJson: (req, res) => lives.listJson(req, res),
    listPage: (req, res) => lives.listPage(req, res),
    watchPage: (req, res, id) => lives.watchPage(req, res, id),
    lives,
  };
}

module.exports = { createLives, createHandlers, validateAnnounce, signJwt, decodeJwt, verifyJwt, secretEqual, loadRegistry, TRUTH_CACHE_MS, WATCH_TOKEN_TTL_S };
