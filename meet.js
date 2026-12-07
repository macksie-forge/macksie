'use strict';
/* MEET — the dating room (founder ruling 2026-11-28 ~18:45: "make sure
   the dating app is built into the shit, maybe trolls can use it? It
   starts anonymous"). Decided YES under the founder's license: Meet v1
   lives on the troll road — troll accounts only; members enter by their
   own road later (designed, unbuilt).

   The privacy ladder is the house canon (Meet follows the ladder,
   EXPANSION/standing rules) and v1 climbs exactly its first rungs:
     1. ANONYMOUS: a profile is a mask (the troll name), three chosen
        symbols, and ONE photo shown BLURRED.
     2. ADULTS ONLY: entry asks an oath (18+) — a symbol oath on the
        page, logged here with its time. No oath, no room.
     3. A ♡ from both sides makes a match. ONLY matched pairs can
        write to each other (text, inside Meet, stored here).
     4. The photo unblurs only after a SUSTAINED exchange: 33 messages
        EACH way. Counts ride in the thread view as state, never as a
        promise — the ladder is climbed, not bought.
   NOT in v1 (the ladder's upper rungs, designed, unbuilt): the clear
   picture as a mutual opt-in step beyond the threshold, video, and the
   name reveal. Either side may END a thread at any time; the thread
   seals and keeps its record.

   Blurring in v1 was presentation-layer: the photo bytes were served
   only to oath'd trolls over their own session (cards must show the
   blurred photo — that is the design), and the room's chrome rendered
   them blurred until the pair's threshold.

   HARDENED (2026-11-30, the named follow-up above, paid): the blur
   now stands at the byte level. The photo road serves the whole face
   ONLY to its owner, and to a match whose thread has cleared the
   33-each-way threshold. Everyone else the room shows a face to
   receives the PIXELATED DERIVATIVE (see PIXEL_GRID below): the
   photo averaged down to a coarse grid and blown back up with hard
   edges. The averaging destroys the detail before the bytes leave
   the house — the derivative cannot be sharpened back into the
   face, because the detail is not in it. If a derivative cannot be
   made, the road refuses; a face is never served whole by accident.
   The room's chrome may still blur what it shows — that is now a
   second coat, not the wall.

   Safety: a report on a card or a thread goes to the Round Table's
   court (written into the troll store's meetReports, beside the posts
   and the knocks). Three distinct open reports hide a mask pending the
   court's word; a court seal hides it and seals its threads for good.
   The Hunt's note applies here as everywhere: this room is adults-only
   by oath, and the court sees every flag.

   COMPLETION (2026-11-29, MEET-COURTING-PROPOSAL §§2–5 — the entrance
   half of item (c); the bond itself and the Proposal live in the Core):
     - MEMBER PASS: a second way in. The Core mints a short-lived sealed
       pass (mkp1.<base64url(payload)>.<base64url(seal)>); the seal is
       HMAC-SHA256 over the literal note under the bridge word — the
       same word, from the same source (MACKSIE_BRIDGE_SECRET), that
       seals the mkc1 claims in trolls.js, run in the other direction.
       A verified pass is the Meet identity `member:<account name>`;
       troll records keep their troll ids, unchanged. The pass's bond
       snapshot is stored on the member's Meet profile as badge data.
     - MODES: every profile stands on one shelf — "courting" or
       "kindred". Profiles written before modes existed read as
       "courting": v1 was a dating room, and its masks came courting.
       Cards show only the caller's shelf; a ♡ across shelves is
       recorded but can never complete a match.
     - VOICE: a matched thread may carry voice messages beside text,
       under the troll media discipline (magic bytes, ≤3 MiB,
       participants-only download). A voice counts toward the 33
       each way exactly as a text does.
     - RUNG 3 (video): after the faces clear, video opens only when
       BOTH sides have said yes; either side may take their yes back
       at any time, and the rung closes again. Calls are never
       recorded — there is no record control here, nothing to refuse.
     - RUNG 4 (names): after 3 completed video calls (counted by the
       pair's own call road, deduped by call id), each side may reveal
       their name; a name shows to the other only when its owner
       reveals it. A member's name is their account name; a troll's
       revealed name is their mask — the only name a troll has. */
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { execFile } = require('node:child_process');
const T = require('./trolls.js');

const UNBLUR_EACH_WAY = 33;              // messages each way before a face clears
const MSG_MAX = 500;                      // the bridge's own measure
const PHOTO_MAX_BYTES = 3 * 1024 * 1024;  // a troll's pouch, as everywhere
const VOICE_MAX_BYTES = 3 * 1024 * 1024;  // a voice is a pouch too (§5)
const VIDEO_CALLS_FOR_NAMES = 3;          // rung 4: "enough video chats"
const MODES = ['courting', 'kindred'];
const PROFILE_SIGNS = ['✶', '☾', '☼', '❧', '♫', '⬡', '◉', '△', '☥', '⚒', 'ᚦ', '✿', '≋', '◎', '∩', '✎', '⚡', '⛓', '🕯', '⚔', '💀', '▸', '⚜', 'ᛟ'];
const REPORT_REASONS = T.REPORT_REASONS;
const AUTO_HIDE_REPORTS = 3;              // mirrors the board's hold-at-3
/* The audio kinds the troll media road takes (trolls.js MEDIA_KIND),
   with the file tails this house stores them under. */
const AUDIO_EXT = { 'audio/mpeg': 'mp3', 'audio/mp4': 'm4a', 'audio/ogg': 'ogg', 'audio/wav': 'wav' };

function sniffPhoto(buf) {
  if (buf.length >= 3 && buf[0] === 0xff && buf[1] === 0xd8 && buf[2] === 0xff) return { mime: 'image/jpeg', ext: 'jpg' };
  if (buf.length >= 8 && buf.toString('latin1', 0, 8) === '\x89PNG\r\n\x1a\n') return { mime: 'image/png', ext: 'png' };
  if (buf.length >= 12 && buf.toString('latin1', 0, 4) === 'RIFF' && buf.toString('latin1', 8, 12) === 'WEBP') return { mime: 'image/webp', ext: 'webp' };
  return null;
}

/* THE PIXELATED DERIVATIVE — the blur at the byte level (the header
   tells the whole story). Made by ffmpeg, the house's media tool
   (ffprobe's brother, trolls.js), from the stored original: averaged
   down to at most PIXEL_GRID squares on the long side, then blown
   back up ×PIXEL_ZOOM with hard edges, written as a PNG beside the
   original. Made at upload, and remade on the road if ever missing;
   if it cannot be made the face is not served at all — never whole
   by accident, never faked. */
const PIXEL_GRID = 24;   // squares on the long side of the mosaic
const PIXEL_ZOOM = 16;   // each square blown back up, hard-edged
function pixelPath(ctx, photo) { return path.join(photoDir(ctx), `${photo.id}.pxl.png`); }
function makeDerivative(ctx, photo) {
  return new Promise((resolve) => {
    const src = path.join(photoDir(ctx), `${photo.id}.${photo.ext}`);
    const dst = pixelPath(ctx, photo);
    const tmp = `${dst}.tmp.png`;
    const vf = `scale=${PIXEL_GRID}:${PIXEL_GRID}:force_original_aspect_ratio=decrease:flags=area,scale='iw*${PIXEL_ZOOM}':'ih*${PIXEL_ZOOM}':flags=neighbor`;
    execFile('ffmpeg', ['-v', 'error', '-i', src, '-vf', vf, '-map_metadata', '-1', '-frames:v', '1', '-y', tmp], { timeout: 15000 }, (err) => {
      if (err) { try { fs.unlinkSync(tmp); } catch {} return resolve(false); }
      try {
        if (fs.statSync(tmp).size === 0) { fs.unlinkSync(tmp); return resolve(false); }
        fs.renameSync(tmp, dst);
        try { fs.chmodSync(dst, 0o600); } catch {}
        return resolve(true);
      } catch { return resolve(false); }
    });
  });
}
async function ensureDerivative(ctx, photo) {
  try { if (fs.existsSync(pixelPath(ctx, photo))) return true; } catch {}
  return makeDerivative(ctx, photo);
}

/* A voice must be what it claims to be: the declared mime and the
   magic bytes agree, under the same sniff the troll media road uses. */
function sniffVoice(buf, declared) {
  if (!AUDIO_EXT[declared]) return null;
  const sniffed = T.sniffMedia(buf);
  if (sniffed === declared) return { mime: declared, ext: AUDIO_EXT[declared] };
  if (sniffed === 'mp4-family' && declared === 'audio/mp4') return { mime: declared, ext: AUDIO_EXT[declared] };
  return null;
}

/* The member pass (§2): verify the seal under the bridge word, the
   version, and the expiry. Returns the payload, or null. The word
   itself is never printed, stored, or sent anywhere. */
function verifyPass(ctx, token) {
  if (typeof token !== 'string' || !ctx.bridgeSecret) return null;
  const parts = token.split('.');
  if (parts.length !== 3 || parts[0] !== 'mkp1' || !parts[1] || !parts[2]) return null;
  const expect = crypto.createHmac('sha256', String(ctx.bridgeSecret)).update(`mkp1.${parts[1]}`).digest('base64url');
  const a = Buffer.from(expect, 'utf8'); const b = Buffer.from(parts[2], 'utf8');
  if (a.length !== b.length || !crypto.timingSafeEqual(a, b)) return null;
  let payload;
  try { payload = JSON.parse(Buffer.from(parts[1], 'base64url').toString('utf8')); } catch { return null; }
  if (!payload || payload.v !== 1) return null;
  if (typeof payload.member !== 'string' || !payload.member) return null;
  if (typeof payload.exp !== 'number' || payload.exp <= Math.floor(Date.now() / 1000)) return null; // expired passes do not open the room
  return payload;
}

/* The bond badge (§3): the pass carries a snapshot of the Core bond —
   a partner name, or {with, state}. Normalized to {with, state}. */
function bondBadge(bond) {
  if (!bond) return null;
  if (typeof bond === 'string') return bond ? { with: bond, state: 'courting' } : null;
  if (typeof bond === 'object') {
    const w = bond.with || bond.partner || bond.name || null;
    if (!w) return null;
    return { with: String(w), state: (bond.state === 'betrothed' || bond.status === 'betrothed') ? 'betrothed' : 'courting' };
  }
  return null;
}

/* Records written before identities were generalized carry trollId;
   records written since carry ownerId (a troll id, or member:<name>).
   Both read as the one identity string. */
const ownerOf = (rec) => (rec && (rec.ownerId || rec.trollId)) || null;
/* A profile with no mode stands on the courting shelf: v1 was a
   dating room, and its masks came courting. */
const modeOf = (prof) => (prof && prof.mode === 'kindred' ? 'kindred' : 'courting');
const isMemberId = (id) => typeof id === 'string' && id.startsWith('member:');

function meetFile(ctx) { return path.join(ctx.dataDir, 'meet.json'); }
function photoDir(ctx) { return path.join(ctx.dataDir, 'meet-media'); }
function loadMeet(ctx) {
  try {
    const s = JSON.parse(fs.readFileSync(meetFile(ctx), 'utf8'));
    if (s && Array.isArray(s.profiles)) return Object.assign({ oaths: [], profiles: [], photos: [], likes: [], threads: [], messages: [], voices: [], bonds: {} }, s);
  } catch {}
  return { oaths: [], profiles: [], photos: [], likes: [], threads: [], messages: [], voices: [], bonds: {} };
}
function saveMeet(ctx, m) {
  const tmp = meetFile(ctx) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(m, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, meetFile(ctx));
}
function readRawBody(req, hardCap) {
  return new Promise((resolve, reject) => {
    const chunks = []; let size = 0; let over = false;
    req.on('data', (c) => { size += c.length; if (size > hardCap) { over = true; return; } chunks.push(c); });
    req.on('end', () => (over ? reject(new Error('too-large')) : resolve(Buffer.concat(chunks))));
    req.on('error', reject);
  });
}

function createHandlers(ctx) {
  const json = ctx.json;
  const trollCtx = { dataDir: ctx.dataDir, hash: ctx.hash };

  /* A pass may ride the Bearer line (when it starts mkp1.), its own
     header, or the road's query. The enter road also takes it in the
     body — it is the one road that reads its body before the door. */
  function passFromReq(req, bodyPass) {
    const bearer = (req.headers.authorization || '').startsWith('Bearer ') ? req.headers.authorization.slice(7).trim() : '';
    if (bearer.startsWith('mkp1.')) return bearer;
    const hdr = String(req.headers['x-meet-pass'] || '').trim();
    if (hdr) return hdr;
    if (typeof bodyPass === 'string' && bodyPass) return bodyPass;
    try { const q = new URL(req.url, 'http://meet.invalid').searchParams.get('pass'); if (q) return q; } catch {}
    return '';
  }

  /* Resolve the caller to one identity string: a troll id for troll
     sessions (unchanged from v1), member:<name> for a verified pass.
     A pass that is presented but does not verify is refused outright —
     it never falls through to another road in. */
  function resolveActor(req, res, bodyPass) {
    const store = T.loadStore(trollCtx);
    const pass = passFromReq(req, bodyPass);
    if (pass) {
      const payload = verifyPass(ctx, pass);
      if (!payload) { json(res, 401, { ok: false, error: 'That pass does not open the room.' }); return null; }
      return { store, id: `member:${payload.member}`, name: payload.member, kind: 'member', troll: null, payload };
    }
    const t = T.trollFromReq(trollCtx, store, req);
    if (!t) { json(res, 401, { ok: false, error: 'No troll key. Claim a name at the Troll Gate.' }); return null; }
    return { store, id: t.id, name: t.name, kind: 'troll', troll: t, payload: null };
  }
  function needActor(req, res) { return resolveActor(req, res, null); }
  function needOath(req, res) {
    const a = needActor(req, res); if (!a) return null;
    const meet = loadMeet(ctx);
    if (!meet.oaths.find((o) => (o.id || o.trollId) === a.id)) {
      json(res, 403, { ok: false, error: 'The room asks the oath first: this room is for adults, and the oath is logged.', oathRequired: true });
      return null;
    }
    return { ...a, meet };
  }
  /* A member's pass carries the bond snapshot (§2): keep the freshest
     one on the member's profile, where the card's badge reads it. */
  function noteBond(meet, a) {
    if (a.kind !== 'member') return false;
    const badge = bondBadge(a.payload ? a.payload.bond : null);
    meet.bonds = meet.bonds || {};
    const before = JSON.stringify(meet.bonds[a.id] || null);
    if (badge) meet.bonds[a.id] = { ...badge, at: new Date().toISOString() }; else delete meet.bonds[a.id];
    const prof = profileOf(meet, a.id);
    if (prof) { if (badge) prof.bond = badge; else delete prof.bond; }
    return JSON.stringify(meet.bonds[a.id] || null) !== before || Boolean(prof);
  }
  const profileOf = (meet, id) => meet.profiles.find((p) => ownerOf(p) === id) || null;
  function countsFor(meet, thread) {
    let a = 0, b = 0;
    for (const m of meet.messages) if (m.threadId === thread.id) { if (m.fromId === thread.aId) a++; else if (m.fromId === thread.bId) b++; }
    return { [thread.aId]: a, [thread.bId]: b };
  }
  const facesClear = (meet, thread) => { const c = countsFor(meet, thread); return c[thread.aId] >= UNBLUR_EACH_WAY && c[thread.bId] >= UNBLUR_EACH_WAY; };
  function displayName(store, id) {
    if (isMemberId(id)) return 'ᚦ'; // a member's name is rung 4's, not the room's
    const t = store.trolls.find((x) => x.id === id);
    return t ? t.name : 'ᚦ';
  }
  function threadView(meet, store, thread, meId) {
    const otherId = thread.aId === meId ? thread.bId : thread.aId;
    const prof = profileOf(meet, otherId);
    const counts = countsFor(meet, thread);
    const clear = counts[thread.aId] >= UNBLUR_EACH_WAY && counts[thread.bId] >= UNBLUR_EACH_WAY;
    const videoYes = Array.isArray(thread.videoYes) ? thread.videoYes : [];
    const videoOpen = videoYes.includes(thread.aId) && videoYes.includes(thread.bId);
    const revealed = Array.isArray(thread.revealed) ? thread.revealed : [];
    const otherRevealed = revealed.includes(otherId);
    // A revealed name: a member's account name; a troll's mask.
    const otherRealName = isMemberId(otherId) ? otherId.slice('member:'.length) : displayName(store, otherId);
    return {
      id: thread.id, sealed: Boolean(thread.sealed), createdAt: thread.createdAt,
      partner: {
        name: displayName(store, otherId), member: isMemberId(otherId),
        symbols: prof ? prof.symbols : [], photoUrl: prof && prof.photoId ? `/api/v1/meet/photo?id=${prof.photoId}` : null, photoBlurred: !clear,
        revealedName: otherRevealed ? otherRealName : null,
      },
      counts: { mine: counts[meId] || 0, theirs: counts[otherId] || 0, unblurAt: UNBLUR_EACH_WAY },
      photoClear: clear,
      video: { mine: videoYes.includes(meId), theirs: videoYes.includes(otherId), open: videoOpen },
      videoCalls: thread.videoCalls || 0,
      videoNote: clear && (!isMemberId(meId) || !isMemberId(otherId)) ? 'Video calls need both people as members. Your yeses are kept.' : null,
      names: { mine: revealed.includes(meId), theirs: otherRevealed, open: (thread.videoCalls || 0) >= VIDEO_CALLS_FOR_NAMES },
    };
  }
  function findThread(a, res, id) {
    const th = a.meet.threads.find((x) => x.id === String(id || ''));
    if (!th || (th.aId !== a.id && th.bId !== a.id)) { json(res, 404, { ok: false, error: 'No such thread.' }); return null; }
    return th;
  }

  async function enter(req, res) {
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const a = resolveActor(req, res, data.pass); if (!a) return true;
    if (data.oath !== true) return json(res, 422, { ok: false, error: 'The oath is the door: swear you are an adult (18 or older), and the room opens.' });
    const meet = loadMeet(ctx);
    if (!meet.oaths.find((o) => (o.id || o.trollId) === a.id)) {
      // the oath is logged — troll records keep their v1 shape
      if (a.kind === 'troll') meet.oaths.push({ trollId: a.id, name: a.name, at: new Date().toISOString() });
      else meet.oaths.push({ id: a.id, name: a.name, at: new Date().toISOString() });
    }
    noteBond(meet, a);
    saveMeet(ctx, meet);
    return json(res, 200, { ok: true, entered: true, kind: a.kind });
  }
  function state(req, res) {
    const a = needActor(req, res); if (!a) return true;
    const meet = loadMeet(ctx);
    const prof = profileOf(meet, a.id);
    return json(res, 200, {
      ok: true, entered: Boolean(meet.oaths.find((o) => (o.id || o.trollId) === a.id)), kind: a.kind,
      profile: prof ? { symbols: prof.symbols, photoId: prof.photoId, hidden: Boolean(prof.hidden), mode: modeOf(prof), bond: bondBadge(prof.bond) || bondBadge((meet.bonds || {})[a.id]) } : null,
      signs: PROFILE_SIGNS,
    });
  }

  async function photoUpload(req, res) {
    const a = needOath(req, res); if (!a) return true;
    const declared = String(req.headers['content-type'] || '').split(';')[0].trim().toLowerCase();
    let buf;
    try { buf = await readRawBody(req, PHOTO_MAX_BYTES); }
    catch { return json(res, 413, { ok: false, error: 'A face is 3 MB at most under the bridge.' }); }
    if (buf.length === 0) return json(res, 422, { ok: false, error: 'An empty offering.' });
    const sniffed = sniffPhoto(buf);
    if (!sniffed || sniffed.mime !== declared) return json(res, 415, { ok: false, error: 'A face is a jpeg, png, or webp — and must be what it claims to be.' });
    const id = crypto.randomUUID();
    fs.mkdirSync(photoDir(ctx), { recursive: true });
    fs.writeFileSync(path.join(photoDir(ctx), `${id}.${sniffed.ext}`), buf, { mode: 0o600 });
    const rec = { id, mime: sniffed.mime, ext: sniffed.ext, size: buf.length, createdAt: new Date().toISOString() };
    if (a.kind === 'troll') rec.trollId = a.id; else rec.ownerId = a.id;
    /* The pixelated derivative is made now, while the face arrives;
       the photo road remakes it if it is ever missing, and refuses
       rather than serve the whole face when it cannot be made. */
    await makeDerivative(ctx, rec);
    a.meet.photos.push(rec);
    saveMeet(ctx, a.meet);
    return json(res, 201, { ok: true, id, mime: sniffed.mime, size: buf.length });
  }
  async function photoServe(req, res, url) {
    const a = needOath(req, res); if (!a) return true;
    const photo = a.meet.photos.find((p) => p.id === url.searchParams.get('id'));
    if (!photo) { res.writeHead(404); return res.end('Not found'); }
    const owner = ownerOf(photo);
    const prof = profileOf(a.meet, owner);
    let thread = null;
    if (owner !== a.id) {
      thread = a.meet.threads.find((th) => (th.aId === a.id && th.bId === owner) || (th.bId === a.id && th.aId === owner)) || null;
      // A hidden mask's face is served only to its owner and its matches.
      if (prof && prof.hidden && !thread) { res.writeHead(404); return res.end('Not found'); }
    }
    /* The ladder at the byte level: the whole face goes only to its
       owner, or to a match whose thread has cleared 33 each way.
       Everyone else receives the pixelated derivative — and if the
       derivative cannot be made, the road refuses (503) rather than
       let the whole face out by accident. */
    const clear = owner === a.id || Boolean(thread && facesClear(a.meet, thread));
    if (!clear) {
      if (!(await ensureDerivative(ctx, photo))) { res.writeHead(503); return res.end('Not available'); }
      let buf;
      try { buf = fs.readFileSync(pixelPath(ctx, photo)); } catch { res.writeHead(404); return res.end('Not found'); }
      res.writeHead(200, { 'Content-Type': 'image/png', 'Content-Length': buf.length, 'Cache-Control': 'private, no-store', 'X-Content-Type-Options': 'nosniff' });
      return res.end(buf);
    }
    let buf;
    try { buf = fs.readFileSync(path.join(photoDir(ctx), `${photo.id}.${photo.ext}`)); } catch { res.writeHead(404); return res.end('Not found'); }
    res.writeHead(200, { 'Content-Type': photo.mime, 'Content-Length': buf.length, 'Cache-Control': 'private, no-store', 'X-Content-Type-Options': 'nosniff' });
    return res.end(buf);
  }

  async function setProfile(req, res) {
    const a = needOath(req, res); if (!a) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const symbols = Array.isArray(data.symbols) ? data.symbols.map(String) : [];
    if (symbols.length !== 3 || new Set(symbols).size !== 3 || !symbols.every((s) => PROFILE_SIGNS.includes(s))) {
      return json(res, 422, { ok: false, error: 'Choose three different signs to speak for you.' });
    }
    if (data.mode !== undefined && !MODES.includes(data.mode)) {
      return json(res, 422, { ok: false, error: 'The room has two shelves: courting and kindred. Pick one.' });
    }
    const photo = a.meet.photos.find((p) => p.id === String(data.photoId || '') && ownerOf(p) === a.id);
    if (!photo) return json(res, 422, { ok: false, error: 'Bring one face first (a photo of yours).' });
    let prof = profileOf(a.meet, a.id);
    if (!prof) {
      prof = { id: crypto.randomUUID(), createdAt: new Date().toISOString(), hidden: false, hiddenReason: null, mode: 'courting' };
      if (a.kind === 'troll') prof.trollId = a.id; else prof.ownerId = a.id;
      a.meet.profiles.push(prof);
    }
    prof.symbols = symbols; prof.photoId = photo.id; prof.updatedAt = new Date().toISOString();
    if (data.mode !== undefined) prof.mode = data.mode; // changing mode moves the card to the other shelf
    noteBond(a.meet, a);
    saveMeet(ctx, a.meet);
    return json(res, 200, { ok: true, profile: { symbols: prof.symbols, photoId: prof.photoId, hidden: Boolean(prof.hidden), mode: modeOf(prof), bond: bondBadge(prof.bond) || bondBadge((a.meet.bonds || {})[a.id]) } });
  }

  function cards(req, res) {
    const a = needOath(req, res); if (!a) return true;
    const myProf = profileOf(a.meet, a.id);
    // The caller's own shelf; a caller with no mask yet browses the
    // shelf they ask for (?mode=), courting by default.
    let shelf = myProf ? modeOf(myProf) : 'courting';
    if (!myProf) {
      let asked = '';
      try { asked = new URL(req.url, 'http://meet.invalid').searchParams.get('mode') || ''; } catch {}
      if (MODES.includes(asked)) shelf = asked;
    }
    const matchedIds = new Set();
    for (const th of a.meet.threads) { matchedIds.add(th.aId); matchedIds.add(th.bId); }
    const out = a.meet.profiles
      .filter((p) => ownerOf(p) !== a.id && !p.hidden && p.photoId && !matchedIds.has(ownerOf(p)) && modeOf(p) === shelf)
      .slice(-100).reverse()
      .map((p) => {
        const oid = ownerOf(p);
        return {
          profileId: p.id, name: displayName(a.store, oid), member: isMemberId(oid),
          symbols: p.symbols, photoUrl: `/api/v1/meet/photo?id=${p.photoId}`, photoBlurred: true,
          mode: modeOf(p), bond: bondBadge(p.bond) || bondBadge((a.meet.bonds || {})[oid]),
        };
      });
    return json(res, 200, { ok: true, cards: out, mode: shelf });
  }

  async function like(req, res) {
    const a = needOath(req, res); if (!a) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const prof = a.meet.profiles.find((p) => p.id === String(data.profileId || ''));
    if (!prof || prof.hidden || ownerOf(prof) === a.id) return json(res, 404, { ok: false, error: 'No such mask.' });
    const targetId = ownerOf(prof);
    if (!a.meet.likes.find((l) => l.fromId === a.id && l.toId === targetId)) {
      a.meet.likes.push({ fromId: a.id, toId: targetId, at: new Date().toISOString() });
    }
    let thread = a.meet.threads.find((th) => (th.aId === a.id && th.bId === targetId) || (th.bId === a.id && th.aId === targetId));
    let matched = Boolean(thread);
    // A match completes only when both masks stand on the same shelf
    // at the moment the second ♡ lands (§4 rung 1). A ♡ across
    // shelves is recorded above, and simply cannot complete.
    const myProf = profileOf(a.meet, a.id);
    const sameShelf = Boolean(myProf) && modeOf(myProf) === modeOf(prof);
    if (!thread && sameShelf && a.meet.likes.find((l) => l.fromId === targetId && l.toId === a.id)) {
      thread = { id: crypto.randomUUID(), aId: a.id, bId: targetId, createdAt: new Date().toISOString(), sealed: false, sealedBy: null, sealedAt: null, videoYes: [], videoCalls: 0, callIds: [], revealed: [] };
      a.meet.threads.push(thread);
      matched = true;
    }
    saveMeet(ctx, a.meet);
    return json(res, 200, { ok: true, matched, threadId: thread ? thread.id : null });
  }

  function threads(req, res) {
    const a = needOath(req, res); if (!a) return true;
    const mine = a.meet.threads.filter((th) => th.aId === a.id || th.bId === a.id).slice().reverse()
      .map((th) => threadView(a.meet, a.store, th, a.id));
    return json(res, 200, { ok: true, threads: mine });
  }
  function thread(req, res, url) {
    const a = needOath(req, res); if (!a) return true;
    const th = findThread(a, res, url.searchParams.get('id')); if (!th) return true;
    const messages = a.meet.messages.filter((m) => m.threadId === th.id)
      .map((m) => ({ id: m.id, mine: m.fromId === a.id, kind: m.kind || 'text', text: m.text != null ? m.text : null, media: m.media || null, mime: m.mime || null, at: m.at }));
    return json(res, 200, { ok: true, thread: threadView(a.meet, a.store, th, a.id), messages });
  }
  async function threadSend(req, res) {
    const a = needOath(req, res); if (!a) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const th = findThread(a, res, data.threadId); if (!th) return true;
    if (th.sealed) return json(res, 409, { ok: false, error: 'This thread is sealed.' });
    const text = String(data.text || '').trim();
    if (!text) return json(res, 422, { ok: false, error: 'Say something.' });
    if (text.length > MSG_MAX) return json(res, 422, { ok: false, error: `Keep it under ${MSG_MAX} characters.` });
    const msg = { id: crypto.randomUUID(), threadId: th.id, fromId: a.id, kind: 'text', text, at: new Date().toISOString() };
    a.meet.messages.push(msg);
    saveMeet(ctx, a.meet);
    return json(res, 201, { ok: true, thread: threadView(a.meet, a.store, th, a.id) });
  }

  /* VOICE (§5): the thread rides in the query (?thread=), the body is
     the sound itself. Same discipline as the face: magic bytes, the
     declared kind must agree, 3 MiB at most, and the message counts
     toward the 33 each way exactly as a text does. */
  async function threadVoice(req, res, url) {
    const a = needOath(req, res); if (!a) return true;
    const th = findThread(a, res, url.searchParams.get('thread') || req.headers['x-thread-id']); if (!th) return true;
    if (th.sealed) return json(res, 409, { ok: false, error: 'This thread is sealed.' });
    const declared = String(req.headers['content-type'] || '').split(';')[0].trim().toLowerCase();
    let buf;
    try { buf = await readRawBody(req, VOICE_MAX_BYTES); }
    catch { return json(res, 413, { ok: false, error: 'A voice is 3 MB at most under the bridge.' }); }
    if (buf.length === 0) return json(res, 422, { ok: false, error: 'An empty offering.' });
    const sniffed = sniffVoice(buf, declared);
    if (!sniffed) return json(res, 415, { ok: false, error: 'A voice is mp3, m4a, ogg, or wav — and must be what it claims to be.' });
    const id = crypto.randomUUID();
    fs.mkdirSync(photoDir(ctx), { recursive: true });
    fs.writeFileSync(path.join(photoDir(ctx), `${id}.${sniffed.ext}`), buf, { mode: 0o600 });
    a.meet.voices = a.meet.voices || [];
    a.meet.voices.push({ id, threadId: th.id, ownerId: a.id, mime: sniffed.mime, ext: sniffed.ext, size: buf.length, createdAt: new Date().toISOString() });
    const msg = { id: crypto.randomUUID(), threadId: th.id, fromId: a.id, kind: 'voice', media: id, mime: sniffed.mime, text: null, at: new Date().toISOString() };
    a.meet.messages.push(msg);
    saveMeet(ctx, a.meet);
    return json(res, 201, { ok: true, id: msg.id, media: id, thread: threadView(a.meet, a.store, th, a.id) });
  }
  /* A voice's bytes are served to the thread's two people, and to no
     one else — the photo road's discipline, for sound. */
  function threadMedia(req, res, url) {
    const a = needOath(req, res); if (!a) return true;
    const voice = (a.meet.voices || []).find((v) => v.id === url.searchParams.get('id'));
    if (!voice) { res.writeHead(404); return res.end('Not found'); }
    const th = a.meet.threads.find((x) => x.id === voice.threadId);
    if (!th || (th.aId !== a.id && th.bId !== a.id)) { res.writeHead(404); return res.end('Not found'); }
    let buf;
    try { buf = fs.readFileSync(path.join(photoDir(ctx), `${voice.id}.${voice.ext}`)); } catch { res.writeHead(404); return res.end('Not found'); }
    res.writeHead(200, { 'Content-Type': voice.mime, 'Content-Length': buf.length, 'Cache-Control': 'private, no-store', 'X-Content-Type-Options': 'nosniff' });
    return res.end(buf);
  }

  /* RUNG 3 (§4): video opens on two yeses, after the faces clear.
     Either side may take their yes back at any time; the rung closes. */
  async function threadVideo(req, res) {
    const a = needOath(req, res); if (!a) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const th = findThread(a, res, data.thread || data.threadId); if (!th) return true;
    if (!facesClear(a.meet, th)) return json(res, 422, { ok: false, error: 'Video opens after the faces clear: 33 messages each way first.' });
    th.videoYes = Array.isArray(th.videoYes) ? th.videoYes : [];
    if (data.yes === true) { if (!th.videoYes.includes(a.id)) th.videoYes.push(a.id); }
    else th.videoYes = th.videoYes.filter((x) => x !== a.id);
    saveMeet(ctx, a.meet);
    return json(res, 200, { ok: true, thread: threadView(a.meet, a.store, th, a.id) });
  }

  /* RUNG 4 (§4): the pair's own call road reports a finished call.
     A call id counts once, however many times it is reported, and
     reports from either side count the same one call. */
  async function threadCallDone(req, res) {
    const a = needOath(req, res); if (!a) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const th = findThread(a, res, data.thread || data.threadId); if (!th) return true;
    const callId = String(data.callId || '');
    if (!callId) return json(res, 422, { ok: false, error: 'A finished call is reported with its call number.' });
    th.callIds = Array.isArray(th.callIds) ? th.callIds : [];
    let counted = false;
    if (!th.callIds.includes(callId)) { th.callIds.push(callId); th.videoCalls = (th.videoCalls || 0) + 1; counted = true; saveMeet(ctx, a.meet); }
    return json(res, 200, { ok: true, counted, videoCalls: th.videoCalls || 0, thread: threadView(a.meet, a.store, th, a.id) });
  }
  /* RUNG 4: a name is shown only when its owner reveals it, and only
     after three finished calls. Revealing is one-way. */
  async function threadReveal(req, res) {
    const a = needOath(req, res); if (!a) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const th = findThread(a, res, data.thread || data.threadId); if (!th) return true;
    if ((th.videoCalls || 0) < VIDEO_CALLS_FOR_NAMES) return json(res, 422, { ok: false, error: 'Names open after three video calls.' });
    th.revealed = Array.isArray(th.revealed) ? th.revealed : [];
    if (!th.revealed.includes(a.id)) { th.revealed.push(a.id); saveMeet(ctx, a.meet); }
    return json(res, 200, { ok: true, thread: threadView(a.meet, a.store, th, a.id) });
  }

  async function threadEnd(req, res) {
    const a = needOath(req, res); if (!a) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const th = findThread(a, res, data.threadId); if (!th) return true;
    if (!th.sealed) { th.sealed = true; th.sealedBy = a.id; th.sealedAt = new Date().toISOString(); saveMeet(ctx, a.meet); }
    return json(res, 200, { ok: true, sealed: true });
  }

  async function report(req, res) {
    const a = needOath(req, res); if (!a) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const reason = String(data.reason || 'other');
    if (!REPORT_REASONS.includes(reason)) return json(res, 422, { ok: false, error: 'Reasons are illegal, harassment, spam, or other.' });
    let subjectId = null; let threadId = null; let excerpt = '';
    if (data.threadId) {
      const th = a.meet.threads.find((x) => x.id === String(data.threadId));
      if (!th || (th.aId !== a.id && th.bId !== a.id)) return json(res, 404, { ok: false, error: 'No such thread.' });
      subjectId = th.aId === a.id ? th.bId : th.aId; threadId = th.id;
      excerpt = a.meet.messages.filter((m) => m.threadId === th.id).slice(-3).map((m) => (m.text != null ? m.text : '[voice]')).join(' / ').slice(0, 300);
    } else if (data.profileId) {
      const prof = a.meet.profiles.find((p) => p.id === String(data.profileId));
      if (!prof || ownerOf(prof) === a.id) return json(res, 404, { ok: false, error: 'No such mask.' });
      subjectId = ownerOf(prof);
    } else return json(res, 422, { ok: false, error: 'Report a mask or a thread.' });
    const store = T.loadStore(trollCtx);
    if ((store.meetReports || []).find((r) => r.reporterId === a.id && r.subjectTrollId === subjectId && r.status === 'open' && (r.threadId || null) === threadId)) {
      return json(res, 409, { ok: false, error: 'You have already laid this before the Table.' });
    }
    const subject = store.trolls.find((t) => t.id === subjectId);
    store.meetReports = store.meetReports || [];
    store.meetReports.push({
      id: crypto.randomUUID(), reporterId: a.id, reporterName: a.name,
      subjectTrollId: subjectId, subjectName: subject ? subject.name : subjectId,
      threadId, reason, excerpt, createdAt: new Date().toISOString(),
      status: 'open', decidedBy: null, decidedAt: null,
    });
    T.saveStore(trollCtx, store);
    // Three distinct open reports hide the mask until the Table speaks.
    const openReporters = new Set(store.meetReports.filter((r) => r.subjectTrollId === subjectId && r.status === 'open').map((r) => r.reporterId));
    const prof = profileOf(a.meet, subjectId);
    if (prof && openReporters.size >= AUTO_HIDE_REPORTS && !prof.hidden) {
      prof.hidden = true; prof.hiddenReason = 'reports'; saveMeet(ctx, a.meet);
    }
    return json(res, 200, { ok: true, beforeTable: true });
  }

  /* The court's word lands here (wired from the keepers' decide-meet):
     'seal' hides the mask and seals its threads; 'clear' recomputes the
     report-hold — a mask hidden only by reports stands again when fewer
     than three open reports remain. */
  function courtDecide(report) {
    const meet = loadMeet(ctx);
    const prof = profileOf(meet, report.subjectTrollId);
    if (report.action === 'seal') {
      if (prof) { prof.hidden = true; prof.hiddenReason = 'court'; }
      for (const th of meet.threads) {
        if ((th.aId === report.subjectTrollId || th.bId === report.subjectTrollId) && !th.sealed) {
          th.sealed = true; th.sealedBy = 'the-table'; th.sealedAt = new Date().toISOString();
        }
      }
      saveMeet(ctx, meet);
    } else if (report.action === 'clear' && prof && prof.hiddenReason === 'reports') {
      const store = T.loadStore(trollCtx);
      const openReporters = new Set((store.meetReports || []).filter((r) => r.subjectTrollId === report.subjectTrollId && r.status === 'open').map((r) => r.reporterId));
      if (openReporters.size < AUTO_HIDE_REPORTS) { prof.hidden = false; prof.hiddenReason = null; saveMeet(ctx, meet); }
    }
  }

  return { enter, state, photoUpload, photoServe, setProfile, cards, like, threads, thread, threadSend, threadVoice, threadMedia, threadVideo, threadCallDone, threadReveal, threadEnd, report, courtDecide };
}

module.exports = { createHandlers, loadMeet, saveMeet, sniffPhoto, sniffVoice, verifyPass, bondBadge, UNBLUR_EACH_WAY, MSG_MAX, PHOTO_MAX_BYTES, VOICE_MAX_BYTES, VIDEO_CALLS_FOR_NAMES, MODES, PROFILE_SIGNS };
