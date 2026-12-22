import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

/* Lane Commons (2026-12-22): the knowledge commons.
 * Every road Commons calls must already stand in the Core, every list
 * fills from the Core's answer and nothing else, the shelves with no
 * road say so plainly, moderation stays where the Core keeps it, and
 * the face wears the lapis finish in plain words. */
import {
  commonsRoads, bookQuery, bookId, boardsView, boardView, booksView, worksView, paragraphs, isHeading,
  matchForums, matchWorks, snippet, terms, plainWords, ago, postsWords,
  loadShade, saveShade, loadSize, saveSize, loadPlace, savePlace, recentBooks, rememberBook,
  handBoardToPlaza, takePlazaHandoff, SHELVES_NOT_YET, WIKI_WORDS, BOOK_TOPICS, SHADES,
  PLAZA_OPEN_KEY, SHADE_KEY, SIZE_KEY, RECENT_KEY, placeKey, commonsWords,
} from '../src/api/commons.js';

const read = (rel) => readFileSync(new URL(rel, import.meta.url), 'utf8');
const page = read('../src/pages/CommonsPage.jsx');
const logic = read('../src/api/commons.js');
const css = read('../src/styles/CommonsPage.css');
const app = read('../src/App.jsx');
const plaza = read('../src/pages/PlazaPage.jsx');
const coreBoards = read('../../core/src/routes/boards.rs');
const coreBooks = read('../../core/src/routes/books.rs');
const coreHerald = read('../../core/src/routes/herald.rs');
const coreHeraldStore = read('../../core/src/herald.rs');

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

function memStore(seed = {}) {
  const data = { ...seed };
  return { data, getItem: (k) => (k in data ? data[k] : null), setItem: (k, v) => { data[k] = String(v); }, removeItem: (k) => { delete data[k]; } };
}

test('commons: every road the app calls is a route the Core already serves', () => {
  const used = [...logic.matchAll(/["`](\/api\/v1\/[a-z\-/]+)/g)].map((m) => m[1].replace(/\/$/, ''));
  assert.ok(used.length >= 4, 'the app walks the boards, books and Herald roads');
  const routes = [...`${coreBoards}\n${coreBooks}\n${coreHerald}`.matchAll(/"(\/api\/v1\/[^"]+)"/g)].map((m) => m[1]);
  for (const path of new Set(used)) {
    assert.ok(routes.some((route) => route === path || route.startsWith(`${path}/`)), `${path} is a Core route`);
  }
  for (const route of ['"/api/v1/boards"', '"/api/v1/boards/{topic_id}"', '"/api/v1/books"', '"/api/v1/books/{id}/text"', '"/api/v1/books/{id}/cover"', '"/api/v1/herald/publications"']) {
    assert.ok(`${coreBoards}${coreBooks}${coreHerald}`.includes(route), `the Core serves ${route}`);
  }
  assert.doesNotMatch(logic, /\/api\/v1\/(wiki|codex|halls|pages|uploads|maps|audiobooks|films|commons|search|highlights|packs|welcome)/, 'no invented roads');
  assert.doesNotMatch(page, /coreRequest|fetch\(/, 'the page reaches the Core only through commons.js');
});

test('commons: the roads speak exactly the Core\'s methods, paths and query words', async () => {
  const { calls, restore } = mockInvoke((command) => (command === 'core_binary_request' ? { bytes: [104, 105], content_type: 'text/plain' } : {}));
  try {
    await commonsRoads.boards();
    await commonsRoads.board('topic one');
    await commonsRoads.books({ words: 'pride', topic: '', page: 2 });
    await commonsRoads.works();
    assert.equal(await commonsRoads.bookText('1342'), 'hi');
    await commonsRoads.bookCover(1342);
  } finally { restore(); }
  assert.deepEqual(calls.map((c) => [c.command, c.method || 'GET', c.path]), [
    ['core_request', 'GET', '/api/v1/boards'],
    ['core_request', 'GET', '/api/v1/boards/topic%20one'],
    ['core_request', 'GET', '/api/v1/books?q=pride&page=2'],
    ['core_request', 'GET', '/api/v1/herald/publications'],
    ['core_binary_request', 'GET', '/api/v1/books/1342/text'],
    ['core_binary_request', 'GET', '/api/v1/books/1342/cover'],
  ]);
  // books.rs search() reads q, topic and page, nothing else.
  for (const word of ['"q"', '"topic"', '"page"']) assert.ok(coreBooks.includes(`get(${word})`), `books.rs reads ${word}`);
  assert.equal(bookQuery({ words: '', topic: 'poetry', page: 1 }), 'topic=poetry');
  assert.equal(bookQuery({}), '', 'no words and no topic: the most read');
  assert.equal(bookQuery({ page: 99999 }), 'page=2000', 'the Core caps the page at 2000');
  assert.equal(bookId('12abc'), 0);
  assert.equal(bookId(84.9), 84);
});

test('commons: Commons reads and never speaks, flags, marks or places', () => {
  assert.doesNotMatch(logic, /method:\s*"(POST|PUT|DELETE)"/, 'no write road in Commons');
  assert.doesNotMatch(logic, /troll-flag|\/table\/|\/place|\/marks?\b|\/report|sentinel/, 'flagging and the Ten Marks stay with the Core\'s own faces');
  assert.match(page, /Talk about it in Plaza/, 'a board\'s talk opens in Plaza');
  assert.match(page, /Only a Round Table ruling removes a post\./);
});

test('commons: the forums fill from the boards road, threaded, held posts marked as the Core marks them', () => {
  const list = boardsView({ member: 'ada', boards: [
    { gift: 'time', topic_id: 't1', name: 'Gardening', inviter: 'ada', invitee: 'bo', founded_at_unix: 100 },
    { gift: 'talent', topic_id: 't2', name: null, inviter: 'cy', invitee: 'di', founded_at_unix: 200 },
    { gift: 'treasure', topic_id: '', name: 'ghost' },
  ] });
  assert.equal(list.member, 'ada');
  assert.deepEqual(list.boards.map((b) => [b.topicId, b.name, b.gift, b.host]), [['t2', 'Talent board', 'Talent', 'cy'], ['t1', 'Gardening', 'Time', 'ada']]);
  assert.deepEqual(boardsView(null).boards, [], 'an empty answer is shown empty');

  const one = boardView({
    member: 'ada',
    board: { topic_id: 't1', inviter: 'ada' },
    topic: { name: 'Gardening', rules: 'Be kind.' },
    posts: [
      { post_id: 'p3', parent_post_id: 'p1', author: 'bo', body: 'Reply', created_at_unix: 30, held: false },
      { post_id: 'p1', parent_post_id: null, author: 'ada', body: 'Seed', created_at_unix: 10, held: false },
      { post_id: 'p2', parent_post_id: null, author: 'bo', body: 'Answer', created_at_unix: 20, held: false },
      { post_id: 'p4', parent_post_id: 'p3', author: 'ada', body: 'Mine, held', created_at_unix: 40, held: true },
      { post_id: 'p5', parent_post_id: 'gone', author: 'cy', body: 'Orphan', created_at_unix: 50 },
    ],
  });
  assert.deepEqual(one.posts.map((p) => [p.id, p.depth, p.held]), [['p1', 0, false], ['p3', 1, false], ['p4', 2, true], ['p2', 0, false], ['p5', 0, false]]);
  assert.equal(one.name, 'Gardening');
  assert.equal(one.rules, 'Be kind.');
  // The Core withholds others' held posts; Commons shows what it is given.
  assert.match(coreBoards, /filter\(\|post\| !post\.held \|\| post\.author_identity == member\)/);
  assert.match(page, /Held for the Round Table/);
});

test('commons: the Herald\'s writing is published works only, never a draft', () => {
  const works = worksView({ publications: [
    { publication_id: 'a', kind: 'article', title: 'On soil', summary: 'Dirt', body: 'Words', author_identity: 'ada', status: 'published', published_at_unix: 5 },
    { publication_id: 'b', kind: 'book', title: 'Secret draft', body: 'x', author_identity: 'ada', status: 'draft', updated_at_unix: 9 },
    { publication_id: 'c', kind: 'newsletter', title: 'Weekly', body: 'y', author_identity: 'bo', status: 'published', published_at_unix: 7 },
  ], tip: {} });
  assert.deepEqual(works.map((w) => [w.id, w.kind]), [['c', 'Newsletter'], ['a', 'Article']]);
  assert.match(coreHeraldStore, /rename_all = "snake_case"\)\]\s*pub enum PublicationStatus \{\s*Draft,\s*Published,/, 'the Core names the status "published"');
  assert.match(coreHerald, /"publications": publications,/, 'the list answer is an object with publications');
  assert.deepEqual(worksView(undefined), []);
});

test('commons: the books fill from the books road; the reader cuts the text as the Library does', () => {
  const v = booksView({ count: 2, page: 1, has_next: true, books: [
    { id: 1342, title: 'Pride and Prejudice', authors: ['Austen, Jane'], has_cover: true, readable: true },
    { id: 9, title: 'Audio only', authors: [], has_cover: false, readable: false },
  ] });
  assert.deepEqual(v.books.map((b) => [b.id, b.by, b.cover]), [[1342, 'Austen, Jane', true]]);
  assert.equal(v.hasNext, true);
  assert.deepEqual(paragraphs('CHAPTER I\n\nIt is a truth\nuniversally acknowledged.\n\n[Illustration: a ball]\n\n'), ['CHAPTER I', 'It is a truth universally acknowledged.']);
  assert.ok(isHeading('CHAPTER I'));
  assert.ok(!isHeading('It is a truth universally acknowledged.'));
  assert.equal(BOOK_TOPICS[0][0], '', 'the first chip is the Core\'s most read list');
});

test('commons: one search across the books, the forums and the writing, honestly scoped', () => {
  const boards = [{ topicId: 't1', name: 'Gardening', gift: 'Time' }, { topicId: 't2', name: 'Bikes', gift: 'Talent' }];
  const reads = new Map([['t2', { posts: [{ id: 'p', author: 'bo', body: 'Tomato soup from the garden' }] }]]);
  const hits = matchForums(boards, reads, 'garden');
  assert.deepEqual(hits.map((h) => [h.board.topicId, h.post?.id || null]), [['t1', null], ['t2', 'p']]);
  assert.deepEqual(matchForums(boards, reads, '   '), [], 'no words, no hits');
  assert.deepEqual(matchWorks([{ title: 'On soil', summary: '', body: 'good garden', author: 'ada' }], 'GARDEN soil').length, 1);
  assert.deepEqual(terms('a  b c d e f g h i j'), ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h']);
  assert.ok(snippet('x'.repeat(300) + ' needle ' + 'y'.repeat(300), 'needle').includes('needle'));
  assert.match(commonsWords.searchSays, /books.*forum.*Herald/);
  assert.match(page, /SEARCH_BOARD_READS/, 'a search reads a few boards at most');
});

test('commons: the shelves and the wiki with no road say so, with no made-up rows', () => {
  assert.deepEqual(SHELVES_NOT_YET.map((s) => s.name), ['Audiobooks', 'Films', 'Maps', 'Your uploads']);
  for (const s of SHELVES_NOT_YET) assert.match(s.words, /not (on the shelves|built|in the Archive) yet/);
  assert.match(WIKI_WORDS.title, /not built yet/);
  // None of the prototype's sample rows were carried over.
  assert.doesNotMatch(`${page}\n${logic}`, /Pride and Prejudice|Morte d|Grumbling Turnip|Quiet Badger|Sir |Dame |Knight|codex:press|sample/i);
  assert.doesNotMatch(page, /Math\.random|faker|lorem/i);
});

test('commons: what is kept on this computer is said, and shared with the Library', () => {
  const s = memStore();
  assert.equal(loadShade(s), 'day');
  saveShade(s, 'sepia'); assert.equal(loadShade(s), 'sepia');
  saveShade(s, 'neon'); assert.equal(loadShade(s), 'sepia', 'only the three pages');
  assert.deepEqual(SHADES.map(([k]) => k), ['day', 'sepia', 'night']);
  assert.equal(saveSize(s, 99), 30); assert.equal(loadSize(s), 30);
  savePlace(s, 1342, 57); assert.equal(loadPlace(s, 1342), 57);
  rememberBook(s, { id: 1342, title: 'A', authors: ['B'] }); rememberBook(s, { id: 84, title: 'C' }); rememberBook(s, { id: 1342, title: 'A' });
  assert.deepEqual(recentBooks(s).map((b) => b.id), [1342, 84]);
  assert.equal(SHADE_KEY, 'macksie.commons.shade');
  // The Library's own keys (linux-app/dist/app.js), so a book opens at the same place in both.
  const shell = read('../../linux-app/dist/app.js');
  for (const key of [SIZE_KEY, RECENT_KEY, 'macksie.library.at.']) assert.ok(shell.includes(key), `${key} is the Library's key`);
  assert.equal(placeKey(1342), 'macksie.library.at.1342');
  assert.match(page, /kept on this computer only/);
});

test('commons: a board is handed to Plaza through one key, read once', () => {
  const s = memStore();
  handBoardToPlaza(s, 't9');
  assert.equal(s.data[PLAZA_OPEN_KEY], 't9');
  assert.equal(takePlazaHandoff(s), 't9');
  assert.equal(takePlazaHandoff(s), '', 'read once');
  assert.match(plaza, /takePlazaHandoff\(tavernStore\(\)\)/, 'Plaza takes the board');
  assert.match(plaza, /handed \|\| window\.location\.hash\.includes\("topics"\) \? "topics" : "feed"/, 'and opens its Topics view on it');
  assert.match(plaza, /event\.key === PLAZA_OPEN_KEY/, 'also when Plaza already stands');
});

test('commons: the room stands at /commons, with Home and Back always in reach', () => {
  assert.match(app, /import CommonsPage from "\.\/pages\/CommonsPage";/);
  assert.match(app, /if \(path === "\/commons"\) return <CommonsPage \/>;/);
  assert.match(page, /onClick=\{goHome\}><FiHome aria-hidden="true" \/> Home<\/button>/);
  for (const inner of ['BoardRead', 'Reader', 'WorkRead', 'SearchResults']) {
    const body = page.slice(page.indexOf(`function ${inner}(`));
    assert.match(body.slice(0, body.indexOf('\n}\n')), /<Back onBack=\{onBack\}/, `${inner} has Back`);
  }
  assert.equal(commonsWords.line, 'Read, learn and share what you know.');
});

test('commons: Core errors are reworded for the screen', () => {
  assert.equal(plainWords(new Error('Core request failed: HTTP 502')), 'Commons could not reach the Core just now. Try again in a moment.');
  assert.equal(plainWords('Name or word not accepted.'), 'Sign in to Macksie to read the forums.');
  assert.equal(plainWords(new Error('No board stands under that name.')), 'That board is not here any more.');
  assert.equal(plainWords('The Table \u2014 the members'), 'The Table: the members');
  assert.equal(postsWords(1), '1 post');
  assert.equal(ago(0), '');
});

test('commons: the lapis finish in plain words', () => {
  assert.ok(!page.includes('\u2014'), 'no em dash in the face');
  assert.ok(!logic.replace(/\\u2014/g, '').includes('\u2014'), 'no em dash in the logic\'s words');
  assert.doesNotMatch(`${page}\n${logic}`, /\b(demo|alpha|beta|preview build|AI-built|built by AI|generated|prototype)\b/i);
  assert.doesNotMatch(css, /teal|#0?0?8080|#14b8a6|#0d9488|#2dd4bf|cyan/i, 'zero teal');
  assert.doesNotMatch(css.replace(/\/\*[\s\S]*?\*\//g, ''), /brass|gold|#b8860b|#c9a227|#d4af37/i, 'no brass outside the butterfly');
  assert.doesNotMatch(css, /backdrop-filter/, 'no blur');
  assert.doesNotMatch(css, /infinite/, 'no idle animation');
  assert.match(css, /var\(--lz-grad\)/);
  assert.match(css, /#5E2B97/);
  assert.match(css, /#2B47C4/);
  assert.match(css, /prefers-reduced-motion/);
});
