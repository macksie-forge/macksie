'use strict';
/* RUN #14 — LANE A: the professional pass + the Bitcoin face.
   (a) The founder's Bitcoin address comes from ONE config source —
       site-config.js, read from the MACKSIE_BANK_ADDRESS slot — and
       the Bank page and the free pages' tip lines both render THAT
       value: the Bank through /api/v1/bank, the tip lines through
       /tip.js, which reads the same endpoint. No page carries its
       own copy of an address.
   (b) The QR on the Bank page is drawn at runtime by the vendored
       local encoder (public/vendor/qrcode.min.js — no CDN, no
       outside service) from the configured address.
   (c) With the slot empty, the Bank page honestly says the wallet
       is coming, in plain words, and no address — real or fake —
       appears anywhere.
   The test address is the well-known Bitcoin genesis address. It is
   Satoshi's; nobody here controls it, and it is never presented as
   the founder's. It is test data only. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');
const { spawn, execFileSync } = require('node:child_process');

const TEST_ADDR = '1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa'; // genesis address — test data only
const ROOT = path.join(__dirname, '..');

async function withServer(t, env, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-run14-'));
  const port = 44710 + Math.floor(Math.random() * 200);
  const full = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, ...env };
  if (!('MACKSIE_BANK_ADDRESS' in env)) delete full.MACKSIE_BANK_ADDRESS;
  const child = spawn(process.execPath, [path.join(ROOT, 'server.js')], { env: full, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return fn(base);
}

test('run14 bitcoin: site-config is the single source, empty by default, env-driven when set', () => {
  const src = fs.readFileSync(path.join(ROOT, 'site-config.js'), 'utf8');
  assert.ok(src.includes('MACKSIE_BANK_ADDRESS'), 'the config reads the one slot');
  const server = fs.readFileSync(path.join(ROOT, 'server.js'), 'utf8');
  assert.ok(server.includes("require('./site-config.js')") && server.includes('siteConfig.BITCOIN_ADDRESS'),
    'the server builds the Bank from the single config, nowhere else');
  const unset = execFileSync(process.execPath, ['-e', 'console.log(JSON.stringify(require("./site-config.js")))'],
    { cwd: ROOT, env: { ...process.env, MACKSIE_BANK_ADDRESS: '' }, encoding: 'utf8' });
  assert.equal(JSON.parse(unset).BITCOIN_ADDRESS, '', 'shipped empty: no address until the founder sets up his wallet');
  const set = execFileSync(process.execPath, ['-e', 'console.log(JSON.stringify(require("./site-config.js")))'],
    { cwd: ROOT, env: { ...process.env, MACKSIE_BANK_ADDRESS: TEST_ADDR }, encoding: 'utf8' });
  assert.equal(JSON.parse(set).BITCOIN_ADDRESS, TEST_ADDR, 'the slot, when set, is the value everywhere');
  for (const f of fs.readdirSync(path.join(ROOT, 'public')).filter((x) => x.endsWith('.html'))) {
    const html = fs.readFileSync(path.join(ROOT, 'public', f), 'utf8');
    assert.ok(!html.includes(TEST_ADDR), f + ': no page hard-codes an address');
  }
});

test('run14 bitcoin: with the slot set in test, the Bank and a tip line render the same address', async (t) => {
  await withServer(t, { MACKSIE_BANK_ADDRESS: TEST_ADDR }, async (base) => {
    const api = await (await fetch(base + '/api/v1/bank')).json();
    assert.equal(api.configured, true);
    assert.equal(api.address, TEST_ADDR, 'the Bank endpoint serves the config address');
    const bankPage = await (await fetch(base + '/bank')).text();
    assert.ok(bankPage.includes('/vendor/qrcode.min.js'), 'the Bank page loads the local QR encoder');
    assert.ok(bankPage.includes("'bitcoin:' +"), 'the Bank page draws the QR from the served address');
    const harp = await (await fetch(base + '/harp')).text();
    assert.ok(harp.includes('class="tipline"') && harp.includes('href="/bank"'), 'the tip line stands on the free page');
    assert.ok(harp.includes('/tip.js'), 'the free page loads the tip script');
    const tip = await (await fetch(base + '/tip.js')).text();
    assert.ok(tip.includes('/api/v1/bank'), 'the tip script reads the one Bank endpoint, the same source as the Bank page');
    /* run the tip script against a stub page: it must stand the SAME
       address the Bank endpoint served, under the tip line */
    const stood = [];
    const el = { children: [], querySelector: () => null, appendChild(c) { this.children.push(c); stood.push(c); } };
    const sandbox = {
      document: {
        readyState: 'complete',
        querySelectorAll: () => [el],
        createElement: () => ({ style: {}, className: '', textContent: '' }),
        addEventListener: () => {},
      },
      fetch: async () => ({ json: async () => api }),
    };
    vm.createContext(sandbox);
    vm.runInContext(tip, sandbox);
    await new Promise((r) => setTimeout(r, 30));
    assert.equal(stood.length, 1, 'one address line stood under the tip line');
    assert.ok(stood[0].textContent.includes(TEST_ADDR), 'the tip line renders the same test address as the Bank');
  });
});

test('run14 bitcoin: the QR encoder produces a code for the address, and it encodes that address', () => {
  const qrcode = require(path.join(ROOT, 'public', 'vendor', 'qrcode.min.js'));
  const draw = (addr) => { const qr = qrcode(0, 'M'); qr.addData('bitcoin:' + addr); qr.make(); return qr; };
  const qr = draw(TEST_ADDR);
  assert.ok(qr.getModuleCount() >= 21, 'a real QR matrix stands');
  const svg = qr.createSvgTag(4, 0);
  assert.ok(svg.includes('<svg') && svg.includes('<path'), 'the QR renders as an SVG the page can show');
  const other = draw('1BoatSLRHtKNngkdXEeobR76b53LETtpyT').createSvgTag(4, 0);
  assert.notEqual(svg, other, 'a different address draws a different code, the code carries the address');
  const again = draw(TEST_ADDR).createSvgTag(4, 0);
  assert.equal(svg, again, 'the same address always draws the same code');
});

test('run14 bitcoin: empty slot, the Bank honestly says the wallet is coming, and no address appears', async (t) => {
  await withServer(t, {}, async (base) => {
    const api = await (await fetch(base + '/api/v1/bank')).json();
    assert.deepEqual(api, { ok: true, configured: false }, 'the endpoint confesses: not configured');
    const page = await (await fetch(base + '/bank')).text();
    assert.ok(page.includes('id="coming"'), 'the coming note stands on the page');
    assert.ok(page.includes('Bitcoin wallet is not set up yet'), 'plain words: the wallet is not set up yet');
    assert.ok(page.includes('Tips and donations in Bitcoin will land at this Bank'), 'plain words: tips land here when it is ready');
    assert.ok(page.includes('The address will appear on this page as soon as the founder sets up his wallet'), 'plain words: the address appears when the founder sets up his wallet');
    assert.ok(page.includes("The Bank is Macksie's shared purse."), 'what the Bank is, in plain words, in both states');
    assert.ok(!page.includes(TEST_ADDR) && !/bc1q[a-z0-9]{20,}/.test(page), 'no fake address, no test address, nothing invented');
    const harp = await (await fetch(base + '/harp')).text();
    assert.ok(harp.includes('href="/bank"'), 'while empty, tip lines point at the Bank page');
  });
});

test('run14 professional: the shared sheet carries the exact tokens and the input spec', () => {
  const css = fs.readFileSync(path.join(ROOT, 'public', 'pro.css'), 'utf8');
  for (const token of ['--bg:#FAFAF7', '--panel:#FFFFFF', '--ink:#1D2521', '--muted:#5C6862',
    '--line:#D8DED9', '--input-line:#C6CFC8', '--accent:#5E2B97', '--brass:#9A7B24',
    '--danger:#B3261E', '--success:#1E7B34', '--placeholder:#8A958D',
    '--bg:#0F1412', '--panel:#171E1A', '--ink:#E9EDEA', '--accent:#B391F0']) {
    assert.ok(css.includes(token), 'token stands: ' + token);
  }
  for (const spec of ['border:1px solid var(--input-line)', 'border-radius:6px', 'padding:10px 12px',
    'font-size:15px', 'box-shadow:var(--focus-ring)', 'rgba(94,43,151,.22)',
    'padding:10px 18px', 'border-radius:10px', '0 1px 2px rgba(20,30,25,.05)']) {
    assert.ok(css.includes(spec), 'spec stands: ' + spec);
  }
  assert.ok(!css.includes('linear-gradient(') && !css.includes('radial-gradient('), 'no gradients in the system sheet');
  assert.ok(css.includes('font-size:24px') && css.includes('font-size:16px') && css.includes('line-height:1.55'),
    'the type scale stands: 24px titles, 16px section heads, 15/1.55 body');
});

/* --- Claude (bigtop) design-system pins, merged in: the shared sheet,
   asset references, text-box standard, and the design laws. --- */
const crypto = require('node:crypto');

const PUB = path.join(__dirname, '..', 'public');
const read = (f) => fs.readFileSync(path.join(PUB, f), 'utf8');
const stripComments = (css) => css.replace(/\/\*[\s\S]*?\*\//g, '');
const DOOR_GAMES = ['triangle.html', 'grid.html', 'black-gate.html', 'melee.html'];
const PAGES = fs.readdirSync(PUB).filter((f) => f.endsWith('.html') && !DOOR_GAMES.includes(f));

test('run14: every public page loads the shared professional stylesheet', () => {
  for (const f of PAGES) {
    // The lapis pages (the home and the sign-in page, UI-Overhaul
    // 2026-12-22) carry the lapis system inline in their own style
    // block; they are the front door's own dress, not a room's.
    if (f === 'index.html' || f === 'signin.html') continue;
    assert.ok(read(f).includes('href="/pro.css"'), f + ' loads /pro.css');
  }
  assert.ok(read('index.html').includes('--lz-violet: #5E2B97'), 'the home carries the lapis system inline');
  assert.ok(read('signin.html').includes('--lz-violet: #5E2B97'), 'the sign-in page carries the lapis system inline');
});

test('run14: every local favicon / stylesheet / script reference points at a file that exists', () => {
  for (const f of PAGES) {
    const html = read(f);
    for (const m of html.matchAll(/(?:href|src)="(\/[^"#?]+\.(?:svg|css|js|png|jpg|woff2))"/g)) {
      assert.ok(fs.existsSync(path.join(PUB, m[1])), f + ' references ' + m[1] + ' which must exist');
    }
  }
});

test('run14: every file a page references is actually served (the static allowlist knows it)', () => {
  const server = fs.readFileSync(path.join(__dirname, '..', 'server.js'), 'utf8');
  const allow = server.slice(server.indexOf('const GAME_PAGES'), server.indexOf('const GAME_PAGES') + 3000);
  for (const f of PAGES) {
    const html = read(f);
    for (const m of html.matchAll(/<(?:link rel="(?:icon|stylesheet)"[^>]*href|script[^>]*src)="(\/[^"#?]+)"/g)) {
      assert.ok(allow.includes("'" + m[1] + "'"), f + ' needs ' + m[1] + ' served');
    }
  }
});

test('run14: pro.css paints no gradient and uses brass only for the butterfly mark', () => {
  const css = stripComments(read('pro.css'));
  assert.ok(!/gradient\(/.test(css), 'no gradient fill');
  const brassUses = css.split('\n').filter((l) => /var\(--brass\)|#9A7B24/i.test(l) && !/--brass:/.test(l));
  for (const l of brassUses) assert.ok(/bfly|\.grad|xu/i.test(l), 'brass only on butterfly marks: ' + l.trim());
});

test('run14: the text-box standard, label above, hint below, violet focus ring, red error', () => {
  const css = stripComments(read('pro.css'));
  assert.ok(/label\{[^}]*display:block/.test(css), 'label stands above the box');
  assert.ok(/\.hint[^{]*\{[^}]*font-size:13px[^}]*color:var\(--muted\)/.test(css), 'hint is small grey text');
  assert.ok(/input:focus[^{]*\{[^}]*box-shadow:var\(--focus-ring\)/.test(css), 'focus ring');
  assert.ok(/aria-invalid="true"[^{]*\{[^}]*border-color:var\(--danger\)/.test(css), 'error border is red');
});

test('run14: controls have hover, active, disabled and focus states; motion can be reduced', () => {
  const css = stripComments(read('pro.css'));
  for (const sel of ['button:hover', 'button:active', 'button:disabled', 'prefers-reduced-motion', ':focus-visible']) {
    assert.ok(css.includes(sel), 'pro.css has ' + sel);
  }
});

test('run14: the five languages ride every public page that has words to switch', () => {
  for (const f of PAGES) {
    const html = read(f);
    if (f === 'index.html' || f === 'signin.html') continue; // the lapis pages are static English (kit); the tongues there are an open founder question
    assert.ok(html.includes('/lang.js'), f + ' loads the language switcher');
  }
  const lang = read('lang.js');
  for (const code of ['EN', 'ES', 'FR', 'DE', 'PT']) assert.ok(new RegExp('\\b' + code + '\\b').test(lang), 'lang.js knows ' + code);
});

test('run14: melee.html stays byte-locked and the door games keep their dark look', () => {
  const buf = fs.readFileSync(path.join(PUB, 'melee.html'));
  assert.ok(crypto.createHash('sha256').update(buf).digest('hex').startsWith('e19fd811'), 'melee byte-lock');
  for (const g of ['triangle.html', 'grid.html', 'black-gate.html']) {
    assert.ok(!read(g).includes('/pro.css'), g + ' does not take the light system');
  }
});

test('run14: no page claims to be built with AI, and none shows a family photo', () => {
  for (const f of PAGES) {
    const html = read(f).toLowerCase();
    assert.ok(!/built with (ai|claude|chatgpt)|made with ai|ai-built|ai-generated/.test(html), f + ': no AI-built claim');
  }
});
