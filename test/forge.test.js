'use strict';
/* Mission 008 acceptance: real history, accurate divergence and parents,
   inspectable diffs, graceful empties, UNKNOWNs, one record for both
   interfaces, no leaks, other projects untouched. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { spawn, execFileSync } = require('node:child_process');

const SH = (dir, ...args) => execFileSync('git', args, { cwd: dir, timeout: 15000, stdio: ['ignore', 'pipe', 'ignore'] }).toString('utf8');
function launch(dir, port, env) {
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')],
    { env: { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, ...(env || {}) }, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  async function ready() {
    for (let i = 0; i < 100; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) return; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    throw new Error('server did not start');
  }
  const api = async (p, opts) => {
    const r = await fetch(base + p, { ...(opts || {}) });
    const body = await r.json().catch(() => ({}));
    return { status: r.status, body };
  };
  return { child, base, ready, api };
}
function makeRepo(kind) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'forge-' + kind + '-'));
  SH(dir, 'init', '-q');
  SH(dir, 'config', 'user.name', 'Forge Test');
  SH(dir, 'config', 'user.email', 'forge-test@example.com');
  return dir;
}

function makeLanding() {
  // A hermetic stand-in for the original macksie-landing checkout.
  // The two history tests below once assumed the suite ran inside that
  // checkout: its directory name became the world slug and its real
  // history supplied the moments (baseline b13dc2906585 had no
  // caterpillar; head did). The entrance no longer lives inside a Git
  // checkout anywhere -- on the founder's machines and in production
  // it is a plain directory -- so the default world never materialized
  // and the tests failed before asserting anything about the API.
  // This fixture rebuilds the same shape locally: a repo named
  // macksie-landing whose first commit predates the caterpillar and
  // whose head carries it, with pinned commit dates so the eon
  // chronology order is deterministic. The API behavior under test is
  // unchanged; only the fixture's provenance moved.
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'forge-landing-'));
  const dir = path.join(root, 'macksie-landing');
  fs.mkdirSync(path.join(dir, 'public'), { recursive: true });
  fs.mkdirSync(path.join(dir, 'preview'), { recursive: true });
  SH(dir, 'init', '-q', '-b', 'master');
  SH(dir, 'config', 'user.name', 'Forge Test');
  SH(dir, 'config', 'user.email', 'forge-test@example.com');
  const commit = (msg, day) => execFileSync('git', ['commit', '-qm', msg], {
    cwd: dir, timeout: 15000, stdio: ['ignore', 'pipe', 'ignore'],
    env: { ...process.env, GIT_AUTHOR_DATE: '2026-01-' + day + 'T00:00:00Z', GIT_COMMITTER_DATE: '2026-01-' + day + 'T00:00:00Z' },
  });
  // baseline: an index page, no creature anywhere in it
  fs.writeFileSync(path.join(dir, 'public', 'index.html'),
    '<!doctype html>\n<html><head><title>MACKSIE</title></head><body><p>The door is shut.</p></body></html>\n');
  SH(dir, 'add', '.');
  commit('the landing, before the creature', '01');
  const baseline = SH(dir, 'rev-parse', 'HEAD').trim();
  // head: the caterpillar arrives, the stage opens, a picture is kept
  fs.copyFileSync(path.join(__dirname, '..', 'public', 'caterpillar.js'), path.join(dir, 'public', 'caterpillar.js'));
  fs.writeFileSync(path.join(dir, 'public', 'index.html'),
    '<!doctype html>\n<html><head><title>MACKSIE</title></head><body><div class="cat-stage"></div><p>The door is open.</p></body></html>\n');
  fs.writeFileSync(path.join(dir, 'preview', 'landing.png'),
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x01, 0x00, 0x01, 0xff, 0xfe]));
  SH(dir, 'add', '.');
  commit('the caterpillar arrives', '02');
  return { root, dir, baseline };
}

test('forge: real history, divergence, parents, diffs, unknowns', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-forge-'));
  const port = 44180;
  const landing = makeLanding();
  const s = launch(dir, port, { MACKSIE_FORGE_WORLDS: landing.dir });
  t.after(() => { try { s.child.kill(); } catch {} fs.rmSync(dir, { recursive: true, force: true }); fs.rmSync(landing.root, { recursive: true, force: true }); });
  await s.ready();
  const F = (p, opts) => s.api('/api/forge/v1' + p, opts);

  // worlds: only authorized repositories appear
  let r = await F('/worlds');
  assert.equal(r.status, 200);
  assert.ok(r.body.worlds.some((w) => w.slug === 'macksie-landing' && w.head && !w.empty), 'landing world with real head');
  r = await F('/worlds/../etc');
  assert.equal(r.status, 404, 'traversal is not a world');
  r = await F('/worlds', { method: 'POST' });
  assert.equal(r.status, 405, 'forge is read-only');

  // timelines: real branches, accurate divergence
  r = await F('/worlds/macksie-landing/timelines');
  assert.equal(r.status, 200);
  const names = r.body.timelines.map((x) => x.name);
  assert.ok(names.includes('master'), 'master timeline present');
  for (const x of r.body.timelines) {
    assert.ok(x.head && x.lastCommitAt, x.name + ' has head and date');
    assert.ok('ahead' in x && 'behind' in x && 'diverged' in x, x.name + ' carries divergence');
  }

  // moments: paginated, stable, parents resolve
  r = await F('/worlds/macksie-landing/moments?timeline=master&limit=2');
  assert.equal(r.status, 200);
  assert.equal(r.body.moments.length, 2);
  assert.equal(typeof r.body.hasMore, 'boolean');
  const first = r.body.moments[0];
  assert.ok(/^[0-9a-f]{40}$/.test(first.sha), 'full object identity, never truncated ids');
  for (const p of first.parents) {
    const pr = await F('/worlds/macksie-landing/moments/' + p);
    assert.equal(pr.status, 200, 'parent ' + p.slice(0, 12) + ' resolves');
  }
  r = await F('/worlds/macksie-landing/moments?timeline=master&limit=2');
  assert.deepEqual(r.body.moments.map((m) => m.sha), [first.sha, (await F('/worlds/macksie-landing/moments?timeline=master&limit=2')).body.moments[1].sha], 'same records every read');
  r = await F('/worlds/macksie-landing/moments?timeline=..%2Fx&limit=2');
  assert.equal(r.status, 422, 'ill-formed timeline rejected');
  r = await F('/worlds/macksie-landing/moments?timeline=no-such-line&limit=2');
  assert.equal(r.status, 404, 'missing timeline is 404, not invented');

  // diff: real, inspectable
  r = await F('/worlds/macksie-landing/diff/' + first.sha);
  assert.equal(r.status, 200);
  assert.ok(r.body.diff.length > 0, 'a real diff to inspect');
  assert.equal(typeof r.body.secretsRedacted, 'number');
  r = await F('/worlds/macksie-landing/diff/xyz');
  assert.equal(r.status, 422);
  r = await F('/worlds/macksie-landing/diff/0000000000000000000000000000000000000000');
  assert.equal(r.status, 404);

  // milestones + eon + deployments: honest UNKNOWNs where unverified
  r = await F('/worlds/macksie-landing/milestones');
  assert.equal(r.status, 200);
  assert.ok(Array.isArray(r.body.milestones), 'milestones array (possibly empty → UI shows UNKNOWN)');
  r = await F('/worlds/macksie-landing/eon?limit=10');
  assert.equal(r.status, 200);
  const evs = r.body.events;
  assert.ok(evs.length > 0 && evs.length <= 10, 'bounded chronology');
  for (let i = 1; i < evs.length; i++) assert.ok(evs[i - 1].gitAt >= evs[i].gitAt, 'date-sorted, git time labeled as such');
  assert.ok(evs.every((e) => e.verifiedAt === null), 'no invented verification times');
  r = await F('/worlds/macksie-landing/deployments');
  assert.equal(r.body.unknown, true, 'no record file → UNKNOWN, not assumed');

  // codex bridge: explicit fingerprint, defensive when catalog absent
  r = await F('/worlds/macksie-landing/codex/HEAD');
  assert.equal(r.status, 422, 'a Git object id is not accepted as a file fingerprint');
  r = await F('/worlds/macksie-landing/codex/e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
  assert.equal(r.status, 200);
  assert.equal(r.body.unknown, true, 'master has no catalog — UNKNOWN, honestly');
});

test('forge: empty repos, secrets, verified deployments, one record', async (t) => {
  const emptyRepo = makeRepo('empty');
  const leakRepo = makeRepo('leak');
  fs.writeFileSync(path.join(leakRepo, 'notes.txt'), 'just a grocery list: oats, honey\n');
  fs.writeFileSync(path.join(leakRepo, 'deploy.env'), 'password = hunter2-test-only-secret\ntoken = ghp_faketoken0123456789abcdefghij\nuser = plain-farmer\n');
  SH(leakRepo, 'add', '.');
  SH(leakRepo, 'commit', '-qm', 'add notes and (regrettable) deploy env');
  const depFile = path.join(os.tmpdir(), 'forge-dep-' + Date.now() + '.json');
  fs.writeFileSync(depFile, JSON.stringify([{ id: 'dep-1', at: '2026-11-01T00:00:00Z', commit: 'abc123', where: 'staging', by: 'Muse Bot' }]));
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-forge-'));
  const port = 44181;
  const s = launch(dir, port, { MACKSIE_FORGE_WORLDS: emptyRepo + ':' + leakRepo, MACKSIE_FORGE_DEPLOYMENTS: depFile });
  t.after(() => {
    try { s.child.kill(); } catch {}
    fs.rmSync(dir, { recursive: true, force: true });
    fs.rmSync(emptyRepo, { recursive: true, force: true });
    fs.rmSync(leakRepo, { recursive: true, force: true });
    fs.rmSync(depFile, { force: true });
  });
  await s.ready();
  const F = (p, opts) => s.api('/api/forge/v1' + p, opts);

  const slugOf = async (needle) => (await F('/worlds')).body.worlds.find((w) => w.path === needle).slug;
  const emptySlug = await slugOf(emptyRepo);
  const leakSlug = await slugOf(leakRepo);

  // empty repository works, gracefully
  let r = await F('/worlds/' + emptySlug + '/timelines');
  assert.equal(r.status, 200);
  assert.equal(r.body.empty, true);
  assert.deepEqual(r.body.timelines, []);
  r = await F('/worlds/' + emptySlug + '/milestones');
  assert.equal(r.body.empty, true);
  r = await F('/worlds/' + emptySlug + '/eon');
  assert.deepEqual(r.body.events, []);

  // secrets scrubbed at display, history intact underneath
  const head = (await F('/worlds/' + leakSlug + '/moments?timeline=master&limit=1')).body.moments[0].sha;
  r = await F('/worlds/' + leakSlug + '/diff/' + head);
  assert.equal(r.status, 200);
  assert.ok(!r.body.diff.includes('hunter2-test-only-secret'), 'password value not exposed');
  assert.ok(!r.body.diff.includes('ghp_faketoken0123456789abcdefghij'), 'token value not exposed');
  assert.ok(r.body.diff.includes('[redacted:secret]'), 'redaction is labeled');
  assert.ok(r.body.diff.includes('plain-farmer') && r.body.diff.includes('oats, honey'), 'ordinary content intact');
  assert.ok(r.body.note && /untouched/.test(r.body.note), 'presentation-layer honesty note');
  const raw = SH(leakRepo, 'show', '--format=', head);
  assert.ok(raw.includes('hunter2-test-only-secret'), 'real history NOT rewritten');

  // verified deployments come from the explicit record
  r = await F('/worlds/' + leakSlug + '/deployments');
  assert.equal(r.status, 200);
  assert.ok(!r.body.unknown && r.body.deployments[0].id === 'dep-1', 'explicit record honored');

  // graphical + text interfaces share one fetch layer and one menu
  const js = fs.readFileSync(path.join(__dirname, '..', 'public', 'forge.js'), 'utf8');
  assert.equal((js.match(/await fetch\(/g) || []).length, 1, 'single fetch site');
  assert.ok((js.match(/forgeFetch\(/g) || []).length > 8, 'both interfaces share the fetch layer');
  for (const item of ['01 EXPLORE WORLDS', '02 CHOOSE TIMELINE', '03 VIEW MOMENTS', '04 LOOKING GLASS', '05 VIEW MILESTONES', '06 RETURN', '07 CODEX LOOKUP']) {
    assert.ok(js.includes(item), 'console offers ' + item);
  }
});

test('eon: travel real history, compare moments, preview safely', async (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-forge-'));
  const port = 44183;
  const landing = makeLanding();
  const s = launch(dir, port, { MACKSIE_FORGE_WORLDS: landing.dir });
  t.after(() => { try { s.child.kill(); } catch {} fs.rmSync(dir, { recursive: true, force: true }); fs.rmSync(landing.root, { recursive: true, force: true }); });
  await s.ready();
  const F = (p, opts) => s.api('/api/forge/v1' + p, opts);
  const BEFORE = landing.baseline.slice(0, 12); // baseline: no caterpillar anywhere in it
  const head = (await F('/worlds')).body.worlds.find((w) => w.slug === 'macksie-landing').head;

  // file browser through time
  let r = await F('/worlds/macksie-landing/tree/' + head + '?path=');
  assert.equal(r.status, 200);
  assert.ok(r.body.entries.some((e) => e.name === 'public' && e.kind === 'tree'), 'root lists the public tree');
  r = await F('/worlds/macksie-landing/tree/' + head + '?path=public');
  assert.ok(r.body.entries.some((e) => e.name === 'index.html'), 'subdirectory opens');
  // the verified discovery: no caterpillar before, creature after
  r = await F('/worlds/macksie-landing/file/' + BEFORE + '?path=public%2Fcaterpillar.js');
  assert.equal(r.status, 404, 'before the caterpillar existed: 404, not invented');
  r = await F('/worlds/macksie-landing/file/' + head + '?path=public%2Fcaterpillar.js');
  assert.equal(r.status, 200);
  assert.ok(r.body.bytes > 1000 && r.body.text.includes('cat-svg'), 'the creature, as kept');
  // determinism: same moment reads identically twice
  const again = await F('/worlds/macksie-landing/file/' + head + '?path=public%2Fcaterpillar.js');
  assert.equal(again.body.text, r.body.text);
  // binary named, never rendered
  r = await F('/worlds/macksie-landing/file/' + head + '?path=preview%2Flanding.png');
  assert.equal(r.status, 200);
  assert.equal(r.body.binary, true);
  assert.equal(r.body.text, null, 'no bytes, no execution vector');
  // traversal and nonsense rejected
  for (const bad of ['..%2Fx', '%2Fetc%2Fpasswd', 'a%2F.%2Fb', 'public%2F..%2Fserver.js']) {
    r = await F('/worlds/macksie-landing/file/' + head + '?path=' + bad);
    assert.equal(r.status, 422, bad + ' refused');
  }
  r = await F('/worlds/macksie-landing/tree/' + head + '?path=' + encodeURIComponent('public/../server.js'));
  assert.equal(r.status, 422);
  r = await F('/worlds/macksie-landing/file/xyz?path=public%2Findex.html');
  assert.equal(r.status, 422);
  r = await F('/worlds/macksie-landing/file/' + head + '?path=public');
  assert.equal(r.status, 422, 'a directory is not a file');
  // compare across history
  r = await F('/worlds/macksie-landing/compare?a=' + BEFORE + '&b=' + head + '&path=public%2Findex.html');
  assert.equal(r.status, 200);
  assert.equal(r.body.identical, false);
  assert.ok(r.body.diff.includes('cat-stage') || r.body.diff.length > 0, 'real changes shown');
  r = await F('/worlds/macksie-landing/compare?a=' + head + '&b=' + head + '&path=public%2Findex.html');
  assert.equal(r.body.identical, true);
  // file endpoint answers JSON, never executable content types
  const raw = await fetch(s.base + '/api/forge/v1/worlds/macksie-landing/file/' + head + '?path=' + encodeURIComponent('public/index.html'));
  assert.ok((raw.headers.get('content-type') || '').includes('application/json'), 'JSON envelope only');
  // preview sandbox + console commands ship in the client
  const js = fs.readFileSync(path.join(__dirname, '..', 'public', 'forge.js'), 'utf8');
  assert.ok(js.includes("setAttribute('sandbox', '')") && js.includes('srcdoc'), 'sandboxed preview, scripts shut');
  for (const item of ['08 EON CHRONOLOGY', '09 TRAVEL', '10 COMPARE', '11 READ FILE']) {
    assert.ok(js.includes(item), 'console offers ' + item);
  }
});

test('game-only website: gates serve, forge console stays out of browsers', async (t) => {
  // The forge API (/api/forge/v1/*) is unchanged and covered above. The
  // old console page moved to the Android app, and its own assets
  // (forge.js, forge.css) still 404 like every other internal page.
  // The public Forge window at /forge.html is NOT the console: the
  // founder opened it to browsers on 2026-11-28, and api.test.js
  // covers it standing open.
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-forge-'));
  const port = 44182;
  const s = launch(dir, port);
  t.after(() => { try { s.child.kill(); } catch {} fs.rmSync(dir, { recursive: true, force: true }); });
  await s.ready();
  for (const p of ['/', '/triangle.html', '/grid.html', '/black-gate.html']) {
    const r = await fetch(s.base + p);
    assert.equal(r.status, 200, p + ' serves');
  }
  // (/realm.html left this list in run 10, lane D: the Manor page was
  // brought up to the words law and promoted to the served set.)
  for (const p of ['/forge.js', '/forge.css', '/m.html', '/accords']) {
    const r = await fetch(s.base + p);
    assert.equal(r.status, 404, p + ' is not browser-accessible');
  }
});
