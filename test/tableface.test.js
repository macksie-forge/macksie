'use strict';
/* THE ROUND TABLE'S FACE — the design pass reaches the Table
   (2026-11-30). The audit carried the Table's decision surfaces as
   design-pass debt: "bare forms where YES/NO buttons + marks belong."
   The recorded pass (founder's law, carried in the build log since
   item (b)): buttons, not boxes; YES/NO-shaped answers for moderation
   decisions; the marks stand on the decision surface; and every face
   wears the porch's visual language — the deep-space field, the
   glowing title, hairline rows instead of bordered boxes, standing
   and marks counted in tally pips with their words beside them
   (the Plaza's shape).
   This pass changed PRESENTATION ONLY: the same roads, the same
   payloads, the same decision words (Place / Restore / Reject /
   Grant / Decline / Seal / Clear / Open the board / Place on the
   shelf / Let it flow / Place in the column stand exactly as they
   stood), the same moderation semantics. These tests pin the new
   shape so the debt cannot quietly regrow, and pin that the roads
   and words survived the move. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { spawn } = require('node:child_process');

const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'keepers.html'), 'utf8');

test('tableface: the court wears the modern system — flat ground, quiet title', () => {
  /* The 2026-11-30 reimagination (founder's order, DESIGN.md) retired
     the deep-space field and the glowing title this test once pinned;
     the court wears the same flat system as every other room now. */
  const PRO = fs.readFileSync(path.join(__dirname, '..', 'public', 'pro.css'), 'utf8');
  assert.ok(PRO.includes('background:var(--bg)') && html.includes('/pro.css'), 'the flat modern ground (pro.css)');
  assert.ok(!html.includes('radial-gradient(1000px 700px at 50% -10%,#18103c'), 'the deep-space field is retired');
  assert.ok(!html.includes('text-shadow'), 'the glowing title is retired');
  assert.ok(/h1\{[^}]*font-size:24px/.test(PRO), 'the quiet title size (pro.css)');
  assert.ok(!html.includes('background:#070514'), 'the old flat background is gone');
});

test('tableface: buttons, not boxes — cases are hairline rows, decisions are buttons', () => {
  assert.ok(!html.includes('.card{'), 'no bordered box rule remains');
  assert.ok(!html.includes("className = 'card'") && !html.includes('className = \'card\''), 'no case renders as a card');
  const PROF = fs.readFileSync(path.join(__dirname, '..', 'public', 'pro.css'), 'utf8');
  assert.ok(html.includes('.case{') && /\.case,[^{]*\{[^}]*border:1px solid var\(--line\)/.test(PROF), 'cases stand as hairline-bordered rows (pro.css)');
  assert.ok(html.includes('/pro.css'), 'the shared professional stylesheet dresses the buttons');
  assert.ok(html.includes('.acts{display:flex;gap:10px;flex-wrap:wrap'), 'decisions stand in a button row');
});

test('tableface: the marks stand on the decision surface, counted in pips with their words', () => {
  assert.ok(html.includes("const tally = (n) =>"), 'the tally counter rides the page (the Plaza shape)');
  assert.ok(html.includes("mark('⚔ Blade', p.marks.blade)"), 'post marks render as word + pips');
  assert.ok(html.includes("mark('⚔ Blade', c.marks.blade)"), 'column marks render as word + pips');
  assert.ok(html.includes('🕯 Candle') && html.includes('💀 Skull'), 'all three marks named');
  assert.ok(html.includes('✶ standing ${tally(p.authorRep)}'), 'standing counted in pips');
  assert.ok(!html.includes('⚔ blade ${p.marks.blade}'), 'marks no longer buried as numerals in the meta line');
});

test('tableface: every decision word stands exactly as it stood', () => {
  for (const w of ['Place on the board', 'To Plaza', 'To Commons', 'Restore', 'Reject',
    'Grant', 'Decline', 'Seal', 'Clear', 'Mark redeemed (Core ledger shows it spent)',
    'Take back', 'Open the board', 'Place on the shelf', 'Refuse', 'Let it flow',
    'Place in the column']) {
    assert.ok(html.includes(w), 'decision word stands: ' + w);
  }
});

test('tableface: the same roads carry the court — nothing moved', () => {
  for (const r of ['/api/v1/keepers/auth', '/api/v1/keepers/queue', '/api/v1/keepers/decide',
    '/api/v1/keepers/decide-application', '/api/v1/keepers/decide-meet',
    '/api/v1/keepers/claims/resolve', '/api/v1/keepers/claims/revoke',
    '/api/v1/keepers/boards/decide', '/api/v1/keepers/decide-shop',
    '/api/v1/keepers/decide-pulse', '/api/v1/trolls/keeper/herald']) {
    assert.ok(html.includes(r), 'road stands: ' + r);
  }
  for (const a of ['data-decide=', 'data-grant=', 'data-decline=', 'data-meet-seal=', 'data-meet-clear=',
    'data-claim-resolve=', 'data-claim-revoke=', 'data-board-open=', 'data-board-decline=',
    'data-shop-place=', 'data-shop-refuse=', 'data-pulse-place=', 'data-pulse-refuse=',
    'data-herald-place=', 'data-herald-restore=', 'data-herald-reject=']) {
    assert.ok(html.includes(a), 'decision hook stands: ' + a);
  }
});

test('tableface: the words law stands — name, one plain sentence, labelled controls, the stone', () => {
  assert.ok(html.includes('data-i18n="keepersTitle">THE ROUND TABLE<'), 'the name in words on top');
  assert.ok(html.includes('data-i18n="keepersIntro"'), 'the one plain explaining sentence');
  assert.ok(html.includes("This is the Round Table's court, where the Table reads reports and held posts and decides what stands."), 'the plain opening sentence stands under the title');
  assert.ok(html.includes('<nav><a href="/" aria-label="The First Tablet">✶ Home</a></nav>'), 'the way out stands: ✶ Home to the porch');
  assert.ok(html.includes('<label for="key"'), 'the key field carries its label');
  assert.ok(html.includes('<script src="/lang.js"></script>'), 'the language stone keeps working over the page');
});

let portSeq = 46100;
test('tableface: the court is served whole at /the-keepers', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-tableface-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  try {
    for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    const r = await fetch(base + '/the-keepers');
    assert.equal(r.status, 200, 'the court answers');
    const served = await r.text();
    assert.equal(served, html, 'the served bytes are the built page, whole');
  } finally { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
});
