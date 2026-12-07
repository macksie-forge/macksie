'use strict';
/* DEAD LINKS — the functionality + clarity pass (2026-12-01) found two
   server-composed faces pointing at addresses that do not exist:
   · the Manor-key-confirmed page linked "Enter your Manor" to
     /realm.html — the Manor was RETIRED and /realm.html was the honest
     404 by ruling. (Run #10, 2026-12-05: the ruling reversed — Lane D
     brought realm.html up to the words law and it serves again; the
     key-confirmed page now truthfully links to the Manor, and this
     test pins the new truth instead.)
   · the mailing-list confirm error pages linked "sign up again on the
     homepage" to /#join — the porch has no #join anchor; its Scroll
     section is #scroll. The links now land on the form they name.
     (2026-12-02: the founder's one-viewport order struck the Scroll
     form from the porch — it stands on its own page, /enter — and
     the links land there now.)
   · /api/v1/docs named the same dead Manor as the project's home;
     it now names the entrance.
   These pins hold all three honest. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');

let portSeq = 45210;
async function withServer(t, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-deadlinks-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  t.after(() => { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
  return fn(base);
}

test('dead links: the Manor serves again (run #10 ruling) and the key page says so', async (t) => {
  await withServer(t, async (base) => {
    const docs = await (await fetch(base + '/api/v1/docs')).json();
    assert.equal(docs.home, 'Entrance — /', 'the docs name the entrance as home');
    const serverSrc = fs.readFileSync(path.join(__dirname, '..', 'server.js'), 'utf8');
    assert.ok(!serverSrc.includes('href="/#join"'), 'no composed page links to the missing #join anchor');
    assert.ok(!serverSrc.includes('There is no Manor page on this website'), 'the retired-Manor line is gone — the Manor serves again');
    assert.ok(serverSrc.includes('href="/realm.html"'), 'the key-confirmed page links to the Manor it names');
    const manor = await fetch(base + '/realm.html');
    assert.equal(manor.status, 200, 'the Manor page the key page names actually serves');
  });
});

test('dead links: the confirm error page lands on the Scroll form', async (t) => {
  await withServer(t, async (base) => {
    const page = await (await fetch(base + '/confirm?token=bogus-token')).text();
    assert.ok(page.includes('href="/enter"'), 'the sign-up-again link names the Scroll page');
    const scroll = await (await fetch(base + '/enter')).text();
    assert.ok(scroll.includes('id="scrollForm"'), 'the Scroll page carries the form the link names');
    const porch = await (await fetch(base + '/')).text();
    assert.ok(!porch.includes('id="scroll"'), 'the porch carries no Scroll section any more (the 2026-12-02 one-viewport order)');
    assert.ok(!porch.includes('id="join"'), 'the porch has no #join anchor (the old link was dead)');
  });
});
