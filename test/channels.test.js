'use strict';
/* THE CHANNELS — a bring-your-own IPTV player (founder ruling
   2026-11-28 19:44: "No don't put my channels live! Those are for
   me! But make it so somebody can put xtream and m3u playlists like
   any other IPTV player").

   Proven here: no catalog is bundled or kept server-side (the old
   founder-catalog roads answer 404); a visitor's own Xtream codes,
   asked with in a POST body, return their own provider's answers; an
   M3U address is fetched under the gate; playback runs through
   opaque tokens and the visitor's credentials NEVER appear in a
   served byte, a board view, or any file in the data dir — except,
   when a troll explicitly keeps a source under their name, their own
   record alone, which only their own /me shows back. Link-local /
   metadata addresses are refused even when "entered". */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const http = require('node:http');
const { spawn } = require('node:child_process');

let portSeq = 44710;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-channels-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  Object.assign(env, extraEnv || {});
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  try {
    for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    await fn(base, dir);
  } finally { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
}
async function jpost(base, p, body, headers) {
  const r = await fetch(base + p, { method: 'POST', headers: { 'Content-Type': 'application/json', ...(headers || {}) }, body: JSON.stringify(body || {}) });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
async function jget(base, p, headers) {
  const r = await fetch(base + p, { headers: headers || {} });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
let ipSeq = 0;
async function makeTroll(base, email, name) {
  const ip = `10.12.0.${++ipSeq}`;
  const r = await jpost(base, '/api/v1/trolls/signup', { email, name, consent: true, password: 'under-the-bridge-9' }, { 'X-Forwarded-For': ip });
  assert.equal(r.status, 201, `signup ${name}: ${JSON.stringify(r.body)}`);
  const conf = await fetch(r.body.devConfirmUrl);
  assert.equal(conf.status, 200);
  const cookies = conf.headers.getSetCookie ? conf.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_troll='));
  assert.ok(cookie, 'confirm sets the troll cookie');
  const token = decodeURIComponent(cookie.split(';')[0].split('=')[1]);
  await conf.text();
  return { token, name, auth: { Authorization: `Bearer ${token}` } };
}
function dataDirFiles(dir) {
  const out = [];
  (function walk(d) {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const p = path.join(d, e.name);
      if (e.isDirectory()) walk(p); else out.push(p);
    }
  })(dir);
  return out;
}

/* ---------- the fixture provider (the visitor's own, in miniature) ---------- */
const FIX_USER = 'fixtureuser';
const FIX_PASS = 'FIXTURESECRET-never-served';
function fixtureProvider() {
  return http.createServer((req, res) => {
    const u = new URL(req.url, 'http://fixture');
    const host = req.headers.host;
    if (u.pathname === '/player_api.php') {
      if (u.searchParams.get('username') !== FIX_USER || u.searchParams.get('password') !== FIX_PASS) { res.writeHead(403); return res.end('no'); }
      const action = u.searchParams.get('action');
      res.writeHead(200, { 'Content-Type': 'application/json' });
      if (action === 'get_live_categories') return res.end(JSON.stringify([
        { category_id: '1', category_name: 'News' }, { category_id: '2', category_name: 'Films' },
      ]));
      if (action === 'get_live_streams') return res.end(JSON.stringify([
        { stream_id: 101, name: 'Alpha News', category_id: '1' },
        { stream_id: 102, name: 'Beta Film', category_id: '2' },
      ]));
      if (action === 'get_short_epg') return res.end(JSON.stringify({
        epg_listings: [
          { id: 'e1', title: Buffer.from('Morning Wire').toString('base64'), start_timestamp: '1764475200', end_timestamp: '1764478800', now_playing: '1', has_archive: '1' },
        ],
      }));
      if (action === 'get_series_info') return res.end(JSON.stringify({
        seasons: { '1': [{ season_number: 1 }] },
        episodes: { '1': [{ id: '9001', title: 'The First Stone', container_extension: 'mp4', season: 1, episode_num: 1 }] },
      }));
      return res.end('[]');
    }
    if (u.pathname === `/live/${FIX_USER}/${FIX_PASS}/101.m3u8`) {
      res.writeHead(200, { 'Content-Type': 'application/vnd.apple.mpegurl' });
      return res.end('#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:10,\nseg-101-a.ts\n#EXTINF:10,\nhttp://' + host + '/live/' + FIX_USER + '/' + FIX_PASS + '/seg-101-b.ts\n');
    }
    if (u.pathname === `/live/${FIX_USER}/${FIX_PASS}/102.m3u8`) {
      res.writeHead(302, { Location: '/edge/pl-102.m3u8' });
      return res.end();
    }
    if (u.pathname === '/edge/pl-102.m3u8') {
      res.writeHead(200, { 'Content-Type': 'application/vnd.apple.mpegurl' });
      return res.end('#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:10,\nseg-102-a.ts\n');
    }
    if (u.pathname === '/list.m3u') {
      res.writeHead(200, { 'Content-Type': 'text/plain' });
      return res.end('#EXTM3U\n#EXTINF:-1 group-title="News",Alpha News\nhttp://' + host + '/live/' + FIX_USER + '/' + FIX_PASS + '/101.m3u8\n#EXTINF:-1 group-title="Films",Beta Film\nhttp://' + host + '/live/' + FIX_USER + '/' + FIX_PASS + '/102.m3u8\n');
    }
    if (u.pathname.endsWith('.ts')) { res.writeHead(200, { 'Content-Type': 'video/mp2t' }); return res.end('FAKESEGMENT'); }
    res.writeHead(404); return res.end('no');
  });
}
async function withFixture(fn) {
  const fx = fixtureProvider();
  await new Promise((r) => fx.listen(0, '127.0.0.1', r));
  const origin = `http://127.0.0.1:${fx.address().port}`;
  try { await fn(origin); } finally { fx.close(); }
}

/* ---------- no bundled catalog: the founder's roads are gone ---------- */
test('channels: no catalog is bundled — the old roads answer 404 and the data dir holds no codes', async () => {
  await withServer({}, async (base, dir) => {
    for (const p of ['/api/v1/iptv/status', '/api/v1/iptv/groups', '/api/v1/iptv/channels', '/api/v1/iptv/play/101']) {
      const r = await fetch(base + p);
      assert.equal(r.status, 404, `${p} is gone`);
      await r.text();
    }
    assert.ok(!fs.existsSync(path.join(dir, 'xtream.json')), 'no codes file is read or kept');
    const ivy = await (await fetch(base + '/ivy')).text();
    assert.ok(ivy.includes('/api/v1/iptv/xtream'), 'the ivy carries the bring-your-own player');
    assert.ok(!ivy.includes('/api/v1/iptv/groups') && !ivy.includes('/api/v1/iptv/channels?'), 'the ivy carries no catalog road');
  });
});

/* ---------- the xtream road ---------- */
test('channels: the visitor\'s own xtream codes bring their own catalog', async () => {
  await withFixture(async (origin) => {
    await withServer({}, async (base) => {
      const cats = await jpost(base, '/api/v1/iptv/xtream', { server: origin, username: FIX_USER, password: FIX_PASS, action: 'get_live_categories' });
      assert.equal(cats.status, 200, JSON.stringify(cats.body));
      assert.deepEqual(cats.body.map((c) => c.category_name), ['News', 'Films']);
      const streams = await jpost(base, '/api/v1/iptv/xtream', { server: origin, username: FIX_USER, password: FIX_PASS, action: 'get_live_streams' });
      assert.equal(streams.status, 200);
      assert.deepEqual(streams.body.map((s) => s.name), ['Alpha News', 'Beta Film']);
      assert.ok(!JSON.stringify(streams.body).includes(FIX_PASS), 'the answer carries no credential');

      const wrong = await jpost(base, '/api/v1/iptv/xtream', { server: origin, username: FIX_USER, password: 'wrong-password', action: 'get_live_streams' });
      assert.equal(wrong.status, 502, 'a refused login is a plain closed door');
      assert.ok(!JSON.stringify(wrong.body).includes('wrong-password'), 'a refused code is never echoed');

      const noPass = await jpost(base, '/api/v1/iptv/xtream', { server: origin, username: FIX_USER, action: 'get_live_streams' });
      assert.equal(noPass.status, 422, 'no password, no asking');
      const badAction = await jpost(base, '/api/v1/iptv/xtream', { server: origin, username: FIX_USER, password: FIX_PASS, action: 'delete_everything' });
      assert.equal(badAction.status, 422, 'actions are an allowlist');
      const credsInUrl = await jpost(base, '/api/v1/iptv/xtream', { server: `http://${FIX_USER}:${FIX_PASS}@127.0.0.1:9`, username: FIX_USER, password: FIX_PASS, action: 'get_live_streams' });
      assert.equal(credsInUrl.status, 422, 'codes travel in their own fields, never in the address');
      const meta = await jpost(base, '/api/v1/iptv/xtream', { server: 'http://169.254.169.254', username: FIX_USER, password: FIX_PASS, action: 'get_live_streams' });
      assert.equal(meta.status, 403, 'the metadata address is refused even when entered');
    });
  });
});

/* ---------- the guide road: EPG + series info ride the same gate ---------- */
test('channels: the guide askings (EPG, series info) pass the same allowlist and gate', async () => {
  await withFixture(async (origin) => {
    await withServer({}, async (base) => {
      const epg = await jpost(base, '/api/v1/iptv/xtream', { server: origin, username: FIX_USER, password: FIX_PASS, action: 'get_short_epg', stream_id: '101', limit: '4' });
      assert.equal(epg.status, 200, JSON.stringify(epg.body));
      assert.equal(epg.body.epg_listings.length, 1);
      assert.ok(!JSON.stringify(epg.body).includes(FIX_PASS), 'the guide answer carries no credential');

      const info = await jpost(base, '/api/v1/iptv/xtream', { server: origin, username: FIX_USER, password: FIX_PASS, action: 'get_series_info', series_id: '77' });
      assert.equal(info.status, 200, JSON.stringify(info.body));
      assert.equal(info.body.episodes['1'][0].title, 'The First Stone');

      const badParam = await jpost(base, '/api/v1/iptv/xtream', { server: origin, username: FIX_USER, password: FIX_PASS, action: 'get_short_epg', stream_id: '101;drop' });
      assert.equal(badParam.status, 422, 'guide parameters are shape-checked like the rest');
      const meta = await jpost(base, '/api/v1/iptv/xtream', { server: 'http://169.254.169.254', username: FIX_USER, password: FIX_PASS, action: 'get_short_epg', stream_id: '101' });
      assert.equal(meta.status, 403, 'the metadata wall stands on the guide road too');
    });
  });
});

/* ---------- playback through the token gate ---------- */
test('channels: playback is token-gated, rewritten, and credential-free', async () => {
  await withFixture(async (origin) => {
    await withServer({}, async (base, dir) => {
      const streamUrl = `${origin}/live/${FIX_USER}/${FIX_PASS}/101.m3u8`;
      const mint = await jpost(base, '/api/v1/iptv/play', { url: streamUrl, origin });
      assert.equal(mint.status, 200, JSON.stringify(mint.body));
      assert.ok(mint.body.src.startsWith('/api/v1/iptv/hls?t='), 'the browser is handed a token, never an address');
      assert.ok(!mint.body.src.includes(FIX_PASS) && !mint.body.src.includes(FIX_USER), 'the token names nothing');

      const play = await fetch(base + mint.body.src);
      assert.equal(play.status, 200);
      const playlist = await play.text();
      assert.ok(playlist.includes('/api/v1/iptv/hls?t='), 'segments are rewritten through the token gate');
      assert.ok(!playlist.includes(FIX_PASS) && !playlist.includes(FIX_USER), 'the playlist carries no credential');
      const segPath = playlist.split(/\r?\n/).find((l) => l.startsWith('/api/v1/iptv/hls'));
      const seg = await fetch(base + segPath);
      assert.equal(seg.status, 200);
      assert.equal(await seg.text(), 'FAKESEGMENT', 'the segment itself flows through the gate');

      // the provider's redirect to its edge playlist is followed + rewritten
      const mint2 = await jpost(base, '/api/v1/iptv/play', { url: `${origin}/live/${FIX_USER}/${FIX_PASS}/102.m3u8`, origin });
      const play2 = await fetch(base + mint2.body.src);
      assert.equal(play2.status, 200, 'a provider redirect is followed');
      const pl2 = await play2.text();
      assert.ok(pl2.includes('/api/v1/iptv/hls?t=') && !pl2.includes(FIX_PASS), 'edge playlist rewritten, no credential');

      const forged = await fetch(base + '/api/v1/iptv/hls?t=forged-token');
      assert.equal(forged.status, 404, 'a forged token opens nothing');
      await forged.text();

      const offHome = await jpost(base, '/api/v1/iptv/play', { url: 'http://192.168.1.5/live/x.m3u8', origin });
      assert.equal(offHome.status, 403, 'an address off the entered origin must be a public host');
      const linkLocal = await jpost(base, '/api/v1/iptv/play', { url: 'http://169.254.169.254/latest/meta-data', origin: 'http://169.254.169.254' });
      assert.equal(linkLocal.status, 403, 'link-local is refused even as its own origin');

      // nothing the visitor brought was written anywhere on this server
      for (const f of dataDirFiles(dir)) {
        const bytes = fs.readFileSync(f, 'utf8');
        assert.ok(!bytes.includes(FIX_PASS) && !bytes.includes(FIX_USER), `no credential rests in ${path.basename(f)}`);
      }
    });
  });
});

/* ---------- the m3u road ---------- */
test('channels: an m3u address is fetched under the gate and its lines play', async () => {
  await withFixture(async (origin) => {
    await withServer({}, async (base) => {
      const r = await fetch(base + '/api/v1/iptv/m3u', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ url: `${origin}/list.m3u` }) });
      assert.equal(r.status, 200);
      const text = await r.text();
      assert.ok(text.includes('#EXTINF:-1 group-title="News",Alpha News'), 'the playlist itself answers');
      const entry = text.split(/\r?\n/).find((l) => l.startsWith('http') && l.includes('101.m3u8'));
      assert.ok(entry, 'an entry line is there to play');
      const mint = await jpost(base, '/api/v1/iptv/play', { url: entry, origin });
      assert.equal(mint.status, 200);
      const play = await fetch(base + mint.body.src);
      assert.equal(play.status, 200, 'a playlist entry plays through the gate');
      await play.text();

      const meta = await jpost(base, '/api/v1/iptv/m3u', { url: 'http://169.254.169.254/list.m3u' });
      assert.equal(meta.status, 403, 'the metadata address is refused even when entered');
      const junk = await jpost(base, '/api/v1/iptv/m3u', { url: 'ftp://example.com/list.m3u' });
      assert.equal(junk.status, 422, 'playlists travel by http or https only');
    });
  });
});

/* ---------- a troll may keep a source — under their name only ---------- */
test('channels: a troll\'s kept source is theirs alone', async () => {
  await withFixture(async (origin) => {
    await withServer({}, async (base, dir) => {
      const keeper = await makeTroll(base, 'wicket@example.com', 'Wicket');
      const other = await makeTroll(base, 'bramble@example.com', 'Bramble');
      const src = { kind: 'xtream', server: origin, username: FIX_USER, password: FIX_PASS };

      let r = await jpost(base, '/api/v1/trolls/iptv', { source: src });
      assert.equal(r.status, 401, 'no key, no keeping');
      r = await jpost(base, '/api/v1/trolls/iptv', { source: { kind: 'xtream', server: 'not a url', username: 'x', password: 'y' } }, keeper.auth);
      assert.equal(r.status, 422, 'a broken source is refused');
      r = await jpost(base, '/api/v1/trolls/iptv', { source: src }, keeper.auth);
      assert.equal(r.status, 200, `keep: ${JSON.stringify(r.body)}`);
      assert.equal(r.body.iptv.username, FIX_USER);

      const mine = await jget(base, '/api/v1/trolls/me', keeper.auth);
      assert.equal(mine.body.iptv.server, origin, 'my own /me shows my source back to me');
      const theirs = await jget(base, '/api/v1/trolls/me', other.auth);
      assert.equal(theirs.body.iptv, null, 'no one else\'s /me carries it');

      for (const p of ['/api/v1/trolls/board', '/api/v1/trolls/plaza', '/api/v1/trolls/commons', '/api/v1/trolls/ivy', '/api/v1/trolls/harp']) {
        const view = await jget(base, p);
        assert.ok(!JSON.stringify(view.body).includes(FIX_PASS), `${p} never carries a kept credential`);
      }

      // on disk it rests in exactly one file: the troll store itself
      const holders = dataDirFiles(dir).filter((f) => fs.readFileSync(f, 'utf8').includes(FIX_PASS));
      assert.equal(holders.length, 1, `the kept code rests in one file only: ${holders.map((h) => path.basename(h)).join(',')}`);
      assert.ok(/troll/i.test(path.basename(holders[0])), 'and that file is the troll store');

      r = await jpost(base, '/api/v1/trolls/iptv', { source: null }, keeper.auth);
      assert.equal(r.status, 200);
      const after = await jget(base, '/api/v1/trolls/me', keeper.auth);
      assert.equal(after.body.iptv, null, 'forgetting works');
    });
  });
});
