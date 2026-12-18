'use strict';
/* THE COMMONS DIRECTORY — the public web face of the business
   directory (Wave 2, founder's order 2026-12-01 ~14:34). The Core's
   directory is real (Florida 1,453,755 businesses, Crestview 2,590);
   the website's face rides a web pack generated from the real pack
   by tools/build-directory-data.js. These tests build a tiny pack
   the same way, from a fixture in the Core pack's own shape, and pin:
     - coverage answers the pack's true counts and attribution;
     - search by name, by place, and by both returns real records;
     - a business page answers its dataset facts by its stable ID;
     - an unknown ID and an unknown place say so honestly;
     - with no pack shelved, the roads answer 503 in plain words —
       the search is never faked;
     - /commons/directory serves the search page, and /commons
       links to it in words. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const zlib = require('node:zlib');
const { spawn, execFileSync } = require('node:child_process');

const ROOT = path.join(__dirname, '..');
let portSeq = 45510;

function fixturePack(dir) {
  const rows = [
    { format: 'macksie-business-directory', pack: 'biz-test', region: 'US-FL', overture_release: '2026-11-18.0', ingest_date: '2026-12-01' },
    { i: 'biz:US:FL:1', n: '1 Thirteen Beauty', bc: 'personal_or_beauty_service', tx: 'beauty_salon',
      addr: { freeform: '106 N Main St', locality: 'Crestview', region: 'US-FL', postcode: '32536', country: 'US' },
      ph: ['+18136907097'], web: [], anchor: { p: 'pl:US:FL:Okaloosa:4152311', m: 'in', d: null } },
    { i: 'biz:US:FL:2', n: 'Crestview Bakery', bc: 'bakery', tx: 'bakery',
      addr: { freeform: '200 Main St', locality: 'Crestview', region: 'US-FL', postcode: '32536', country: 'US' },
      ph: [], web: ['https://example.com/bakery'], anchor: { p: 'pl:US:FL:Okaloosa:4152311', m: 'in', d: null } },
    { i: 'biz:US:FL:3', n: 'Miami Bakery', bc: 'bakery', tx: 'bakery',
      addr: { freeform: '1 Ocean Dr', locality: 'Miami', region: 'US-FL', postcode: '33139', country: 'US' },
      ph: ['+13055550100'], web: [], anchor: { p: 'pl:US:FL:Miami-Dade:1', m: 'near', d: 400 } },
  ];
  const gz = zlib.gzipSync(rows.map((r) => JSON.stringify(r)).join('\n') + '\n');
  const pack = path.join(dir, 'pack.gz');
  fs.writeFileSync(pack, gz);
  const out = path.join(dir, 'web-pack');
  execFileSync(process.execPath, [path.join(ROOT, 'tools', 'build-directory-data.js'), pack, out]);
  return out;
}

async function withServer(t, dirEnv) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-dir-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  if (dirEnv) env.MACKSIE_DIRECTORY_DIR = dirEnv;
  const child = spawn(process.execPath, [path.join(ROOT, 'server.js')], { env, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return base;
}

test('directory: coverage, search and business pages answer real pack facts', async (t) => {
  const packDir = fixturePack(fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-pack-')));
  const base = await withServer(t, packDir);
  const cov = await (await fetch(base + '/api/v1/directory/coverage')).json();
  assert.equal(cov.ok, true);
  assert.equal(cov.total, 3, 'coverage counts the pack, nothing else');
  assert.ok(cov.attribution.includes('Overture Maps Foundation'), 'attribution rides the coverage answer');

  const byPlace = await (await fetch(base + '/api/v1/directory/search?place=Crestview')).json();
  assert.equal(byPlace.total, 2, 'place search finds both Crestview businesses');
  const byName = await (await fetch(base + '/api/v1/directory/search?q=bakery')).json();
  assert.equal(byName.total, 2, 'name search finds both bakeries');
  const both = await (await fetch(base + '/api/v1/directory/search?q=bakery&place=Crestview')).json();
  assert.equal(both.total, 1);
  assert.equal(both.businesses[0].name, 'Crestview Bakery');

  const page = await (await fetch(base + '/api/v1/directory/businesses/biz:US:FL:1')).json();
  assert.equal(page.business.name, '1 Thirteen Beauty');
  assert.equal(page.business.address, '106 N Main St');
  assert.deepEqual(page.business.phones, ['+18136907097']);
  assert.equal(page.business.category, 'personal or beauty service');

  const missing = await fetch(base + '/api/v1/directory/businesses/biz:US:FL:99');
  assert.equal(missing.status, 404, 'an unknown business says so');
  const noPlace = await (await fetch(base + '/api/v1/directory/search?place=Nowhere')).json();
  assert.equal(noPlace.total, 0);
  assert.equal(noPlace.placeKnown, false, 'an unknown place is named as unknown, not as an empty town');
});

test('directory: with no pack shelved the roads refuse in plain words', async (t) => {
  const base = await withServer(t, path.join(os.tmpdir(), 'macksie-no-such-pack'));
  const r = await fetch(base + '/api/v1/directory/coverage');
  assert.equal(r.status, 503);
  assert.ok((await r.json()).error.includes('not shelved'), 'the refusal is plain');
});

test('directory: the pages stand — search page served, Commons links to it', async (t) => {
  const base = await withServer(t, null);
  const page = await fetch(base + '/commons/directory');
  assert.equal(page.status, 200);
  const html = await page.text();
  assert.ok(html.includes('The Commons Directory'), 'the page names itself in words');
  assert.ok(html.includes('Search by name, by place, or by both'), 'one plain sentence at the top');
  assert.ok(html.includes('href="/bank"') && html.includes('Donate to support Macksie'), 'the donate slot stands, pointing at the Bank');
  const commons = await (await fetch(base + '/commons')).text();
  assert.ok(commons.includes('href="/commons/directory"'), 'the Commons page wires the directory in words');
  assert.ok(commons.includes('The Commons is where troll posts stand in the open.'), 'the troll-posts face still stands');
});
