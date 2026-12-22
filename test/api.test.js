'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');

// isolate DB: copy server with temp cwd is complex; instead test against live server module with env DB override not supported.
// We test validEmail unit + HTTP flow against a spawned server using a temp copy of data dir via env.
// Simpler: spawn server.js with PORT and rely on data/subscribers.json, cleaning test emails after.
const { validEmail } = require('../server.js');

test('validEmail accepts normal and rejects junk', () => {
  assert.equal(validEmail('a@example.com'), true);
  assert.equal(validEmail('first.last+tag@sub.example.co.uk'), true);
  assert.equal(validEmail('not-an-email'), false);
  assert.equal(validEmail('a@b'), false);
  assert.equal(validEmail(''), false);
  assert.equal(validEmail('a b@example.com'), false);
});

const { validateInterest, validIdentity } = require('../server.js');
test('validIdentity accepts the three identities and rejects others', () => {
  assert.equal(validIdentity('knight').identity, 'knight');
  assert.equal(validIdentity('Dame').identity, 'dame');
  assert.equal(validIdentity('troll').identity, 'troll');
  assert.equal(validIdentity('').identity, null);
  assert.equal(validIdentity(undefined).identity, null);
  assert.ok(validIdentity('wizard').error);
});

test('homepage assets are entrance-served, never proxied to the Rust app', async (t) => {
  // Regression: with APP_ORIGIN set (as in production), any homepage
  // asset missing from the entrance allowlist proxies to Rust and 404s.
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44174;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, MACKSIE_APP_ORIGIN: 'http://127.0.0.1:9' }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  const refs = [...html.matchAll(/(?:src|href)="([^"#]+)"/g)].map((m) => m[1])
    .filter((p) => !p.startsWith('/api/') && !p.startsWith('http') && !p.startsWith('data:'))
    .map((p) => (p.startsWith('/') ? p : '/' + p)); // page uses a relative backdrop path
  assert.ok(refs.length > 0, 'homepage references local assets');
  for (const p of refs) {
    const r = await fetch(base + p);
    assert.equal(r.status, 200, p + ' must be entrance-served, not proxied');
    await r.arrayBuffer();
  }
});
test('the door paths: tablet at the root, scroll for login and join', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44175;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  const root = await fetch(base + '/');
  assert.equal(root.status, 200);
  const rootText = await root.text();
  assert.ok(rootText.includes('Welcome to Macksie'), 'the lapis home is the entrance (UI-Overhaul, 2026-12-22)');
  assert.ok(rootText.includes('#5E2B97'), 'the lapis violet stands at the root');
  assert.ok(!rootText.includes('Come in'), 'no gate modal on the front door');
  for (const p of ['/login', '/join']) {
    const r = await fetch(base + p, { redirect: 'manual' });
    assert.equal(r.status, 302, p + ' redirects');
    assert.equal(r.headers.get('location'), '/enter.html', p + ' lands on the Scroll');
    await r.arrayBuffer();
  }
  const scroll = await fetch(base + '/enter.html');
  assert.equal(scroll.status, 200);
  assert.ok((await scroll.text()).includes('THE SCROLL'), 'the Scroll page serves');
  const signin = await fetch(base + '/signin');
  assert.equal(signin.status, 200, '/signin serves');
  const signinText = await signin.text();
  assert.ok(signinText.includes('Sign in') && signinText.includes('/api/v1/trolls/login'), 'the sign-in page carries the real credential form (the kit road)');
  assert.ok(!signinText.includes('\u2014'), 'the sign-in page speaks without em dashes');
  const gate = await fetch(base + '/melee.html');
  assert.equal(gate.status, 200);
  assert.ok((await gate.text()).includes('id="introRune"'), 'the journey still opens at the Gate');
  const lost = await fetch(base + '/no-such-space');
  assert.equal(lost.status, 404);
  assert.ok((await lost.text()).includes('NOT WRITTEN'), 'a wrong turn gets the written 404');
});

test('the landing is the lapis home: the butterfly grid, the greeting, plain links, no gate, no script', () => {
  // SUPERSEDED, founder's orders 2026-12-21 evening + 2026-12-22:
  // the landing page becomes a fresh butterfly grid in the lapis
  // finish, the old grid stays dead, the greeting headline stands
  // and the centre mark is the lapis butterfly. Lane UI-Overhaul
  // built the kit (web/lapis-home, from the app's own parts) and
  // this coordinator wired it into the entrance 2026-12-22. The
  // porch contract is now the kit's: a static page, no script, no
  // gate modal, sixteen tiles as plain links, the Round Table at
  // the centre, Sign in at /signin, Join at /troll.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  // the greeting stands
  for (const s of ['Welcome to Macksie', 'Pick a space to open it. No account needed.',
    'Every tile opens. Sign in later and what you made comes with you.'])
    assert.ok(html.includes(s), 'lapis home keeps: ' + s);
  // the lapis tokens, and no teal anywhere
  for (const s of ['#5E2B97', '#4C2080', '#3B1768', '#2B47C4', '#B391F0', '#EDE5F7', '#07051A'])
    assert.ok(html.includes(s), 'lapis token stands: ' + s);
  assert.ok(!/teal|#2FD6B5|#0E5F50/i.test(html), 'no teal, no retired mint');
  // sixteen tiles, two shapes of one butterfly (wide + narrow)
  assert.equal((html.match(/class="bfly-hex lz-tile door"/g) || []).length, 32, 'sixteen tiles on each of the two grids');
  assert.ok(html.includes('lapis-grid is-wide') && html.includes('lapis-grid is-narrow'), 'two shapes of one butterfly');
  assert.ok(html.includes('sixteen apps in four wings, around the Round Table'), 'the grid names itself plainly');
  // every routed tile opens its page (web/lapis-home/routes.json)
  for (const [name, href] of [['Talk', '/meet'], ['Plaza', '/plaza'], ['Ivy', '/ivy'],
    ['Harp', '/harp'], ['Herald', '/herald'], ['Library', '/library'], ['Photos', '/photos'],
    ['Melee', '/melee.html'], ['Bank', '/bank'], ['Forge', '/forge']])
    assert.ok(html.includes('href="' + href + '"'), name + ' tile opens ' + href);
  // tiles with no page yet go to the coming page, plainly
  assert.equal((html.match(/href="\/soon\.html"/g) || []).length, 12, 'six tiles ride to /soon.html on each grid');
  // the centre is the Round Table, a plain link
  assert.ok(html.includes('class="bfly-centre" href="/keepers"'), 'the centre opens the Round Table');
  assert.ok(html.includes('The Round Table keeps Macksie fair: reports, holds and appeals, in the open.'), 'the Table explains itself in one plain sentence');
  // the header roads, exactly as the kit specifies
  assert.ok(html.includes('<a class="btn" href="/troll">Start without an account</a>'), 'join rides to the Troll Gate');
  assert.ok(html.includes('<a class="btn btn-primary" href="/signin">Sign in</a>'), 'sign in rides to the credential form');
  // the footer: the Accords stands at its own page, Source code at the repo root
  for (const s of ['href="/commons"', 'href="/tally"', 'href="/proof"', 'href="/charter"',
    'href="/accords"', 'href="https://github.com/macksie-forge/macksie"'])
    assert.ok(html.includes(s), 'footer keeps: ' + s);
  // no gate, no script, no old porch machinery
  assert.ok(!html.includes('Come in'), 'the gate text is gone');
  assert.ok(!html.includes('<script'), 'the home page is static: no script at all');
  for (const s of ['id="grid"', 'id="wings"', 'id="loginForm"', 'porch-wake-v1', 'VIA LACTEA',
    'id="langStone"', 'SPACE_NAMES', 'class="chip"', 'id="duLine"', 'DU_BEATS'])
    assert.ok(!html.includes(s), 'the old porch has shed: ' + s);
  assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
  assert.ok(!html.includes('\u2014'), 'no em dash on the home page');
});

test('the old porch host is retired: no greeting machinery on the lapis home', () => {
  // Du's porch greeting belonged to the old grid, which the founder
  // ordered dead (2026-12-21: the landing becomes a fresh butterfly
  // grid, the old grid stays dead). The lapis home is static and
  // speaks in plain words; Du lives in the app (the Du tile rides
  // to /soon.html until her page stands). Nothing of the greeting
  // machinery may regrow on the front door.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  for (const s of ['id="duLine"', 'id="duText"', 'id="duSkip"', 'DU_BEATS', 'first-tablet-intro-v1',
    'INTRO_KEY', 'startIntro', 'endIntro', 'centreByNum[22]'])
    assert.ok(!html.includes(s), 'retired from the home page: ' + s);
  assert.ok(html.includes('Dù: Your settings'), 'Du stands as a tile line on the grid');
});

test('the charter stands on the site: whole, numbered, and kept', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44178;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  const r = await fetch(base + '/charter.html');
  assert.equal(r.status, 200, 'the Charter is served by the entrance');
  const html = await r.text();
  assert.ok(html.includes('THE CHARTER'), 'the Charter page stands');
  // the whole law, not an excerpt: preamble, all fourteen articles, the rule, the ledger
  for (const s of ['The Preamble', 'The Sovereignty of the Person', 'The Right to Own Thy Stuff', 'Speech, Attention, and Association', 'The Sanctity of the Private Chamber', 'The Liberation of the Code', 'Small Crowns and Local Rule', 'Blocks, Courts, and Due Process', "The Troll's Mask", 'The Right of Exit, Fork, and Federation', 'The Lantern in Hard Places', 'No Empire in the Machine', 'The Shield of the Vulnerable', 'The Voluntary Commons', 'The Amendment Ledger', 'Genesis Ratification Rule', 'No amendments have been ratified', 'First proclaimed by Maxwell']) assert.ok(html.includes(s), 'charter carries: ' + s);
  for (const n of ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X', 'XI', 'XII', 'XIII', 'XIV']) assert.ok(html.includes('>' + n + '<'), 'article ' + n + ' is numbered');
  assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
});

test('the forge is the app store: one plain sentence, real software, how to get it, no changelog, no invitation talk', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44179;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  for (const p of ['/forge.html', '/forge']) {
    const r = await fetch(base + p);
    assert.equal(r.status, 200, p + ' is served by the entrance');
    const html = await r.text();
    assert.ok(html.includes('THE FORGE'), 'the Forge page stands (its title keeps the words)');
    // Lane W1 (founder order 2026-12-17: "simplicity is key"): the Forge
    // says what it is in one sentence at the top, then shows real
    // open-source software (from the content pack's Forge listing) with
    // name, one plain sentence, what it runs on, and a link to its makers.
    // The changelog, the bench and the invitation road are gone.
    for (const s of ["The Forge is Macksie's app store: free, open-source software you can get today.",
      'Apps for everyday use', 'Run at home, on your own server', 'For people who make software',
      'href="https://www.libreoffice.org/"', 'href="https://godotengine.org/"', 'href="https://nextcloud.com/"',
      'Runs on', 'not by Macksie',
      '⧉', 'href="https://github.com/macksie-forge/macksie"'])
      assert.ok(html.includes(s), 'forge carries: ' + s);
    assert.ok((html.match(/<li><strong><a href="https?:\/\//g) || []).length >= 25, 'forge lists real software, each linked to its makers');
    for (const s of ['Finished recently', 'Being worked on now', 'How to get in', 'December 1, 2026',
      'invitation', 'Sign the Scroll', 'still being built', 'MacksieOS', 'ᚦ', '⚜', '\u2014'])
      assert.ok(!html.includes(s), 'forge has shed: ' + s);
    assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
  }
});

test('journey page: intro first, nine locked stages, no menu', () => {
  // One continuous journey: /melee.html opens with the atmospheric
  // intro, never a selection menu. (The root is the First Tablet now;
  // the journey moved, unchanged.) Signup stays API-only
  // (/api/v1/signup) and is covered by the v1 signup test below.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'melee.html'), 'utf8');
  assert.ok(html.includes('id="introRune"'), 'intro rune first');
  assert.ok(html.includes('id="introWord"'), 'intro whisper present');
  const seals = [...html.matchAll(/data-stage="(\d)"/g)].map((m) => +m[1]);
  assert.deepEqual(seals, [0, 1, 2, 3, 4, 5, 6, 7, 8], 'nine stages, in order');
  assert.ok(!html.includes('class="gate'), 'no menu cards');
  assert.ok(html.includes('prefers-reduced-motion'), 'reduced-motion respected');
  assert.ok(!html.includes('name="username"'), 'no signup form on the public homepage');
  assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
});

const { spawn } = require('node:child_process');
test('v1 signup: consent, duplicate, fellowship separation, persistence', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-test-'));
  const port = 44173;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  const post = (body) => fetch(base + '/api/v1/signup', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
  let r = await post({ email: 'junk', consent: true });
  assert.equal(r.status, 422);
  r = await post({ email: 'a@example.com', consent: false, fellowshipInterest: false });
  assert.equal(r.status, 422); // neither chosen
  r = await post({ email: 'a@example.com', consent: true, identity: 'troll' });
  assert.equal(r.status, 201);
  let subs = JSON.parse(fs.readFileSync(path.join(dir, 'subscribers.json'), 'utf8')).subscribers;
  assert.equal(subs.length, 1); assert.equal(subs[0].identity, 'troll'); assert.equal(subs[0].status, 'pending');
  // fellowship-only: no mailing-list consent, separate store
  r = await post({ email: 'b@example.com', fellowshipInterest: true, identity: 'knight', consent: false });
  assert.equal(r.status, 201);
  subs = JSON.parse(fs.readFileSync(path.join(dir, 'subscribers.json'), 'utf8')).subscribers;
  assert.equal(subs.length, 1); // unchanged: fellowship did not join the list
  const apps = JSON.parse(fs.readFileSync(path.join(dir, 'applications.json'), 'utf8')).applications;
  assert.equal(apps.length, 1); assert.equal(apps[0].interest, 'fellowship');
  r = await post({ email: 'b@example.com', fellowshipInterest: true });
  const dup = await r.json(); assert.equal(dup.fellowship, 'already-recorded');
});
test('troll room frontend: dispatch client intact, chamber off the homepage', () => {
  // Approved Mission 035 homepage carries no chamber UI; the dispatch
  // client itself is unchanged and covered here.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  const js = fs.readFileSync(path.join(__dirname, '..', 'public', 'app.js'), 'utf8');
  assert.ok(!html.includes('data-dispatch-open'), 'no chamber markup on the public homepage');
  assert.ok(!/members online|active now|users joined/i.test(html + js));
  // chat client: authed-only fetch with credentials, history + post + report + ws
  for (const s of ['credentials', 'api/v1/trollroom', '/messages', '/report', 'WebSocket', 'sessionAlive', 'data-enter-chamber']) assert.ok(js.includes(s), s);
});

test('validateInterest accepts roundtable/architect and rejects junk', () => {
  assert.equal(validateInterest({ name: 'Sam', email: 'sam@example.com', interest: 'roundtable', message: 'hi' }).interest, 'roundtable');
  assert.equal(validateInterest({ name: 'Sam', email: 'sam@example.com', interest: 'architect' }).interest, 'architect');
  assert.ok(validateInterest({ name: '', email: 'sam@example.com', interest: 'roundtable' }).error);
  assert.ok(validateInterest({ name: 'Sam', email: 'junk', interest: 'roundtable' }).error);
  assert.ok(validateInterest({ name: 'Sam', email: 'sam@example.com', interest: 'vip' }).error);
  assert.ok(validateInterest({ name: 'Sam', email: 'sam@example.com', interest: 'roundtable', message: 'x'.repeat(1001) }).error);
});
