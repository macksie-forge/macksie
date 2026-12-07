'use strict';
/* THE COMMONS DIRECTORY — the public web face of the business
   directory (BUSINESS-DIRECTORY.md). The directory itself is REAL in
   the home Core: Florida's 1,453,755 businesses from Overture Maps
   Places release 2026-11-18.0, each with its own page and a comment
   thread that opens on its first comment (members, in the app).

   How the data reaches this website, plainly: the Core's pack is
   176 MB gzipped and its records are members'-roads data on a home
   machine the OVH entrance cannot call. So a WEB PACK is generated
   from the real pack by tools/build-directory-data.js and shipped
   beside this server (directory-data/, or $MACKSIE_DIRECTORY_DIR):
     meta.json      — counts, region, release, attribution (the truth)
     records.jsonl  — one compact line per business, in ID order
     offsets.bin    — uint64 LE byte offset of each record line
     tokens.json    — name-token dictionary: {token:[postingsAt,count]}
     places.json    — [{name,count,at,n}] place postings, name-sorted
     postings.bin   — uint32 LE record indexes, name-sorted per list
   Business IDs are biz:US:FL:<seq> with seq contiguous, so an ID is
   an index: one seek reads one business. A search reads the rarest
   token's posting list and fetches only matching records — the whole
   directory is never loaded into memory. With no pack shelved, the
   roads answer 503 in plain words and the page says so: no fake
   search box, ever. */

const fs = require('node:fs');
const path = require('node:path');

const DEFAULT_DIR = path.join(__dirname, 'directory-data');
const MAX_LIMIT = 50;
const MAX_EXAMINE = 20000; // candidates examined per search (honest cap)

function normalize(s) {
  return String(s == null ? '' : s)
    .normalize('NFD').replace(/[̀-ͯ]/g, '')
    .toLowerCase().replace(/[^a-z0-9]+/g, ' ').trim();
}
function tokensOf(name) {
  return [...new Set(normalize(name).split(' ').filter((t) => t.length >= 2))];
}

function createDirectory(dir) {
  const root = dir || process.env.MACKSIE_DIRECTORY_DIR || DEFAULT_DIR;
  let meta = null, tokens = null, places = null;
  let recordsFh = null, offsetsFh = null, postingsFh = null;
  let ready = false, loadError = null;

  async function load() {
    if (ready || loadError) return ready;
    try {
      meta = JSON.parse(await fs.promises.readFile(path.join(root, 'meta.json'), 'utf8'));
      tokens = JSON.parse(await fs.promises.readFile(path.join(root, 'tokens.json'), 'utf8'));
      places = JSON.parse(await fs.promises.readFile(path.join(root, 'places.json'), 'utf8'));
      recordsFh = await fs.promises.open(path.join(root, 'records.jsonl'), 'r');
      offsetsFh = await fs.promises.open(path.join(root, 'offsets.bin'), 'r');
      postingsFh = await fs.promises.open(path.join(root, 'postings.bin'), 'r');
      ready = true;
    } catch (e) { loadError = e; }
    return ready;
  }

  async function recordAt(idx) {
    const ob = Buffer.alloc(8);
    await offsetsFh.read(ob, 0, 8, idx * 8);
    const off = Number(ob.readBigUInt64LE(0));
    const buf = Buffer.alloc(4096);
    const { bytesRead } = await recordsFh.read(buf, 0, buf.length, off);
    const line = buf.subarray(0, bytesRead).toString('utf8').split('\n')[0];
    return JSON.parse(line);
  }
  async function postings(at, count) {
    const buf = Buffer.alloc(count * 4);
    await postingsFh.read(buf, 0, buf.length, at * 4);
    const out = new Array(count);
    for (let i = 0; i < count; i++) out[i] = buf.readUInt32LE(i * 4);
    return out;
  }
  function pub(rec) {
    return {
      id: rec.i, name: rec.n,
      category: rec.c || null,
      address: rec.a || null, place: rec.l || null, postcode: rec.z || null,
      phones: rec.p || [], website: rec.w || null,
      anchor: rec.m || null, // "in" the place, or "near" it
    };
  }

  /* Search: name tokens (all must appear in the business name) and/or
     a place (the business's own locality, exactly as the dataset
     names it). Results ride the posting lists' name order. */
  async function search(q, place, limit, offset) {
    const lim = Math.min(MAX_LIMIT, Math.max(1, limit || 25));
    const off = Math.max(0, offset || 0);
    const qTokens = tokensOf(q || '');
    const placeNorm = normalize(place || '');
    let placeEntry = null;
    if (placeNorm) {
      placeEntry = places.find((p) => normalize(p.name) === placeNorm) || null;
      if (!placeEntry) return { total: 0, businesses: [], placeKnown: false };
    }
    let candidates;
    if (qTokens.length) {
      let rarest = null;
      for (const t of qTokens) {
        const e = tokens[t];
        if (!e) return { total: 0, businesses: [], placeKnown: true };
        if (!rarest || e[1] < rarest[1]) rarest = e;
      }
      candidates = await postings(rarest[0], Math.min(rarest[1], MAX_EXAMINE));
    } else if (placeEntry) {
      candidates = await postings(placeEntry.at, placeEntry.n);
    } else {
      return { error: 'empty' };
    }
    const placeSet = placeEntry && qTokens.length
      ? new Set(await postings(placeEntry.at, placeEntry.n)) : null;
    const matches = [];
    let total = 0;
    for (const idx of candidates) {
      if (placeSet && !placeSet.has(idx)) continue;
      const rec = await recordAt(idx);
      if (qTokens.length) {
        const nameTokens = new Set(tokensOf(rec.n));
        if (!qTokens.every((t) => nameTokens.has(t))) continue;
      }
      total += 1;
      if (total > off && matches.length < lim) matches.push(pub(rec));
    }
    return { total, businesses: matches, placeKnown: true };
  }

  return { load, search, recordAt, pub,
    get ready() { return ready; }, get meta() { return meta; },
    get places() { return places; } };
}

function createHandlers(ctx) {
  const { json } = ctx;
  const dir = ctx.directory || createDirectory(ctx.dir);
  const notShelved = (res) => json(res, 503, { ok: false, error: 'The directory is not shelved on this website yet.' });
  return {
    directory: dir,
    async coverage(req, res) {
      if (!await dir.load()) return notShelved(res);
      const m = dir.meta;
      return json(res, 200, { ok: true, total: m.total, region: m.region,
        pack: m.pack, overtureRelease: m.overtureRelease, ingestedAt: m.ingestedAt,
        attribution: m.attribution, places: dir.places.length });
    },
    async placesList(req, res) {
      if (!await dir.load()) return notShelved(res);
      return json(res, 200, { ok: true, places: dir.places.map((p) => ({ name: p.name, count: p.n })) });
    },
    async search(req, res, url) {
      if (!await dir.load()) return notShelved(res);
      const q = url.searchParams.get('q') || '';
      const place = url.searchParams.get('place') || '';
      const limit = Number(url.searchParams.get('limit') || 25);
      const offset = Number(url.searchParams.get('offset') || 0);
      const r = await dir.search(q, place, limit, offset);
      if (r.error === 'empty') return json(res, 422, { ok: false, error: 'Search for a business name, a place, or both.' });
      return json(res, 200, { ok: true, total: r.total, businesses: r.businesses,
        placeKnown: r.placeKnown !== false });
    },
    async business(req, res, id) {
      if (!await dir.load()) return notShelved(res);
      const m = /^biz:US:FL:(\d+)$/.exec(id || '');
      if (!m) return json(res, 404, { ok: false, error: 'No business stands under that name here.' });
      const idx = Number(m[1]) - dir.meta.firstSeq;
      if (idx < 0 || idx >= dir.meta.total) return json(res, 404, { ok: false, error: 'No business stands under that name here.' });
      const rec = await dir.recordAt(idx);
      if (!rec || rec.i !== id) return json(res, 404, { ok: false, error: 'No business stands under that name here.' });
      return json(res, 200, { ok: true, business: dir.pub(rec),
        source: 'Overture Maps Places, release ' + dir.meta.overtureRelease,
        comments: 'Members can comment on this business in the Macksie app. Its thread opens when the first comment is written.' });
    },
  };
}

module.exports = { createHandlers, createDirectory, normalize, tokensOf };
