'use strict';
/* FREE SHELVES — HERALD + MUSEUM (founder's order 2026-12-01 ~14:44,
   generalized by the Modules Plan P4 wave): every public module full
   of REAL free content, sources named, tip line under every item.
   - HERALD: 5 whole newspaper issues from the Library of Congress
     "Chronicling America" collection (public domain; each issue's
     existence and each paper's title verified against the Library's
     own pages on 2026-12-01; every link answered 200).
   - MUSEUM: 6 real works from open collections — 4 from The Met
     Open Access (each object's own API record read on 2026-12-01:
     title, artist, date, medium, isPublicDomain true) and 2 from
     Wikimedia Commons (NASA's Blue Marble; Van Gogh's Starry Night).
     Every image URL answered 206 image/jpeg on 2026-12-01. The Met
     cards link to the Met's own Collection API record for the object
     (answered 200) — the Met's website pages answered 429 from every
     exit tried on 2026-12-01, so the pretty pages were NOT wired.
   Both pages carry the page-level donate slot to /bank, and every
   free item carries the house tip line naming its own source.
   - PLAY (the door game page): 6 real free, openly licensed games,
     each verified on 2026-12-01 — the official site answered 200
     and the licence was read at the project's own home (SuperTuxKart
     COPYING: GPL v3+ code, CC art; 0 A.D. project overview: GPL v2
     code, CC BY-SA 3.0 art; Freedoom COPYING: BSD 3-clause; Luanti
     README: LGPL v2.1+; SuperTux LICENSE.txt: GPL v3; OpenTTD about
     page: GPL v2). The game page gained its donate slot with this
     shelf — it had none before.
   - PHOTOS (space 7's new public page): 6 real photographs, all
     public domain, all read at their Wikimedia Commons file pages
     on 2026-12-01 (licence + maker from each file's own record):
     Earthrise (William Anders, NASA), Buzz Aldrin on the Moon
     (Neil Armstrong, NASA), Migrant Mother (Dorothea Lange, FSA /
     Library of Congress), The Tetons and the Snake River (Ansel
     Adams, NPS), The Pillars of Creation and The Hubble Ultra Deep
     Field (NASA/ESA Hubble teams). Every image URL is the file's
     own upload.wikimedia.org thumbnail and answered 206 image/jpeg
     on 2026-12-01; every file page answered 200. DROPPED: Alfred
     Stieglitz's "The Steerage" at The Met — the Met's own API
     record says isPublicDomain false, so it was NOT wired. The
     page says honestly that members' own photos live in the app
     and are not public here, and the porch wires space 7 as a
     door to /photos with that same honest line.
   - KNOW (the boards page, below the boards): 6 real places where
     knowledge is free for everyone, each verified on 2026-12-01 —
     the official home answered 200 from this machine and the
     licence was read at the source (Wikipedia: CC BY-SA 4.0, read
     in its own footer; OpenStax: CC BY 4.0, read in its books' own
     front matter at openstax.org; MIT OpenCourseWare: CC BY-NC-SA
     4.0, read on MIT's own terms page; Wikibooks: CC BY-SA 4.0,
     read on Wikibooks:Copyrights; Wikisource: its own copyright
     policy — every work public domain or under a free licence;
     Standard Ebooks: public domain, read on its own About page).
     The boards page gained its donate slot with this shelf — it
     had none before. DROPPED: the CIA World Factbook — its
     official home now serves a farewell post ("The World
     Factbook has sunset… The World Factbook is gone"), so there
     is no Factbook left to link to; Project Gutenberg — its home
     answered 503 from this machine on every attempt (its known
     bot block), so it was NOT wired; the 1911 Encyclopædia
     Britannica at Wikisource — the page stands and its copyright
     notice reads "(expired)", but its own URL never answered 200
     from this machine (429 on repeated attempts), so it is named
     inside the Wikisource card instead of linked on its own. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { spawn } = require('node:child_process');

let portSeq = 44910;
async function withServer(fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-freeshelf-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  try {
    for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    await fn(base);
  } finally { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
}

const HERALD_ISSUES = [
  ['New-York Tribune', 'November 11, 1918', 'https://www.loc.gov/item/sn83030214/1918-11-11/ed-1/'],
  ['New-York Tribune', 'April 16, 1912', 'https://www.loc.gov/item/sn83030214/1912-04-16/ed-1/'],
  ['The San Francisco Call', 'April 16, 1912', 'https://www.loc.gov/item/sn85066387/1912-04-16/ed-1/'],
  ['The San Francisco Call', 'April 19, 1906', 'https://www.loc.gov/item/sn85066387/1906-04-19/ed-1/'],
  ['The Evening World', 'June 15, 1904', 'https://www.loc.gov/item/sn83030193/1904-06-15/ed-1/'],
];

test('herald free shelf: five real Chronicling America issues, each with its tip line', async () => {
  await withServer(async (base) => {
    const html = await (await fetch(base + '/herald')).text();
    assert.ok(html.includes('Free Shelf, Old Newspapers'), 'the free shelf stands in words');
    assert.ok(html.includes('Whole issues of real newspapers from the Library of Congress'), 'the shelf explains itself in one plain sentence');
    assert.equal((html.match(/class="paper"/g) || []).length, 5, 'exactly five newspaper cards');
    for (const [paper, date, url] of HERALD_ISSUES) {
      assert.ok(html.includes(paper) && html.includes(date), `card stands: ${paper}, ${date}`);
      assert.ok(html.includes(`href="${url}"`), `issue link stands: ${url}`);
    }
    assert.equal((html.match(/class="tipline"/g) || []).length, 5, 'one tip line per newspaper');
    assert.ok(html.includes('Free, from</span> Library of Congress, Chronicling America'), 'the tip line names the Library of Congress');
    assert.equal((html.match(/Licence: Public domain/g) || []).length, 5, 'every card states its licence in plain words');
    assert.ok(html.includes('class="donate"') && html.includes('data-i18n="donateLink">Donate to support Macksie'), 'the page carries the donate slot to /bank');
  });
});

const MUSEUM_WORKS = [
  ['Under the Wave off Kanagawa (The Great Wave)', 'Katsushika Hokusai', 'https://images.metmuseum.org/CRDImages/as/web-large/DP130155.jpg', 'https://collectionapi.metmuseum.org/public/collection/v1/objects/45434'],
  ['Self-Portrait with a Straw Hat', 'Vincent van Gogh', 'https://images.metmuseum.org/CRDImages/ep/web-large/DT1502_cropped2.jpg', 'https://collectionapi.metmuseum.org/public/collection/v1/objects/436532'],
  ['Self-Portrait', 'Rembrandt van Rijn', 'https://images.metmuseum.org/CRDImages/ep/web-large/DP-16323-001.jpg', 'https://collectionapi.metmuseum.org/public/collection/v1/objects/437397'],
  ['A Bear Walking', 'Leonardo da Vinci', 'https://images.metmuseum.org/CRDImages/rl/web-large/DP324213.jpg', 'https://collectionapi.metmuseum.org/public/collection/v1/objects/459184'],
  ['The Earth Seen from Apollo 17 (The Blue Marble)', 'Apollo 17', 'The_Earth_seen_from_Apollo_17.jpg?width=640', 'https://commons.wikimedia.org/wiki/File:The_Earth_seen_from_Apollo_17.jpg'],
  ['The Starry Night', 'Vincent van Gogh', 'Van_Gogh_-_Starry_Night_-_Google_Art_Project.jpg?width=640', 'https://commons.wikimedia.org/wiki/File:Van_Gogh_-_Starry_Night_-_Google_Art_Project.jpg'],
];

test('museum free shelf: six real open-access works, each pictured, sourced, and tipped', async () => {
  await withServer(async (base) => {
    const html = await (await fetch(base + '/museum')).text();
    assert.ok(html.includes('Free Shelf, Works Anyone May See'), 'the free shelf stands in words');
    assert.ok(html.includes('Real works from open collections that share them freely with everyone.'), 'the shelf explains itself in one plain sentence');
    assert.equal((html.match(/class="work"/g) || []).length, 6, 'exactly six work cards');
    for (const [title, maker, img, link] of MUSEUM_WORKS) {
      assert.ok(html.includes(title) && html.includes(maker), `card stands: ${title} by ${maker}`);
      assert.ok(html.includes(img), `the work's own picture stands: ${img}`);
      assert.ok(html.includes(`href="${link}"`), `source link stands: ${link}`);
    }
    assert.equal((html.match(/class="tipline"/g) || []).length, 6, 'one tip line per work');
    assert.ok(html.includes('Free, from</span> The Met Open Access') && html.includes('Free, from</span> Wikimedia Commons'), 'the tip lines name their collections');
    assert.equal((html.match(/Licence: Public domain/g) || []).length, 6, 'every card states its licence in plain words');
    assert.ok(html.includes('class="donate"') && html.includes('data-i18n="donateLink">Donate to support Macksie'), 'the page carries the donate slot to /bank');
    // the members' catalog still stands below the shelf, untouched
    assert.ok(html.includes("fetch('/api/v1/museum')") && html.includes('No thing stands in the museum yet.'), 'the member catalog and its honest empty still stand');
  });
});

const PLAY_GAMES = [
  ['SuperTuxKart', 'supertuxkart.net', 'GNU GPL v3 or later', 'https://supertuxkart.net/'],
  ['0 A.D.', 'play0ad.com', 'GNU GPL v2', 'https://play0ad.com/'],
  ['Freedoom', 'freedoom.github.io', 'BSD licence', 'https://freedoom.github.io/'],
  ['Luanti', 'luanti.org', 'GNU LGPL v2.1 or later', 'https://www.luanti.org/'],
  ['SuperTux', 'supertux.org', 'GNU GPL v3', 'https://www.supertux.org/'],
  ['OpenTTD', 'openttd.org', 'GNU GPL v2', 'https://www.openttd.org/'],
];

test('play free shelf: six real free games on the door game page, each with its tip line', async () => {
  await withServer(async (base) => {
    const html = await (await fetch(base + '/game')).text();
    assert.ok(html.includes('Free Shelf, Free Games'), 'the free shelf stands in words');
    assert.ok(html.includes('Real games that are free for everyone, made by open communities and shared under free licences.'), 'the shelf explains itself in one plain sentence');
    assert.equal((html.match(/class="gamecard"/g) || []).length, 6, 'exactly six game cards');
    for (const [name, source, licence, url] of PLAY_GAMES) {
      assert.ok(html.includes(`<h3>${name}</h3>`), `card stands: ${name}`);
      assert.ok(html.includes(`Source: ${source}`), `card names its source: ${source}`);
      assert.ok(html.includes(licence), `card states its licence in plain words: ${licence}`);
      assert.ok(html.includes(`href="${url}"`), `official site link stands: ${url}`);
      assert.ok(html.includes(`Free, from</span> ${source}.`), `the tip line names the source: ${source}`);
    }
    assert.equal((html.match(/class="tipline"/g) || []).length, 6, 'one tip line per game');
    assert.ok(html.includes('class="donate"') && html.includes('data-i18n="donateLink">Donate to support Macksie'), 'the page carries the donate slot to /bank');
    // the shelf stands after the game and its panels, before the closing nav
    const stuckAt = html.indexOf('If you get stuck');
    const shelfAt = html.indexOf('id="free-shelf"');
    const navAt = html.indexOf('<nav>', shelfAt);
    assert.ok(stuckAt >= 0 && shelfAt > stuckAt && navAt > shelfAt, 'the shelf stands after the stuck panel and before the closing nav');
    // the game itself and its honest note stand untouched beside the shelf
    assert.ok(html.includes('<iframe class="game" src="/melee.html"'), 'the locked game still stands in its frame');
    assert.ok(html.includes('winning does not unlock an app download'), 'the honest note stands: winning unlocks nothing (lane W1 wording)');
  });
});

const PHOTOS = [
  ['Earthrise', 'William Anders', 'December 24, 1968', 'NASA, via Wikimedia Commons', 'https://upload.wikimedia.org/wikipedia/commons/thumb/a/a8/NASA-Apollo8-Dec24-Earthrise.jpg/960px-NASA-Apollo8-Dec24-Earthrise.jpg', 'https://commons.wikimedia.org/wiki/File:NASA-Apollo8-Dec24-Earthrise.jpg'],
  ['Buzz Aldrin on the Moon', 'Neil Armstrong', 'July 20, 1969', 'NASA, via Wikimedia Commons', 'https://upload.wikimedia.org/wikipedia/commons/thumb/9/98/Aldrin_Apollo_11_original.jpg/960px-Aldrin_Apollo_11_original.jpg', 'https://commons.wikimedia.org/wiki/File:Aldrin_Apollo_11_original.jpg'],
  ['Migrant Mother', 'Dorothea Lange', 'March 1936', 'Library of Congress, via Wikimedia Commons', 'https://upload.wikimedia.org/wikipedia/commons/thumb/5/54/Lange-MigrantMother02.jpg/960px-Lange-MigrantMother02.jpg', 'https://commons.wikimedia.org/wiki/File:Lange-MigrantMother02.jpg'],
  ['The Tetons and the Snake River', 'Ansel Adams', '1942', 'Wikimedia Commons', 'https://upload.wikimedia.org/wikipedia/commons/thumb/2/21/Adams_The_Tetons_and_the_Snake_River.jpg/960px-Adams_The_Tetons_and_the_Snake_River.jpg', 'https://commons.wikimedia.org/wiki/File:Adams_The_Tetons_and_the_Snake_River.jpg'],
  ['The Pillars of Creation', 'Hubble Heritage Team', '2014', 'NASA and ESA, via Wikimedia Commons', 'https://upload.wikimedia.org/wikipedia/commons/thumb/8/81/Pillars_of_creation_2014_HST_WFC3-UVIS_full-res.jpg/960px-Pillars_of_creation_2014_HST_WFC3-UVIS_full-res.jpg', 'https://commons.wikimedia.org/wiki/File:Pillars_of_creation_2014_HST_WFC3-UVIS_full-res.jpg'],
  ['The Hubble Ultra Deep Field', 'Koekemoer', '2014', 'NASA and ESA, via Wikimedia Commons', 'https://upload.wikimedia.org/wikipedia/commons/thumb/6/69/NASA-HS201427a-HubbleUltraDeepField2014-20140603.jpg/960px-NASA-HS201427a-HubbleUltraDeepField2014-20140603.jpg', 'https://commons.wikimedia.org/wiki/File:NASA-HS201427a-HubbleUltraDeepField2014-20140603.jpg'],
];

test('photos free shelf: six real public-domain photographs, each pictured, sourced, and tipped', async () => {
  await withServer(async (base) => {
    const res = await fetch(base + '/photos');
    assert.equal(res.status, 200, '/photos answers at its clean road');
    const html = await res.text();
    assert.ok(html.includes('The Photos'), 'the room stands in words');
    assert.ok(html.includes("Photos is Macksie's room for photographs"), 'the room explains itself in one plain sentence');
    // the honest line: members' own photos are NOT public here
    assert.ok(html.includes("A member's own photos live in the Macksie app, synced between their own machines, and they are not public here."), 'the members-honesty line stands');
    assert.ok(html.includes('Free Shelf, Photographs Anyone May See'), 'the free shelf stands in words');
    assert.ok(html.includes('Real photographs from open collections that share them freely with everyone.'), 'the shelf explains itself in one plain sentence');
    assert.equal((html.match(/class="work"/g) || []).length, 6, 'exactly six photograph cards');
    for (const [title, maker, date, source, img, link] of PHOTOS) {
      assert.ok(html.includes(title) && html.includes(maker) && html.includes(date), `card stands: ${title} by ${maker}, ${date}`);
      assert.ok(html.includes(`Source: ${source}`), `card names its source: ${source}`);
      assert.ok(html.includes(`src="${img}"`), `the photograph itself stands: ${img}`);
      assert.ok(html.includes(`href="${link}"`), `source link stands: ${link}`);
    }
    assert.equal((html.match(/class="tipline"/g) || []).length, 6, 'one tip line per photograph');
    assert.equal((html.match(/Free, from<\/span> Wikimedia Commons\./g) || []).length, 6, 'every tip line names Wikimedia Commons');
    assert.equal((html.match(/Licence: Public domain/g) || []).length, 6, 'every card states its licence in plain words');
    assert.ok(html.includes('class="donate"') && html.includes('data-i18n="donateLink">Donate to support Macksie'), 'the page carries the donate slot to /bank');
    // none of the Museum shelf's six works is repeated here
    for (const other of ['Under the Wave off Kanagawa', 'Self-Portrait with a Straw Hat', 'A Bear Walking', 'The Starry Night', 'The Earth Seen from Apollo 17'])
      assert.ok(!html.includes(other), 'no Museum work repeated: ' + other);
  });
});

const KNOW_PLACES = [
  ['Wikipedia', 'en.wikipedia.org', 'Creative Commons Attribution-ShareAlike (CC BY-SA 4.0)', 'https://en.wikipedia.org/wiki/Main_Page'],
  ['OpenStax', 'openstax.org', 'Creative Commons Attribution (CC BY 4.0)', 'https://openstax.org/'],
  ['MIT OpenCourseWare', 'ocw.mit.edu', 'Creative Commons Attribution-NonCommercial-ShareAlike (CC BY-NC-SA 4.0)', 'https://ocw.mit.edu/'],
  ['Wikibooks', 'en.wikibooks.org', 'Creative Commons Attribution-ShareAlike (CC BY-SA 4.0)', 'https://en.wikibooks.org/wiki/Main_Page'],
  ['Wikisource', 'en.wikisource.org', 'Public domain or a free licence', 'https://en.wikisource.org/wiki/Main_Page'],
  ['Standard Ebooks', 'standardebooks.org', 'Public domain', 'https://standardebooks.org/'],
];

test('know free shelf: six real free knowledge places below the boards, each with its tip line', async () => {
  await withServer(async (base) => {
    const html = await (await fetch(base + '/boards')).text();
    assert.ok(html.includes('Free Shelf, Knowledge That Belongs to Everyone'), 'the free shelf stands in words');
    assert.ok(html.includes('Real places on the open internet where knowledge is free for everyone.'), 'the shelf explains itself in plain words');
    assert.equal((html.match(/class="knowcard"/g) || []).length, 6, 'exactly six knowledge cards');
    for (const [name, source, licence, url] of KNOW_PLACES) {
      assert.ok(html.includes(`<h3>${name}</h3>`), `card stands: ${name}`);
      assert.ok(html.includes(`Source: ${source}`), `card names its source: ${source}`);
      assert.ok(html.includes(`Licence: ${licence}`), `card states its licence in plain words: ${licence}`);
      assert.ok(html.includes(`href="${url}"`), `official home link stands: ${url}`);
      assert.ok(html.includes(`Free, from</span> ${source}.`), `the tip line names the source: ${source}`);
    }
    assert.equal((html.match(/class="tipline"/g) || []).length, 6, 'one tip line per place');
    assert.ok(html.includes('class="donate"') && html.includes('data-i18n="donateLink">Donate to support Macksie'), 'the page carries the donate slot to /bank');
    // the boards themselves stand untouched above the shelf
    assert.ok(html.includes('id="boards"') && html.includes("fetch('/api/v1/boards')"), 'the boards and their live loading stand untouched');
    const boardsAt = html.indexOf('id="boards"');
    const shelfAt = html.indexOf('id="free-shelf"');
    const navAt = html.indexOf('<nav>', shelfAt);
    assert.ok(boardsAt >= 0 && shelfAt > boardsAt && navAt > shelfAt, 'the shelf stands below the boards and before the closing nav');
  });
});

test('photos: the lapis home wires Photos as a tile, its line still honest', () => {
  // The 33-space door table is retired with the old grid
  // (2026-12-22): Photos is a tile on the lapis grid, a plain
  // link, and its line says where photos live: kept at home.
  const index = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  assert.ok(index.includes('href="/photos"'), 'the Photos tile opens /photos');
  assert.ok(index.includes('Photos: Your photos and albums, kept at home.'), 'the Photos line says photos are kept at home');
  assert.ok(!index.includes('Members only: Photos lives in the app'), 'the old non-door line is gone');
});
