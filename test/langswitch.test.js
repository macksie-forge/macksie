'use strict';
/* THE LANGUAGE SWITCH TESTS — the founder's language law (2026-11-29):
   Selwa symbols are the universal spine, simple words ride beside them,
   and ONE button switches the whole experience between EN/ES/FR/DE/PT.
   The porch had the stone first (index.html's own machinery, key
   porch-lang-v1); on 2026-11-30 the switch went site-wide over
   public/lang.js — the porch's pattern, lifted out: every public page
   carries the same stone, the choice persists across pages under the
   porch's key, and each page teaches the script its words through
   window.MACKSIE_PAGE_I18N + data-i18n marks.
   These tests pin:
     - every covered page carries the switch and a complete dictionary
       (the same keys in all five languages — nothing half-translated);
     - every marked word resolves, and every dictionary word is used;
     - the two verbatim lines NEVER carry a key: the Charter (no
       data-i18n anywhere in charter.html) and the Scroll's consent
       sentence (byte-exact in enter.html; it stood on index.html too
       until the founder's one-viewport order of 2026-12-02 struck
       the porch's Scroll form — the porch links to the Scroll now);
     - melee.html keeps its byte-lock and carries no switch;
     - lang.js itself behaves: it stands the stone up, applies the
       saved language, cycles on click, persists the choice, and falls
       back to the original words for any string without a translation;
     - the server serves /lang.js, and the 404 carries the stone too.
   2026-11-30, completeness: forge.html — the one public page the
   site-wide pass left standing outside — carries the stone now, and
   the phone placement is pinned: at phone widths the stone stands in
   the page flow (never over a word); the locked journey-gate scenes
   keep a fixed stone lifted clear of their bottom bar. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const PUB = path.join(__dirname, '..', 'public');
const read = (f) => fs.readFileSync(path.join(PUB, f), 'utf8');

const COVERED = ['commons.html', 'plaza.html', 'boards.html', 'bank.html',
  'library.html', 'museum.html', 'accords.html', 'soon.html', 'harp.html', 'podcast.html',
  'ivy.html', 'meet.html', 'keepers.html', 'troll.html', 'herald.html',
  'devices.html', 'enter.html', 'charter.html', 'atrium.html', 'realm.html',
  'kart.html', 'grid.html', 'triangle.html', 'black-gate.html', 'forge.html', 'directory.html', 'gifts.html', 'wall.html', 'photos.html'];
const LANGS = ['EN', 'ES', 'FR', 'DE', 'PT'];
const SHARED_KEYS = ['doorLibrary', 'doorBank', 'doorForge', 'doorGames',
  'doorCharter', 'doorWrite', 'doorLive'];
const CONSENT = 'Record my interest in an invitation — a petition, not a promise. It is not membership, and it may never be called. Your address is never sold or shared.';
const HONEST = 'Joining the list is asking, not joining — we write only if a place opens, and your address is never sold or shared.'; // the simplified Scroll line (live since 2026-12-07)

function pageDict(html) {
  const m = html.match(/<script>\s*(window\.MACKSIE_PAGE_I18N[\s\S]*?)<\/script>/);
  assert.ok(m, 'page carries its dictionary script');
  const sandbox = { window: {} };
  vm.createContext(sandbox);
  vm.runInContext(m[1], sandbox);
  return sandbox.window.MACKSIE_PAGE_I18N;
}

function markedKeys(html, attr) {
  const out = new Set();
  const re = new RegExp(attr + '="([^"]+)"', 'g');
  let m;
  while ((m = re.exec(html)) !== null) out.add(m[1]);
  return out;
}

/* ---------- coverage: the stone stands on every public page ---------- */
test('langswitch: every covered page carries the switch', () => {
  for (const page of COVERED) {
    const html = read(page);
    assert.ok(html.includes('<script src="/lang.js"></script>'), page + ' loads /lang.js');
    assert.ok(html.includes('window.MACKSIE_PAGE_I18N'), page + ' teaches the switch its words');
  }
  const index = read('index.html');
  // The lapis home (UI-Overhaul kit, wired 2026-12-22) is a static
  // page with no script: it carries no stone. The tongues on the
  // front door are an open founder question, recorded with the
  // wiring; every other covered page keeps the switch.
  assert.ok(!index.includes('langStone') && !index.includes('<script'),
    'the lapis home carries no stone and no script');
});

/* ---------- dictionaries: complete, and every word accounted for ---------- */
test('langswitch: dictionaries are complete in all five languages', () => {
  for (const page of COVERED) {
    const html = read(page);
    const dict = pageDict(html);
    if (page === 'charter.html') {
      // the Charter's dictionary is empty BY LAW — it is never translated
      assert.equal(Object.keys(dict).length, 0, 'charter.html: the dictionary is empty');
      continue;
    }
    for (const l of LANGS) assert.ok(dict[l] && typeof dict[l] === 'object', page + ': ' + l + ' object stands');
    const enKeys = Object.keys(dict.EN).sort();
    for (const l of LANGS.slice(1)) {
      assert.deepEqual(Object.keys(dict[l]).sort(), enKeys, page + ': ' + l + ' carries the same keys as EN');
    }
    const used = new Set([...markedKeys(html, 'data-i18n'), ...markedKeys(html, 'data-i18n-ph')]);
    for (const k of used) {
      assert.ok(dict.EN[k] !== undefined || SHARED_KEYS.includes(k),
        page + ': marked key "' + k + '" resolves (page dictionary or the shared door words)');
    }
    for (const k of enKeys) {
      assert.ok(used.has(k), page + ': dictionary key "' + k + '" is used on the page');
      assert.ok(typeof dict.EN[k] === 'string' && dict.EN[k].length > 0, page + ': "' + k + '" has words');
    }
  }
});

/* ---------- the verbatim lines: never keyed, never altered ---------- */
test('langswitch: the Charter and the Scroll honest line stand verbatim', () => {
  const charter = read('charter.html');
  assert.ok(!charter.includes('data-i18n'), 'charter.html carries no language key anywhere');
  assert.ok(charter.includes('The Sovereignty of the Person') && charter.includes('The Right to Own Thy Stuff'),
    'the Charter stands in its own words');
  for (const page of ['enter.html']) {
    const html = read(page);
    assert.ok(html.includes(HONEST), page + ': the honest line stands byte-exact');
    const line = html.split('\n').find((l) => l.includes(HONEST));
    assert.ok(line && !line.includes('data-i18n'), page + ': the honest line carries no key');
  }
  // The porch carried the consent until the founder's one-viewport
  // order (2026-12-02 ~19:24) struck its Scroll form from the
  // homepage: the sentence now stands on the Scroll's own page
  // only, and the porch keeps just the small link to it.
  assert.ok(!read('index.html').includes(CONSENT), 'index.html: the consent stands on the Scroll page only now');
});

/* ---------- melee.html: the byte-lock is respected ---------- */
test('langswitch: melee.html keeps its byte-lock and no switch', () => {
  const buf = fs.readFileSync(path.join(PUB, 'melee.html'));
  const sha = crypto.createHash('sha256').update(buf).digest('hex');
  assert.ok(sha.startsWith('e19fd811'), 'melee.html is byte-identical to its lock');
  assert.ok(!buf.toString('utf8').includes('lang.js'), 'melee.html carries no language switch');
});

/* ---------- lang.js itself: the stone behaves ---------- */
test('langswitch: the stone applies, cycles, persists, and falls back honestly', () => {
  const store = { 'porch-lang-v1': 'ES' };
  const handlers = {};
  const mkEl = (attrs) => ({
    attrs: attrs || {}, textContent: '', placeholder: '',
    getAttribute(k) { return this.attrs[k] || null; },
    setAttribute(k, v) { this.attrs[k] = v; },
    addEventListener(ev, fn) { handlers[ev] = fn; }
  });
  const bank = mkEl({ 'data-i18n': 'doorBank' });
  const hello = mkEl({ 'data-i18n': 'pageHello' });
  let stone = null;
  const document = {
    documentElement: {},
    head: { appendChild() {} },
    body: { appendChild(el) { stone = el; } },
    getElementById: () => null,
    createElement: () => mkEl({}),
    querySelectorAll: (sel) => (sel === '[data-i18n]' ? [bank, hello] : [])
  };
  const sandbox = {
    window: {
      MACKSIE_PAGE_I18N: {
        EN: { pageHello: 'Hello' }, ES: { pageHello: 'Hola' },
        FR: {}, DE: { pageHello: 'Hallo' }, PT: { pageHello: 'Olá' }
      },
      localStorage: {
        getItem: (k) => (k in store ? store[k] : null),
        setItem: (k, v) => { store[k] = v; }
      }
    },
    document
  };
  sandbox.window.document = document;
  vm.createContext(sandbox);
  vm.runInContext(read('lang.js'), sandbox);
  // the saved ES stands on load: shared door word + page word
  assert.ok(stone, 'the stone stands up');
  assert.equal(stone.textContent, 'ES');
  assert.equal(bank.textContent, 'Banco', 'the shared door word rides along');
  assert.equal(hello.textContent, 'Hola', 'the page word switches');
  // one click: ES -> FR; FR has no pageHello — the original words stand
  handlers.click();
  assert.equal(sandbox.window.MacksieLang.lang(), 'FR');
  assert.equal(bank.textContent, 'Banque');
  assert.equal(hello.textContent, 'Hello', 'an untranslated string falls back to the original words');
  assert.equal(store['porch-lang-v1'], 'FR', 'the choice persists under the porch key');
  // the porch reads the same key — a choice here is a choice there
  assert.equal(sandbox.window.MacksieLang.t('doorGames'), 'Jeux');
});

/* ---------- the phone stone: in the flow, never over a word ---------- */
test('langswitch: on phones the stone stands in the page, never over it', () => {
  // The Porch row's named limit, struck 2026-11-30: the fixed stone
  // could cover a line of content at some scroll positions on a phone.
  // At phone widths the stone leaves the fixed corner and stands in
  // the flow at the foot of the page; the desktop corner is unmoved.
  const lang = read('lang.js');
  assert.ok(lang.includes('@media (max-width:640px)') && lang.includes('#langStone{position:static'),
    'lang.js: at phone widths the stone stands in the flow');
  assert.ok(lang.includes('#langStone{position:fixed;right:18px;bottom:18px'),
    'lang.js: the desktop stone keeps its fixed corner');
  const index = read('index.html');
  assert.ok(!index.includes('langStone'), 'the lapis home carries no stone at any width (static kit)');
  // The journey gates are locked full-screen scenes — they do not
  // scroll, so an in-flow stone would be clipped out of sight. Their
  // stone stays fixed, lifted clear of the bottom bar's words.
  for (const gate of ['grid.html', 'triangle.html', 'black-gate.html']) {
    const html = read(gate);
    assert.ok(html.includes('body #langStone{position:fixed') && html.includes('bottom:104px'),
      gate + ': the scene stone stays fixed, lifted clear of its bottom bar');
  }
});

/* ---------- served: the switch and the 404 over HTTP ---------- */
async function withServer(t, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-lang-'));
  const port = 44610 + Math.floor(Math.random() * 400);
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')],
    { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return fn(base);
}

test('langswitch: served pages carry the stone; the 404 speaks every language', async (t) => {
  await withServer(t, async (base) => {
    const js = await fetch(base + '/lang.js');
    assert.equal(js.status, 200, '/lang.js is served');
    const jsText = await js.text();
    assert.ok(jsText.includes('porch-lang-v1'), 'the switch persists under the porch key');
    const bank = await (await fetch(base + '/bank')).text();
    assert.ok(bank.includes('<script src="/lang.js"></script>'), 'the bank page carries the switch');
    const forge = await (await fetch(base + '/forge.html')).text();
    assert.ok(forge.includes('<script src="/lang.js"></script>') && forge.includes('data-i18n="forgeTitle"'),
      'the forge page carries the switch and its keyed words');
    const charter = await (await fetch(base + '/charter.html')).text();
    assert.ok(charter.includes('<script src="/lang.js"></script>') && !charter.includes('data-i18n'),
      'the Charter carries the stone and no key');
    const nf = await fetch(base + '/no-such-address');
    assert.equal(nf.status, 404);
    const nfHtml = await nf.text();
    assert.ok(nfHtml.includes('data-i18n="nfWord"') && nfHtml.includes('src="/lang.js"'),
      'the 404 carries the stone and its words are keyed');
    const melee = await (await fetch(base + '/melee.html')).text();
    assert.ok(!melee.includes('lang.js'), 'the served melee page carries no switch');
  });
});
