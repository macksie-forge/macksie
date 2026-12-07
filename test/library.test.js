'use strict';
/* THE KNIGHT'S LIBRARY — the founding shelf of free redistributable
   works (founder's direction 2026-11-28 ~20:10: free redistributable
   media "on the knight account"; "I want Macksie to be a place to
   learn").

   The 2026-10-22 lesson is enforced here as a test: never invent
   content in his name. Every row on the shelf must be a real work
   carrying BOTH a license named plainly AND the source URL where
   that license was read — a row without either cannot ship, and the
   source's host must be the source the row claims. Licenses are
   verified by a human at the source page (the `checked` date and
   the evidence sentence in `licenseNote`); this suite guards the
   shape so no unverified row can slip in later. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { spawn } = require('node:child_process');
const { SHELF } = require('../library.js');

let portSeq = 44910;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-library-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  Object.assign(env, extraEnv || {});
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  try {
    for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    await fn(base, dir);
  } finally { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
}

const ALLOWED_LICENSE = (s) => s === 'Public domain' || s === 'CC0 1.0' || /^CC-BY( |$)/.test(s);
const SOURCE_HOSTS = {
  'Project Gutenberg': ['www.gutenberg.org'],
  'LibriVox': ['librivox.org'],
  'Internet Archive': ['archive.org'],
  'Wikimedia Commons': ['commons.wikimedia.org'],
  'NASA': ['www.nasa.gov'],
};

test('library: every shelf row is a real work with a license and a source', () => {
  assert.ok(SHELF.length >= 12 && SHELF.length <= 200, `the shelf holds a real library, not a token row or an unbounded dump (holds ${SHELF.length})`);
  const ids = new Set();
  const kinds = { book: 0, audio: 0, film: 0 };
  for (const w of SHELF) {
    assert.ok(w.id && !ids.has(w.id), `unique id: ${w.id}`);
    ids.add(w.id);
    assert.ok(['book', 'audio', 'film'].includes(w.kind), `${w.id}: a known kind`);
    kinds[w.kind]++;
    assert.ok(w.title && w.title.length > 2, `${w.id}: a real title`);
    assert.ok(w.author && w.author.length > 2, `${w.id}: a named author`);
    assert.ok(Number.isInteger(w.year) && w.year > 1400 && w.year < 2000, `${w.id}: a plausible year`);
    assert.ok(w.license && ALLOWED_LICENSE(w.license), `${w.id}: license is public domain, CC0, or CC-BY (got "${w.license}")`);
    assert.ok(w.licenseNote && w.licenseNote.length > 20, `${w.id}: the license evidence sentence rides along`);
    assert.ok(w.checked && /^\d{4}-\d{2}-\d{2}$/.test(w.checked), `${w.id}: a checked date`);
    assert.ok(w.source && w.source.startsWith('https://'), `${w.id}: an https source`);
    assert.ok(w.sourceName && SOURCE_HOSTS[w.sourceName], `${w.id}: a known source (${w.sourceName})`);
    const host = new URL(w.source).hostname;
    assert.ok(SOURCE_HOSTS[w.sourceName].includes(host), `${w.id}: the link lives at the claimed source (${host} vs ${w.sourceName})`);
  }
  assert.ok(kinds.book >= 3 && kinds.audio >= 3 && kinds.film >= 3, `all three kinds stand on the shelf (${JSON.stringify(kinds)})`);
});

test('library: the API serves the shelf whole', async () => {
  await withServer({}, async (base) => {
    const r = await fetch(base + '/api/v1/library');
    assert.equal(r.status, 200);
    const body = await r.json();
    assert.equal(body.ok, true);
    assert.deepEqual(body.shelf, SHELF, 'the served shelf is the shelved shelf — no drift');
  });
});

test('library: the room stands at /library with its door on the landing', async () => {
  await withServer({}, async (base) => {
    for (const p of ['/library', '/library.html']) {
      const r = await fetch(base + p);
      assert.equal(r.status, 200, p);
      const html = await r.text();
      assert.ok(html.includes('¶'), p + ': the pilcrow stands');
      assert.ok(html.includes('♞'), p + ': the knight keeps the shelf');
      assert.ok(html.includes("fetch('/api/v1/library')"), p + ': the shelf arrives as data');
      assert.ok(html.includes('data-i18n="libraryEmpty"') && html.includes('Nothing stands on the shelf yet.'), p + ': an empty shelf speaks in plain words');
      assert.ok(html.includes('data-i18n="libraryUnreadable"') && html.includes('The shelf could not be read.'), p + ': a failed read speaks in plain words (the Harp law) — "¶ Loading…" never stands forever');
    }
    const landing = await (await fetch(base + '/')).text();
    // The landing's doors stand in the butterfly's table now (the
    // chips were struck by the founder's one-viewport order,
    // 2026-12-02); the grid's renderer makes the link of the href.
    assert.ok(landing.includes('href: "/library"'), 'the landing\'s Library door opens the library');
  });
});
