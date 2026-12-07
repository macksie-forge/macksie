'use strict';
/* Mission 003 acceptance: deterministic butterfly, persisted configuration,
   gated Dark Side, Accords prototype, and a living world derived from real
   events — with Missions 001+002 intact. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { spawn } = require('node:child_process');

const Butterfly = require('../public/butterfly.js');
const SEALS12 = ['dame', 'knight', 'troll', 'good', 'bad', 'evil', 'time', 'work', 'treasure', 'lore', 'kin', 'liberty'];

test('butterfly generator: known hash, determinism, meaningful change', () => {
  assert.equal(Butterfly.sha256hex('abc'), 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
  const cfg = { character: 'dame', ward: 'hearth', seals: ['lore', 'treasure', 'time'] };
  const a = Butterfly.generate(cfg);
  const b = Butterfly.generate({ character: 'dame', ward: 'hearth', seals: ['time', 'lore', 'treasure'] });
  assert.deepEqual(a.spec, b.spec, 'same configuration, seal order aside, grows the same butterfly');
  assert.equal(Butterfly.render(a.spec, { uid: 'a' }), Butterfly.render(b.spec, { uid: 'a' }));
  for (const ch of ['knight', 'troll']) {
    const c = Butterfly.generate({ character: ch, ward: 'hearth', seals: ['lore', 'treasure', 'time'] });
    assert.notDeepEqual(c.spec, a.spec, ch + ' visibly differs');
  }
  const w = Butterfly.generate({ character: 'dame', ward: 'bridge', seals: ['lore', 'treasure', 'time'] });
  assert.notDeepEqual(w.spec, a.spec, 'ward visibly differs');
  for (const s of SEALS12) {
    const trio = ['good', 'kin', 'lore'].includes(s) ? ['good', 'kin', 'lore'] : ['good', 'kin', s];
    const d = Butterfly.generate({ character: 'dame', ward: 'hearth', seals: trio });
    assert.notDeepEqual(d.spec, a.spec, 'seal ' + s + ' changes appearance');
  }
  const kinds = new Set(a.spec.motifs.map((m) => m.kind));
  assert.ok(kinds.has('runes') && kinds.has('coin') && kinds.has('rings'), 'lore/treasure/time mark the wings');
});

test('butterfly generator: validation rejects bad configurations', () => {
  assert.ok(Butterfly.generate({ character: 'dame', ward: 'hearth', seals: ['lore', 'time'] }).error, 'two seals rejected');
  assert.ok(Butterfly.generate({ character: 'dame', ward: 'hearth', seals: ['lore', 'lore', 'time'] }).error, 'duplicate seals rejected');
  assert.ok(Butterfly.generate({ character: 'dame', ward: 'hearth', seals: ['lore', 'time', 'wizard'] }).error, 'unknown seal rejected');
  assert.ok(Butterfly.generate({ character: 'wizard', ward: 'hearth', seals: ['lore', 'time', 'kin'] }).error, 'bad character rejected');
  assert.ok(Butterfly.generate({ character: 'dame', ward: 'tower', seals: ['lore', 'time', 'kin'] }).error, 'bad ward rejected');
  assert.ok(Butterfly.darken(Butterfly.generate({ character: 'troll', ward: 'hearth', seals: ['evil', 'liberty', 'troll'] }).spec).darkside, 'dark form is distinct');
});

test('butterfly render: every generated path is valid SVG path data', () => {
  const ARITY = { M: 2, L: 2, H: 1, V: 1, C: 6, S: 4, Q: 4, T: 2, A: 7, Z: 0, m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, q: 4, t: 2, a: 7, z: 0 };
  function checkPath(d) {
    const toks = d.match(/[MmLlHhVvCcSsQqTtAaZz]|-?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?/g) || [];
    if (toks.join('').replace(/\s+/g, '') !== d.replace(/[\s,]+/g, '')) return 'unparsed chars in ' + d;
    let i = 0, cmd = null;
    while (i < toks.length) {
      if (/[MmLlHhVvCcSsQqTtAaZz]/.test(toks[i])) { cmd = toks[i++]; }
      else if (cmd === null) return 'leading number in ' + d;
      else if (cmd === 'M') cmd = 'L';
      else if (cmd === 'm') cmd = 'l';
      if (toks.length - i < ARITY[cmd]) return 'short args for ' + cmd + ' in ' + d;
      for (let k = 0; k < ARITY[cmd]; k++) {
        if (/[MmLlHhVvCcSsQqTtAaZz]/.test(toks[i])) return 'expected number in ' + d;
        i++;
      }
    }
    return null;
  }
  let n = 0;
  for (const ch of Butterfly.CHARACTERS) for (const w of Butterfly.WARDS) {
    for (let i = 0; i < SEALS12.length; i += 2) {
      const trio = [SEALS12[i], SEALS12[(i + 1) % SEALS12.length], SEALS12[(i + 3) % SEALS12.length]];
      const spec = Butterfly.generate({ character: ch, ward: w, seals: trio }).spec;
      for (const svg of [Butterfly.render(spec, { uid: 'v' }), Butterfly.render(Butterfly.darken(spec), { uid: 'd' })]) {
        for (const m of svg.matchAll(/ d="([^"]+)"/g)) {
          n++;
          assert.equal(checkPath(m[1]), null, ch + '/' + w + '/' + trio.join('+'));
        }
      }
    }
  }
  assert.ok(n > 500, 'checked ' + n + ' paths');
});

test('journey page opens with its intro, never a menu', () => {
  // One continuous journey from the intro. The butterfly generator
  // module itself is untouched and covered by the tests above. The
  // journey lives at /melee.html since the First Tablet became the
  // entrance; the page itself is unchanged.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'melee.html'), 'utf8');
  assert.ok(html.includes('id="introRune"'), 'intro rune first');
  const seals = [...html.matchAll(/data-stage="(\d)"/g)].map((m) => +m[1]);
  assert.deepEqual(seals, [0, 1, 2, 3, 4, 5, 6, 7, 8], 'nine stages, in order');
  assert.ok(!html.includes('class="gate'), 'no menu cards');
  assert.ok(!/members online|active now|users joined/i.test(html), 'no faked presence');
});

function launch(dir, port) {
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')],
    { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}` }, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  async function ready() {
    for (let i = 0; i < 100; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) return; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    throw new Error('server did not start');
  }
  const api = async (p, opts, session) => {
    const r = await fetch(base + p, { ...(opts || {}), headers: { 'Content-Type': 'application/json', ...(session ? { Authorization: 'Bearer ' + session } : {}), ...((opts && opts.headers) || {}) } });
    const body = await r.json().catch(() => ({}));
    return { status: r.status, body };
  };
  return { child, base, ready, api };
}

test('metamorphosis: config persists, dark side gates, accords balance, world lives', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-bfly-'));
  const port = 44176;
  const s = launch(dir, port);
  t.after(() => { try { s.child.kill(); } catch {} fs.rmSync(dir, { recursive: true, force: true }); });
  await s.ready();

  async function join(name, email, ageBand, identity) {
    const r = await s.api('/api/v1/accounts', { method: 'POST', body: JSON.stringify({ name, email, ageBand, identity }) });
    assert.equal(r.status, 201, JSON.stringify(r.body));
    const token = decodeURIComponent(r.body.devConfirmUrl.split('token=')[1]);
    const c = await s.api('/api/v1/accounts/confirm', { method: 'POST', body: JSON.stringify({ token }) });
    assert.equal(c.status, 200);
    return { ...c.body.account, email, session: c.body.session };
  }
  const T = await join('Tilda', 't-bfly@example.com', 'adult', 'troll');
  const K = await join('Kaye', 'k-bfly@example.com', 'adult', 'knight');
  const C = await join('Cub', 'c-bfly@example.com', 'soft', 'troll');

  let r = await s.api('/api/v1/onboarding/words', { method: 'PUT', body: JSON.stringify({ love: 'Moths', teach: 'Mending', need: 'Moonlight', publish: true }) }, T.session);
  assert.equal(r.status, 200);
  r = await s.api('/api/v1/onboarding/words', { method: 'PUT', body: JSON.stringify({ love: 'Stone', teach: 'Songs', need: 'Supper', publish: true }) }, K.session);
  assert.equal(r.status, 200);

  // --- configuration validation ---
  const bad = [
    { character: 'troll', ward: 'hearth', seals: ['evil', 'liberty'] },
    { character: 'troll', ward: 'hearth', seals: ['evil', 'evil', 'liberty'] },
    { character: 'wizard', ward: 'hearth', seals: ['evil', 'liberty', 'troll'] },
  ];
  for (const cfg of bad) {
    r = await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify(cfg) }, T.session);
    assert.equal(r.status, 422, JSON.stringify(cfg));
  }

  // --- save, reload, change; data survives every reshaping ---
  const combo = { character: 'troll', ward: 'hearth', seals: ['evil', 'liberty', 'troll'], prefs: { motion: 'reduced', simple: false, darksideOptIn: false } };
  r = await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify(combo) }, T.session);
  assert.equal(r.status, 200);
  assert.equal(r.body.darkside.eligible, true, 'adult troll combo is eligible');
  assert.equal(r.body.darkside.open, false, 'but closed without opt-in');
  assert.equal(r.body.spec.darkside, false);
  assert.equal(r.body.version, 1);
  const again = await s.api('/api/v1/me/butterfly', {}, T.session);
  assert.deepEqual(again.body.spec, r.body.spec, 'choices survive refresh');
  assert.deepEqual(again.body.config.seals, ['evil', 'liberty', 'troll']);
  r = await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify({ character: 'dame', ward: 'lantern', seals: ['good', 'kin', 'lore'], prefs: { motion: 'full', simple: false, darksideOptIn: false } }) }, T.session);
  assert.equal(r.status, 200);
  assert.equal(r.body.version, 2, 'choices change at any time');
  assert.notDeepEqual(r.body.spec, again.body.spec);
  const kept = await s.api('/api/v1/onboarding/words', {}, T.session);
  assert.equal(kept.body.words.love.display, 'Moths', 'reshaping deletes no knowledge');

  // --- the gate: opt-in opens for grown consent; never for Soft ---
  await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify(combo) }, T.session);
  r = await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify({ ...combo, prefs: { motion: 'full', simple: false, darksideOptIn: true } }) }, T.session);
  assert.equal(r.body.darkside.open, true);
  assert.equal(r.body.spec.darkside, true, 'the butterfly changes into its dark form');
  r = await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify({ character: 'knight', ward: 'hearth', seals: ['evil', 'liberty', 'troll'], prefs: { motion: 'full', simple: false, darksideOptIn: true } }) }, K.session);
  assert.equal(r.body.darkside.eligible, false, 'a knight is no worse a person for missing a theatrical gate');
  assert.equal(r.body.darkside.open, false);
  r = await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify({ ...combo, prefs: { motion: 'full', simple: false, darksideOptIn: true } }) }, C.session);
  assert.equal(r.body.darkside.eligible, false, 'children always remain Soft');
  assert.equal(r.body.darkside.open, false);
  // reversible: stepping back restores the light form, keeps everything
  r = await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify(combo) }, T.session);
  assert.equal(r.body.darkside.open, false);
  assert.equal(r.body.spec.darkside, false);

  // --- the rule is editable configuration, not canon ---
  const rule0 = await s.api('/api/v1/butterfly/rule');
  assert.equal(rule0.body.rule.version, 1);
  r = await s.api('/api/v1/butterfly/rule', { method: 'PUT', body: JSON.stringify({ character: 'knight', seals: ['good', 'kin', 'lore'] }) }, K.session);
  assert.equal(r.status, 200);
  assert.equal(r.body.rule.version, 2);
  const after = await s.api('/api/v1/me/butterfly', {}, T.session);
  assert.equal(after.body.darkside.eligible, false, 'the old combination answers no longer');
  r = await s.api('/api/v1/me/butterfly', { method: 'PUT', body: JSON.stringify({ character: 'knight', ward: 'bridge', seals: ['good', 'kin', 'lore'], prefs: { motion: 'full', simple: false, darksideOptIn: true } }) }, K.session);
  assert.equal(r.body.darkside.open, true, 'the new rule governs');
  await s.api('/api/v1/butterfly/rule', { method: 'PUT', body: JSON.stringify({ character: 'troll', seals: ['evil', 'liberty', 'troll'] }) }, K.session);

  // --- accords: open discussion, labelled opinion, counted-not-binding polls ---
  const ask = async (acct, text) => {
    const x = await s.api('/api/v1/questions', { method: 'POST', body: JSON.stringify({ text, seals: ['dame', 'knight', 'troll'], publicConsent: true }) }, acct.session);
    assert.equal(x.status, 201, JSON.stringify(x.body));
    return x.body.thread;
  };
  const qT = await ask(T, 'Do you believe in God?');
  const qK = await ask(K, 'What does justice mean?');
  r = await s.api('/api/v1/accords', { method: 'POST', body: JSON.stringify({ threadId: qK.id }) }, K.session);
  assert.equal(r.status, 201);
  const accordId = r.body.accord.id;
  r = await s.api('/api/v1/accords', { method: 'POST', body: JSON.stringify({ threadId: qK.id }) }, T.session);
  assert.equal(r.body.duplicate, true);
  r = await s.api(`/api/v1/accords/${accordId}/sources`, { method: 'POST', body: JSON.stringify({ title: 'A charter', url: 'not-a-link' }) }, K.session);
  assert.equal(r.status, 422);
  r = await s.api(`/api/v1/accords/${accordId}/sources`, { method: 'POST', body: JSON.stringify({ title: 'A charter of rights', url: 'https://example.com/charter', note: 'Read the whole text.' }) }, T.session);
  assert.equal(r.status, 201);
  r = await s.api(`/api/v1/accords/${accordId}/perspectives`, { method: 'POST', body: JSON.stringify({ label: 'Restraint', text: 'Justice needs limits to stay just.' }) }, K.session);
  assert.equal(r.status, 201);
  assert.equal(r.body.accord.perspectives[0].kind, 'opinion', 'perspectives arrive labelled');
  r = await s.api(`/api/v1/accords/${accordId}/poll`, { method: 'POST', body: JSON.stringify({ question: 'Should the Accord keep meeting?', options: ['Yes', 'No'] }) }, T.session);
  assert.equal(r.status, 403, 'only the founder sets the poll');
  r = await s.api(`/api/v1/accords/${accordId}/poll`, { method: 'POST', body: JSON.stringify({ question: 'Should the Accord keep meeting?', options: ['Yes', 'No', 'Ask the moon'] }) }, K.session);
  assert.equal(r.status, 200);
  r = await s.api(`/api/v1/accords/${accordId}/votes`, { method: 'POST', body: JSON.stringify({ option: 0 }) }, T.session);
  assert.equal(r.status, 200);
  r = await s.api(`/api/v1/accords/${accordId}/votes`, { method: 'POST', body: JSON.stringify({ option: 2 }) }, T.session);
  assert.equal(r.body.accord.poll.options[0].votes, 0, 'a changed vote moves, never doubles');
  assert.equal(r.body.accord.poll.options[2].votes, 1);
  assert.equal(r.body.accord.poll.myVote, 2);
  // blocking hides a blocked author's thread — and the Accord layered on it
  await s.api('/api/v1/blocks', { method: 'POST', body: JSON.stringify({ userId: K.id }) }, T.session);
  const listed = await s.api('/api/v1/accords', {}, T.session);
  assert.ok(!listed.body.accords.some((a) => a.id === accordId), 'mutual invisibility holds inside Accords');
  await s.api('/api/v1/blocks/' + K.id, { method: 'DELETE' }, T.session);
  const relisted = await s.api('/api/v1/accords', {}, T.session);
  assert.equal(relisted.body.accords.find((a) => a.id === accordId).perspectives.length, 1, 'unblocking restores the shared view');

  // --- the world grows from real events only ---
  let w = (await s.api('/api/v1/world', {}, T.session)).body.world;
  assert.ok(w.books.some((b) => b.id === qT.id), 'a real question becomes a book');
  assert.ok(w.lights.some((l) => l.canonical === 'moths'), 'a shared word becomes a light');
  assert.ok(w.events.some((e) => e.type === 'question.published'), 'event vocabulary is declarative');
  r = await s.api('/api/v1/keeps', { method: 'POST', body: JSON.stringify({ name: 'Moonlit Mend', threadIds: [qT.id] }) }, T.session);
  assert.equal(r.status, 201);
  w = (await s.api('/api/v1/world', {}, T.session)).body.world;
  assert.ok(w.doorways.some((k) => k.name === 'Moonlit Mend' && k.rooms === 1), 'a new Keep raises a doorway');
  assert.ok(w.events.some((e) => e.type === 'keep.created'), 'keep creation is an auditable event');
  // the wisp: a first reply guides, dismissal rests it, privates never surface
  r = await s.api(`/api/v1/threads/${qT.id}/replies`, { method: 'POST', body: JSON.stringify({ body: 'Yes, and here is why.', seals: ['dame', 'knight', 'troll'], publicConsent: true }) }, K.session);
  assert.equal(r.status, 201);
  await s.api('/api/v1/dispatch/messages', { method: 'POST', body: JSON.stringify({ to: K.id, body: 'wisp-whisper-secret' }) }, T.session);
  w = (await s.api('/api/v1/world', {}, T.session)).body.world;
  assert.ok(w.guidance.some((g) => g.threadId === qT.id), 'first replies guide attention');
  assert.ok(!JSON.stringify(w).includes('wisp-whisper-secret'), 'private mail never reaches the world');
  assert.ok(w.events.some((e) => e.type === 'thread.replied' && e.threadId === qT.id));
  r = await s.api('/api/v1/world/dismiss', { method: 'POST', body: JSON.stringify({ threadId: qT.id }) }, T.session);
  assert.equal(r.status, 200);
  w = (await s.api('/api/v1/world', {}, T.session)).body.world;
  assert.ok(!w.guidance.some((g) => g.threadId === qT.id), 'dismissal rests the wisp');
  // safety still rules the world: darkside threads hide from Soft eyes
  await s.api(`/api/v1/threads/${qK.id}/darkside`, { method: 'PUT', body: JSON.stringify({ darkside: true }) }, K.session);
  const wc = (await s.api('/api/v1/world', {}, C.session)).body.world;
  assert.ok(!wc.books.some((b) => b.id === qK.id), 'Soft travellers never see Dark Side books');
  const wk = (await s.api('/api/v1/world', {}, K.session)).body.world;
  assert.ok(wk.books.some((b) => b.id === qK.id), 'grown eyes still see');
});
