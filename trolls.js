'use strict';
/* The Troll Gate — the no-invite on-ramp to Macksie (founder rulings
   2026-11-28 ~17:13–17:20).

   A troll account is a lesser key, and the signup says so plainly: it
   posts and earns standing; it cannot send mail, hold a number, or Talk —
   those are for knights and dames. Trolls are pseudonymous (a troll name,
   never a real identity), start WEIGHTLESS, and never enter kids' spaces
   (the public site has none and this module adds none).

   The pipeline: a post lives on the Troll Board first. From there the two
   founders — knight and dame, the ONLY approvers — may place it on the
   Plaza and/or the Commons, or reject it. Rejected = gone from every
   public surface, kept in the operator record. Approvals are the strongest
   mark (+3 standing each; a visitor mark is +1). At 33 standing a troll is
   PROMOTED ("a troll of standing") and may APPLY to become a knight or
   dame by answering one question: "Why do you knock?" A granted troll is
   told the door will open for them — the activation key itself comes by
   the founder's hand through the member-invite path, and this module
   never mints member credentials. THE GRANTED BRIDGE (2026-11-28) spans
   the old seam without moving the hand: at a grant, this module mints a
   CLAIM — a sealed note (payload + HMAC-SHA256 under the bridge word,
   MACKSIE_BRIDGE_SECRET) saying who was granted, their standing, and
   who granted them, good for 33 days. The troll is shown the claim
   exactly once (the ⚿ pattern); only its SHA-256 rests in
   data/claims.json. The Core — which holds the same word, set by the
   founder's CLI — verifies the seal at activation and spends the
   claim exactly once, laying the troll-road record on the new member
   account. Without the bridge word set, no claim is minted and the
   old seam stands, honestly.

   Standing rule (reputation): for each of the troll's posts in good
   standing (status 'visible'): +1 per mark on it, +3 per founder
   placement (Plaza, Commons). Held posts contribute nothing while held;
   rejected posts contribute nothing ever. All thresholds live in the
   numerology of 3s: PROMOTION_THRESHOLD 33, hold at 3 reports,
   re-application after +9 standing earned since a decline.

   SAVING NEEDS A NAME AND A PASSWORD, NOTHING ELSE (founder order,
   no-login build 2026-12-12): no address, no tick box, no letter. The
   account is confirmed at once, and a mask claimed this way keeps its
   record, so every post and mark carries over. Such an account has no
   way to recover a forgotten password, and the page says so. Its
   posts are born held, as a mask's are, until the Table places them. A request
   that DOES carry an address (older clients) walks the old road below,
   unchanged.

   Emails, where one is given: collected with the Scroll's honesty — a petition, promises
   nothing, never sold or shared, no trackers. Stored in a SEPARATE store
   (data/trolls.json), never mixed with the Scroll list. Double opt-in,
   same 48-hour confirm pattern as the Scroll.

   THE SETTLEMENT (founder rulings 2026-11-28 ~18:45) grew the gate up:
   - The founders' queue IS the Round Table's court: knight and dame sit
     as the Table (the two keys, every act attributed). When membership
     grows, seated members join this court — designed, not built here.
   - Troll accounts are REAL accounts: email + password (scrypt, node:
     crypto, no new deps) + emailed recovery (hashed, single-use, 1 h).
     The token credential remains the session a login mints. A troll
     whose account predates passwords sets one with the token itself —
     the token works once for that, then the password rules.
   - HARD LIMITS: a troll is a small key. ≤3 posts per rolling day,
     audio ≤3 MiB, video ≤9 MiB, ≤33 MiB of stored media in total.
     (A member's backup quota in the Core is 20 GiB — the contrast is
     the design: the Table's people hold a cloud; trolls hold a pouch.)
   - TROLL MAIL: every troll holds <mask>@troll.macksie.com — a mailbox
     INSIDE the kingdom only (troll↔troll, troll→knight@/dame@ as
     internal letters). No external sending or receiving in v1; the
     address is real inside these walls and the record says so plainly.
     ≤33 KiB a letter, ≤33 letters a box, a full box refuses — nothing
     is silently lost. Wiring troll→knight@/dame@ into the real Dovecot
     boxes is a named follow-up; OVH mail config is untouched.
   - MEET reports land in this store (meetReports) so the Table's court
     sees them beside the posts and the knocks.

   TROLL BOARDS (the founder's word 2026-11-28 ~20:12 — "let the trolls
   build the Commons and Plaza with approval from the Round Table";
   build go-ahead 2026-11-29 ~05:27): trolls BUILD the place now. A
   troll with standing ≥ 3 may PETITION the Table for a board (▦) of
   their own — one open petition at a time, and a petition is not a
   post: it never spends the 3-a-day rope. The Table (knight + dame,
   in the court's new ▦ chamber) opens the board or declines it. A
   post offered to a board joins it only when the Table PLACES it
   there (the same word as the Plaza and the Commons). A board FLIES
   OPEN — goes live — on a clean streak of 33 placed posts; an upheld
   removal (the Table rejecting a post it had placed) breaks the
   streak, and at 3 upheld removals the host FALLS: the board closes
   and the honor falls with it. While a board is live its host holds
   +3 Table-dealt honor, counted in their standing like a placement;
   the honor stands only while the board lives. Boards rest in their
   own store (data/boards.json), apart from the post road.

   Design mined from the old Rust Troll Room (wt-trollroom, a member-only
   chat in the production server repo — a different stack and product, so
   mined, not integrated): the 500-character cap, the author's name frozen
   on each post, the report reasons, and the kept moderation trail. */
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { execFile } = require('node:child_process');
const { cleanSource: iptvClean } = require('./iptv.js');

/* Duration, honestly: probed with ffprobe at upload and stored on the
   media record. If the probe cannot speak (no ffprobe, a file it cannot
   read), the duration is null and the piece carries NO length class —
   never guessed, never faked. MACKSIE_FFPROBE=off disables probing. */
function probeDuration(file) {
  return new Promise((resolve) => {
    if (process.env.MACKSIE_FFPROBE === 'off') return resolve(null);
    execFile('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', file], { timeout: 5000 }, (err, out) => {
      if (err) return resolve(null);
      const d = parseFloat(String(out || '').trim());
      resolve(Number.isFinite(d) && d > 0 ? Math.round(d) : null);
    });
  });
}

/* ---------- numbers (all in 3s where they are thresholds) ---------- */
const POST_TEXT_MAX = 500;            // mined from the Rust room's MAX_BODY
const ANSWER_MAX = 600;               // "Why do you knock?" — short, by design
const NAME_MIN = 2, NAME_MAX = 24;
const PROMOTION_THRESHOLD = 33;       // a troll of standing
const APPROVAL_WEIGHT = 3;            // one founder placement
const MARK_WEIGHT = 1;                // one visitor mark
const REPORT_HOLD_THRESHOLD = 3;      // distinct reports that hold a post
const REAPPLY_GROWTH = 9;             // standing to earn after a decline
const CONFIRM_TTL_MS = 48 * 3600 * 1000; // the Scroll's pattern
const KEEPER_SESSION_MS = 7 * 24 * 3600 * 1000;
/* The settlement's hard limits (2026-11-28 ~18:45): trolls are small keys. */
const AUDIO_MAX_BYTES = 3 * 1024 * 1024;   // was 5 MiB before the settlement
const VIDEO_MAX_BYTES = 9 * 1024 * 1024;   // was 25 MiB before the settlement
const POSTS_PER_DAY = 3;                   // rolling 24 h
const MEDIA_TOTAL_MAX = 33 * 1024 * 1024;  // all a troll's stored media, ever at once
const PASSWORD_MIN = 10;
const RESET_TTL_MS = 3600 * 1000;          // recovery letters live one hour
const CLAIM_TTL_SECONDS = 33 * 24 * 3600;  // a granted claim lives 33 days
const MAIL_MSG_MAX = 33 * 1024;            // one letter, bytes
const MAIL_BOX_MAX = 33;                   // letters held per box
const MAIL_SUBJECT_MAX = 200;
/* Troll boards (2026-11-29): petition, streak, fall — all in 3s. */
const BOARD_PROPOSE_STANDING = 3;   // the floor to petition the Table
const BOARD_FLY_STREAK = 33;        // clean placed posts that open the sky
const BOARD_FALL_REMOVALS = 3;      // upheld removals that fell the host
const BOARD_TITLE_MIN = 3, BOARD_TITLE_MAX = 60;
const BOARD_ABOUT_MAX = 300;
/* Troll shops + troll Pulse (PULSE.md §6, completion item (e)): a shop
   is a sign, a door, and ≤33 listings in the Core's listing shape.
   Every listing is public life, so it rides the Table's placement:
   born held, placed or refused by a keeper, attributed either way. */
const SHOP_SIGN_MAX = 60;
const SHOP_LISTINGS_MAX = 33;
const LISTING_ID_MAX = 40;
const LISTING_TITLE_MAX = 80;
const LISTING_WORDS_MAX = 600;
const LISTING_KINDS = ['thing', 'making', 'print'];
const ANNOUNCE_TITLE_MAX = 80;
const ANNOUNCE_WORDS_MAX = 600;
const PULSE_PUBLIC_MAX = 100;
/* The Herald soapbox (founder directive 2026-11-29 ~20:37): a public
   writing column where dames, knights, and trolls (both types) write.
   A column rests in the troll store (store.columns). Keepers and
   troll accounts publish at once; a visitor under a mask is HELD
   until the Round Table places the piece. Standing: a mark on a
   troll's PUBLIC column counts +1, exactly like a visible post;
   held and rejected columns lend nothing, and there is no placement
   bonus for columns. */
const COLUMN_TITLE_MIN = 3, COLUMN_TITLE_MAX = 90;
const COLUMN_BODY_MIN = 40, COLUMN_BODY_MAX = 6000;
const COLUMN_TROLL_PER_DAY = 1;        // one column per rolling 24 h for a troll account
const COLUMN_MASK_PER_HOUR = 6;        // mask pieces per IP per hour
/* The mayfly road (the troll zero-friction entry): a stranger posts
   FIRST, and the act of posting mints a mask — a name plus a key the
   device holds. A mask is not an account: it never gets mail, a shop,
   a board petition, an application, or a phone number. Its posts are
   born HELD and stand only when the Round Table places them. The
   mask may later be CLAIMED at signup (the SAVE road), keeping the
   same record, so its posts and standing carry into the account. */
const MASK_MINT_PER_HOUR = 6;          // new masks per corner per hour
const NAME_SAVE_PER_HOUR = 6;          // name-and-password saves per corner per hour
const HERALD_PUBLIC_MAX = 100;
const MAIL_DOMAIN = 'troll.macksie.com';
const MEMBER_BOXES = ['knight', 'dame'];   // internal letters may address the two founders
const MARKS = { blade: '⚔', candle: '🕯', skull: '💀' }; // three of the Ten, for v1
const REPORT_REASONS = ['illegal', 'harassment', 'spam', 'other']; // mined from the Rust room
const RESERVED_NAMES = ['knight', 'dame', 'muse', 'maxwell', 'keeper', 'admin', 'macksie', 'troll', 'system', 'operator', 'founder'];

/* ---------- media: declared mime + magic bytes must agree ---------- */
function sniffMedia(buf) {
  if (buf.length >= 12 && buf.toString('latin1', 0, 4) === 'RIFF' && buf.toString('latin1', 8, 12) === 'WAVE') return 'audio/wav';
  if (buf.length >= 4 && buf.toString('latin1', 0, 4) === 'OggS') return 'audio/ogg';
  if (buf.length >= 3 && buf.toString('latin1', 0, 3) === 'ID3') return 'audio/mpeg';
  if (buf.length >= 2 && buf[0] === 0xff && (buf[1] & 0xe0) === 0xe0) return 'audio/mpeg'; // mp3 frame sync
  if (buf.length >= 4 && buf[0] === 0x1a && buf[1] === 0x45 && buf[2] === 0xdf && buf[3] === 0xa3) return 'video/webm';
  if (buf.length >= 8 && buf.toString('latin1', 4, 8) === 'ftyp') return 'mp4-family'; // audio/mp4 or video/mp4 — declared mime decides the class
  return null;
}
const MEDIA_KIND = { 'audio/mpeg': 'audio', 'audio/mp4': 'audio', 'audio/ogg': 'audio', 'audio/wav': 'audio', 'video/mp4': 'video', 'video/webm': 'video' };
const MEDIA_EXT = { 'audio/mpeg': 'mp3', 'audio/mp4': 'm4a', 'audio/ogg': 'ogg', 'audio/wav': 'wav', 'video/mp4': 'mp4', 'video/webm': 'webm' };

/* ---------- store (the entrance idiom: JSON file, tmp + rename, 0600) ---------- */
function storeFile(ctx) { return path.join(ctx.dataDir, 'trolls.json'); }
function mediaDir(ctx) { return path.join(ctx.dataDir, 'troll-media'); }
function loadStore(ctx) {
  try {
    const s = JSON.parse(fs.readFileSync(storeFile(ctx), 'utf8'));
    if (s && Array.isArray(s.trolls)) return Object.assign({ trolls: [], posts: [], media: [], applications: [], keeperSessions: [], meetReports: [], columns: [] }, s);
  } catch {}
  return { trolls: [], posts: [], media: [], applications: [], keeperSessions: [], meetReports: [], columns: [] };
}
function saveStore(ctx, store) {
  const tmp = storeFile(ctx) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(store, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, storeFile(ctx));
}

/* ---------- passwords (scrypt from node:crypto — no new deps) ---------- */
const SCRYPT = { N: 16384, r: 8, p: 1 };
function hashPassword(pw) {
  const salt = crypto.randomBytes(16);
  const key = crypto.scryptSync(String(pw), salt, 64, SCRYPT);
  return `scrypt$${SCRYPT.N}$${SCRYPT.r}$${SCRYPT.p}$${salt.toString('base64')}$${key.toString('base64')}`;
}
function verifyPassword(pw, stored) {
  try {
    const parts = String(stored || '').split('$');
    if (parts.length !== 6 || parts[0] !== 'scrypt') return false;
    const opts = { N: Number(parts[1]), r: Number(parts[2]), p: Number(parts[3]) };
    const salt = Buffer.from(parts[4], 'base64');
    const want = Buffer.from(parts[5], 'base64');
    const got = crypto.scryptSync(String(pw), salt, want.length, opts);
    return got.length === want.length && crypto.timingSafeEqual(got, want);
  } catch { return false; }
}
const validPassword = (pw) => typeof pw === 'string' && pw.length >= PASSWORD_MIN;

/* ---------- troll mail: the kingdom-internal box ---------- */
function mailFile(ctx) { return path.join(ctx.dataDir, 'troll-mail.json'); }
function loadMail(ctx) {
  try {
    const s = JSON.parse(fs.readFileSync(mailFile(ctx), 'utf8'));
    if (s && Array.isArray(s.messages)) return s;
  } catch {}
  return { messages: [] };
}
function saveMail(ctx, mail) {
  const tmp = mailFile(ctx) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(mail, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, mailFile(ctx));
}
/* ---------- the Granted Bridge: claims the Core redeems ---------- */
function claimsFile(ctx) { return path.join(ctx.dataDir, 'claims.json'); }
function loadClaims(ctx) {
  try {
    const s = JSON.parse(fs.readFileSync(claimsFile(ctx), 'utf8'));
    if (s && Array.isArray(s.claims)) return s;
  } catch {}
  return { claims: [] };
}
function saveClaims(ctx, claims) {
  const tmp = claimsFile(ctx) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(claims, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, claimsFile(ctx));
}
/* A claim is a sealed note, not a credential this house honors: the
   payload says who was granted (mask, standing, by whom, when, until
   when) and the seal is HMAC-SHA256 over the note under the bridge
   word both houses hold. The full token is NEVER stored — only its
   SHA-256. The troll is shown the token exactly once: the reveal
   recomputes the seal from the stored payload, so what rests on
   disk can neither spend a claim nor forge one. */
function claimToken(ctx, payloadJson) {
  const body = Buffer.from(payloadJson, 'utf8').toString('base64url');
  const seal = crypto.createHmac('sha256', String(ctx.bridgeSecret)).update(`mkc1.${body}`).digest('base64url');
  return `mkc1.${body}.${seal}`;
}
function mintClaim(ctx, claims, troll, standing, approver) {
  const at = Math.floor(Date.now() / 1000);
  const payload = { v: 1, id: crypto.randomUUID(), tid: troll.id, mask: troll.name, standing, by: approver, at, exp: at + CLAIM_TTL_SECONDS };
  const payloadJson = JSON.stringify(payload);
  const token = claimToken(ctx, payloadJson);
  const record = {
    id: payload.id, trollId: troll.id, mask: troll.name, standing, by: approver,
    payloadJson, tokenHash: crypto.createHash('sha256').update(token).digest('hex'),
    status: 'minted', mintedAt: new Date().toISOString(),
    expiresAt: new Date(payload.exp * 1000).toISOString(), revealedAt: null, resolvedAt: null,
  };
  claims.claims.push(record);
  return record;
}
function latestClaimFor(claims, trollId) {
  const mine = claims.claims.filter((c) => c.trollId === trollId);
  return mine.length ? mine[mine.length - 1] : null;
}
function claimView(c) {
  return { id: c.id, status: c.status, revealed: Boolean(c.revealedAt), expiresAt: c.expiresAt };
}

/* ---------- troll boards: petitions and the hosted (data/boards.json) ---------- */
function boardsFile(ctx) { return path.join(ctx.dataDir, 'boards.json'); }
function loadBoards(ctx) {
  try {
    const s = JSON.parse(fs.readFileSync(boardsFile(ctx), 'utf8'));
    if (s && Array.isArray(s.boards)) return Object.assign({ proposals: [], boards: [] }, s);
  } catch {}
  return { proposals: [], boards: [] };
}
function saveBoards(ctx, bs) {
  const tmp = boardsFile(ctx) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(bs, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, boardsFile(ctx));
}
function validBoardTitle(title) {
  const t = String(title || '').trim();
  if (t.length < BOARD_TITLE_MIN || t.length > BOARD_TITLE_MAX) return { error: `A board's name is ${BOARD_TITLE_MIN}–${BOARD_TITLE_MAX} characters.` };
  if (!/^[A-Za-z0-9 _\-·'&]+$/.test(t)) return { error: 'Letters, numbers, spaces, and a few marks only — no tricks.' };
  return { title: t };
}
function proposalView(p) {
  return {
    id: p.id, name: p.name, title: p.title, about: p.about, createdAt: p.createdAt,
    status: p.status, decidedBy: p.decidedBy, decidedAt: p.decidedAt, boardId: p.boardId || null,
  };
}
function boardView(store, b) {
  const host = store.trolls.find((t) => t.id === b.hostId);
  return {
    id: b.id, title: b.title, about: b.about, host: b.hostName, hostId: b.hostId,
    hostRep: reputationFor(store, b.hostId), hostPromoted: isPromoted(reputationFor(store, b.hostId)), hostGranted: Boolean(host && host.granted),
    status: b.status, live: b.status === 'live',
    streak: b.streak, streakGoal: BOARD_FLY_STREAK, placed: b.placedCount,
    removals: b.removals, removalsGoal: BOARD_FALL_REMOVALS,
    openedAt: b.openedAt, openedBy: b.openedBy, liveAt: b.liveAt, fallenAt: b.fallenAt, fallenBy: b.fallenBy,
  };
}
const boardStands = (b) => Boolean(b) && (b.status === 'open' || b.status === 'live');

/* ---------- troll Pulse: announcements resting apart (data/pulse.json) ---------- */
function pulseFile(ctx) { return path.join(ctx.dataDir, 'pulse.json'); }
function loadPulse(ctx) {
  try {
    const s = JSON.parse(fs.readFileSync(pulseFile(ctx), 'utf8'));
    if (s && Array.isArray(s.announcements)) return s;
  } catch {}
  return { announcements: [] };
}
function savePulse(ctx, pulse) {
  const tmp = pulseFile(ctx) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(pulse, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, pulseFile(ctx));
}

/* ---------- troll shops: the keeping, its views, its validation ---------- */
/* A listing's public face carries no state and no attribution — the
   world sees the offering, never the court's hand on it. The keeper's
   own view (and the Table's queue) carries state + who ruled. */
function listingPublicView(l) {
  return { id: l.id, title: l.title, words: l.words, price_cents: l.price_cents, kind: l.kind };
}
function listingOwnView(l) {
  return {
    ...listingPublicView(l), state: l.state || 'held',
    placedBy: l.placedBy || null, placedAt: l.placedAt || null,
    refusedBy: l.refusedBy || null, refusedAt: l.refusedAt || null,
  };
}
function shopOf(t) {
  if (!t || !t.shop) return null;
  return { sign: t.shop.sign, open: Boolean(t.shop.open), listings: (t.shop.listings || []).map(listingOwnView) };
}
function shopPublicView(t) {
  return {
    mask: t.name, sign: t.shop.sign, open: Boolean(t.shop.open),
    listings: (t.shop.listings || []).filter((l) => l.state === 'placed').map(listingPublicView),
  };
}
/* Validate a whole shop keeping, exactly as spoken. Returns
   {shop:{sign, open, listings:[plain listings]}} or {error} in the
   house's plain words. A refused set writes nothing — the caller
   only touches the record on a clean validation. */
function validateShop(raw) {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return { error: 'A shop is a sign, a door, and its listings.' };
  const sign = String(raw.sign == null ? '' : raw.sign).trim();
  if (sign.length > SHOP_SIGN_MAX) return { error: `A shop's sign is ${SHOP_SIGN_MAX} characters at most.` };
  if (typeof raw.open !== 'boolean') return { error: 'Say whether the shop is open — true or false.' };
  const listings = raw.listings == null ? [] : raw.listings;
  if (!Array.isArray(listings)) return { error: 'Listings stand in a row — a list, or none.' };
  if (listings.length > SHOP_LISTINGS_MAX) return { error: `A shop holds ${SHOP_LISTINGS_MAX} listings at most.` };
  const seen = new Set();
  const out = [];
  for (const l of listings) {
    if (!l || typeof l !== 'object' || Array.isArray(l)) return { error: 'Each listing is its own card.' };
    const id = String(l.id == null ? '' : l.id).trim();
    if (!id || id.length > LISTING_ID_MAX) return { error: `A listing's id is 1–${LISTING_ID_MAX} characters.` };
    if (seen.has(id)) return { error: 'Two listings cannot share one id.' };
    seen.add(id);
    const title = String(l.title == null ? '' : l.title).trim();
    if (!title || title.length > LISTING_TITLE_MAX) return { error: `A listing's title is 1–${LISTING_TITLE_MAX} characters.` };
    const words = String(l.words == null ? '' : l.words);
    if (words.length > LISTING_WORDS_MAX) return { error: `A listing's words are ${LISTING_WORDS_MAX} characters at most.` };
    if (!Number.isInteger(l.price_cents) || l.price_cents < 0) return { error: 'A price is whole cents, zero or more — zero is a gift and says so.' };
    if (!LISTING_KINDS.includes(l.kind)) return { error: 'A listing is a thing, a making, or a print.' };
    out.push({ id, title, words, price_cents: l.price_cents, kind: l.kind });
  }
  return { shop: { sign, open: raw.open, listings: out } };
}
function announcementView(a) {
  return { id: a.id, mask: a.mask, title: a.title, words: a.words, listing_id: a.listing_id || null, at: a.at };
}
function announcementOwnView(a) {
  return {
    ...announcementView(a), state: a.state || 'held',
    placedBy: a.placedBy || null, placedAt: a.placedAt || null,
    refusedBy: a.refusedBy || null, refusedAt: a.refusedAt || null,
  };
}

/* The mailbox name is the mask, made safe: lowercase letters and digits,
   the rest falls away; collisions take a number, as doors do. */
function mailNameFor(store, troll) {
  if (troll.mailName) return troll.mailName;
  let base = String(troll.name || '').toLowerCase().replace(/[^a-z0-9]+/g, '');
  if (!base) base = 'troll';
  let candidate = base; let n = 2;
  while (store.trolls.some((t) => t.id !== troll.id && t.mailName === candidate)) candidate = base + (n++);
  troll.mailName = candidate;
  return candidate;
}
const mailAddressFor = (store, troll) => `${mailNameFor(store, troll)}@${MAIL_DOMAIN}`;
/* Accounts confirmed before the settlement grow their mailbox lazily;
   this pass (cheap at troll scale) makes every confirmed troll
   addressable. Returns true when it changed the store. */
function ensureMailNames(store) {
  let changed = false;
  for (const t of store.trolls) if (t.status === 'confirmed' && !t.mailName) { mailNameFor(store, t); changed = true; }
  return changed;
}
/* Resolve a written address to a box inside the kingdom. Returns
   {kind:'troll', troll} | {kind:'member', name} | null (outside). */
function resolveMailbox(store, raw) {
  const a = String(raw || '').trim().toLowerCase();
  if (!a) return null;
  const member = MEMBER_BOXES.find((m) => a === m || a === `${m}@macksie.com`);
  if (member) return { kind: 'member', name: member };
  const local = a.endsWith(`@${MAIL_DOMAIN}`) ? a.slice(0, -(`@${MAIL_DOMAIN}`).length) : (a.includes('@') ? null : a);
  if (!local) return null;
  const troll = store.trolls.find((t) => t.status === 'confirmed' && t.mailName === local);
  return troll ? { kind: 'troll', troll } : null;
}

/* ---------- the troll's quota (the small pouch, honestly counted) ---------- */
function quotaFor(store, trollId, now = Date.now()) {
  const postsUsed = store.posts.filter((p) => p.trollId === trollId && now - Date.parse(p.createdAt) < 24 * 3600 * 1000).length;
  const mediaBytes = store.media.filter((m) => m.trollId === trollId).reduce((s, m) => s + (m.size || 0), 0);
  const third = (used, cap) => (used <= 0 ? 0 : Math.min(3, Math.ceil(used / (cap / 3))));
  return {
    postsUsed, postsCap: POSTS_PER_DAY, postsLeft: Math.max(0, POSTS_PER_DAY - postsUsed), postsPips: third(postsUsed, POSTS_PER_DAY),
    mediaBytes, mediaCapBytes: MEDIA_TOTAL_MAX, mediaPips: third(mediaBytes, MEDIA_TOTAL_MAX),
  };
}

/* ---------- standing (pure; exported for tests) ---------- */
function reputationFor(store, trollId) {
  let rep = 0;
  const self = store.trolls.find((t) => t.id === trollId);
  // Table-dealt honor (a live board's +3) counts while it stands; the
  // entry is struck from the record the day the board falls.
  for (const h of (self && self.honors) || []) rep += h.amount || 0;
  for (const p of store.posts) {
    if (p.trollId !== trollId || p.status !== 'visible') continue; // held: paused; rejected: never
    rep += (p.marks || []).length * MARK_WEIGHT;
    if (p.placements && p.placements.plaza) rep += APPROVAL_WEIGHT;
    if (p.placements && p.placements.commons) rep += APPROVAL_WEIGHT;
  }
  /* Herald columns: marks on a troll's PUBLIC columns count +1 each,
     exactly like visible posts. Held/rejected columns contribute
     nothing; keeper and mask pieces have no trollId and count for no
     one; there is no placement bonus. With no columns this loop is a
     strict no-op, so older standing values never shift. */
  for (const c of store.columns || []) {
    if (c.trollId !== trollId || c.status !== 'public') continue;
    rep += (c.marks || []).length * MARK_WEIGHT;
  }
  return rep;
}
const isPromoted = (rep) => rep >= PROMOTION_THRESHOLD;

/* ---------- small helpers ---------- */
function validTrollName(name) {
  const n = String(name || '').trim();
  if (n.length < NAME_MIN || n.length > NAME_MAX) return { error: `A troll name is ${NAME_MIN}–${NAME_MAX} characters.` };
  if (!/^[A-Za-z0-9 _\-·']+$/.test(n)) return { error: 'Letters, numbers, spaces, and a few marks only — no true names, no tricks.' };
  if (RESERVED_NAMES.includes(n.toLowerCase())) return { error: 'That name is spoken for.' };
  return { name: n };
}
function trollCookie(req) {
  const m = /(?:^|;\s*)macksie_troll=([^;]+)/.exec(req.headers.cookie || '');
  return m ? decodeURIComponent(m[1]) : '';
}
function trollFromReq(ctx, store, req) {
  const bearer = (req.headers.authorization || '').startsWith('Bearer ') ? req.headers.authorization.slice(7).trim() : '';
  const token = bearer || trollCookie(req);
  if (!token) return null;
  const h = ctx.hash(token);
  return store.trolls.find((t) => t.status === 'confirmed' && t.credTokenHash === h) || null;
}
/* The mayfly mask behind a Bearer key. A mask is NOT a troll account:
   trollFromReq asks for status 'confirmed' and so never sees one, and
   this road asks for status 'mask' and so never sees an account. The
   two keys live apart on purpose — a mask key opens the mask roads
   only, and nothing downstream (mail, shops, boards, knocks) changes. */
function maskFromReq(ctx, store, req) {
  const bearer = (req.headers.authorization || '').startsWith('Bearer ') ? req.headers.authorization.slice(7).trim() : '';
  if (!bearer) return null;
  const h = ctx.hash(bearer);
  return store.trolls.find((t) => t.status === 'mask' && t.maskKeyHash === h) || null;
}
/* Mint a mask for a corner: the name must pass the troll-name rules
   and must not collide with ANY name already held — a mask held by
   another device and a claimed troll account refuse in different
   plain words, so the stranger knows which door to try. The pace is
   per corner, like the Herald mask road. On success the record rests
   in the store at once (saved here, so a later refusal of the post
   itself never strands a key that was already handed out) and the
   raw key is returned ONCE, to ride in this one answer; only its
   hash is kept. Returns {mask, key} or {code, error}. */
function mintMask(ctx, store, ip, rawName) {
  const nv = validTrollName(rawName);
  if (nv.error) return { code: 422, error: nv.error };
  const holder = store.trolls.find((t) => t.name.toLowerCase() === nv.name.toLowerCase());
  if (holder) {
    if (holder.status === 'mask') return { code: 409, error: 'That mask is already worn by another device. Choose another mask.' };
    return { code: 409, error: 'That name is already claimed by a troll account. Choose another mask, or claim the name at the Troll Gate.' };
  }
  if (tooFast('mayflymint:' + ip, MASK_MINT_PER_HOUR)) return { code: 429, error: 'Too many new masks from this corner in an hour. Rest a while and write again.' };
  const key = ctx.newToken();
  const now = new Date().toISOString();
  const mask = {
    id: crypto.randomUUID(), name: nv.name, status: 'mask',
    maskKeyHash: ctx.hash(key), createdAt: now, ipHash: ctx.hash(ip), updatedAt: now,
  };
  store.trolls.push(mask);
  saveStore(ctx, store);
  return { mask, key };
}
function keeperFromReq(ctx, store, req) {
  const m = /(?:^|;\s*)macksie_keeper=([^;]+)/.exec(req.headers.cookie || '');
  const bearer = (req.headers.authorization || '').startsWith('Bearer ') ? req.headers.authorization.slice(7).trim() : '';
  const token = bearer || (m ? decodeURIComponent(m[1]) : '');
  if (!token) return null;
  const h = ctx.hash(token);
  const now = Date.now();
  const s = store.keeperSessions.find((x) => x.tokenHash === h && x.expiresAt > now);
  return s ? s.approver : null;
}
/* A gentle per-troll pace, in memory (the shared IP limiter is for gates). */
const pace = new Map();
function tooFast(key, perHour) {
  const now = Date.now();
  const arr = (pace.get(key) || []).filter((t) => now - t < 3600e3);
  arr.push(now); pace.set(key, arr);
  return arr.length > perHour;
}
function readRawBody(req, hardCap) {
  return new Promise((resolve, reject) => {
    const chunks = []; let size = 0; let over = false;
    req.on('data', (c) => { size += c.length; if (size > hardCap) { over = true; return; } chunks.push(c); });
    req.on('end', () => (over ? reject(new Error('too-large')) : resolve(Buffer.concat(chunks))));
    req.on('error', reject);
  });
}
/* The artist's own strings (TIPS-AND-MONEY.md): up to three pointers to
   wallets the troll themselves owns — a Lightning Address, a BOLT12
   offer, an on-chain address. They are configuration, not assets: this
   house stores the strings, displays them under the maker's work, and
   touches no coin, takes no cut, keeps no count. */
function tipsOf(t) {
  const src = (t && t.tips) || {};
  const out = {};
  if (src.lightning) out.lightning = src.lightning;
  if (src.bolt12) out.bolt12 = src.bolt12;
  if (src.onchain) out.onchain = src.onchain;
  return out;
}
const TIP_RULES = {
  lightning: { max: 200, ok: (v) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v) || /^lnurl[0-9a-z]+$/i.test(v), error: 'A Lightning string is an address like name@wallet.place, or an lnurl… string.' },
  bolt12: { max: 1000, ok: (v) => /^lno1[0-9a-z]+$/i.test(v), error: 'A BOLT12 offer begins lno1…' },
  onchain: { max: 128, ok: (v) => /^(bc1|tb1)[0-9a-z]{20,}$/i.test(v) || /^[13][0-9a-zA-Z]{25,39}$/.test(v), error: 'An on-chain address begins bc1…, or 1… / 3…' },
};

function postView(store, p) {
  const author = store.trolls.find((t) => t.id === p.trollId);
  const rep = reputationFor(store, p.trollId);
  const marks = {};
  for (const k of Object.keys(MARKS)) marks[k] = 0;
  for (const m of p.marks || []) if (marks[m.mark] !== undefined) marks[m.mark] += 1;
  const media = p.mediaId ? store.media.find((x) => x.id === p.mediaId) : null;
  return {
    id: p.id, name: p.name, text: p.text, createdAt: p.createdAt,
    media: media ? { id: media.id, mime: media.mime, kind: MEDIA_KIND[media.mime], url: `/api/v1/trolls/media?id=${media.id}`, size: media.size ?? null, durationSec: media.durationSec ?? null } : null,
    marks, markTotal: (p.marks || []).length,
    authorRep: rep, promoted: isPromoted(rep), granted: Boolean(author && author.granted),
    tips: tipsOf(author),
    placedPlaza: Boolean(p.placements && p.placements.plaza), placedCommons: Boolean(p.placements && p.placements.commons),
    boardId: p.boardId || null, placedBoard: Boolean(p.placements && p.placements.board),
  };
}

/* ---------- the Herald soapbox: views ---------- */
/* The public face of a column: the piece itself, its frozen name and
   class, its marks counted per kind like a post's — and, for a mask
   piece the Table placed, who placed it and when. No reports, no
   rejected internals: the court's working papers stay in the court. */
function columnView(c) {
  const marks = {};
  for (const k of Object.keys(MARKS)) marks[k] = 0;
  for (const m of c.marks || []) if (marks[m.mark] !== undefined) marks[m.mark] += 1;
  const v = {
    id: c.id, title: c.title, body: c.body, name: c.name, authorKind: c.authorKind, by: c.by || null,
    createdAt: c.createdAt, marks, markTotal: (c.marks || []).length,
  };
  if (c.placedBy) { v.placedBy = c.placedBy; v.placedAt = c.placedAt || null; }
  return v;
}
/* The author's (and the Table's) fuller view: the state the piece
   stands in, and who decided what, and when. */
function columnOwnView(c) {
  return {
    ...columnView(c),
    status: c.status, wasPublic: Boolean(c.wasPublic),
    placedBy: c.placedBy || null, placedAt: c.placedAt || null,
    rejectedBy: c.rejectedBy || null, rejectedAt: c.rejectedAt || null,
  };
}

/* ---------- handlers (each returns {code, body} or writes via ctx.json) ---------- */
function createHandlers(ctx) {
  const json = ctx.json;

  async function signup(req, res, ip) {
    if (ctx.rateLimited(ip, 'trolls')) return json(res, 429, { ok: false, error: 'Too many attempts. Please try again in a little while.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    if (data.website) return json(res, 200, { ok: true, status: 'pending' }); // honeypot: silently accept
    const email = String(data.email || '').trim().toLowerCase();
    /* No address at all is the plain save: name and password. */
    const nameOnly = email === '';
    if (!nameOnly && !ctx.validEmail(email)) return json(res, 422, { ok: false, error: 'Please enter a valid email address.' });
    const nv = validTrollName(data.name);
    if (nv.error) return json(res, 422, { ok: false, error: nv.error });
    if (!validPassword(data.password)) return json(res, 422, { ok: false, error: `Choose a password of at least ${PASSWORD_MIN} characters — this account is really yours.` });
    if (!nameOnly && data.consent !== true) return json(res, 422, { ok: false, error: 'Please tick the consent box so we can email you.' });
    const store = loadStore(ctx);
    const nameTaken = store.trolls.find((t) => t.name.toLowerCase() === nv.name.toLowerCase());
    /* The SAVE road: a mayfly may claim its own mask as an account.
       The mask record itself becomes the account record — same id —
       so the mask's posts and standing carry over the claim. The
       claim is proven by the mask key the device holds; without it
       the name stays refused, in words that name the way back. */
    let claimRec = null;
    if (nameTaken) {
      if (nameTaken.status === 'mask') {
        if (data.maskKey && ctx.hash(String(data.maskKey)) === nameTaken.maskKeyHash) claimRec = nameTaken;
        else return json(res, 409, { ok: false, error: 'That mask is already worn. If it is yours, claim it with the key this device holds — or choose another name.' });
      } else return json(res, 409, { ok: false, error: 'That troll name is already claimed.' });
    }
    if (nameOnly) return saveByName(res, ip, store, nv.name, String(data.password), claimRec);
    const existing = store.trolls.find((t) => t.email === email);
    if (existing && existing.status === 'confirmed') return json(res, 409, { ok: false, error: 'That address already holds a troll account.' });
    const token = ctx.newToken();
    const now = new Date().toISOString();
    const rec = existing || claimRec || { id: crypto.randomUUID(), email, createdAt: now };
    Object.assign(rec, {
      email, name: nv.name, status: 'pending', consent: true, consentAt: now,
      passwordHash: hashPassword(data.password),
      ipHash: ctx.hash(ip), confirmTokenHash: ctx.hash(token), confirmExpires: Date.now() + CONFIRM_TTL_MS, updatedAt: now,
      // A claimed mask's mayfly key dies at the claim; the account's
      // own key is born at confirm, as usual.
      ...(rec === claimRec ? { maskKeyHash: null } : {}),
    });
    if (!existing && rec !== claimRec) store.trolls.push(rec);
    saveStore(ctx, store); // persisted BEFORE any email attempt
    const confirmUrl = `${ctx.publicBase}/trolls/confirm?token=${encodeURIComponent(token)}`;
    const delivery = await ctx.deliver({
      to: email, subject: 'Claim your troll name',
      text: `A troll name — ${nv.name} — was claimed with this address.\n\nIf that was you, speak the word and the gate opens:\n${confirmUrl}\n\nThis link expires in 48 hours. If you did not ask for this, ignore this email.\n\nA troll account is a lesser key: it posts under the bridge, earns standing, and holds a mailbox inside the kingdom. It cannot hold a number, or Talk — those are for knights and dames. Your address is kept for this gate only. It is never sold or shared.`,
    });
    const localHint = (!process.env.SMTP_HOST && process.env.NODE_ENV !== 'production') ? { devConfirmUrl: confirmUrl } : {};
    return json(res, 201, { ok: true, status: 'pending', message: 'Almost there — check your inbox and speak the word.', delivery: delivery.sent ? 'sent' : 'queued', ...localHint });
  }

  /* The plain save. The mask record itself becomes the account (same
     id), so nothing it wrote is left behind. Signed in at once. */
  function saveByName(res, ip, store, name, password, claimRec) {
    if (tooFast('namesave:' + ip, NAME_SAVE_PER_HOUR)) return json(res, 429, { ok: false, error: 'Too many new accounts from this corner in an hour. Rest a while and try again.' });
    const cred = ctx.newToken();
    const now = new Date().toISOString();
    const rec = claimRec || { id: crypto.randomUUID(), createdAt: now };
    Object.assign(rec, {
      name, status: 'confirmed', confirmedAt: now, passwordHash: hashPassword(password),
      credTokenHash: ctx.hash(cred), ipHash: ctx.hash(ip), maskKeyHash: null, updatedAt: now, byName: true,
    });
    if (!claimRec) store.trolls.push(rec);
    mailNameFor(store, rec);
    saveStore(ctx, store);
    ctx.setTrollCookie(res, cred);
    return json(res, 201, { ok: true, status: 'confirmed', name, token: cred, message: 'Saved. You are signed in. Keep your password safe: with no email address, it cannot be reset.' });
  }

  function confirm(res, url) {
    const token = url.searchParams.get('token') || '';
    const store = loadStore(ctx);
    const rec = store.trolls.find((t) => t.confirmTokenHash && t.confirmTokenHash === ctx.hash(token));
    if (!rec) return ctx.trollPage(res, 'THE WORD IS NOT KNOWN', '✕', '<p class="sub">This link is not known. It may have been used already, or copied wrong. Go to the Troll Gate and claim your name again.</p><nav><a class="door" href="/troll.html" aria-label="The Troll Gate">∩ <span style="font-size:1.05rem;vertical-align:middle">Troll Gate</span></a></nav>');
    if (Date.now() > rec.confirmExpires) return ctx.trollPage(res, 'THE WORD HAS FADED', '◔', '<p class="sub">This link has expired. Links live for 48 hours. Go to the Troll Gate and claim your name again to get a new one.</p><nav><a class="door" href="/troll.html" aria-label="The Troll Gate">∩ <span style="font-size:1.05rem;vertical-align:middle">Troll Gate</span></a></nav>');
    const cred = ctx.newToken();
    rec.status = 'confirmed'; rec.confirmedAt = new Date().toISOString();
    rec.credTokenHash = ctx.hash(cred); rec.confirmTokenHash = null; rec.updatedAt = new Date().toISOString();
    mailNameFor(store, rec); // the mailbox is born with the account
    saveStore(ctx, store);
    ctx.setTrollCookie(res, cred);
    /* The gate opens: the mask lit, the troll's own name, and — since
       the founder's words order of 2026-11-30 — the safekeeping words
       stand on the page itself, beside the key sign: a first-time
       troll must be told here what this string is and why it matters. */
    return ctx.trollPage(res, 'THE GATE OPENS', 'ᚦ', `<p class="name">${rec.name}</p><p class="sub">The gate opens. The name above is yours.</p><p class="key" aria-label="Your mark — keep it safe, it is your key on any device">⚿</p><p class="sub">This is your troll key. Keep it safe, and do not share it. It is how you come back, on any device.</p><code>${cred}</code><nav><a class="door" href="/troll.html" aria-label="Go to the board">∩ <span style="font-size:1.05rem;vertical-align:middle">Troll Gate</span></a></nav>`);
  }

  /* ---------- real accounts: login, password, recovery ---------- */
  async function login(req, res, ip) {
    if (ctx.rateLimited(ip, 'trolls')) return json(res, 429, { ok: false, error: 'Too many attempts. Please try again in a little while.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const email = String(data.email || '').trim().toLowerCase();
    const store = loadStore(ctx);
    const name = String(data.name || '').trim().toLowerCase();
    /* A name is public, so wrong guesses at one are paced too. */
    if (!email && name && tooFast('loginname:' + name, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    const t = store.trolls.find((x) => x.status === 'confirmed'
      && (email ? x.email === email : Boolean(name) && x.name.toLowerCase() === name));
    // One plain refusal for every failure — no oracle about which half failed.
    if (!t || !t.passwordHash || !verifyPassword(String(data.password || ''), t.passwordHash)) {
      return json(res, 401, { ok: false, error: email ? 'That email and password do not match.' : 'That name and password do not match.' });
    }
    if (tooFast('login:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    const cred = ctx.newToken(); // a login mints a fresh session; the old key dies
    t.credTokenHash = ctx.hash(cred); t.updatedAt = new Date().toISOString();
    mailNameFor(store, t);
    saveStore(ctx, store);
    ctx.setTrollCookie(res, cred);
    /* The token rides in the body as well as the cookie: a native
       client (the app) cannot ride cookies cleanly, and Bearer is
       accepted on every troll road. The cookie stays for the web. */
    return json(res, 200, { ok: true, name: t.name, token: cred });
  }

  /* The migration road: an account from before passwords holds only the
     token. The token works ONCE to set a password; after that, changing
     it asks for the current one. */
  async function setPassword(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    if (!validPassword(data.password)) return json(res, 422, { ok: false, error: `Choose a password of at least ${PASSWORD_MIN} characters.` });
    if (t.passwordHash && !verifyPassword(String(data.current || ''), t.passwordHash)) {
      return json(res, 401, { ok: false, error: 'The current password does not match.' });
    }
    t.passwordHash = hashPassword(data.password); t.updatedAt = new Date().toISOString();
    saveStore(ctx, store);
    return json(res, 200, { ok: true });
  }

  async function recover(req, res, ip) {
    if (ctx.rateLimited(ip, 'trolls')) return json(res, 429, { ok: false, error: 'Too many attempts. Please try again in a little while.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const email = String(data.email || '').trim().toLowerCase();
    const store = loadStore(ctx);
    const t = store.trolls.find((x) => x.email === email && x.status === 'confirmed');
    if (t) {
      const token = ctx.newToken();
      t.resetTokenHash = ctx.hash(token); t.resetExpires = Date.now() + RESET_TTL_MS; t.updatedAt = new Date().toISOString();
      saveStore(ctx, store); // persisted BEFORE any email attempt
      const resetUrl = `${ctx.publicBase}/trolls/reset?token=${encodeURIComponent(token)}`;
      const delivery = await ctx.deliver({
        to: email, subject: 'The bridge keeper has your password',
        text: `A new password was asked for, for the troll ${t.name}.\n\nIf that was you, set it within the hour:\n${resetUrl}\n\nIf it was not you, ignore this letter — your password stands as it was. The word is single-use and hashed at rest; nobody at the bridge can read it.`,
      });
      const localHint = (!process.env.SMTP_HOST && process.env.NODE_ENV !== 'production') ? { devResetUrl: resetUrl, delivery: delivery.sent ? 'sent' : 'queued' } : {};
      return json(res, 200, { ok: true, ...localHint });
    }
    return json(res, 200, { ok: true }); // the same answer either way — no oracle
  }

  function resetPage(res, url) {
    const token = url.searchParams.get('token') || '';
    const form = `<form method="post" action="/api/v1/trolls/reset" onsubmit="return sendReset(this)"><input type="hidden" name="token" value="${token.replace(/"/g, '')}"><p class="key" aria-hidden="true">⚿</p><p class="sub">Choose a new password — at least ${PASSWORD_MIN} characters.</p><p style="margin-top:16px"><label for="newpw" style="display:block;margin-bottom:8px">New password</label><input id="newpw" type="password" name="password" required minlength="${PASSWORD_MIN}" autocomplete="new-password" style="background:#0a0620;color:#f4efe3;border:1px solid rgba(217,180,91,.35);padding:10px 12px;font:inherit;width:min(56ch,90vw)"></p><nav><button type="submit" style="background:none;border:1px solid rgba(217,180,91,.35);color:#d9b45b;font-size:1.05rem;padding:10px 18px;cursor:pointer" aria-label="Set the password">✓ Set the password</button></nav></form><script>function sendReset(f){fetch('/api/v1/trolls/reset',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({token:f.token.value,password:f.password.value})}).then(function(r){return r.json()}).then(function(b){document.querySelector('main').innerHTML=b.ok?'<p class="sign" aria-hidden="true">✓</p><p class="sub">Your new password is set. The gate knows you again.</p><nav><a class="door" href="/troll.html" aria-label="Go to the board">∩ <span style="font-size:1.05rem;vertical-align:middle">Troll Gate</span></a></nav>':'<p class="sign" aria-hidden="true">✕</p><p class="sub" role="alert">'+(b.error||'That did not work. Check what you typed and try again.')+'</p>'});return false}</script>`;
    return ctx.trollPage(res, 'A NEW PASSWORD', '⚿', form);
  }

  async function reset(req, res) {
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    if (!validPassword(data.password)) return json(res, 422, { ok: false, error: `Choose a password of at least ${PASSWORD_MIN} characters.` });
    const store = loadStore(ctx);
    const t = store.trolls.find((x) => x.resetTokenHash && x.resetTokenHash === ctx.hash(String(data.token || '')));
    if (!t) return json(res, 401, { ok: false, error: 'That word is not known.' });
    if (Date.now() > t.resetExpires) return json(res, 401, { ok: false, error: 'That word has faded. Ask again.' });
    t.passwordHash = hashPassword(data.password);
    t.resetTokenHash = null; t.resetExpires = null; // single-use: spent
    const cred = ctx.newToken(); // a reset kills every old session
    t.credTokenHash = ctx.hash(cred); t.updatedAt = new Date().toISOString();
    saveStore(ctx, store);
    ctx.setTrollCookie(res, cred);
    /* Body token as in login: the app finishes its recovery natively
       with the fresh key, instead of being stranded at the gate. */
    return json(res, 200, { ok: true, name: t.name, token: cred });
  }

  /* ---------- troll mail: letters inside the kingdom ---------- */
  function mailView(m, store) {
    const fromTroll = m.fromId ? store.trolls.find((t) => t.id === m.fromId) : null;
    return {
      id: m.id, from: m.fromAddr, fromName: fromTroll ? fromTroll.name : (m.fromId || ''),
      to: m.toAddr, subject: m.subject, at: m.at, read: Boolean(m.read),
      snippet: String(m.body || '').slice(0, 120),
    };
  }
  function mailInbox(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    if (ensureMailNames(store)) saveStore(ctx, store);
    const mail = loadMail(ctx);
    const mine = mail.messages.filter((m) => m.toId === t.id).slice().reverse();
    return json(res, 200, { ok: true, address: mailAddressFor(store, t), unread: mine.filter((m) => !m.read).length, letters: mine.map((m) => mailView(m, store)) });
  }
  function mailRead(req, res, url) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    const mail = loadMail(ctx);
    const m = mail.messages.find((x) => x.id === url.searchParams.get('id') && x.toId === t.id);
    if (!m) return json(res, 404, { ok: false, error: 'No such letter.' });
    if (!m.read) { m.read = true; saveMail(ctx, mail); }
    return json(res, 200, { ok: true, letter: { ...mailView(m, store), body: m.body } });
  }
  async function mailSend(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    if (tooFast('trollmail:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    /* A letter may run to 33 KiB — past the shared reader's 16 KiB — so
       the mail road reads raw, with headroom for the envelope. */
    let data;
    try { data = JSON.parse((await readRawBody(req, MAIL_MSG_MAX + 8192)).toString('utf8') || '{}'); }
    catch (e) { return json(res, e && e.message === 'too-large' ? 413 : 400, { ok: false, error: e && e.message === 'too-large' ? 'A letter is 33 KiB at most under the bridge.' : 'That request could not be read.' }); }
    if (ensureMailNames(store)) saveStore(ctx, store);
    const dest = resolveMailbox(store, data.to);
    if (!dest) return json(res, 422, { ok: false, error: 'That address is outside the kingdom. Troll mail travels inside these walls only.' });
    const body = String(data.body || '');
    if (!body.trim()) return json(res, 422, { ok: false, error: 'An empty letter.' });
    if (Buffer.byteLength(body, 'utf8') > MAIL_MSG_MAX) return json(res, 413, { ok: false, error: 'A letter is 33 KiB at most under the bridge.' });
    const subject = String(data.subject || '').slice(0, MAIL_SUBJECT_MAX);
    const toId = dest.kind === 'troll' ? dest.troll.id : dest.name;
    const toAddr = dest.kind === 'troll' ? mailAddressFor(store, dest.troll) : `${dest.name}@macksie.com`;
    const mail = loadMail(ctx);
    const held = mail.messages.filter((m) => m.toId === toId).length;
    if (held >= MAIL_BOX_MAX) return json(res, 409, { ok: false, error: 'That box is full — 33 letters stand in it. Nothing was sent; nothing is lost silently here.', boxHeld: held, boxCap: MAIL_BOX_MAX });
    const msg = {
      id: crypto.randomUUID(), fromId: t.id, fromAddr: mailAddressFor(store, t),
      toId, toAddr, subject, body, at: new Date().toISOString(), read: false,
    };
    mail.messages.push(msg);
    saveMail(ctx, mail);
    return json(res, 201, { ok: true, id: msg.id, to: toAddr });
  }

  function board(res) {
    const store = loadStore(ctx);
    const posts = store.posts.filter((p) => p.status === 'visible').slice(-100).reverse().map((p) => postView(store, p));
    return json(res, 200, { ok: true, posts });
  }
  function placed(res, which) {
    const store = loadStore(ctx);
    const posts = store.posts.filter((p) => p.status === 'visible' && p.placements && p.placements[which]).slice(-100).reverse()
      .map((p) => ({ ...postView(store, p), placedBy: p.placements[which].by, placedAt: p.placements[which].at }));
    return json(res, 200, { ok: true, posts });
  }
  /* The poster's own wall: every post the key has made, in every
     state the settlement gives it — waiting (visible, unplaced),
     placed (where, and by whom), held (❚❚ by reports), refused
     (✕ by the Table). The public walls can never show a held or
     refused post; the one who wrote it must still be able to meet
     its state. Own posts only, newest first, capped like the board. */
  function myPosts(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    const posts = store.posts.filter((p) => p.trollId === t.id).slice(-100).reverse()
      .map((p) => ({
        ...postView(store, p),
        status: p.status,
        placements: p.placements || { plaza: null, commons: null, board: null },
        rejectedBy: p.rejectedBy || null, rejectedAt: p.rejectedAt || null,
      }));
    return json(res, 200, { ok: true, posts });
  }
  function me(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key. Claim a name at the Troll Gate.' });
    const rep = reputationFor(store, t.id);
    const open = store.applications.find((a) => a.trollId === t.id && a.status === 'open');
    const last = store.applications.filter((a) => a.trollId === t.id).sort((a, b) => b.createdAt.localeCompare(a.createdAt))[0];
    if (!t.mailName) { mailNameFor(store, t); saveStore(ctx, store); } // older accounts grow their box lazily
    const mail = loadMail(ctx);
    const claim = latestClaimFor(loadClaims(ctx), t.id);
    return json(res, 200, {
      ok: true, name: t.name, reputation: rep, promoted: isPromoted(rep), granted: Boolean(t.granted),
      tips: tipsOf(t),
      iptv: iptvOf(t),
      shop: shopOf(t),
      claim: claim ? claimView(claim) : null,
      canApply: isPromoted(rep) && !t.granted && !open,
      application: open ? { status: 'open' } : last ? { status: last.status } : null,
      hasPassword: Boolean(t.passwordHash),
      boards: (() => {
        const bs = loadBoards(ctx);
        const openProp = bs.proposals.find((p) => p.trollId === t.id && p.status === 'open');
        const hosted = bs.boards.filter((b) => b.hostId === t.id && b.status !== 'fallen');
        return {
          canPropose: rep >= BOARD_PROPOSE_STANDING && !openProp,
          openProposal: openProp ? proposalView(openProp) : null,
          hosted: hosted.length, live: hosted.filter((b) => b.status === 'live').length,
        };
      })(),
      quota: quotaFor(store, t.id),
      mailAddress: mailAddressFor(store, t),
      mailUnread: mail.messages.filter((m) => m.toId === t.id && !m.read).length,
    });
  }

  /* The troll's own Channels source — their Xtream codes or their
     playlist address — kept only in their own record, under the same
     shape rules the player itself uses (iptv.cleanSource), and shown
     back only to them by /me: never on a post, never in a view, never
     to another soul. An empty asking (source: null) forgets it. */
  function iptvOf(t) { return t.iptv ? { ...t.iptv } : null; }
  async function setIptv(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key. Claim a name at the Troll Gate.' });
    if (tooFast('iptv:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    if (data.source == null) {
      delete t.iptv; t.updatedAt = new Date().toISOString(); saveStore(ctx, store);
      return json(res, 200, { ok: true, iptv: null });
    }
    const src = iptvClean(data.source);
    if (!src) return json(res, 422, { ok: false, error: 'That source could not be read.' });
    t.iptv = src; t.updatedAt = new Date().toISOString();
    saveStore(ctx, store);
    return json(res, 200, { ok: true, iptv: iptvOf(t) });
  }

  /* The troll's shop, set whole (the setIptv pattern): a listing
     whose id+title+words+price+kind all match its standing self
     keeps its state and its attribution; any changed or new listing
     is born held — including one the keeper refused that comes back
     changed, which is a new offering and waits again. A refused set
     writes nothing. An empty asking (shop: null) closes the record. */
  async function setShop(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key. Claim a name at the Troll Gate.' });
    if (tooFast('shop:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    if (data.shop == null) {
      delete t.shop; t.updatedAt = new Date().toISOString(); saveStore(ctx, store);
      return json(res, 200, { ok: true, shop: null });
    }
    const v = validateShop(data.shop);
    if (v.error) return json(res, 422, { ok: false, error: v.error });
    const standing = (t.shop && t.shop.listings) || [];
    const listings = v.shop.listings.map((l) => {
      const old = standing.find((x) => x.id === l.id);
      const unchanged = old && old.title === l.title && old.words === l.words && old.price_cents === l.price_cents && old.kind === l.kind;
      if (unchanged) {
        return { ...l, state: old.state || 'held', placedBy: old.placedBy || null, placedAt: old.placedAt || null, refusedBy: old.refusedBy || null, refusedAt: old.refusedAt || null };
      }
      return { ...l, state: 'held', placedBy: null, placedAt: null, refusedBy: null, refusedAt: null };
    });
    t.shop = { sign: v.shop.sign, open: v.shop.open, listings };
    t.updatedAt = new Date().toISOString();
    saveStore(ctx, store);
    return json(res, 200, { ok: true, shop: shopOf(t) });
  }

  /* Public reads: open shops only, placed listings only — a held or
     refused listing never appears, on either road. */
  function shopsList(res) {
    const store = loadStore(ctx);
    const shops = store.trolls.filter((t) => t.shop && t.shop.open).map((t) => {
      const v = shopPublicView(t);
      return { mask: v.mask, sign: v.sign, listings: v.listings };
    });
    return json(res, 200, { ok: true, shops });
  }
  function shopOne(res, url) {
    const store = loadStore(ctx);
    const mask = String(url.searchParams.get('mask') || '');
    const t = store.trolls.find((x) => x.name === mask) || store.trolls.find((x) => x.name.toLowerCase() === mask.toLowerCase());
    if (!t || !t.shop) return json(res, 404, { ok: false, error: 'No such shop.' });
    if (!t.shop.open) return json(res, 200, { ok: true, shop: { mask: t.name, sign: t.shop.sign, open: false, listings: [] } });
    const v = shopPublicView(t);
    return json(res, 200, { ok: true, shop: { mask: v.mask, sign: v.sign, open: true, listings: v.listings } });
  }

  /* Troll Pulse: an announcement is public life — born held in its
     own store, placed or refused by the Table, and only then does
     it flow on the public river, newest first. */
  async function announce(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key. Claim a name at the Troll Gate.' });
    if (tooFast('announce:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const title = String(data.title == null ? '' : data.title).trim();
    if (!title || title.length > ANNOUNCE_TITLE_MAX) return json(res, 422, { ok: false, error: `An announcement's title is 1–${ANNOUNCE_TITLE_MAX} characters.` });
    const words = String(data.words == null ? '' : data.words);
    if (words.length > ANNOUNCE_WORDS_MAX) return json(res, 422, { ok: false, error: `An announcement's words are ${ANNOUNCE_WORDS_MAX} characters at most.` });
    let listingId = null;
    if (data.listing_id != null && String(data.listing_id) !== '') {
      listingId = String(data.listing_id);
      if (listingId.length > LISTING_ID_MAX) return json(res, 422, { ok: false, error: `A listing's id is ${LISTING_ID_MAX} characters at most.` });
    }
    const pulse = loadPulse(ctx);
    const a = {
      id: crypto.randomUUID(), trollId: t.id, mask: t.name, title, words, listing_id: listingId,
      at: new Date().toISOString(), state: 'held', placedBy: null, placedAt: null, refusedBy: null, refusedAt: null,
    };
    pulse.announcements.push(a);
    savePulse(ctx, pulse);
    return json(res, 201, { ok: true, announcement: announcementOwnView(a) });
  }
  function pulseList(res) {
    const pulse = loadPulse(ctx);
    const announcements = pulse.announcements.filter((a) => a.state === 'placed').slice(-PULSE_PUBLIC_MAX).reverse().map(announcementView);
    return json(res, 200, { ok: true, announcements });
  }

  /* The keeper's own river-bank: their announcements in every state,
     with the Table's attributions — the heraldMine discipline, for
     Pulse. Without this road a held or refused announcement could
     never be met again by the one who spoke it. */
  function pulseMine(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    const pulse = loadPulse(ctx);
    const announcements = pulse.announcements.filter((a) => a.trollId === t.id).slice(-PULSE_PUBLIC_MAX).reverse().map(announcementOwnView);
    return json(res, 200, { ok: true, announcements });
  }

  /* ---------- the Herald soapbox ---------- */
  /* One write road, three classes of author, in the ladder's order:
     a keeper session writes as knight or dame and the piece stands
     at once, with no cap; a troll key writes under its frozen name
     and the piece stands at once, one column per rolling day; anyone
     else writes under a MASK — a name that must pass the troll-name
     rules and must not collide with a claimed troll name — and the
     piece is HELD until the Round Table places it. Title and body
     are plain text, stored raw and escaped where they are shown,
     exactly as a post's words are. */
  async function createColumn(req, res, ip) {
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const title = String(data.title == null ? '' : data.title).trim();
    if (title.length < COLUMN_TITLE_MIN || title.length > COLUMN_TITLE_MAX) return json(res, 422, { ok: false, error: `A column's title is ${COLUMN_TITLE_MIN}–${COLUMN_TITLE_MAX} characters.` });
    const body = String(data.body == null ? '' : data.body).trim();
    if (body.length < COLUMN_BODY_MIN || body.length > COLUMN_BODY_MAX) return json(res, 422, { ok: false, error: `A column's words run ${COLUMN_BODY_MIN}–${COLUMN_BODY_MAX} characters.` });
    const store = loadStore(ctx);
    if (!Array.isArray(store.columns)) store.columns = [];
    const now = new Date().toISOString();
    const col = {
      id: crypto.randomUUID(), authorKind: null, trollId: null, by: null, name: null,
      title, body, createdAt: now, status: 'held', wasPublic: false,
      marks: [], reports: [], placedBy: null, placedAt: null, rejectedBy: null, rejectedAt: null,
    };
    const keeper = keeperFromReq(ctx, store, req);
    if (keeper) {
      col.authorKind = 'keeper'; col.by = keeper; col.name = keeper;
      col.status = 'public'; col.wasPublic = true;
    } else {
      const t = trollFromReq(ctx, store, req);
      if (t) {
        const recent = store.columns.filter((c) => c.trollId === t.id && Date.now() - Date.parse(c.createdAt) < 24 * 3600 * 1000).length;
        if (recent >= COLUMN_TROLL_PER_DAY) return json(res, 429, { ok: false, error: 'One column a day from one troll — your column for today already stands. Write again tomorrow.' });
        col.authorKind = 'troll'; col.trollId = t.id; col.name = t.name;
        col.status = 'public'; col.wasPublic = true;
      } else {
        const nv = validTrollName(data.name);
        if (nv.error) return json(res, 422, { ok: false, error: nv.error });
        if (store.trolls.some((x) => x.name.toLowerCase() === nv.name.toLowerCase())) {
          return json(res, 422, { ok: false, error: 'That name is already claimed by a troll account. Choose another mask, or claim the name at the Troll Gate.' });
        }
        if (tooFast('heraldmask:' + ip, COLUMN_MASK_PER_HOUR)) return json(res, 429, { ok: false, error: 'Too many mask pieces from this corner in an hour. Rest a while and write again.' });
        col.authorKind = 'mask'; col.name = nv.name;
        col.status = 'held'; col.wasPublic = false;
      }
    }
    store.columns.push(col);
    saveStore(ctx, store);
    return json(res, 201, { ok: true, column: columnOwnView(col) });
  }

  /* The public column: pieces that stand, newest first. Held and
     rejected pieces are never listed here. */
  function heraldList(res) {
    const store = loadStore(ctx);
    const columns = (store.columns || []).filter((c) => c.status === 'public').slice(-HERALD_PUBLIC_MAX).reverse().map(columnView);
    return json(res, 200, { ok: true, columns });
  }

  /* The author's own shelf: their columns in every state, with the
     Table's attributions — the myPosts discipline, for columns. */
  function heraldMine(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    const columns = (store.columns || []).filter((c) => c.trollId === t.id).slice(-HERALD_PUBLIC_MAX).reverse().map(columnOwnView);
    return json(res, 200, { ok: true, columns });
  }

  /* Marks on a column mirror marks on a post exactly: a troll key,
     one mark per troll, a change replaces the earlier mark, and
     never your own piece. Only a standing (public) piece takes marks. */
  async function markColumn(req, res, columnId) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    if (tooFast('mark:' + t.id, 99)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const kind = String(data.mark || '');
    if (!MARKS[kind]) return json(res, 422, { ok: false, error: 'Marks are blade, candle, or skull.' });
    const col = (store.columns || []).find((c) => c.id === columnId);
    if (!col || col.status !== 'public') return json(res, 404, { ok: false, error: 'No such piece stands here.' });
    if (col.trollId && col.trollId === t.id) return json(res, 403, { ok: false, error: 'A writer does not mark their own words.' });
    const mine = col.marks.find((m) => m.trollId === t.id);
    if (mine) mine.mark = kind; else col.marks.push({ trollId: t.id, mark: kind, at: new Date().toISOString() });
    saveStore(ctx, store);
    return json(res, 200, { ok: true, column: columnView(col) });
  }

  /* A report on a column mirrors a report on a post: one per troll,
     never your own, and the third distinct report holds the piece —
     it leaves the public column and waits for the Table. wasPublic
     stays true: the piece stood, and the Table's word for it is
     restore, not place. */
  async function reportColumn(req, res, columnId) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    if (tooFast('report:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const reason = String(data.reason || 'other');
    if (!REPORT_REASONS.includes(reason)) return json(res, 422, { ok: false, error: 'Reasons are illegal, harassment, spam, or other.' });
    const col = (store.columns || []).find((c) => c.id === columnId);
    if (!col || col.status !== 'public') return json(res, 404, { ok: false, error: 'No such piece stands here.' });
    if (col.trollId && col.trollId === t.id) return json(res, 403, { ok: false, error: 'Report another’s words, not your own.' });
    if (col.reports.find((r) => r.trollId === t.id)) return json(res, 409, { ok: false, error: 'You have already reported this.' });
    col.reports.push({ trollId: t.id, reason, at: new Date().toISOString() });
    let held = false;
    if (col.reports.length >= REPORT_HOLD_THRESHOLD) { col.status = 'held'; held = true; }
    saveStore(ctx, store);
    return json(res, 200, { ok: true, held });
  }

  /* The Table rules on a held column. The words are kept apart on
     purpose: PLACE is for a piece that has never stood in public
     (a mask piece, born held); RESTORE is for a piece that stood and
     was held by reports (its reports are cleared as it returns);
     REJECT ends any piece that is not already rejected, finally,
     and attributed. Using one word for the other's case is refused
     with the right word named in plain words. */
  async function keeperDecideColumn(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const { store, approver } = k;
    if (!Array.isArray(store.columns)) store.columns = [];
    const col = store.columns.find((c) => c.id === String(data.columnId || ''));
    if (!col) return json(res, 404, { ok: false, error: 'No such piece.' });
    const action = String(data.action || '');
    if (action !== 'place' && action !== 'restore' && action !== 'reject') return json(res, 422, { ok: false, error: 'Actions are place, restore, reject.' });
    const at = new Date().toISOString();
    if (action === 'place') {
      if (col.status === 'rejected') return json(res, 409, { ok: false, error: 'Rejected is final.' });
      if (col.status === 'public') return json(res, 409, { ok: false, error: 'That piece already stands in public.' });
      if (col.wasPublic) return json(res, 409, { ok: false, error: 'That piece stood in public and was held by reports — restore is the word.' });
      col.status = 'public'; col.placedBy = approver; col.placedAt = at;
    } else if (action === 'restore') {
      if (col.status === 'rejected') return json(res, 409, { ok: false, error: 'Rejected is final.' });
      if (col.status !== 'held') return json(res, 409, { ok: false, error: 'Only a held piece can be restored.' });
      if (!col.wasPublic) return json(res, 409, { ok: false, error: 'That piece has never stood in public — place is the word.' });
      col.status = 'public'; col.reports = [];
    } else { // reject
      if (col.status === 'rejected') return json(res, 409, { ok: false, error: 'Rejected is final.' });
      col.status = 'rejected'; col.rejectedBy = approver; col.rejectedAt = at;
    }
    saveStore(ctx, store);
    return json(res, 200, { ok: true, column: columnOwnView(col) });
  }

  /* The maker's strings, set by the maker alone. An empty field clears
     that string. Loose shape checks only — the strings are pointers to
     wallets this house does not run and cannot verify. */
  async function setTips(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key. Claim a name at the Troll Gate.' });
    if (tooFast('tips:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const tips = {};
    for (const k of Object.keys(TIP_RULES)) {
      const v = String(data[k] == null ? '' : data[k]).trim();
      if (!v) continue; // absent or empty clears the string
      const rule = TIP_RULES[k];
      if (v.length > rule.max || !rule.ok(v)) return json(res, 422, { ok: false, error: rule.error });
      tips[k] = v;
    }
    t.tips = tips; t.updatedAt = new Date().toISOString();
    saveStore(ctx, store);
    return json(res, 200, { ok: true, tips: tipsOf(t) });
  }

  /* The showcase: what the founders hung, sorted by kind — video climbs
     the Ivy, audio sounds in the Harp. Same gate as the Plaza/Commons
     (a placement by knight or dame), no new road in, no ranking: the
     newest hang first, as everywhere in this house. */
  function showcase(res, kind) {
    const store = loadStore(ctx);
    const posts = store.posts
      .filter((p) => p.status === 'visible' && p.placements && (p.placements.plaza || p.placements.commons) && p.mediaId)
      .filter((p) => { const m = store.media.find((x) => x.id === p.mediaId); return m && MEDIA_KIND[m.mime] === kind; })
      .slice(-100).reverse()
      .map((p) => {
        const pl = p.placements.plaza || p.placements.commons;
        return { ...postView(store, p), placedBy: pl.by, placedAt: pl.at };
      });
    return json(res, 200, { ok: true, kind, posts });
  }

  /* The offering itself, once the author is known: declared mime and
     magic bytes must agree, the caps and the pouch are the settlement's,
     and the piece rests in the media store under the author's id.
     Returns {code, body} instead of writing the answer, so a caller
     (the mayfly road) can fold its own fields into the 201; the thin
     wrappers below write it, and the account road's outward answers
     stay exactly what they were. */
  async function takeMedia(req, res, store, authorId) {
    const declared = String(req.headers['content-type'] || '').split(';')[0].trim().toLowerCase();
    const kind = MEDIA_KIND[declared];
    if (!kind) return { code: 415, body: { ok: false, error: 'That kind of offering is not taken. Audio: mp3, m4a, ogg, wav. Video: mp4, webm.' } };
    let buf;
    try { buf = await readRawBody(req, VIDEO_MAX_BYTES); }
    catch { return { code: 413, body: { ok: false, error: 'Too large. Video is capped at 9 MB, audio at 3 MB.', quota: quotaFor(store, authorId) } }; }
    const cap = kind === 'audio' ? AUDIO_MAX_BYTES : VIDEO_MAX_BYTES;
    if (buf.length > cap) return { code: 413, body: { ok: false, error: kind === 'audio' ? 'Audio is capped at 3 MB.' : 'Video is capped at 9 MB.', quota: quotaFor(store, authorId) } };
    if (buf.length === 0) return { code: 422, body: { ok: false, error: 'An empty offering.' } };
    const quota = quotaFor(store, authorId);
    if (quota.mediaBytes + buf.length > MEDIA_TOTAL_MAX) {
      return { code: 413, body: { ok: false, error: 'Your store under the bridge is full — 33 MB is all a troll holds. The offering was not taken.', quota } };
    }
    const sniffed = sniffMedia(buf);
    const agrees = sniffed === declared || (sniffed === 'mp4-family' && (declared === 'audio/mp4' || declared === 'video/mp4'));
    if (!agrees) return { code: 415, body: { ok: false, error: 'The offering is not what it claims to be.' } };
    const id = crypto.randomUUID();
    fs.mkdirSync(mediaDir(ctx), { recursive: true });
    const file = path.join(mediaDir(ctx), `${id}.${MEDIA_EXT[declared]}`);
    fs.writeFileSync(file, buf, { mode: 0o600 });
    const durationSec = await probeDuration(file);
    store.media.push({ id, trollId: authorId, mime: declared, size: buf.length, durationSec, createdAt: new Date().toISOString(), postId: null });
    saveStore(ctx, store);
    return { code: 201, body: { ok: true, id, mime: declared, kind, size: buf.length, durationSec } };
  }

  async function mediaUpload(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    const r = await takeMedia(req, res, store, t.id);
    return json(res, r.code, r.body);
  }

  /* The mayfly media road: the same offering, under a mask. A device
     that already wears a mask brings its key; a device with no key
     names a mask in the query and one is minted for it, the key
     riding back in this one 201 beside the offering's own answer. */
  async function mayflyMedia(req, res, url) {
    const store = loadStore(ctx);
    const bearer = (req.headers.authorization || '').startsWith('Bearer ') ? req.headers.authorization.slice(7).trim() : '';
    let mask = null; let key = null;
    if (bearer) {
      mask = maskFromReq(ctx, store, req);
      if (!mask) return json(res, 401, { ok: false, error: 'That mask key is not known. This device may wear a new mask.' });
    } else {
      // No ip rides this road's signature; the corner is read from
      // the request the same way the server reads it for its routes.
      const ip = (req.headers['x-forwarded-for'] || (req.socket && req.socket.remoteAddress) || 'unknown').toString().split(',')[0].trim();
      const m = mintMask(ctx, store, ip, url.searchParams.get('name') || '');
      if (m.error) return json(res, m.code, { ok: false, error: m.error });
      mask = m.mask; key = m.key;
    }
    const r = await takeMedia(req, res, store, mask.id);
    const body = r.code === 201 && key ? { ...r.body, maskKey: key, mask: { name: mask.name } } : r.body;
    return json(res, r.code, body);
  }

  function mediaServe(req, res, url) {
    const store = loadStore(ctx);
    const m = store.media.find((x) => x.id === url.searchParams.get('id'));
    if (!m || !m.postId) { res.writeHead(404); return res.end('Not found'); }
    const post = store.posts.find((p) => p.id === m.postId);
    // Public: only while the post stands visible. A keeper session may view
    // a held or rejected post's offering — the queue must be able to judge
    // what it cannot show the world.
    const keeper = keeperFromReq(ctx, store, req);
    if (!post || (post.status !== 'visible' && !keeper)) { res.writeHead(404); return res.end('Not found'); }
    let buf;
    try { buf = fs.readFileSync(path.join(mediaDir(ctx), `${m.id}.${MEDIA_EXT[m.mime]}`)); } catch { res.writeHead(404); return res.end('Not found'); }
    res.writeHead(200, { 'Content-Type': m.mime, 'Content-Length': buf.length, 'Cache-Control': 'public, max-age=3600', 'X-Content-Type-Options': 'nosniff', 'Content-Disposition': 'inline' });
    return res.end(buf);
  }

  async function createPost(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    if (tooFast('post:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const quota = quotaFor(store, t.id);
    if (quota.postsLeft <= 0) return json(res, 429, { ok: false, error: 'Three posts a day under the bridge — the rope is spent. It rewinds by morning.', quota });
    const text = String(data.text || '').trim();
    if (text.length > POST_TEXT_MAX) return json(res, 422, { ok: false, error: `Keep it under ${POST_TEXT_MAX} characters.` });
    let media = null;
    if (data.mediaId) {
      media = store.media.find((x) => x.id === String(data.mediaId));
      if (!media || media.trollId !== t.id || media.postId) return json(res, 422, { ok: false, error: 'That offering is not yours to post.' });
    }
    if (!text && !media) return json(res, 422, { ok: false, error: 'Say something, or bring an offering.' });
    /* A post may be offered to a board (▦). It joins the board only
       when the Table places it there — until then it is a post like
       any other, standing on the troll board. */
    let board = null;
    if (data.boardId) {
      const bs = loadBoards(ctx);
      board = bs.boards.find((b) => b.id === String(data.boardId)) || null;
      if (!boardStands(board)) return json(res, 422, { ok: false, error: 'That board does not stand open.' });
    }
    const post = {
      id: crypto.randomUUID(), trollId: t.id, name: t.name, // the name is frozen on the post, as in the old room
      text, mediaId: media ? media.id : null, createdAt: new Date().toISOString(),
      status: 'visible', marks: [], reports: [], placements: { plaza: null, commons: null, board: null }, rejectedBy: null, rejectedAt: null,
      boardId: board ? board.id : null,
    };
    /* A name-only account has proved nothing but a name, so its words
       are born held, as a mask's are: the page promises the Table
       reads them first. */
    if (t.byName) Object.assign(post, { status: 'held', wasPublic: false });
    store.posts.push(post);
    if (media) media.postId = post.id;
    saveStore(ctx, store);
    return json(res, 201, { ok: true, held: post.status === 'held', post: postView(store, post) });
  }

  /* ---------- the mayfly road: post first, under a mask ---------- */
  /* A stranger posts FIRST: with no key, naming a mask mints one and
     the key rides back in this one answer; with a key, the device
     speaks as the mask it already wears. Either way the post is born
     HELD — it has never stood in public (wasPublic false) — and only
     the Table's word 'place' stands it. Every other limit is the
     account road's own: the same pace, the same rope of three posts
     a day, the same words about offerings and boards. */
  async function mayflyPost(req, res, ip) {
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const store = loadStore(ctx);
    const bearer = (req.headers.authorization || '').startsWith('Bearer ') ? req.headers.authorization.slice(7).trim() : '';
    let mask = null; let key = null; let minted = false;
    if (bearer) {
      mask = maskFromReq(ctx, store, req);
      if (!mask) return json(res, 401, { ok: false, error: 'That mask key is not known. This device may wear a new mask.' });
      if (data.name != null && String(data.name).trim().toLowerCase() !== mask.name.toLowerCase()) {
        return json(res, 409, { ok: false, error: `This device already wears the mask ${mask.name}.` });
      }
    } else {
      const m = mintMask(ctx, store, ip, data.name);
      if (m.error) return json(res, m.code, { ok: false, error: m.error });
      mask = m.mask; key = m.key; minted = true;
    }
    if (tooFast('mayflypost:' + mask.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    const quota = quotaFor(store, mask.id);
    if (quota.postsLeft <= 0) return json(res, 429, { ok: false, error: 'Three posts a day under the bridge — the rope is spent. It rewinds by morning.', quota });
    const text = String(data.text || '').trim();
    if (text.length > POST_TEXT_MAX) return json(res, 422, { ok: false, error: `Keep it under ${POST_TEXT_MAX} characters.` });
    let media = null;
    if (data.mediaId) {
      media = store.media.find((x) => x.id === String(data.mediaId));
      if (!media || media.trollId !== mask.id || media.postId) return json(res, 422, { ok: false, error: 'That offering is not yours to post.' });
    }
    if (!text && !media) return json(res, 422, { ok: false, error: 'Say something, or bring an offering.' });
    let board = null;
    if (data.boardId) {
      const bs = loadBoards(ctx);
      board = bs.boards.find((b) => b.id === String(data.boardId)) || null;
      if (!boardStands(board)) return json(res, 422, { ok: false, error: 'That board does not stand open.' });
    }
    const post = {
      id: crypto.randomUUID(), trollId: mask.id, name: mask.name, // the mask is frozen on the post, as a troll's name is
      text, mediaId: media ? media.id : null, createdAt: new Date().toISOString(),
      status: 'held', wasPublic: false, maskBorn: true, marks: [], reports: [], placements: { plaza: null, commons: null, board: null }, rejectedBy: null, rejectedAt: null,
      boardId: board ? board.id : null,
    };
    store.posts.push(post);
    if (media) media.postId = post.id;
    saveStore(ctx, store);
    return json(res, 201, {
      ok: true, mask: { name: mask.name }, quota: quotaFor(store, mask.id),
      post: {
        ...postView(store, post),
        status: post.status, placements: post.placements, rejectedBy: post.rejectedBy, rejectedAt: post.rejectedAt,
      },
      ...(minted ? { maskKey: key } : {}),
    });
  }

  /* The mask's own wall: its posts in every state, its standing, its
     rope — the myPosts discipline, for a device-held key. No key, no
     wall: a mask has no other door. */
  function mayflyMine(req, res) {
    const store = loadStore(ctx);
    const mask = maskFromReq(ctx, store, req);
    if (!mask) return json(res, 401, { ok: false, error: 'No mask key.' });
    const posts = store.posts.filter((p) => p.trollId === mask.id).slice(-100).reverse()
      .map((p) => ({
        ...postView(store, p),
        status: p.status,
        placements: p.placements || { plaza: null, commons: null, board: null },
        rejectedBy: p.rejectedBy || null, rejectedAt: p.rejectedAt || null,
      }));
    return json(res, 200, { ok: true, name: mask.name, reputation: reputationFor(store, mask.id), quota: quotaFor(store, mask.id), posts });
  }

  async function mark(req, res, postId) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    if (tooFast('mark:' + t.id, 99)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const kind = String(data.mark || '');
    if (!MARKS[kind]) return json(res, 422, { ok: false, error: 'Marks are blade, candle, or skull.' });
    const post = store.posts.find((p) => p.id === postId);
    if (!post || post.status !== 'visible') return json(res, 404, { ok: false, error: 'No such post.' });
    if (post.trollId === t.id) return json(res, 403, { ok: false, error: 'A troll does not mark their own words.' });
    const mine = post.marks.find((m) => m.trollId === t.id);
    if (mine) mine.mark = kind; else post.marks.push({ trollId: t.id, mark: kind, at: new Date().toISOString() });
    saveStore(ctx, store);
    return json(res, 200, { ok: true, post: postView(store, post) });
  }

  async function report(req, res, postId) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    if (tooFast('report:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const reason = String(data.reason || 'other');
    if (!REPORT_REASONS.includes(reason)) return json(res, 422, { ok: false, error: 'Reasons are illegal, harassment, spam, or other.' });
    const post = store.posts.find((p) => p.id === postId);
    if (!post || post.status !== 'visible') return json(res, 404, { ok: false, error: 'No such post.' });
    if (post.trollId === t.id) return json(res, 403, { ok: false, error: 'Report another’s words, not your own.' });
    if (post.reports.find((r) => r.trollId === t.id)) return json(res, 409, { ok: false, error: 'You have already reported this.' });
    post.reports.push({ trollId: t.id, reason, at: new Date().toISOString() });
    let held = false;
    if (post.reports.length >= REPORT_HOLD_THRESHOLD) { post.status = 'held'; held = true; }
    saveStore(ctx, store);
    return json(res, 200, { ok: true, held });
  }

  async function apply(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    if (t.granted) return json(res, 409, { ok: false, error: 'The door already opens for you.' });
    const rep = reputationFor(store, t.id);
    if (!isPromoted(rep)) return json(res, 403, { ok: false, error: `Only a troll of standing may knock. Standing is ${PROMOTION_THRESHOLD}; yours is ${rep}.` });
    const open = store.applications.find((a) => a.trollId === t.id && a.status === 'open');
    if (open) return json(res, 409, { ok: false, error: 'Your knock is already before the founders.' });
    const lastDecline = store.applications.filter((a) => a.trollId === t.id && a.status === 'declined').sort((a, b) => b.decidedAt.localeCompare(a.decidedAt))[0];
    if (lastDecline && rep < lastDecline.repAtDecision + REAPPLY_GROWTH) {
      return json(res, 403, { ok: false, error: `You were declined. Earn ${REAPPLY_GROWTH} more standing before you knock again (yours is ${rep}, the bar is ${lastDecline.repAtDecision + REAPPLY_GROWTH}).` });
    }
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const answer = String(data.answer || '').trim();
    if (answer.length < 1 || answer.length > ANSWER_MAX) return json(res, 422, { ok: false, error: `Answer the question in 1–${ANSWER_MAX} characters.` });
    const app = { id: crypto.randomUUID(), trollId: t.id, name: t.name, question: 'Why do you knock?', answer, createdAt: new Date().toISOString(), status: 'open', decidedBy: null, decidedAt: null, repAtApply: rep, repAtDecision: null };
    store.applications.push(app);
    saveStore(ctx, store);
    return json(res, 201, { ok: true, application: { id: app.id, status: 'open' } });
  }

  /* ---------- troll boards: petitions, the hosted, the sky ---------- */
  /* A petition is not a post: it is written in the boards store and
     never counted by quotaFor — the rope is for posts alone. */
  async function proposeBoard(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    if (tooFast('boardpropose:' + t.id, 33)) return json(res, 429, { ok: false, error: 'Slow down a moment.' });
    const rep = reputationFor(store, t.id);
    if (rep < BOARD_PROPOSE_STANDING) {
      return json(res, 403, { ok: false, error: `A troll needs standing ${BOARD_PROPOSE_STANDING} to petition for a board; yours is ${rep}.`, reputation: rep });
    }
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const tv = validBoardTitle(data.title);
    if (tv.error) return json(res, 422, { ok: false, error: tv.error });
    const about = String(data.about || '').trim();
    if (about.length > BOARD_ABOUT_MAX) return json(res, 422, { ok: false, error: `Say what the board is for in ${BOARD_ABOUT_MAX} characters at most.` });
    const bs = loadBoards(ctx);
    if (bs.proposals.some((p) => p.trollId === t.id && p.status === 'open')) {
      return json(res, 409, { ok: false, error: 'One petition at a time — yours is already before the Table.' });
    }
    const prop = {
      id: crypto.randomUUID(), trollId: t.id, name: t.name, // the mask is frozen on the petition
      title: tv.title, about, createdAt: new Date().toISOString(),
      status: 'open', decidedBy: null, decidedAt: null, boardId: null,
    };
    bs.proposals.push(prop);
    saveBoards(ctx, bs);
    return json(res, 201, { ok: true, proposal: proposalView(prop) });
  }

  function myBoards(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    const bs = loadBoards(ctx);
    const proposals = bs.proposals.filter((p) => p.trollId === t.id).slice().reverse().map(proposalView);
    const hosted = bs.boards.filter((b) => b.hostId === t.id).slice().reverse().map((b) => boardView(store, b));
    return json(res, 200, { ok: true, reputation: reputationFor(store, t.id), canPropose: reputationFor(store, t.id) >= BOARD_PROPOSE_STANDING, proposals, hosted });
  }

  /* The public shelf: boards that stand (open or live), newest first.
     Petitions and the fallen are not shown — the fallen are a record
     for the Table, not a sight for the road. */
  function boardsList(res) {
    const store = loadStore(ctx);
    const bs = loadBoards(ctx);
    const boards = bs.boards.filter(boardStands).slice().reverse().map((b) => boardView(store, b));
    return json(res, 200, { ok: true, boards });
  }

  function boardPosts(res, url) {
    const store = loadStore(ctx);
    const bs = loadBoards(ctx);
    const b = bs.boards.find((x) => x.id === url.searchParams.get('id'));
    if (!boardStands(b)) { return json(res, 404, { ok: false, error: 'No such board stands.' }); }
    const posts = store.posts
      .filter((p) => p.boardId === b.id && p.status === 'visible' && p.placements && p.placements.board)
      .slice(-100).reverse()
      .map((p) => ({ ...postView(store, p), placedBy: p.placements.board.by, placedAt: p.placements.board.at }));
    return json(res, 200, { ok: true, board: boardView(store, b), posts });
  }

  /* The Table rules on a petition: 'open' raises the board (the
     petitioner hosts it); 'decline' lets the petition fall — the
     troll may petition again once no petition stands open. */
  async function keeperDecideBoardProposal(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const { store, approver } = k;
    const bs = loadBoards(ctx);
    const prop = bs.proposals.find((p) => p.id === String(data.proposalId || ''));
    if (!prop) return json(res, 404, { ok: false, error: 'No such petition.' });
    if (prop.status !== 'open') return json(res, 409, { ok: false, error: 'That petition is already ruled.' });
    const action = String(data.action || '');
    if (action !== 'open' && action !== 'decline') return json(res, 422, { ok: false, error: 'Actions are open, decline.' });
    const at = new Date().toISOString();
    let board = null;
    if (action === 'open') {
      board = {
        id: crypto.randomUUID(), proposalId: prop.id, hostId: prop.trollId, hostName: prop.name,
        title: prop.title, about: prop.about, status: 'open',
        streak: 0, placedCount: 0, removals: 0, honorDealt: false,
        openedAt: at, openedBy: approver, liveAt: null, fallenAt: null, fallenBy: null,
      };
      bs.boards.push(board);
      prop.status = 'opened'; prop.boardId = board.id;
    } else {
      prop.status = 'declined';
    }
    prop.decidedBy = approver; prop.decidedAt = at;
    saveBoards(ctx, bs);
    return json(res, 200, { ok: true, proposal: proposalView(prop), board: board ? boardView(store, board) : null });
  }

  /* The troll's one look at their claim. Shown ONCE: the reveal
     recomputes the token from the stored payload and the bridge
     word, marks the record revealed, and never shows it again —
     the same discipline as the member invite code in the app. */
  async function claimReveal(req, res) {
    const store = loadStore(ctx);
    const t = trollFromReq(ctx, store, req);
    if (!t) return json(res, 401, { ok: false, error: 'No troll key.' });
    const claims = loadClaims(ctx);
    const c = latestClaimFor(claims, t.id);
    if (!c) return json(res, 404, { ok: false, error: 'No claim waits for you.' });
    if (c.status === 'revoked') return json(res, 409, { ok: false, error: 'That claim was taken back by the Table.' });
    if (c.status === 'redeemed') return json(res, 409, { ok: false, error: 'That claim has already opened its door.' });
    if (c.revealedAt) return json(res, 409, { ok: false, error: 'The claim is shown once. It was shown.' });
    if (Date.parse(c.expiresAt) <= Date.now()) return json(res, 422, { ok: false, error: 'That claim has faded — its days are spent. The Table must grant again.' });
    if (!ctx.bridgeSecret) return json(res, 503, { ok: false, error: 'The bridge word is gone from this house; the founder must set it again.' });
    c.revealedAt = new Date().toISOString();
    saveClaims(ctx, claims);
    return json(res, 200, { ok: true, claim: claimToken(ctx, c.payloadJson), expiresAt: c.expiresAt });
  }

  /* ---------- the founders' queue (knight + dame only, attributed) ---------- */
  async function keeperAuth(req, res, ip) {
    if (ctx.rateLimited(ip, 'keepers')) return json(res, 429, { ok: false, error: 'Too many attempts.' });
    if (!ctx.keeperHashes.knight && !ctx.keeperHashes.dame) return json(res, 404, { ok: false, error: 'Not found.' });
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const h = ctx.hash(String(data.key || ''));
    const approver = ctx.keeperHashes.knight && h === ctx.keeperHashes.knight ? 'knight'
      : ctx.keeperHashes.dame && h === ctx.keeperHashes.dame ? 'dame' : null;
    if (!approver) return json(res, 401, { ok: false, error: 'That word opens nothing.' });
    const token = ctx.newToken();
    const store = loadStore(ctx);
    store.keeperSessions = store.keeperSessions.filter((s) => s.expiresAt > Date.now());
    store.keeperSessions.push({ tokenHash: ctx.hash(token), approver, createdAt: Date.now(), expiresAt: Date.now() + KEEPER_SESSION_MS });
    saveStore(ctx, store);
    ctx.setKeeperCookie(res, token);
    return json(res, 200, { ok: true, approver });
  }
  function needKeeper(req, res) {
    const store = loadStore(ctx);
    const approver = keeperFromReq(ctx, store, req);
    if (!approver) { json(res, 401, { ok: false, error: 'Keepers only.' }); return null; }
    return { store, approver };
  }
  function keeperQueue(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    const { store } = k;
    const bs = loadBoards(ctx);
    const posts = store.posts.filter((p) => p.status !== 'rejected').slice().reverse().map((p) => {
      const itsBoard = p.boardId ? bs.boards.find((b) => b.id === p.boardId) : null;
      return {
        ...postView(store, p), status: p.status,
        // wasPublic is false only for a post born held that has never
        // stood (a mayfly mask post); older posts carry no such field
        // and read as having stood, exactly as they always have.
        wasPublic: (p.wasPublic === false ? false : true), maskBorn: Boolean(p.maskBorn),
        reports: (p.reports || []).map((r) => ({ reason: r.reason, at: r.at })),
        placements: p.placements,
        boardTitle: itsBoard ? itsBoard.title : null, boardStatus: itsBoard ? itsBoard.status : null,
      };
    });
    const boardProposals = bs.proposals.slice().reverse().map((p) => ({
      ...proposalView(p), authorRep: reputationFor(store, p.trollId),
    }));
    const boards = bs.boards.slice().reverse().map((b) => boardView(store, b));
    const applications = store.applications.slice().reverse().map((a) => ({
      id: a.id, name: a.name, question: a.question, answer: a.answer, createdAt: a.createdAt,
      status: a.status, decidedBy: a.decidedBy, decidedAt: a.decidedAt, repAtApply: a.repAtApply,
      authorRep: reputationFor(store, a.trollId),
    }));
    const meetReports = (store.meetReports || []).slice().reverse().map((r) => ({
      id: r.id, kind: 'meet', reporterName: r.reporterName, subjectName: r.subjectName,
      reason: r.reason, threadId: r.threadId || null, excerpt: r.excerpt || '',
      createdAt: r.createdAt, status: r.status, decidedBy: r.decidedBy, decidedAt: r.decidedAt,
    }));
    const claims = loadClaims(ctx).claims.slice().reverse().slice(0, 50).map((c) => ({
      id: c.id, mask: c.mask, standing: c.standing, by: c.by,
      status: c.status, mintedAt: c.mintedAt, expiresAt: c.expiresAt, revealed: Boolean(c.revealedAt),
    }));
    const shopListings = [];
    for (const t of store.trolls) {
      if (!t.shop) continue;
      for (const l of t.shop.listings || []) {
        if ((l.state || 'held') === 'held') shopListings.push({ trollId: t.id, mask: t.name, sign: t.shop.sign, listing: listingOwnView(l) });
      }
    }
    const pulseAnnouncements = loadPulse(ctx).announcements.filter((a) => (a.state || 'held') === 'held').slice().reverse().map(announcementOwnView);
    /* The Herald chamber: held columns only — mask pieces born held
       (wasPublic false: the Table's word is place) and public pieces
       held by reports (wasPublic true: the word is restore). */
    const columns = (store.columns || []).filter((c) => c.status === 'held').slice().reverse().map((c) => ({
      ...columnView(c), status: c.status, wasPublic: Boolean(c.wasPublic),
      reportsCount: (c.reports || []).length,
      reports: (c.reports || []).map((r) => ({ reason: r.reason, at: r.at })),
    }));
    return json(res, 200, { ok: true, approver: k.approver, posts, applications, meetReports, claims, boardProposals, boards, shopListings, pulseAnnouncements, columns });
  }
  /* The Table rules on a held shop listing: place sets it on the
     public shelf; refuse keeps it from ever appearing. Either act
     is attributed on the listing itself. A listing that is not
     held has already been ruled — deciding it again is a 409. */
  async function keeperDecideShop(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const { store, approver } = k;
    const troll = store.trolls.find((t) => t.id === String(data.trollId || ''));
    if (!troll || !troll.shop) return json(res, 404, { ok: false, error: 'No such shop.' });
    const listing = (troll.shop.listings || []).find((l) => l.id === String(data.listingId || ''));
    if (!listing) return json(res, 404, { ok: false, error: 'No such listing.' });
    if ((listing.state || 'held') !== 'held') return json(res, 409, { ok: false, error: 'That listing is not waiting — the Table has already ruled on it.' });
    const action = String(data.action || '');
    if (action !== 'place' && action !== 'refuse') return json(res, 422, { ok: false, error: 'Actions are place, refuse.' });
    const at = new Date().toISOString();
    if (action === 'place') { listing.state = 'placed'; listing.placedBy = approver; listing.placedAt = at; listing.refusedBy = null; listing.refusedAt = null; }
    else { listing.state = 'refused'; listing.refusedBy = approver; listing.refusedAt = at; listing.placedBy = null; listing.placedAt = null; }
    troll.updatedAt = at;
    saveStore(ctx, store);
    return json(res, 200, { ok: true, trollId: troll.id, mask: troll.name, sign: troll.shop.sign, listing: listingOwnView(listing) });
  }
  /* The Table rules on a held Pulse announcement, the same court,
     the same attribution, resting in the pulse store. */
  async function keeperDecidePulse(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const { approver } = k;
    const pulse = loadPulse(ctx);
    const a = pulse.announcements.find((x) => x.id === String(data.announcementId || ''));
    if (!a) return json(res, 404, { ok: false, error: 'No such announcement.' });
    if ((a.state || 'held') !== 'held') return json(res, 409, { ok: false, error: 'That announcement is not waiting — the Table has already ruled on it.' });
    const action = String(data.action || '');
    if (action !== 'place' && action !== 'refuse') return json(res, 422, { ok: false, error: 'Actions are place, refuse.' });
    const at = new Date().toISOString();
    if (action === 'place') { a.state = 'placed'; a.placedBy = approver; a.placedAt = at; a.refusedBy = null; a.refusedAt = null; }
    else { a.state = 'refused'; a.refusedBy = approver; a.refusedAt = at; a.placedBy = null; a.placedAt = null; }
    savePulse(ctx, pulse);
    return json(res, 200, { ok: true, announcement: announcementOwnView(a) });
  }
  /* The Table rules on a Meet report: 'seal' ends the thread and hides
     the mask; 'clear' lets the matter fall. The Meet effects themselves
     live in meet.js — ctx.courtDecide carries the seal across. */
  async function keeperDecideMeet(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const { store, approver } = k;
    const report = (store.meetReports || []).find((r) => r.id === String(data.reportId || ''));
    if (!report) return json(res, 404, { ok: false, error: 'No such report.' });
    if (report.status !== 'open') return json(res, 409, { ok: false, error: 'That matter is already ruled.' });
    const action = String(data.action || '');
    if (action !== 'seal' && action !== 'clear') return json(res, 422, { ok: false, error: 'Actions are seal, clear.' });
    report.status = action === 'seal' ? 'sealed' : 'cleared';
    report.decidedBy = approver; report.decidedAt = new Date().toISOString();
    saveStore(ctx, store);
    if (typeof ctx.courtDecide === 'function') ctx.courtDecide({ ...report, action });
    return json(res, 200, { ok: true, report: { id: report.id, status: report.status, decidedBy: approver } });
  }
  async function keeperDecide(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const { store, approver } = k;
    const post = store.posts.find((p) => p.id === String(data.postId || ''));
    if (!post) return json(res, 404, { ok: false, error: 'No such post.' });
    const action = String(data.action || '');
    const at = new Date().toISOString();
    let boardAfter = null;
    if (action === 'plaza' || action === 'commons') {
      if (post.status === 'held' && post.wasPublic === false) return json(res, 409, { ok: false, error: 'That post has not stood yet — place is the word.' });
      if (post.status === 'rejected') return json(res, 409, { ok: false, error: 'Rejected is final.' });
      post.placements[action] = { by: approver, at };
    } else if (action === 'board') {
      /* Placing a post on its board: the streak grows by one clean
         stone. At 33 in a row the board FLIES OPEN and the Table
         deals its host +3 honor, which stands while the board lives. */
      if (post.status === 'held' && post.wasPublic === false) return json(res, 409, { ok: false, error: 'That post has not stood yet — place is the word.' });
      if (post.status === 'rejected') return json(res, 409, { ok: false, error: 'Rejected is final.' });
      if (!post.boardId) return json(res, 422, { ok: false, error: 'That post was not offered to a board.' });
      if (post.placements.board) return json(res, 409, { ok: false, error: 'Already placed on its board.' });
      const bs = loadBoards(ctx);
      const b = bs.boards.find((x) => x.id === post.boardId);
      if (!boardStands(b)) return json(res, 409, { ok: false, error: 'That board does not stand open.' });
      post.placements.board = { by: approver, at };
      b.streak += 1; b.placedCount += 1;
      if (b.status === 'open' && b.streak >= BOARD_FLY_STREAK) {
        b.status = 'live'; b.liveAt = at;
        if (!b.honorDealt) {
          const host = store.trolls.find((t) => t.id === b.hostId);
          if (host) { host.honors = host.honors || []; host.honors.push({ amount: APPROVAL_WEIGHT, boardId: b.id, by: approver, at }); }
          b.honorDealt = true;
        }
      }
      saveBoards(ctx, bs);
      boardAfter = boardView(store, b);
    } else if (action === 'place') {
      /* PLACE is for a post that has never stood in public (a mayfly
         mask post, born held) — the columns' discipline, kept for
         posts: RESTORE is for a post that stood and was held by
         reports. Using one word for the other's case is refused with
         the right word named in plain words. The === false checks
         are exact on purpose: older posts carry no wasPublic field
         and must rule exactly as they always have. */
      if (post.status === 'rejected') return json(res, 409, { ok: false, error: 'Rejected is final.' });
      if (post.status === 'visible') return json(res, 409, { ok: false, error: 'That post already stands.' });
      if (post.wasPublic !== false) return json(res, 409, { ok: false, error: 'That post stood in public and was held by reports — restore is the word.' });
      post.status = 'visible'; post.stoodBy = approver; post.stoodAt = at;
    } else if (action === 'reject') {
      post.status = 'rejected'; post.rejectedBy = approver; post.rejectedAt = at; // gone from public; kept in the record
      /* Rejecting a post the Table had placed on a board is an UPHELD
         REMOVAL: the streak breaks, and at 3 the host falls — the
         board closes and its honor is struck from the host's record.
         Rejecting a post that was never placed touches no board. */
      if (post.boardId && post.placements && post.placements.board) {
        const bs = loadBoards(ctx);
        const b = bs.boards.find((x) => x.id === post.boardId);
        if (b && b.status !== 'fallen') {
          b.removals += 1; b.streak = 0;
          if (b.removals >= BOARD_FALL_REMOVALS) {
            b.status = 'fallen'; b.fallenAt = at; b.fallenBy = approver;
            const host = store.trolls.find((t) => t.id === b.hostId);
            if (host && host.honors) host.honors = host.honors.filter((h) => h.boardId !== b.id);
          }
          saveBoards(ctx, bs);
          boardAfter = boardView(store, b);
        }
      }
    } else if (action === 'restore') {
      if (post.status !== 'held') return json(res, 409, { ok: false, error: 'Only a held post can be restored.' });
      if (post.wasPublic === false) return json(res, 409, { ok: false, error: 'That post has never stood — place is the word.' });
      post.status = 'visible'; post.reports = [];
    } else return json(res, 422, { ok: false, error: 'Actions are plaza, commons, board, place, reject, restore.' });
    saveStore(ctx, store);
    return json(res, 200, { ok: true, post: { ...postView(store, post), status: post.status, placements: post.placements }, board: boardAfter });
  }
  async function keeperDecideApplication(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const { store, approver } = k;
    const app = store.applications.find((a) => a.id === String(data.applicationId || ''));
    if (!app) return json(res, 404, { ok: false, error: 'No such application.' });
    if (app.status !== 'open') return json(res, 409, { ok: false, error: 'That knock is already decided.' });
    const action = String(data.action || '');
    if (action !== 'grant' && action !== 'decline') return json(res, 422, { ok: false, error: 'Actions are grant, decline.' });
    app.status = action === 'grant' ? 'granted' : 'declined';
    app.decidedBy = approver; app.decidedAt = new Date().toISOString();
    app.repAtDecision = reputationFor(store, app.trollId);
    let claimId = null;
    if (action === 'grant') {
      const troll = store.trolls.find((t) => t.id === app.trollId);
      if (troll) troll.granted = { by: approver, at: app.decidedAt };
      // The member key itself is still NOT minted here — the founder
      // places it by hand through the member-invite path. What the
      // grant mints is the CLAIM (the Granted Bridge): a sealed note
      // the troll carries through the door, which the Core redeems
      // at activation and spends exactly once. Without the bridge
      // word on this house, no claim is minted and the old seam
      // stands, honestly.
      if (troll && ctx.bridgeSecret) {
        const claims = loadClaims(ctx);
        const record = mintClaim(ctx, claims, troll, app.repAtDecision, approver);
        saveClaims(ctx, claims);
        claimId = record.id;
      }
    }
    saveStore(ctx, store);
    return json(res, 200, { ok: true, application: { id: app.id, status: app.status, decidedBy: approver, claimId } });
  }

  /* WHO IS ASKING, for Tally (tally.js): one plain answer from the
     keys the request carries — nothing is ever read from a body.
       keeper — a knight or dame (the Round Table; the only approvers)
       troll  — a saved troll account (name + password)
       mask   — a mayfly mask: it may read, never vote or ask
       null   — a visitor
     `key` is the stable identity a vote is kept under. */
  function identify(req) {
    const store = loadStore(ctx);
    const approver = keeperFromReq(ctx, store, req);
    if (approver) return { kind: 'keeper', key: 'keeper:' + approver, name: approver };
    const t = trollFromReq(ctx, store, req);
    if (t) return { kind: 'troll', key: 'troll:' + t.id, name: t.name };
    const m = maskFromReq(ctx, store, req);
    if (m) return { kind: 'mask', key: 'mask:' + m.id, name: m.name };
    return null;
  }
  /* A placed post a poll may be attached to: 'plaza' or 'commons'. */
  function placedPostExists(surface, id) {
    if (surface !== 'plaza' && surface !== 'commons') return false;
    const store = loadStore(ctx);
    return store.posts.some((p) => p.id === id && p.status === 'visible' && p.placements && p.placements[surface]);
  }

  /* The words of a placed post, for Proof's "Check this" intake. */
  function placedPostText(surface, id) {
    if (surface !== 'plaza' && surface !== 'commons') return '';
    const store = loadStore(ctx);
    const p = store.posts.find((x) => x.id === id && x.status === 'visible' && x.placements && x.placements[surface]);
    return p ? String((p.title ? p.title + '. ' : '') + (p.body || '')).trim() : '';
  }

  /* The Table takes a claim back before it is spent. Enforcement
     is honest about its shape: the Core cannot hear this house, so
     a revoked claim dies here (no reveal; the troll sees ✕) and at
     the founder's hand — no invite is issued for a revoked grant,
     and without an invite the claim opens nothing. A claim the
     Core has already spent cannot be taken back, and need not be. */
  async function keeperClaimsRevoke(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const claims = loadClaims(ctx);
    const c = claims.claims.find((x) => x.id === String(data.claimId || ''));
    if (!c) return json(res, 404, { ok: false, error: 'No such claim.' });
    if (c.status !== 'minted') return json(res, 409, { ok: false, error: 'That claim can no longer be taken back.' });
    c.status = 'revoked'; c.revokedBy = k.approver; c.revokedAt = new Date().toISOString();
    saveClaims(ctx, claims);
    return json(res, 200, { ok: true, claim: claimView(c) });
  }
  /* The founder marks a claim redeemed after the Core's own ledger
     (`macksie-core accounts claims`) shows it spent. Bookkeeping
     only — the Core's spent set is the authority; this house's
     record follows it, never leads it. */
  async function keeperClaimsResolve(req, res) {
    const k = needKeeper(req, res); if (!k) return true;
    let data; try { data = JSON.parse(await ctx.readBody(req) || '{}'); } catch { return json(res, 400, { ok: false, error: 'That request could not be read.' }); }
    const claims = loadClaims(ctx);
    const c = claims.claims.find((x) => x.id === String(data.claimId || ''));
    if (!c) return json(res, 404, { ok: false, error: 'No such claim.' });
    if (c.status !== 'minted') return json(res, 409, { ok: false, error: 'That claim is already settled here.' });
    c.status = 'redeemed'; c.resolvedAt = new Date().toISOString(); c.resolvedBy = k.approver;
    saveClaims(ctx, claims);
    return json(res, 200, { ok: true, claim: claimView(c) });
  }

  return {
    signup, confirm, board, placed, myPosts, me, setTips, setIptv, setShop, shopsList, shopOne, announce, pulseList, pulseMine, showcase, mediaUpload, mediaServe, createPost, mayflyPost, mayflyMedia, mayflyMine, mark, report, apply,
    createColumn, heraldList, heraldMine, markColumn, reportColumn, keeperDecideColumn,
    login, setPassword, recover, resetPage, reset, mailInbox, mailRead, mailSend,
    claimReveal,
    proposeBoard, myBoards, boardsList, boardPosts, keeperDecideBoardProposal,
    keeperAuth, keeperQueue, keeperDecide, keeperDecideApplication, keeperDecideMeet, keeperDecideShop, keeperDecidePulse,
    keeperClaimsRevoke, keeperClaimsResolve,
    identify, placedPostExists, placedPostText,
  };
}

module.exports = {
  createHandlers, loadStore, saveStore, reputationFor, isPromoted, validTrollName, sniffMedia, probeDuration, tipsOf,
  trollFromReq, maskFromReq, MASK_MINT_PER_HOUR, hashPassword, verifyPassword, validPassword, mailNameFor, mailAddressFor, resolveMailbox, quotaFor,
  loadMail, saveMail, ensureMailNames,
  loadClaims, saveClaims, CLAIM_TTL_SECONDS,
  loadBoards, saveBoards, validBoardTitle, proposalView, boardView, boardStands,
  loadPulse, savePulse, validateShop, shopOf, shopPublicView, listingOwnView, listingPublicView, announcementView, announcementOwnView,
  columnView, columnOwnView, COLUMN_TITLE_MIN, COLUMN_TITLE_MAX, COLUMN_BODY_MIN, COLUMN_BODY_MAX, COLUMN_TROLL_PER_DAY, COLUMN_MASK_PER_HOUR,
  SHOP_SIGN_MAX, SHOP_LISTINGS_MAX, LISTING_ID_MAX, LISTING_TITLE_MAX, LISTING_WORDS_MAX, LISTING_KINDS, ANNOUNCE_TITLE_MAX, ANNOUNCE_WORDS_MAX,
  BOARD_PROPOSE_STANDING, BOARD_FLY_STREAK, BOARD_FALL_REMOVALS, BOARD_TITLE_MAX, BOARD_ABOUT_MAX,
  PROMOTION_THRESHOLD, APPROVAL_WEIGHT, MARK_WEIGHT, REPORT_HOLD_THRESHOLD, REAPPLY_GROWTH,
  POST_TEXT_MAX, ANSWER_MAX, AUDIO_MAX_BYTES, VIDEO_MAX_BYTES, MARKS, REPORT_REASONS,
  POSTS_PER_DAY, MEDIA_TOTAL_MAX, PASSWORD_MIN, MAIL_MSG_MAX, MAIL_BOX_MAX, MAIL_DOMAIN,
};
