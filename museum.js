'use strict';
/* THE PORCH MUSEUM — Teddy Quest slice 4, the entrance half
   (TEDDY-QUEST.md §6: "The website porch shows the public catalog as
   a museum anyone can wander").

   The museum shows ONLY what the home Core cleared. The Core pushes
   the whole public catalog as one snapshot to
   POST /internal/museum/publish under the bridge word (the accounts
   bridge secret, MACKSIE_BRIDGE_SECRET — the same word that seals
   the lives announces, compared constant-time exactly as lives.js
   compares it). The snapshot is the whole truth: a photo or specimen
   absent from the latest snapshot is gone from the museum — its
   photo road 404s and its card is not rendered. Nothing is ever
   added locally; there is no local write road but this one.

   The store is the house shape: data/museum.json (0600, tmp+rename)
   holding {catalog, photo_types: {key: content_type}, received_at},
   and the photo bytes as files under data/museum-photos/<key>.bin.
   A photo's key is a 64-hex string; its content type is image/jpeg
   or image/png — anything else is refused at the door, never
   guessed at later. Neither the bridge word nor any photo's bytes
   are ever printed by this module. */
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');

const KEY_RE = /^[0-9a-fA-F]{64}$/;
const PHOTO_TYPES = ['image/jpeg', 'image/png'];

function secretEqual(got, want) {
  if (!got || !want) return false;
  const a = Buffer.from(String(got), 'utf8'); const b = Buffer.from(String(want), 'utf8');
  return a.length === b.length && crypto.timingSafeEqual(a, b);
}

/* The defaults server.js overrides by injection: its own json writer,
   and a body reader with room for photographs (the shared readBody's
   16 KB cap is sized for forms, not for base64 pictures). */
function defaultJson(res, code, obj) {
  const b = JSON.stringify(obj);
  res.writeHead(code, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
  res.end(b);
}
function defaultReadBody(req) {
  return new Promise((resolve, reject) => {
    let s = ''; req.on('data', (c) => { s += c; if (s.length > 64 * 1024 * 1024) reject(new Error('too-large')); });
    req.on('end', () => resolve(s)); req.on('error', reject);
  });
}

/* ---------- the store ---------- */
function storeFile(ctx) { return path.join(ctx.dataDir, 'museum.json'); }
function photosDir(ctx) { return path.join(ctx.dataDir, 'museum-photos'); }
function photoFile(ctx, key) { return path.join(photosDir(ctx), key + '.bin'); }

function loadStore(ctx) {
  try {
    const s = JSON.parse(fs.readFileSync(storeFile(ctx), 'utf8'));
    if (s && s.catalog && Array.isArray(s.catalog.kinds) && s.photo_types && typeof s.photo_types === 'object') {
      return { catalog: s.catalog, photo_types: s.photo_types, received_at: s.received_at || null };
    }
  } catch {}
  return { catalog: { kinds: [] }, photo_types: {}, received_at: null };
}
function saveStore(ctx, store) {
  const tmp = storeFile(ctx) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(store, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, storeFile(ctx));
}

/* The publish shape, sworn: the catalog the Core promises, checked
   the way the Core sends it. Anything else is a 400, not a guess. */
function validatePublish(d) {
  if (!d || typeof d !== 'object' || Array.isArray(d)) return { error: 'That publish could not be read.' };
  const catalog = d.catalog;
  if (!catalog || typeof catalog !== 'object' || Array.isArray(catalog) || !Array.isArray(catalog.kinds)) {
    return { error: 'A publish needs a catalog whose kinds are a list.' };
  }
  for (const kind of catalog.kinds) {
    if (!kind || typeof kind !== 'object' || Array.isArray(kind)) return { error: 'Every kind must be a record.' };
    if (kind.specimens !== undefined && !Array.isArray(kind.specimens)) return { error: 'A kind’s specimens must be a list.' };
    for (const sp of kind.specimens || []) {
      if (!sp || typeof sp !== 'object' || Array.isArray(sp)) return { error: 'Every specimen must be a record.' };
      if (sp.photos !== undefined && (!Array.isArray(sp.photos) || sp.photos.some((k) => typeof k !== 'string' || !KEY_RE.test(k)))) {
        return { error: 'A specimen’s photographs must be named by their keys.' };
      }
      /* The made portrait (Teddy Quest §2) rides beside the
         photographs under the same key law: absent or null
         when no portrait stands, else its 64-hex key — its
         bytes ride the same photos list and the same road. */
      if (sp.portrait !== undefined && sp.portrait !== null && (typeof sp.portrait !== 'string' || !KEY_RE.test(sp.portrait))) {
        return { error: 'A specimen’s portrait must be named by its key.' };
      }
    }
  }
  const photos = d.photos === undefined ? [] : d.photos;
  if (!Array.isArray(photos)) return { error: 'The photographs must be a list.' };
  const seen = new Set();
  for (const p of photos) {
    if (!p || typeof p !== 'object' || Array.isArray(p)) return { error: 'Every photograph must be a record.' };
    if (typeof p.key !== 'string' || !KEY_RE.test(p.key)) return { error: 'A photograph needs its 64-hex key.' };
    if (!PHOTO_TYPES.includes(p.content_type)) return { error: 'A photograph is a JPEG or a PNG, nothing else.' };
    if (typeof p.data !== 'string' || !p.data) return { error: 'A photograph needs its bytes.' };
    if (seen.has(p.key)) return { error: 'A photograph may stand only once in a publish.' };
    seen.add(p.key);
  }
  return { catalog, photos };
}

function createMuseum(opts = {}) {
  const ctx = {
    dataDir: opts.dataDir,
    bridgeSecret: opts.bridgeSecret || '',
    now: opts.now || (() => Date.now()),
  };
  const json = opts.json || defaultJson;
  const readBody = opts.readBody || defaultReadBody;

  /* The Core's publish road: the bridge word, or nothing changes.
     The snapshot replaces the whole museum — photo files first,
     then the store, then every photo file the new snapshot no
     longer names is deleted, so what the Core withdrew is gone. */
  async function publish(req, res) {
    if (!secretEqual(req.headers['x-bridge-secret'], ctx.bridgeSecret)) {
      return json(res, 401, { ok: false, error: 'That word does not open this door.' });
    }
    let data;
    try { data = JSON.parse(await readBody(req) || '{}'); }
    catch { return json(res, 400, { ok: false, error: 'That publish could not be read.' }); }
    const v = validatePublish(data);
    if (v.error) return json(res, 400, { ok: false, error: v.error });

    fs.mkdirSync(photosDir(ctx), { recursive: true });
    const photoTypes = {};
    for (const p of v.photos) {
      fs.writeFileSync(photoFile(ctx, p.key), Buffer.from(p.data, 'base64'), { mode: 0o600 });
      photoTypes[p.key] = p.content_type;
    }
    const store = { catalog: v.catalog, photo_types: photoTypes, received_at: new Date(ctx.now()).toISOString() };
    saveStore(ctx, store);
    // The snapshot is the whole truth: files it no longer names go.
    for (const f of fs.readdirSync(photosDir(ctx))) {
      if (!f.endsWith('.bin')) continue;
      const key = f.slice(0, -4);
      if (!Object.prototype.hasOwnProperty.call(photoTypes, key)) {
        try { fs.unlinkSync(path.join(photosDir(ctx), f)); } catch {}
      }
    }
    return json(res, 200, { ok: true, kinds: v.catalog.kinds.length, photos: v.photos.length });
  }

  /* The catalog as data: the stored snapshot, or the honest empty
     {kinds: []} before any publish has landed. */
  function catalog(req, res) {
    const store = loadStore(ctx);
    return json(res, 200, { ok: true, catalog: store.catalog });
  }

  /* One cleared photograph, by its key: the exact bytes the Core
     sent, under the content type the Core named. Any key the store
     does not hold is a 404 — a withdrawn photo is gone. */
  function photo(req, res, key) {
    const store = loadStore(ctx);
    const type = typeof key === 'string' ? store.photo_types[key] : undefined;
    if (!type || !KEY_RE.test(key)) { res.writeHead(404); return res.end('Not found'); }
    let buf;
    try { buf = fs.readFileSync(photoFile(ctx, key)); }
    catch { res.writeHead(404); return res.end('Not found'); }
    res.writeHead(200, { 'Content-Type': type, 'Cache-Control': 'public, max-age=86400', 'X-Content-Type-Options': 'nosniff' });
    return res.end(buf);
  }

  return { publish, catalog, photo, loadStore, ctx };
}

function createHandlers(opts) {
  const museum = createMuseum(opts);
  return {
    publish: (req, res) => museum.publish(req, res),
    catalog: (req, res) => museum.catalog(req, res),
    photo: (req, res, key) => museum.photo(req, res, key),
    museum,
  };
}

module.exports = { createMuseum, createHandlers, validatePublish, secretEqual, loadStore, KEY_RE, PHOTO_TYPES };
