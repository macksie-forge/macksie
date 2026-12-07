'use strict';
/* THE BANK TESTS — build sheet TREASURY-WALLET.md. The Bank's doctrine
   is testable: watch-only (no address in config = an unlit stone, and
   nothing is ever polled), the figures come from the chain and only
   the chain (fixture Esplora JSON in, the sheet §4.2 formulas out),
   failover is a base-URL change (both explorers speak identical
   Esplora JSON), and degradation never lies (a failed read keeps the
   last good reading; a never-read Bank is UNREADABLE, never 0).
   The page's static face is held to the wordless rule like every
   room; its rendered figures are content — the chain's published
   facts, quoted under SYMBOLS rule 4's data carve-out and the
   sheet's own §6 display spec — so they are asserted as strings the
   render code carries, not as chrome. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { createBank, parseAddressView } = require('../bank.js');

const ADDR = 'bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh'; // the BIP-docs example address; fetch is injected, never the network
const ESPLORA = {
  address: ADDR,
  chain_stats: { funded_txo_count: 3, funded_txo_sum: 6000, spent_txo_count: 1, spent_txo_sum: 1000, tx_count: 3 },
  mempool_stats: { funded_txo_count: 1, funded_txo_sum: 2500, spent_txo_count: 0, spent_txo_sum: 0, tx_count: 1 },
};
const PRICE = { time: 1795835702, USD: 60000, EUR: 54835 };

/* A fetch stub routed by URL: roads.primary / roads.fallback /
   roads.price each hold a value to return or an Error to throw. */
function stubFetch(roads) {
  const calls = [];
  const fetchJson = async (url) => {
    calls.push(url);
    const road = url.includes('/api/v1/prices') ? roads.price
      : url.includes('blockstream.info') ? roads.fallback : roads.primary;
    if (road instanceof Error) throw road;
    return road;
  };
  return { fetchJson, calls };
}

/* ---------- the unlit stone ---------- */
test('bank: no address in config is an unlit stone — and nothing is polled', async () => {
  const { fetchJson, calls } = stubFetch({ primary: ESPLORA, fallback: ESPLORA, price: PRICE });
  const b = createBank({ address: '', fetchJson });
  assert.equal(b.configured, false);
  assert.deepEqual(b.view(), { ok: true, configured: false });
  await b.pollOnce();
  assert.equal(calls.length, 0, 'an unconfigured Bank never touches the explorers');
  assert.deepEqual(b.view(), { ok: true, configured: false });
});

/* ---------- the fixture reading ---------- */
test('bank: a fixture reading becomes the view, by the sheet §4.2 formulas', async () => {
  const { fetchJson } = stubFetch({ primary: ESPLORA, fallback: new Error('unused'), price: PRICE });
  const t0 = 1795900000000;
  const b = createBank({ address: ADDR, fetchJson, now: () => t0 });
  const v = await b.pollOnce();
  assert.equal(v.configured, true);
  assert.equal(v.readable, true);
  assert.equal(v.address, ADDR);
  assert.equal(v.balance_sats, 5000, 'funded − spent, confirmed');
  assert.equal(v.incoming_sats, 2500, 'mempool funded − spent');
  assert.equal(v.gifts, 3, 'tx_count while the Bank has never spent');
  assert.ok(Math.abs(v.btc - 0.00005) < 1e-12);
  assert.ok(Math.abs(v.usd_value - 3) < 1e-9, 'priced from the same poll');
  assert.equal(v.usd_stale, false);
  assert.equal(v.source, 'mempool.space');
  assert.equal(v.fetched_at, t0);
  assert.equal(v.stale, false);
  assert.ok(Math.abs(v.split_fraction - 3 / 1000000) < 1e-12, 'the road to the Split, as a fraction');
  assert.equal(v.multisig_trigger, false);
});

test('bank: parseAddressView refuses shapes it cannot swear by', () => {
  assert.equal(parseAddressView(null), null);
  assert.equal(parseAddressView({}), null);
  assert.equal(parseAddressView({ chain_stats: { funded_txo_sum: '6000' }, mempool_stats: {} }), null);
  assert.deepEqual(parseAddressView(ESPLORA), { balance_sats: 5000, incoming_sats: 2500, gifts: 3 });
});

/* ---------- failover ---------- */
test('bank: when mempool refuses, blockstream answers — same JSON, same figures', async () => {
  const { fetchJson, calls } = stubFetch({ primary: new Error('429'), fallback: ESPLORA, price: new Error('down') });
  const b = createBank({ address: ADDR, fetchJson, now: () => 1795900000000 });
  const v = await b.pollOnce();
  assert.equal(v.readable, true);
  assert.equal(v.source, 'blockstream.info');
  assert.equal(v.balance_sats, 5000);
  assert.ok(calls.some((u) => u.startsWith('https://blockstream.info/api/address/')), 'the fallback road was walked');
  assert.equal(v.usd_value, null, 'no price has ever landed: the USD line hides rather than guesses');
});

test('bank: a malformed reading is a failed reading and falls over too', async () => {
  const { fetchJson } = stubFetch({ primary: { nope: true }, fallback: ESPLORA, price: PRICE });
  const b = createBank({ address: ADDR, fetchJson, now: () => 1795900000000 });
  const v = await b.pollOnce();
  assert.equal(v.source, 'blockstream.info');
  assert.equal(v.balance_sats, 5000);
});

test('bank: a failed price read keeps the last price and marks it stale', async () => {
  const roads = { primary: ESPLORA, fallback: new Error('unused'), price: PRICE };
  const { fetchJson } = stubFetch(roads);
  let t = 1795900000000;
  const b = createBank({ address: ADDR, fetchJson, now: () => t });
  await b.pollOnce();
  roads.price = new Error('down');
  roads.primary = { ...ESPLORA, chain_stats: { ...ESPLORA.chain_stats, funded_txo_sum: 7000 } };
  t += 60000;
  const v = await b.pollOnce();
  assert.equal(v.balance_sats, 6000, 'the new reading landed');
  assert.equal(v.usd_price, 60000, 'the last good price stands');
  assert.equal(v.usd_stale, true, 'and says so');
});

test('bank: total failure keeps the last good reading — never zero, never a guess', async () => {
  const roads = { primary: ESPLORA, fallback: ESPLORA, price: PRICE };
  const { fetchJson } = stubFetch(roads);
  let t = 1795900000000;
  const b = createBank({ address: ADDR, fetchJson, now: () => t });
  await b.pollOnce();
  roads.primary = new Error('down'); roads.fallback = new Error('down'); roads.price = new Error('down');
  t += 10 * 60000;
  const v = await b.pollOnce();
  assert.equal(v.balance_sats, 5000, 'the last true figure stands');
  assert.equal(v.fetched_at, 1795900000000, 'with its true timestamp');
  assert.equal(v.stale, true, 'staleness is the clock confessing, not the data changing');
});

test('bank: total failure before any reading is unreadable — and carries no figures at all', async () => {
  const { fetchJson } = stubFetch({ primary: new Error('down'), fallback: new Error('down'), price: new Error('down') });
  const b = createBank({ address: ADDR, fetchJson, now: () => 1795900000000 });
  const v = await b.pollOnce();
  assert.equal(v.configured, true);
  assert.equal(v.readable, false);
  assert.ok(!('balance_sats' in v), 'no zero, no estimate — the field itself is absent');
});

/* ---------- the served room ---------- */
async function withServer(t, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-bank-'));
  const port = 44510 + Math.floor(Math.random() * 400);
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` };
  delete env.MACKSIE_BANK_ADDRESS; // the seed moment has not happened: the slot is empty
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return fn(base);
}

test('bank: served with an empty slot, the endpoint confesses and the room stands unlit', async (t) => {
  await withServer(t, async (base) => {
    const api = await (await fetch(base + '/api/v1/bank')).json();
    assert.deepEqual(api, { ok: true, configured: false });
    const page = await (await fetch(base + '/bank')).text();
    assert.ok(page.includes('id="stone"'), 'the stone stands');
    assert.ok(page.includes('id="coin" class="dim"'), 'unlit until an address lights it');
    const qr = await fetch(base + '/vendor/qrcode.min.js');
    assert.equal(qr.status, 200, 'the QR hand is local, vendored — no outside service in the deposit path');
  });
});

/* ---------- the page's face ---------- */
function visibleText(html) {
  let s = html
    .replace(/<!DOCTYPE[^>]*>/gi, ' ')
    .replace(/<!--[\s\S]*?-->/g, ' ')
    .replace(/<script[\s\S]*?<\/script>/gi, ' ')
    .replace(/<style[\s\S]*?<\/style>/gi, ' ')
    .replace(/<title[\s\S]*?<\/title>/gi, ' ');
  const tagRe = /<\/?([a-zA-Z][a-zA-Z0-9]*)((?:[^>"']|"[^"]*"|'[^']*')*)>/g;
  const voidEls = new Set(['br', 'img', 'input', 'meta', 'link', 'hr', 'source', 'path', 'circle', 'rect', 'line', 'use']);
  let out = '', last = 0, skip = 0, m;
  while ((m = tagRe.exec(s))) {
    if (skip === 0) out += s.slice(last, m.index) + ' ';
    last = tagRe.lastIndex;
    const full = m[0], name = m[1].toLowerCase(), attrs = m[2] || '';
    const closing = full.startsWith('</');
    const selfClose = full.endsWith('/>') || voidEls.has(name);
    const hidden = /class="[^"]*\bvh\b/.test(attrs) || /aria-hidden="true"/.test(attrs);
    if (closing) { if (skip > 0) skip--; }
    else if (!selfClose && (skip > 0 || hidden)) skip++;
  }
  if (skip === 0) out += s.slice(last);
  return out.replace(/&[a-z]+;|&#\d+;/g, ' ').replace(/\s+/g, ' ').trim();
}

test('bank: the static face speaks (words order), and no address is written into it', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'bank.html'), 'utf8');
  // THE WORDS ORDER (founder, 2026-11-30): the room names itself and
  // explains itself in plain words; the figures still arrive as content.
  const vis = visibleText(html);
  assert.ok(vis.includes('The Bank'), 'the room names itself in words');
  assert.ok(vis.includes("The Bank is the kingdom's shared purse."), 'the explaining sentence stands');
  assert.ok(vis.includes('Verify on the chain'), 'the verify door is named');
  assert.ok(html.includes('data-i18n="bankUnreadable"') && html.includes('The Bank could not be read.'), 'a failed read speaks in plain words (the Harp law) — "Loading…" never stands forever');
  assert.ok(!/bc1q[a-z0-9]{20,}/.test(html), 'no fake address, no anyone’s address — the slot is filled by config or not at all');
  /* the chrome the render code owns: piles, sockets, moons */
  assert.ok(html.includes('const tally'), 'gifts are piles, never digits');
  assert.ok(html.includes('sockets'), 'the road to the Split is a socket row');
  assert.ok(html.includes('◔') && html.includes('◐') && html.includes('○'), 'freshness is moons');
  /* the content the sheet §6 mandates, carried by the render code */
  for (const line of ['BALANCE UNREADABLE — CHECK THE CHAIN', 'FROM THE CHAIN · ', 'LAST SEEN ', 'sats ARRIVING'])
    assert.ok(html.includes(line), 'the sheet’s line stands: ' + line);
  assert.ok(html.includes("'bitcoin:' +"), 'the QR encodes the BIP21 URI, drawn by the local hand');
  assert.ok(html.includes('https://mempool.space/address/'), 'VERIFY points at the chain, not at us');
  const server = fs.readFileSync(path.join(__dirname, '..', 'server.js'), 'utf8');
  const config = fs.readFileSync(path.join(__dirname, '..', 'site-config.js'), 'utf8');
  assert.ok(config.includes('MACKSIE_BANK_ADDRESS') && server.includes('site-config'), 'the address arrives by the one config slot only (site-config.js)');
});

/* ---------- the Split rule panel (§5.4) ---------- */
const BOUNDARY = "The Split's books are kept in the open and every share is counted. No money moves yet: the legal shape of the Split is counsel's to set, and settlement waits for it. Nothing here is a payment, a promise of payment, or a balance you can spend.";
const SPLIT_KEYS = ['splitHeading', 'splitLede', 'splitFounderDoor', 'splitFounderText', 'splitCommonsDoor', 'splitCommonsText', 'splitMembersDoor', 'splitMembersText', 'splitStandingText', 'splitFeeText', 'splitBoundaryText'];

function splitDict(html) {
  const m = html.match(/<script>\s*(window\.MACKSIE_PAGE_I18N[\s\S]*?)<\/script>/);
  assert.ok(m, 'page carries its dictionary script');
  const vm = require('node:vm');
  const sandbox = { window: {} };
  vm.createContext(sandbox);
  vm.runInContext(m[1], sandbox);
  return sandbox.window.MACKSIE_PAGE_I18N;
}

test('bank: the Split panel stands — three doors, their numbers, the era road', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'bank.html'), 'utf8');
  assert.ok(html.includes('id="split"'), 'the panel stands on the page');
  assert.ok(html.includes('data-i18n="splitHeading"') && html.includes('How the pot is divided'), 'the panel is headed in plain words');
  const vis = visibleText(html);
  assert.ok(vis.includes("When gifts flow into the kingdom's pot, a public rule divides them"), 'one plain explaining sentence first');
  for (const door of ["The Founder's Door", 'The Commons Door', "The Members' Door"])
    assert.ok(vis.includes(door), 'the door stands: ' + door);
  for (const n of ['10 of every 100', 'then 5, then 3', '20 of every 100', '70 of every 100', 'then 75, then 77'])
    assert.ok(vis.includes(n), 'the Charter number stands: ' + n);
  for (const th of ['$33,333', '$1,000,000'])
    assert.ok(vis.includes(th), 'the era threshold stands: ' + th);
  assert.ok(vis.includes('33 months'), 'the Commons limit stands');
  assert.ok(vis.includes('One third is shared equally among every member'), 'the equal third stands');
  assert.ok(vis.includes("Two thirds follow each member's Standing"), 'the Standing two thirds stand');
  assert.ok(vis.includes("A child's Standing rides to their parent's share"), 'the child rule stands');
  assert.ok(vis.includes("A troll's Standing counts only after they cross the bridge to a full account"), 'the troll rule stands');
  assert.ok(vis.includes('A fee reserve may be set aside before the doors'), 'the fee honesty line stands');
  assert.ok(vis.includes('While none is published, none is taken'), 'no published figure, no fee taken');
});

test('bank: the Split panel makes no promise of payment — the boundary stands verbatim', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'bank.html'), 'utf8');
  const vis = visibleText(html);
  assert.ok(vis.includes(BOUNDARY), 'the boundary sentence stands verbatim in English');
  assert.ok(html.includes('data-i18n="splitBoundaryText"'), 'the boundary carries its key');
  for (const word of ['No money moves yet', 'settlement waits for it', 'Nothing here is a payment, a promise of payment, or a balance you can spend'])
    assert.ok(vis.includes(word), 'the boundary words stand: ' + word);
  assert.ok(html.includes('id="coin" class="dim"'), 'the Bank stays unlit — the panel lights nothing');
  assert.ok(!/bc1q[a-z0-9]{20,}/.test(html), 'the panel sets no address');
});

test('bank: the Split keys stand complete in all five languages', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'bank.html'), 'utf8');
  const dict = splitDict(html);
  for (const lang of ['EN', 'ES', 'FR', 'DE', 'PT']) {
    assert.ok(dict[lang], lang + ' dictionary stands');
    for (const k of SPLIT_KEYS) {
      assert.ok(typeof dict[lang][k] === 'string' && dict[lang][k].length > 0, lang + ' carries ' + k);
      assert.ok(html.includes('data-i18n="' + k + '"'), 'the key is used on the page: ' + k);
    }
  }
  assert.equal(dict.EN.splitBoundaryText, BOUNDARY, 'the EN boundary is the sworn sentence, word for word');
  assert.equal(dict.EN.splitHeading, 'How the pot is divided');
});
