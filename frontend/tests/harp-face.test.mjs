import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

/* Lane Harp (2026-12-22): the finished music and podcast room.
 * Every road the room calls must already stand in the Core, every list
 * fills from the Core's answer and nothing else, and the face wears the
 * lapis finish in plain words. */
import {
  harpRoads, episodeKey, parseKey, clock, minutes, cleanText, harpWords, musicView, songItem,
  trackItem, audioFiles, shuffled, nextIndex, nextRepeat, showView, saveShowBody, episodeView,
  valueRecipients, resumeView, playbackMap, jumpBackIn, newEpisodes, downloadView, savedCopy,
  downloadsMoving, playbackRecord, harpLives, feedAddress, createShowBody, SPEEDS, SLEEP_CHOICES,
} from '../src/api/harp.js';

const read = (rel) => readFileSync(new URL(rel, import.meta.url), 'utf8');
const page = read('../src/pages/HarpPage.jsx');
const logic = read('../src/api/harp.js');
const css = read('../src/styles/HarpPage.css');
const coreHarp = read('../../core/src/routes/harp.rs');
const coreLists = read('../../core/src/routes/playlists.rs');
const coreLibrary = read('../../core/src/routes/library.rs');

function mockInvoke(answer = () => ({})) {
  const calls = [];
  const before = globalThis.window;
  globalThis.window = {
    __TAURI_INTERNALS__: { invoke: async (command, args) => { calls.push({ command, ...args }); return answer(command, args); } },
    location: { port: '', origin: '' },
  };
  globalThis.window.parent = globalThis.window;
  return { calls, restore: () => { globalThis.window = before; } };
}

test('harp: every road the room calls is a route the Core already serves', () => {
  const used = [...logic.matchAll(/`?"?(\/api\/v1\/(?:harp|library)\/[a-z\-/]+)/g)].map((m) => m[1].replace(/\/$/, ''));
  assert.ok(used.length >= 15, 'the room walks the Harp roads');
  const routes = [...`${coreHarp}\n${coreLists}\n${coreLibrary}`.matchAll(/"(\/api\/v1\/[^"]+)"/g)].map((m) => m[1]);
  for (const path of new Set(used)) {
    const known = routes.some((route) => {
      const pattern = new RegExp(`^${route.replace(/\{[^}]+\}/g, '[^/]+')}`);
      return route === path || pattern.test(path) || route.startsWith(path);
    });
    assert.ok(known, `${path} is a Core route`);
  }
  assert.doesNotMatch(logic, /\/api\/v1\/harp\/(likes|hearts|follow-maker|stations|chapters|transcripts|lyrics|boost|rooms)/, 'no invented roads');
});

test('harp: the roads speak exactly the Core\'s methods, paths and bodies', async () => {
  const { calls, restore } = mockInvoke(() => ({ list: { id: 'l1' }, episode_keys: [] }));
  try {
    await harpRoads.search('  folk tales ');
    await harpRoads.episodes(75075);
    await harpRoads.saveShow(showView({ id: 9, title: 'A show', author: 'Ann', url: 'https://feed.example/rss', artwork: 'https://img.example/a.png' }));
    await harpRoads.unsaveShow(9);
    await harpRoads.playbackFor('pi:9:44');
    await harpRoads.setPlayback({ episode_key: 'pi:9:44', position_seconds: 61, duration_seconds: 600, finished: false, speed_milli: 1250 });
    await harpRoads.setEpisodeQueue(['pi:9:44']);
    await harpRoads.startDownload('pi:9:44', { title: 'Ep', audio: 'https://cdn.example/e.mp3' });
    await harpRoads.music('Folk/Old');
    await harpRoads.enqueue('t-1');
    await harpRoads.saveList({ name: 'Mornings', items: [] });
    await harpRoads.saveList({ id: 'l1', name: 'Mornings', items: [{ source: 'music', key: 'a.mp3', title: 'a', by: '' }] });
    await harpRoads.removeList('l1');
    await harpRoads.myEpisodes('show 1');
    await harpRoads.submitShow('s1');
    await harpRoads.lives();
    assert.deepEqual(calls.map((c) => [c.method, c.path]), [
      ['GET', '/api/v1/harp/discover?q=folk%20tales'],
      ['GET', '/api/v1/harp/episodes?feed_id=75075'],
      ['POST', '/api/v1/harp/saved-shows'],
      ['DELETE', '/api/v1/harp/saved-shows?feed_id=9'],
      ['GET', '/api/v1/harp/playback?key=pi%3A9%3A44'],
      ['POST', '/api/v1/harp/playback'],
      ['POST', '/api/v1/harp/episode-queue'],
      ['POST', '/api/v1/harp/downloads'],
      ['GET', '/api/v1/library/music?folder=Folk%2FOld'],
      ['POST', '/api/v1/harp/queue'],
      ['POST', '/api/v1/harp/lists'],
      ['PUT', '/api/v1/harp/lists/l1'],
      ['DELETE', '/api/v1/harp/lists/l1'],
      ['GET', '/api/v1/harp/my-shows/show%201/episodes'],
      ['POST', '/api/v1/harp/my-shows/s1/submit'],
      ['GET', '/api/v1/lives'],
    ]);
    assert.deepEqual(calls[2].body, { feed_id: 9, title: 'A show', author: 'Ann', description: '', image: 'https://img.example/a.png', feed_url: 'https://feed.example/rss' });
    assert.deepEqual(calls[5].body, { episode_key: 'pi:9:44', position_seconds: 61, duration_seconds: 600, finished: false, speed_milli: 1250 });
    assert.deepEqual(calls[6].body, { episode_keys: ['pi:9:44'] });
    assert.deepEqual(calls[7].body, { episode_key: 'pi:9:44', title: 'Ep', enclosure_url: 'https://cdn.example/e.mp3' });
    assert.deepEqual(calls[9].body, { track_id: 't-1' });
    assert.deepEqual(calls[11].body, { name: 'Mornings', items: [{ source: 'music', key: 'a.mp3', title: 'a', by: '' }] });
    // The Core's own request shapes name these same fields.
    for (const field of ['feed_id', 'feed_url', 'episode_key', 'position_seconds', 'duration_seconds', 'speed_milli', 'episode_keys', 'enclosure_url', 'track_id']) {
      assert.match(coreHarp, new RegExp(`\\b${field}:`), field);
    }
  } finally { restore(); }
});

test('harp: playback keys name episodes, folder songs, files and tracks', () => {
  assert.equal(episodeKey(12, 345), 'pi:12:345');
  assert.deepEqual(parseKey('pi:12:345'), { kind: 'episode', feedId: 12, episodeId: 345 });
  assert.deepEqual(parseKey('music:Folk/a.mp3'), { kind: 'music', path: 'Folk/a.mp3' });
  assert.deepEqual(parseKey('vault:f1'), { kind: 'vault', fileId: 'f1' });
  assert.deepEqual(parseKey('7b9e'), { kind: 'track', trackId: '7b9e' });
  assert.match(coreHarp + read('../../core/src/harp.rs'), /pi:\{feed_id\}:\{episode_id\}/, 'the Core documents the same key');
});

test('harp: the music folder reads the Core\'s own shape (folder: true), songs marked playable in plain words', () => {
  const view = musicView({ items: [
    { path: 'Folk', name: 'Folk', size: 3, folder: true },
    { path: 'river.mp3', name: 'river.mp3', size: 100, kind: 'audio' },
    { path: 'old.wma', name: 'old.wma', size: 100, kind: 'audio' },
    { path: 'notes.txt', name: 'notes.txt', size: 1 },
  ], total: 4 });
  assert.equal(view.folders.length, 1);
  assert.equal(view.folders[0].count, 3);
  assert.deepEqual(view.songs.map((s) => [s.title, s.playable]), [['river', true], ['old', false], ['notes', false]]);
  assert.equal(view.songs[1].why, 'WMA songs cannot play here yet.');
  assert.deepEqual(songItem(view.songs[0]), { source: 'music', key: 'river.mp3', title: 'river', by: '' });
  assert.deepEqual(musicView(null), { folders: [], songs: [] });
});

test('harp: only Vault-held tracks and private audio files are offered to play', () => {
  assert.deepEqual(trackItem({ track_id: 't1', title: 'Song', audio_ref: 'vault/f9' }), { source: 'vault', key: 'f9', title: 'Song', by: '', trackId: 't1' });
  assert.equal(trackItem({ track_id: 't2', title: 'Elsewhere', audio_ref: 'https://x.example/a.mp3' }), null);
  const files = [
    { file_id: 'a', visibility: 'private', content_type: 'audio/mpeg' },
    { file_id: 'b', visibility: 'public', content_type: 'audio/mpeg' },
    { file_id: 'c', visibility: 'private', content_type: 'image/png' },
  ];
  assert.deepEqual(audioFiles(files).map((f) => f.file_id), ['a']);
});

test('harp: runs of songs step, repeat and shuffle', () => {
  assert.equal(nextIndex(0, 3, 1, 'off'), 1);
  assert.equal(nextIndex(2, 3, 1, 'off'), -1);
  assert.equal(nextIndex(2, 3, 1, 'all'), 0);
  assert.equal(nextIndex(0, 3, -1, 'off'), 0);
  assert.equal(nextIndex(1, 3, 0, 'one'), 1);
  assert.equal(nextIndex(0, 0, 1, 'all'), -1);
  assert.deepEqual([nextRepeat('off'), nextRepeat('all'), nextRepeat('one')], ['all', 'one', 'off']);
  const list = [1, 2, 3, 4];
  const mixed = shuffled(list, () => 0);
  assert.deepEqual([...mixed].sort(), list, 'a shuffle keeps every song');
  assert.deepEqual(list, [1, 2, 3, 4], 'and never changes the list it was given');
});

test('harp: a search answer and a saved show read as one show', () => {
  const found = showView({ id: 5, title: 'Night Shift', author: 'R', description: '<p>Late &amp; slow</p>', artwork: 'https://a/x.png', url: 'https://f/rss', episodeCount: 40 });
  const saved = showView({ feed_id: 5, title: 'Night Shift', author: 'R', description: 'Late & slow', image: 'https://a/x.png', feed_url: 'https://f/rss', saved_at_unix: 1 });
  for (const field of ['id', 'title', 'author', 'description', 'art', 'feedUrl']) assert.equal(found[field], saved[field], field);
  assert.deepEqual(saveShowBody(found), saveShowBody(saved));
  assert.equal(cleanText('<b>Hi</b>&nbsp;there'), 'Hi there');
});

test('harp: episodes play only from https, and their value block is shown, never paid', () => {
  const show = showView({ id: 5, title: 'Night Shift', artwork: 'https://a/x.png' });
  const ep = episodeView({ id: 77, title: 'One', description: 'Notes', enclosureUrl: 'https://cdn/1.mp3', datePublished: 100, duration: 1800,
    value: { destinations: [{ name: 'Host', split: 90 }, { type: 'node', split: 10 }] } }, show);
  assert.equal(ep.key, 'pi:5:77');
  assert.equal(ep.audio, 'https://cdn/1.mp3');
  assert.equal(ep.art, 'https://a/x.png', 'the show\'s art stands in when the episode has none');
  assert.deepEqual(ep.recipients, [{ name: 'Host', split: 90 }, { name: 'node', split: 10 }]);
  assert.equal(episodeView({ id: 1, enclosureUrl: 'http://plain/1.mp3' }, show).audio, '');
  assert.deepEqual(valueRecipients(null), []);
  assert.match(page, /Harp does not send boosts\./);
});

test('harp: resume reads the Core\'s playback record', () => {
  assert.deepEqual(resumeView(null), { state: 'new', at: 0, percent: 0, words: '' });
  assert.equal(resumeView({ position_seconds: 3, duration_seconds: 600 }).state, 'new');
  const mid = resumeView({ position_seconds: 300, duration_seconds: 1200 });
  assert.deepEqual([mid.state, mid.at, mid.percent, mid.words], ['started', 300, 25, '15 min left']);
  assert.equal(resumeView({ position_seconds: 1200, duration_seconds: 1200, finished: true }).words, 'Played');
  assert.equal(resumeView({ position_seconds: 90 }).words, 'Stopped at 1:30');
  assert.equal(clock(3725), '1:02:05');
  assert.equal(minutes(4320), '1 h 12 min');
  assert.equal(minutes(0), '');
});

test('harp: Jump back in names only what the room knows, newest first, never a made-up title', () => {
  const shows = [showView({ id: 5, title: 'Night Shift' })];
  const tracks = [{ track_id: 't1', title: 'Mill Song', audio_ref: 'vault/f1' }];
  const records = [
    { episode_key: 'pi:5:1', position_seconds: 100, duration_seconds: 1000, updated_at_unix: 10 },
    { episode_key: 'music:Folk/River Song.mp3', position_seconds: 30, duration_seconds: 200, updated_at_unix: 30 },
    { episode_key: 't1', position_seconds: 20, duration_seconds: 100, updated_at_unix: 20 },
    { episode_key: 'pi:99:1', position_seconds: 100, duration_seconds: 1000, updated_at_unix: 40 },
    { episode_key: 'pi:5:2', position_seconds: 100, finished: true, updated_at_unix: 50 },
  ];
  const jump = jumpBackIn(records, { shows, tracks });
  assert.deepEqual(jump.map((j) => j.title), ['River Song', 'Mill Song', 'Night Shift']);
  assert.equal(playbackMap(records).get('t1').position_seconds, 20);
});

test('harp: new episodes across followed shows, newest first, played ones left out', () => {
  const a = showView({ id: 1, title: 'A' });
  const b = showView({ id: 2, title: 'B' });
  const fresh = newEpisodes([
    { show: a, episodes: [{ id: 10, title: 'A10', datePublished: 300 }, { id: 11, title: 'A11', datePublished: 100 }] },
    { show: b, episodes: [{ id: 20, title: 'B20', datePublished: 200 }] },
  ], [{ episode_key: 'pi:1:10', finished: true }]);
  assert.deepEqual(fresh.map((e) => e.title), ['B20', 'A11']);
  assert.deepEqual(newEpisodes([], []), []);
});

test('harp: saved episodes speak their state plainly and play from this computer', () => {
  assert.equal(downloadView({ state: 'queued' }).words, 'Waiting to save');
  assert.equal(downloadView({ state: 'downloading', bytes_downloaded: 50, bytes_total: 200 }).words, 'Saving, 25%');
  assert.equal(downloadView({ state: 'done' }).words, 'Saved on this computer');
  assert.match(downloadView({ state: 'failed', error: 'The publisher\'s server answered 404' }).words, /^Could not save\./);
  const list = [{ episode_key: 'k', state: 'failed' }, { episode_key: 'k', state: 'done', download_id: 'd2' }];
  assert.equal(savedCopy(list, 'k').download_id, 'd2');
  assert.equal(savedCopy(list, 'x'), null);
  assert.equal(downloadsMoving([{ state: 'downloading' }]), true);
  assert.equal(downloadsMoving(list), false);
  assert.match(page, /harpRoads\.downloadAudio\(copy\.download_id\)/, 'a saved copy plays from the Core, not the show\'s server');
});

test('harp: refusals become one plain sentence, never a code or raw JSON', () => {
  const cases = [
    'Core returned HTTP 503: {"error":"Podcast Index is not configured on this Core. Name the credentials file..."}',
    'Core returned HTTP 429: {"error":"Today\'s download pacing limit is reached."}',
    'Core returned HTTP 401: {"error":"rejected"}',
    'Core returned HTTP 400: {"error":"Search must be between 1 and 160 characters"}',
    'Core returned HTTP 418: {}',
  ];
  const words = cases.map(harpWords);
  assert.match(words[0], /^Podcast search is not set up on this computer yet\./);
  assert.match(words[1], /^Today's saving limit is reached\./);
  assert.match(words[2], /owner/);
  assert.equal(words[3], 'Search must be between 1 and 160 characters');
  for (const w of words) {
    assert.doesNotMatch(w, /HTTP|\{|\}|PODCAST_INDEX|credentials/, w);
  }
});

test('harp: the player keeps the place the Core resumes from', () => {
  assert.deepEqual(playbackRecord('pi:1:2', { currentTime: 61.7, duration: 600.2, ended: false }, 1.5),
    { episode_key: 'pi:1:2', position_seconds: 61, duration_seconds: 600, finished: false, speed_milli: 1500 });
  assert.equal(playbackRecord('k', { currentTime: 5, duration: NaN, ended: true }, 1).duration_seconds, 0);
  assert.ok(SPEEDS.includes(1) && SPEEDS.includes(2));
  assert.deepEqual(SLEEP_CHOICES.map((c) => c.words), ['Off', '15 minutes', '30 minutes', '1 hour', 'When this ends']);
  assert.match(page, /setInterval\(savePlace, 15000\)/, 'the place is kept while playing');
  assert.match(page, /onPause=\{\(\) => \{ setPaused\(true\); savePlace\(\); \}\}/);
});

test('harp: live shows are the shared lives road filtered to Harp, and own shows get this Core\'s feed', () => {
  const lives = harpLives({ lives: [{ id: 1, app: 'harp', on_air: true }, { id: 2, app: 'ivy', on_air: true }, { id: 3, app: 'harp', on_air: false }, { id: 4, on_air: true }] });
  assert.deepEqual(lives.map((l) => l.id), [1]);
  assert.equal(feedAddress({ show_id: 's1' }, 'http://127.0.0.1:7331'), 'http://127.0.0.1:7331/api/v1/harp/shows/s1/feed.xml');
  assert.equal(feedAddress({ show_id: 's1' }, 'tauri://localhost'), '/api/v1/harp/shows/s1/feed.xml');
  assert.deepEqual(createShowBody({ title: ' T ', description: ' D ', author: ' A ', language: '', categories: 'Music, , Stories' }),
    { title: 'T', description: 'D', author: 'A', language: 'en', categories: ['Music', 'Stories'], artwork_file_id: null });
  assert.match(page, /<LivePicker app="harp" \/>/);
});

test('harp: one screen a stranger gets in five seconds, with a way out always in reach', () => {
  assert.match(page, /<h1>Harp<\/h1><p>Listen to music and podcasts\.<\/p>/);
  for (const tab of ['"listen", "Listen"', '"podcasts", "Podcasts"', '"radio", "Radio"', '"mine", "Mine"']) assert.ok(page.includes(tab), tab);
  assert.match(page, /onClick=\{goHome\}><FiHome aria-hidden="true" \/> Home<\/button>/);
  assert.match(page, /window\.top\.location\.hash = "#\/"/, 'Home leaves the frame for the desktop\'s own Home');
  const backs = page.match(/<Back onClick=/g) || [];
  assert.ok(backs.length >= 7, 'every inner screen has a Back');
  assert.match(page, />\s*<FiX aria-hidden="true" \/> Close<\/button>/, 'the player can always be closed');
});

test('harp: honest words about where audio comes from and what is not here', () => {
  assert.match(page, /Playing one streams it from the show's server; a saved episode plays from this computer instead\./);
  assert.doesNotMatch(page, /hosts never see you|never see you/i, 'streaming reaches the show\'s server, so Harp never claims otherwise');
  assert.match(page, /Stations that play all day are not open in Harp yet\./);
  // Nothing from the prototype's sample library is shown as if it were real.
  for (const sample of ['Wren Calloway', 'The Core Hour', 'Rowan Vale', 'Lanterns on the River', 'Workshop mornings', '1,412', '3.1 of 5 GB']) {
    assert.ok(!page.includes(sample), sample);
  }
  assert.doesNotMatch(page, /\b(demo|alpha|prototype|sample data|lorem)\b/i);
  assert.doesNotMatch(page, /\b(AI|artificial intelligence|machine learning)\b/);
});

test('harp: no secrets and no credential handling in the room', () => {
  for (const src of [page, logic]) {
    assert.doesNotMatch(src, /api[_-]?key|api[_-]?secret|PODCAST_INDEX_API|Authorization:\s*['"]|X-Auth-Key/i);
  }
});

test('harp: the lapis finish: violet into lapis, no teal, no brass, no blur, no idle animation, no em dashes', () => {
  assert.match(css, /#5E2B97/);
  assert.match(css, /#2B47C4/);
  assert.match(css, /var\(--lz-grad\)/);
  const rules = css.replace(/\/\*[\s\S]*?\*\//g, '');
  assert.doesNotMatch(rules, /0f6657|0b5546|0F766E|teal|#14b8a6|#0d9488/i, 'zero teal');
  assert.doesNotMatch(rules, /#a7832b|#d9b766|#B08D57|#C9A227|brass|gilt/i, 'brass belongs to the butterfly only');
  assert.doesNotMatch(rules, /backdrop-filter|animation:[^;]*infinite/);
  for (const [name, src] of [['HarpPage.jsx', page], ['harp.js', logic], ['HarpPage.css', css]]) {
    assert.ok(!src.includes('\u2014'), `${name} has no em dash`);
  }
  assert.match(page, /<header className="hp-heading">/, 'the shared lapis room header styles the title');
});
