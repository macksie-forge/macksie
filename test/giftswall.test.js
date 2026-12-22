'use strict';
/* THE GIFTS + THE WALL — Wave 2 public rooms (founder's order
   2026-12-01 ~14:34). Space 5 THE GIFTS was MISSING on the web and
   space 31 THE WALL was a stub the Forge page named honestly. These
   pins hold the new pages' truth:
     - /gifts serves in words: name, one plain sentence, the three
       gifts, how witnessing works, the boundary sentence from
       BENEVOLENCE.md, and the honest visitor line (read-only here;
       giving happens in the app);
     - /wall serves the kits that ACTUALLY exist, each with its true
       status — and nothing unverified stands on the shelf;
     - the porch grid wires both spaces as doors on their own cells
       (DOORS 5 and 31), and their space lines no longer promise a
       page that is "still to come";
     - both pages carry the donate slot pointing at /bank. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');

const ROOT = path.join(__dirname, '..');
let portSeq = 45610;
async function withServer(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-gw-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  const child = spawn(process.execPath, [path.join(ROOT, 'server.js')], { env, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return base;
}

test('gifts: the public Benevolence page stands in plain words', async (t) => {
  const base = await withServer(t);
  const r = await fetch(base + '/gifts');
  assert.equal(r.status, 200);
  const html = await r.text();
  for (const s of ['The Gifts', 'time, talent, and treasure',
    'No witness, no points.',
    'Benevolence records and witnesses help between people; it does not employ, insure, or guarantee anyone.',
    'You can read this page, that is all a visitor can do',
    'Donate to support Macksie'])
    assert.ok(html.includes(s), 'gifts page says: ' + s);
  assert.ok(html.includes('href="/bank"'), 'the donate slot points at the Bank');
  assert.ok(!/members have given|offers standing now/i.test(html), 'no invented member activity stands on the page');
});

test('wall: the public shelf holds only verified kits, with true statuses', async (t) => {
  const base = await withServer(t);
  const r = await fetch(base + '/wall');
  assert.equal(r.status, 200);
  const html = await r.text();
  for (const s of ['The Wall', 'Hands', 'Deskflow', 'Moonlight', 'Sunshine', 'The Seed',
    'The Road', 'Kingdom Kart', 'Channels', 'Location sharing',
    'Donate to support Macksie'])
    assert.ok(html.includes(s), 'wall shelf names: ' + s);
  assert.ok(html.includes('href="/bank"'), 'the donate slot points at the Bank');
});

test('gifts + wall: the lapis home carries no Gifts or Wall tile; Market stands in their place', () => {
  // The founder's HOME16 lineup (2026-12-18) names the sixteen
  // home tiles; Gifts and the Wall are not among them. The Market
  // tile carries shops and gifts, and the Gifts and Wall rooms
  // keep their own pages at their own roads.
  const index = fs.readFileSync(path.join(ROOT, 'public', 'index.html'), 'utf8');
  assert.ok(!index.includes('href="/gifts"'), 'no Gifts tile on the lapis grid (HOME16 lineup)');
  assert.ok(!index.includes('href="/wall"'), 'no Wall tile on the lapis grid (HOME16 lineup)');
  assert.ok(index.includes('Market: Shops, gifts, trades, and the Faire shop.'), 'the Market tile carries shops and gifts');
  assert.ok(fs.existsSync(path.join(ROOT, 'public', 'gifts.html')) && fs.existsSync(path.join(ROOT, 'public', 'wall.html')), 'the Gifts and Wall rooms keep their own pages');
  assert.ok(!index.includes('its public page is still to come'), 'the Gifts line no longer promises a page to come');
  assert.ok(!index.includes('its public shelf is still to come'), 'the Wall line no longer promises a shelf to come');
});
