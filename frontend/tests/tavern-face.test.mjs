import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

/* Lane Tavern (2026-12-22): the chat rooms app.
 * Every road Tavern calls must already stand in the Core, every list
 * fills from the Core's answer and nothing else, gaps are said plainly,
 * and the face wears the lapis finish in plain words. */
import {
  tavernRoads, joinBody, openBody, guardsBody, doorWords, doorBanner, slowWords, hereWords, plainWords,
  isFamilyRefusal, isMask, shownName, maskWorn, screenNameProblem, lobbyView, roomView, lineView, whoIsHere,
  presenceChange, boardsToOpen, reportRange, mayPin, interleave, loadPrefs, savePrefs, takeHandoff,
  KEPT_STRETCH, PIN_RISE_THRESHOLD, HEARTBEAT_MS, PRESENCE_TTL, NAME_MAX, LINE_MAX, OPEN_KEY, PREFS_KEY, NOT_YET, FAMILY_WORDS,
} from '../src/api/tavern.js';

const read = (rel) => readFileSync(new URL(rel, import.meta.url), 'utf8');
const page = read('../src/pages/TavernPage.jsx');
const roomFace = read('../src/components/TavernRoom.jsx');
const logic = read('../src/api/tavern.js');
const css = read('../src/styles/TavernPage.css');
const app = read('../src/App.jsx');
const plaza = read('../src/pages/PlazaPage.jsx');
const coreRooms = read('../../core/src/routes/rooms.rs');
const coreStore = read('../../core/src/chatrooms.rs');
const coreBoards = read('../../core/src/routes/boards.rs');
const coreAccounts = read('../../core/src/routes/accounts.rs');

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

test('tavern: every road the app calls is a route the Core already serves', () => {
  const used = [...logic.matchAll(/["`](\/api\/v1\/[a-z\-/]+)/g)].map((m) => m[1].replace(/\/$/, ''));
  assert.ok(used.length >= 4, 'the app walks the rooms roads');
  const routes = [...`${coreRooms}\n${coreBoards}\n${coreAccounts}`.matchAll(/"(\/api\/v1\/[^"]+)"/g)].map((m) => m[1]);
  for (const path of new Set(used)) {
    assert.ok(routes.some((route) => route === path || route.startsWith(`${path}/`)), `${path} is a Core route`);
  }
  // Each room road's last step is a rooms.rs route.
  for (const step of ['open', 'close', 'settings', 'join', 'leave', 'heartbeat', 'posts', 'marks', 'pin', 'report']) {
    assert.ok(coreRooms.includes(`"/api/v1/rooms/{topic_id}/${step}"`), `rooms.rs serves ${step}`);
    assert.ok(logic.includes(`/${step}\``), `Tavern walks ${step}`);
  }
  assert.doesNotMatch(logic, /\/api\/v1\/(tavern|buddies|away|presence|chime|categories)/, 'no invented roads');
  assert.doesNotMatch(logic, /\/api\/v1\/rooms\/[^`"]*\/(away|invite|kick|ban|category|keep|typing)/, 'no invented room roads');
});

test('tavern: the roads speak exactly the Core\'s methods, paths and bodies', async () => {
  const { calls, restore } = mockInvoke(() => ({ rooms: [] }));
  try {
    await tavernRoads.list();
    await tavernRoads.read('t 1');
    await tavernRoads.open('t1', { door: 'invited', invited: 'Ana, bramble ana', allowTrolls: true, slowSeconds: 10 });
    await tavernRoads.close('t1');
    await tavernRoads.guards('t1', { slowSeconds: 60 });
    await tavernRoads.join('t1', '  SirLute ');
    await tavernRoads.leave('t1');
    await tavernRoads.heartbeat('t1');
    await tavernRoads.say('t1', '  evening all ');
    await tavernRoads.rise('t1', 7);
    await tavernRoads.pin('t1', 7);
    await tavernRoads.report('t1', { from_id: 3, to_id: 7 });
    await tavernRoads.boards();
    await tavernRoads.me();
  } finally { restore(); }
  const seen = calls.map((c) => [c.method, c.path, c.body]);
  assert.deepEqual(seen, [
    ['GET', '/api/v1/rooms', null],
    ['GET', '/api/v1/rooms/t%201', null],
    ['POST', '/api/v1/rooms/t1/open', { door: 'invited', invited: ['ana', 'bramble'], allow_trolls: false, slow_seconds: 10 }],
    ['POST', '/api/v1/rooms/t1/close', {}],
    ['POST', '/api/v1/rooms/t1/settings', { slow_seconds: 60 }],
    ['POST', '/api/v1/rooms/t1/join', { worn_name: 'SirLute' }],
    ['POST', '/api/v1/rooms/t1/leave', {}],
    ['POST', '/api/v1/rooms/t1/heartbeat', {}],
    ['POST', '/api/v1/rooms/t1/posts', { body: 'evening all' }],
    ['POST', '/api/v1/rooms/t1/marks', { message_id: 7, mark: 'rise' }],
    ['POST', '/api/v1/rooms/t1/pin', { message_id: 7 }],
    ['POST', '/api/v1/rooms/t1/report', { from_id: 3, to_id: 7 }],
    ['GET', '/api/v1/boards', null],
    ['GET', '/api/v1/accounts/me', null],
  ]);
  // The request fields are the Core's own field names.
  for (const field of ['door', 'invited', 'allow_trolls', 'slow_seconds', 'worn_name', 'message_id', 'mark', 'from_id', 'to_id']) {
    assert.ok(new RegExp(`\\b${field}\\b`).test(coreRooms), `${field} is a rooms.rs request field`);
  }
  assert.match(coreStore, /Rise/, 'rise is one of the Ten Marks the store counts');
});

test('tavern: the house numbers are the Core\'s numbers', () => {
  assert.ok(coreStore.includes(`pub const KEPT_STRETCH: usize = ${KEPT_STRETCH};`));
  assert.ok(coreStore.includes(`pub const PIN_RISE_THRESHOLD: usize = ${PIN_RISE_THRESHOLD};`));
  assert.ok(coreStore.includes(`pub const PRESENCE_TTL_SECONDS: u64 = ${PRESENCE_TTL};`));
  assert.ok(coreStore.includes(`pub const WORN_MAX_CHARS: usize = ${NAME_MAX};`));
  assert.ok(coreStore.includes(`pub const POST_MAX_CHARS: usize = ${LINE_MAX};`));
  assert.ok(HEARTBEAT_MS / 1000 < PRESENCE_TTL / 2, 'a heartbeat lands well inside the presence window');
});

test('tavern: doors, troll names and slow mode follow the Core\'s rules', () => {
  assert.deepEqual(openBody({ door: 'public', allowTrolls: true }), { door: 'public', invited: [], allow_trolls: true, slow_seconds: 0 });
  assert.equal(openBody({ door: 'members', allowTrolls: true }).allow_trolls, false, 'no troll names behind a members-only door');
  assert.equal(openBody({ door: 'invited', allowTrolls: true }).allow_trolls, false, 'no troll names behind an invited door');
  assert.deepEqual(openBody({ door: 'members', invited: ['ana'] }).invited, [], 'only an invited door carries a list');
  assert.equal(openBody({ door: 'nonsense' }).door, 'public');
  assert.equal(openBody({ slowSeconds: 99999 }).slow_seconds, 3600, 'SLOW_MAX_SECONDS');
  assert.deepEqual(guardsBody({ allowTrolls: false }), { allow_trolls: false });
  assert.deepEqual(joinBody('   '), {}, 'an empty screen name is the member\'s own name');
  assert.equal(joinBody('x'.repeat(60)).worn_name.length, NAME_MAX);
  assert.equal(doorWords('public'), 'Open to all');
  assert.equal(doorWords('members'), 'Members only');
  assert.equal(doorWords('invited'), 'Invited only');
  assert.equal(doorBanner('public'), 'Open room. Talk fades after the last 50 lines.');
  assert.equal(doorBanner('members'), 'Members only. Talk fades after the last 50 lines.');
  assert.equal(slowWords(0), '');
  assert.equal(slowWords(10), 'Slow mode: one line every 10 seconds.');
  assert.equal(slowWords(60), 'Slow mode: one line every minute.');
  assert.equal(hereWords(1), '1 here');
  assert.equal(hereWords(23), '23 here');
  assert.ok(isMask('troll:Grumble'));
  assert.equal(shownName('troll:Grumble'), 'Grumble (troll)');
  assert.equal(shownName('LadyMarigold'), 'LadyMarigold');
  assert.equal(maskWorn('Grumble'), 'troll:Grumble');
  assert.equal(maskWorn('  '), '');
  assert.ok(coreStore.includes('worn_name.starts_with("troll:")'), 'the house spells a mask troll:<mask>');
  assert.equal(screenNameProblem('x'.repeat(41)), 'A screen name is at most 40 letters.');
});

test('tavern: the lobby, the room and who is here fill from the Core\'s answer only', () => {
  assert.deepEqual(lobbyView(null), { member: '', rooms: [] });
  const lobby = lobbyView({ member: 'knight', rooms: [
    { topic_id: 'a', name: 'Quiet', host: 'ana', door: 'invited', presence: [{ worn_name: 'ana' }] },
    { topic_id: 'b', name: 'Busy', host: 'bo', door: 'public', allow_trolls: true, slow_seconds: 10, kept_stretch: 50, presence: [{ worn_name: 'x' }, { worn_name: 'troll:y' }], link: '/rooms/b' },
  ] });
  assert.equal(lobby.member, 'knight');
  assert.deepEqual(lobby.rooms.map((r) => r.topicId), ['b', 'a'], 'the busiest first');
  assert.equal(lobby.rooms[0].here, 2);
  assert.deepEqual(lobby.rooms[0].hereNames, ['x', 'troll:y']);
  const room = roomView({ topic_id: 'b', name: 'Busy', host: 'bo', door: 'public', presence: [{ worn_name: 'x' }],
    messages: [{ id: 9, author: 'bo', worn_name: 'troll:Grumble', body: 'first!!', at: 100, pinned: false }, { id: 4, author: 'ana', worn_name: 'ana', body: 'hi', at: 50, pinned: true }] });
  assert.deepEqual(room.lines.map((l) => l.id), [4, 9], 'lines in the room\'s own order');
  assert.equal(room.lines[0].pinned, true);
  assert.equal(room.lines[1].shown, 'Grumble (troll)');
  assert.equal(lineView({ id: 1, author: 'a' }).worn, 'a');
  // Standing in the room, the heartbeat's roster names the member behind each screen name.
  const read = roomView({ presence: [{ worn_name: 'Bo!' }, { worn_name: 'new' }] }).presence;
  const roster = roomView({ presence: [{ member: 'bo', worn_name: 'Bo!', joined_at: 1 }, { member: 'gone', worn_name: 'left', joined_at: 1 }] }).presence;
  assert.deepEqual(whoIsHere(read, roster).map((p) => [p.member, p.shown]), [['bo', 'Bo!'], ['', 'new']], 'the fresh read decides who is here; the roster only names accounts');
  assert.deepEqual(whoIsHere(room.presence, []).map((p) => p.shown), ['x']);
});

test('tavern: "entered the room" lines are seen between two looks, never stored', () => {
  const a = roomView({ presence: [{ worn_name: 'ana' }, { worn_name: 'bo' }] }).presence;
  const b = roomView({ presence: [{ worn_name: 'bo' }, { worn_name: 'troll:cat' }] }).presence;
  assert.deepEqual(presenceChange(a, b), { entered: ['cat (troll)'], left: ['ana'] });
  assert.deepEqual(presenceChange(b, b), { entered: [], left: [] });
  const lines = [{ id: 1, body: 'x' }, { id: 2, body: 'y' }];
  const out = interleave(lines, [{ id: 'e', after: 1, words: 'bo entered the room' }, { id: 'f', after: 0, words: 'first' }, { id: 'g', after: 99, words: 'faded' }]);
  assert.deepEqual(out.map((o) => o.kind === 'line' ? o.id : o.words), ['faded', 'first', 1, 'bo entered the room', 2]);
  assert.doesNotMatch(logic, /tavernRoads\.\w+\([^)]*entered/, 'arrivals are never sent to the Core');
});

test('tavern: a room is made only beside a board this member hosts', () => {
  const answer = { member: 'knight', boards: [
    { topic_id: 'b1', name: 'Lutes', inviter: 'knight', invitee: 'ana' },
    { topic_id: 'b2', name: 'Not mine', inviter: 'ana', invitee: 'knight' },
    { topic_id: 'b3', name: 'Already open', inviter: 'knight', invitee: 'bo' },
    { topic_id: 'b1', name: 'Lutes', inviter: 'knight', invitee: 'ana' },
  ] };
  assert.deepEqual(boardsToOpen(answer, '', [{ topicId: 'b3' }]), [{ topicId: 'b1', name: 'Lutes' }]);
  assert.deepEqual(boardsToOpen({ boards: [] }, 'knight', []), []);
  // The Core: the host is the board topic's founder, and a seed board's founder is its inviter.
  assert.match(coreRooms, /Only the board's host may open its room\./);
  assert.match(read('../../core/src/seeds.rs'), /create_topic\(name, &set\.inviter/);
  assert.match(coreBoards, /"inviter": set\.inviter/);
});

test('tavern: reports carry the last few minutes, pins follow the host or three Rises', () => {
  const lines = [{ id: 1, at: 100 }, { id: 2, at: 900 }, { id: 3, at: 1000 }];
  assert.deepEqual(reportRange(lines, 1100), { from_id: 2, to_id: 3 });
  assert.deepEqual(reportRange(lines, 100000), { from_id: 1, to_id: 3 }, 'nothing recent: the whole kept stretch');
  assert.equal(reportRange([], 1), null);
  const line = { id: 1, pinned: false };
  assert.equal(mayPin(line, { isHost: true }), true);
  assert.equal(mayPin(line, { standing: true, rise: 2 }), false);
  assert.equal(mayPin(line, { standing: true, rise: 3 }), true);
  assert.equal(mayPin(line, { standing: false, rise: 3 }), false);
  assert.equal(mayPin({ id: 1, pinned: true }, { isHost: true }), false, 'a line is pinned once');
});

test('tavern: the Core\'s sentences reach the face in plain words', () => {
  assert.equal(plainWords(new Error('You are not standing in this room \u2014 join it first.')), 'You are not standing in this room: join it first.');
  assert.equal(plainWords(new Error('Core request failed: HTTP 500')), 'Tavern could not reach the Core just now. Try again in a moment.');
  assert.equal(plainWords(new Error('Name or word not accepted.')), 'Sign in to Macksie to use Tavern.');
  assert.ok(isFamilyRefusal('A family member cannot use Rooms. The family version has no chatrooms.'));
  assert.equal(plainWords('A family member cannot use Rooms. The family version has no chatrooms.'), FAMILY_WORDS);
  assert.ok(coreStore.includes('The family version has no chatrooms.'), 'the Core still refuses family accounts');
  assert.match(coreRooms, /require_not_family\(&state, &member\)\?;/);
});

test('tavern: this device keeps only its own choices; the shell hands over a room', () => {
  const store = memStore();
  assert.deepEqual(loadPrefs(store), { screenName: '', chime: true, entryLines: true, showWho: true });
  savePrefs(store, { screenName: 'SirLute', chime: false });
  assert.deepEqual(loadPrefs(store), { screenName: 'SirLute', chime: false, entryLines: true, showWho: true });
  assert.deepEqual(loadPrefs(memStore({ [PREFS_KEY]: 'not json' })), { screenName: '', chime: true, entryLines: true, showWho: true });
  const handed = memStore({ [OPEN_KEY]: 't9' });
  assert.equal(takeHandoff(handed), 't9');
  assert.equal(takeHandoff(handed), '', 'a hand-off is read once');
  assert.equal(OPEN_KEY, 'macksie.tavern.open');
  assert.ok(read('../../linux-app/dist/app.js').includes(`const TAVERN_OPEN_KEY = "${OPEN_KEY}";`), 'the shell writes the same key');
});

test('tavern: the face is one screen a stranger gets, with a way out everywhere', () => {
  assert.match(app, /if \(path === "\/tavern"\) return <TavernPage \/>;/);
  assert.match(logic, /line: "Hang out and talk in chat rooms\."/);
  assert.match(page, /<p>\{tavernWords\.line\}<\/p>/, 'the sentence under the title');
  assert.match(page, /FiHome[^\n]*Home<\/button>/, 'a Home button on every screen');
  assert.match(page, /All rooms<\/button>/, 'Make a room has a way back');
  assert.match(roomFace, /aria-label="Back to all rooms"/, 'a room has a way back');
  for (const tab of ['"Rooms"', '"People"', '"Settings"']) assert.ok(page.includes(tab), tab);
  for (const words of ['Come in', 'Say something', 'Rise', 'Pin to the board', 'Send this stretch to the Round Table?', 'Host tools', 'Slow mode', 'Allow troll names', 'Close the room', 'Here now', 'Message in Talk']) {
    assert.ok(roomFace.includes(words) || page.includes(words), words);
  }
  assert.match(roomFace, /role="log"/, 'the talk is announced as it comes');
});

test('tavern: private messages go to Talk, never a second inbox', () => {
  assert.match(page, /top\.macksieOpenTalk\(member\)/);
  assert.match(read('../../linux-app/dist/app.js'), /window\.macksieOpenTalk = \(member\) =>/);
  assert.doesNotMatch(logic, /\/api\/v1\/(messages|com)/, 'Tavern sends no private message itself');
});

test('tavern: gaps are said plainly, never filled with made-up rows', () => {
  for (const words of Object.values(NOT_YET)) assert.match(words, /not built yet/);
  assert.ok(page.includes('NOT_YET.away') && page.includes('NOT_YET.buddies') && page.includes('NOT_YET.dmRequests'));
  assert.ok(page.includes('NOT_YET.keep') && page.includes('NOT_YET.categories'));
  for (const madeUp of ['LadyMarigold', 'QuillAndInk', 'SirLancelot', 'Great Hall', 'Florida Folk', 'Unexplained', 'nightwatch', 'samlive', 'Weekend crew', 'Alyssa']) {
    assert.ok(!`${page}${roomFace}${logic}`.includes(madeUp), `no prototype example "${madeUp}"`);
  }
  assert.doesNotMatch(`${page}${roomFace}`, /Town Square|Fandoms/, 'no category chips without a road');
});

test('tavern: rooms show up inside Plaza where the road exists', () => {
  assert.match(plaza, /import TavernRoom from "\.\.\/components\/TavernRoom";/);
  assert.match(plaza, /tavernRoads\.list\(\)/);
  assert.match(plaza, /Room · \{hereWords\(boardRoom\.here\)\}/, 'a board with an open room gets a Room tab beside Posts');
  assert.match(plaza, /rooms\?\.rooms\.find\(\(room\) => room\.topicId === topicId\)/, 'only the room beside this board');
});

test('tavern: the lapis finish in plain words', () => {
  const words = `${page}\n${roomFace}`;
  assert.ok(!words.includes('\u2014'), 'no em dash in the face');
  assert.ok(!logic.replace(/\\u2014/g, '').includes('\u2014'), 'no em dash in the logic\'s words');
  assert.doesNotMatch(words, /\b(demo|alpha|beta|preview build|AI-built|built by AI|generated)\b/i);
  assert.doesNotMatch(css, /teal|#0?0?8080|#14b8a6|#0d9488|#2dd4bf|cyan/i, 'zero teal');
  assert.doesNotMatch(css.replace(/\/\*[\s\S]*?\*\//g, ''), /brass|#b8860b|#c9a227|#d4af37/i, 'no brass outside the butterfly');
  assert.doesNotMatch(css, /backdrop-filter/, 'no blur');
  assert.doesNotMatch(css, /infinite/, 'no idle animation');
  assert.match(css, /var\(--lz-grad\)/);
  assert.match(css, /#5E2B97/);
  assert.match(css, /#2B47C4/);
  assert.match(css, /prefers-reduced-motion/);
});
