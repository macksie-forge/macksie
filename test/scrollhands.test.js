'use strict';
/* THE RAISED HANDS — COMMONS-WORLD §9 Slice 2 + §6.5: the Scroll is a
   pressure valve. A petitioner may name a place; members later see
   "a hand is raised in X" — a count in a named place, never a person.
   These tests pin the whole road: the place is recorded ONLY with a
   Fellowship interest (the petition), the founder's notification names
   it, the hands answer aggregates by normalized name with first-seen
   casing, sorts count-desc then place, and carries exactly
   {place, count} per entry — no email, no name, no message, no
   ipHash, no timestamps anywhere in the payload. The Scroll page
   itself was simplified in 2026-12 (email only, five tongues, one
   honest line); the page test below pins that face. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');
const { spawn } = require('node:child_process');

const HONEST = 'Joining the list is asking, not joining — we write only if a place opens, and your address is never sold or shared.';
const INTRO_WORDS = {
  // lane W1 (open doors): the Scroll is a letter list, not the way in
  EN: 'The Scroll is Macksie\'s letter list. You do not need it to come in: Macksie is open to everyone at the Troll Gate.',
  ES: 'El Pergamino es la lista de cartas de Macksie. No lo necesitas para entrar: Macksie está abierto a todos en la Puerta del Troll.',
  FR: 'Le Parchemin est la liste de lettres de Macksie. Vous n\'en avez pas besoin pour entrer : Macksie est ouvert à tous à la Porte du Troll.',
  DE: 'Die Schriftrolle ist Macksies Briefliste. Du brauchst sie nicht, um hereinzukommen: Macksie ist für alle offen, am Troll-Tor.',
  PT: 'O Pergaminho é a lista de cartas da Macksie. Não precisas dele para entrar: a Macksie está aberta a todos no Portão do Troll.',
};

async function withServer(t, port, seedApps) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-hands-'));
  if (seedApps) fs.writeFileSync(path.join(dir, 'applications.json'), JSON.stringify({ applications: seedApps }, null, 2));
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  let n = 0;
  const post = (body) => fetch(base + '/api/v1/signup', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Forwarded-For': `10.9.1.${++n}` }, body: JSON.stringify(body) });
  return { dir, base, post };
}

test('scroll hands: a fellowship signup stores its place; a list-only signup stores none', async (t) => {
  const { dir, post } = await withServer(t, 44231);
  let r = await post({ email: 'petitioner@example.com', fellowshipInterest: true, name: 'Petra', place: '  Robesonia  ' });
  assert.equal(r.status, 201);
  let apps = JSON.parse(fs.readFileSync(path.join(dir, 'applications.json'), 'utf8')).applications;
  assert.equal(apps.length, 1);
  assert.equal(apps[0].interest, 'fellowship');
  assert.equal(apps[0].place, 'Robesonia', 'the place is stored, trimmed, on the application record');
  // the founder's notification names the place (queued to the file outbox without SMTP)
  let noted = '';
  for (let i = 0; i < 30 && !noted; i++) {
    const outbox = path.join(dir, 'outbox');
    if (fs.existsSync(outbox)) {
      for (const f of fs.readdirSync(outbox).filter((x) => x.endsWith('.json'))) {
        let mail = null;
        try { mail = JSON.parse(fs.readFileSync(path.join(outbox, f), 'utf8')); } catch {} // a mail file mid-write reads as not-yet
        if (mail && mail.subject && mail.subject.includes('Fellowship')) noted = mail.text || '';
      }
    }
    if (!noted) await new Promise((res) => setTimeout(res, 100));
  }
  assert.ok(noted.includes('Place named: Robesonia'), 'the founder notification gains the Place named line');
  // a mailing-list-only signup that sends a place records NO place anywhere
  r = await post({ email: 'listonly@example.com', consent: true, place: 'Nowhere' });
  assert.equal(r.status, 201);
  apps = JSON.parse(fs.readFileSync(path.join(dir, 'applications.json'), 'utf8')).applications;
  assert.equal(apps.length, 1, 'no application record is created for a list-only signup');
  const subs = JSON.parse(fs.readFileSync(path.join(dir, 'subscribers.json'), 'utf8')).subscribers;
  const sub = subs.find((s) => s.email === 'listonly@example.com');
  assert.ok(sub, 'the list signup itself landed');
  assert.ok(!('place' in sub), 'the subscriber record carries no place');
});

test('scroll hands: aggregation, first-seen casing, sorting, anonymity — and no place, no hand', async (t) => {
  const seed = [
    { name: 'Seed Round', email: 'seedround@example.com', interest: 'roundtable', place: 'Seedtown', createdAt: '2026-01-01T00:00:00.000Z', ipHash: 'seedhash1' },
    { name: 'Seed Fellow', email: 'seedfellow@example.com', interest: 'fellowship', place: 'Seedtown', createdAt: '2026-01-01T00:00:00.000Z', ipHash: 'seedhash2' },
  ];
  const { base, post } = await withServer(t, 44232, seed);
  const fellow = async (email, place) => {
    const body = { email, fellowshipInterest: true };
    if (place !== undefined) body.place = place;
    const r = await post(body);
    assert.equal(r.status, 201, email + ': ' + JSON.stringify(await r.clone().json().catch(() => ({}))));
  };
  await fellow('one@example.com', 'Robesonia');
  await fellow('two@example.com', '  ROBESONIA ');
  await fellow('three@example.com', 'alpha town');
  await fellow('four@example.com', 'Alpha   Town');
  await fellow('five@example.com', 'Zion');
  await fellow('six@example.com'); // no place named
  await fellow('seven@example.com', '   '); // a place of pure whitespace names nothing

  const res = await fetch(base + '/api/v1/scroll/hands');
  assert.equal(res.status, 200);
  const raw = await res.text();
  const body = JSON.parse(raw);
  assert.equal(body.ok, true);
  // count desc, then place asc; display casing is the first-seen trimmed original;
  // the roundtable seed never raises a hand; the no-place petitions raise none.
  assert.deepEqual(body.hands, [
    { place: 'alpha town', count: 2 },
    { place: 'Robesonia', count: 2 },
    { place: 'Seedtown', count: 1 },
    { place: 'Zion', count: 1 },
  ]);
  for (const h of body.hands) assert.deepEqual(Object.keys(h).sort(), ['count', 'place'], 'a hand carries exactly {place, count}');
  for (const leak of ['@example.com', 'ipHash', 'seedhash', 'createdAt', 'message', 'Seed Round', 'Seed Fellow'])
    assert.ok(!raw.includes(leak), 'the hands payload never carries: ' + leak);

  const post405 = await fetch(base + '/api/v1/scroll/hands', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{}' });
  assert.equal(post405.status, 405, 'any other method is refused');
  assert.deepEqual(await post405.json(), { ok: false, error: 'Method not allowed.' });

  const docs = await (await fetch(base + '/api/v1/docs')).json();
  const signupDoc = docs.endpoints.find((e) => e.path === '/api/v1/signup');
  assert.equal(signupDoc.body.place, 'string (optional, Fellowship — a place the petitioner hopes wakes)', 'the docs endpoint describes the place');
});

test('scroll hands: the Scroll page is the simplified email-only face, five tongues, and the honest line', () => {
  // The Scroll page was SIMPLIFIED (live on production 2026-12-07,
  // reconciled into this tree 2026-12-12): the page asks for an email
  // only. The place road above still stands in the API — a petitioner
  // who sends a place with a Fellowship interest is still recorded —
  // but the page itself no longer carries the place, name or come-as
  // fields, and the old consent sentence gave way to one honest line.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'enter.html'), 'utf8');
  assert.ok(html.includes('<input type="email" id="email" name="email" autocomplete="email" required placeholder="you@example.com">'), 'the email field stands');
  assert.ok(!html.includes('id="place"') && !html.includes('id="name"') && !html.includes('id="identity"'), 'no place, name or come-as field stands on the simplified page');
  assert.ok(html.includes('var body = { email: email, fellowshipInterest: true, source: "the-scroll" }'), 'the submit script petitions with the email alone');
  const m = html.match(/<script>\s*(window\.MACKSIE_PAGE_I18N[\s\S]*?)<\/script>/);
  assert.ok(m, 'the page carries its dictionary script');
  const sandbox = { window: {} };
  vm.createContext(sandbox);
  vm.runInContext(m[1], sandbox);
  const dict = sandbox.window.MACKSIE_PAGE_I18N;
  const enKeys = Object.keys(dict.EN).sort();
  for (const lang of ['EN', 'ES', 'FR', 'DE', 'PT']) {
    assert.deepEqual(Object.keys(dict[lang]).sort(), enKeys, lang + ' carries the identical key set');
    assert.equal(dict[lang].enterIntro, INTRO_WORDS[lang], lang + ' speaks the short intro');
  }
  assert.ok(html.includes(HONEST), 'the honest line stands byte-exact');
  const line = html.split('\n').find((l) => l.includes(HONEST));
  assert.ok(line && !line.includes('data-i18n'), 'the honest line carries no key');
});
