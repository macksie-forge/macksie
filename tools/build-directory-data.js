'use strict';
/* BUILD THE DIRECTORY WEB PACK — from the Core's real business pack
   (biz-v*.mbk-biz.gz, BUSINESS-DIRECTORY.md) into the entrance's
   disk-seek web pack (see directory.js for the shape and why).

   Usage: node tools/build-directory-data.js <pack.gz> <out-dir>

   The compact record keeps exactly the fields a business page shows:
   name, category, address, place, postcode, phones, website, and the
   anchor word (in / near). Nothing is invented and nothing is added;
   records whose ID is not biz:US:FL:<seq> refuse the build, and the
   seqs must be contiguous — the ID-as-index law the reader rides. */
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');
const readline = require('node:readline');
const { normalize, tokensOf } = require('../directory.js');

async function main() {
  const [packPath, outDir] = process.argv.slice(2);
  if (!packPath || !outDir) { console.error('usage: build-directory-data.js <pack.gz> <out-dir>'); process.exit(2); }
  fs.mkdirSync(outDir, { recursive: true });
  const rl = readline.createInterface({ input: fs.createReadStream(packPath).pipe(zlib.createGunzip()) });
  let header = null;
  const records = []; // compact records, in file order
  for await (const line of rl) {
    if (!line.trim()) continue;
    const row = JSON.parse(line);
    if (!header) { header = row; continue; }
    if (row.r) continue; // retired stub: no page facts to shelve
    const m = /^biz:US:FL:(\d+)$/.exec(row.i || '');
    if (!m) throw new Error('unexpected business id: ' + row.i);
    const cat = row.bc && row.bc !== '(none)' ? row.bc.replace(/_/g, ' ')
      : (row.tx ? row.tx.replace(/_/g, ' ') : null);
    records.push({
      seq: Number(m[1]),
      rec: {
        i: row.i, n: row.n, c: cat,
        a: (row.addr && row.addr.freeform) || null,
        l: (row.addr && row.addr.locality) || null,
        z: (row.addr && row.addr.postcode) || null,
        p: Array.isArray(row.ph) ? row.ph.slice(0, 2) : [],
        w: Array.isArray(row.web) && row.web.length ? row.web[0] : null,
        m: (row.anchor && row.anchor.m) || null,
      },
    });
  }
  records.sort((a, b) => a.seq - b.seq);
  const firstSeq = records[0].seq;
  for (let i = 0; i < records.length; i++) {
    if (records[i].seq !== firstSeq + i) throw new Error('seqs are not contiguous at ' + records[i].seq);
  }
  // records.jsonl + offsets.bin
  const recPath = path.join(outDir, 'records.jsonl');
  const offPath = path.join(outDir, 'offsets.bin');
  const rf = fs.createWriteStream(recPath);
  const offsets = Buffer.alloc(records.length * 8);
  let pos = 0;
  for (let i = 0; i < records.length; i++) {
    const s = JSON.stringify(records[i].rec) + '\n';
    offsets.writeBigUInt64LE(BigInt(pos), i * 8);
    rf.write(s); pos += Buffer.byteLength(s);
  }
  await new Promise((r) => rf.end(r));
  fs.writeFileSync(offPath, offsets);
  // postings: token lists and place lists, each sorted by business name
  const byName = records.map((r, idx) => ({ idx, key: normalize(r.rec.n) + ' ' + r.rec.i }));
  const tokenMap = new Map(); const placeMap = new Map();
  for (const { idx } of byName) {
    const rec = records[idx].rec;
    for (const t of tokensOf(rec.n)) {
      if (!tokenMap.has(t)) tokenMap.set(t, []);
      tokenMap.get(t).push(idx);
    }
    const place = rec.l || '';
    if (place) {
      // The dataset prints the same town in several cases ("Crestview",
      // "CRESTVIEW", "crestview" — 2,582 + 3 + 2 records). Places are
      // grouped by their NORMALIZED name so one town is one place; the
      // display name is the variant the dataset prints most.
      const key = normalize(place);
      if (!placeMap.has(key)) placeMap.set(key, { list: [], variants: new Map() });
      const e = placeMap.get(key);
      e.list.push(idx);
      e.variants.set(place, (e.variants.get(place) || 0) + 1);
    }
  }
  const nameOrder = [...byName].sort((a, b) => a.key < b.key ? -1 : a.key > b.key ? 1 : 0)
    .map((x) => x.idx);
  const rank = new Array(records.length);
  nameOrder.forEach((idx, r) => { rank[idx] = r; });
  const sortByName = (list) => list.sort((a, b) => rank[a] - rank[b]);
  const postings = []; // uint32 record indexes, appended list by list
  const tokens = {};
  for (const t of [...tokenMap.keys()].sort()) {
    const list = sortByName(tokenMap.get(t));
    tokens[t] = [postings.length, list.length];
    postings.push(...list);
  }
  const places = [];
  for (const key of [...placeMap.keys()].sort()) {
    const e = placeMap.get(key);
    const list = sortByName(e.list);
    const name = [...e.variants.entries()].sort((a, b) => b[1] - a[1])[0][0];
    places.push({ name, count: list.length, at: postings.length, n: list.length });
    postings.push(...list);
  }
  const pb = Buffer.alloc(postings.length * 4);
  postings.forEach((v, i) => pb.writeUInt32LE(v, i * 4));
  fs.writeFileSync(path.join(outDir, 'postings.bin'), pb);
  fs.writeFileSync(path.join(outDir, 'tokens.json'), JSON.stringify(tokens));
  fs.writeFileSync(path.join(outDir, 'places.json'), JSON.stringify(places));
  const meta = {
    total: records.length, firstSeq, region: header.region || 'US-FL',
    pack: header.pack || header.pack_version, overtureRelease: header.overture_release,
    ingestedAt: header.ingest_date || header.ingested_at,
    attribution: typeof header.attribution === 'string' ? header.attribution
      : '© Overture Maps Foundation, places theme. Data from Meta, Microsoft, BrightQuery and other Overture sources, under CDLA Permissive 2.0; data from Foursquare under Apache 2.0; data from AllThePlaces under CC0 1.0. Place anchoring: Data © GeoNames contributors, CC BY 4.0.',
  };
  fs.writeFileSync(path.join(outDir, 'meta.json'), JSON.stringify(meta, null, 1));
  console.log('web pack built:', meta.total, 'businesses,', Object.keys(tokens).length, 'tokens,', places.length, 'places ->', outDir);
}
main().catch((e) => { console.error(e); process.exit(1); });
