'use strict';
/* THE DOOR GAME PAGE — the wrapper at /game.html (clarity overhaul,
   2026-12-01). The game itself (public/melee.html) is byte-locked and
   speaks only in signs; this page is its translation: plain instructions
   before the game, the game in an iframe, and a sticky labelled exit
   that stays visible while the game is on screen. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');

const pub = (f) => fs.readFileSync(path.join(__dirname, '..', 'public', f), 'utf8');
const page = () => pub('game.html');

test('game page exists and names itself in plain words', () => {
  const html = page();
  assert.ok(html.includes('The Door Game'), 'the page is named');
  assert.ok(html.includes('This is the door game: a journey of nine stages, played in your browser, just for fun.'), 'one plain sentence says what it is (lane W1: open doors, the game is not a gate)');
  assert.ok(!html.includes('ask for an invitation'), 'no invitation road on the game page');
});

test('instructions stand before the game, in numbered steps a stranger can follow', () => {
  const html = page();
  const stepsAt = html.indexOf('gameStep1');
  const frameAt = html.indexOf('<iframe');
  assert.ok(stepsAt >= 0 && frameAt > stepsAt, 'the steps come before the iframe');
  for (const w of [
    'The game speaks in signs on purpose. This page is its translation.',
    'nine stages in three chapters',
    '△ is the first chapter (stages 1 to 3)',
    '⬡ is the second chapter (stages 4 to 6)',
    '◉ is the third chapter (stages 7 to 9)',
    'Each stage is a small puzzle',
    'Finish all nine stages to reach the Black Gate.',
    'The Black Gate is the end of the game. The gate asks for a password.',
    'Your progress saves itself in this browser.',
  ]) assert.ok(html.includes(w), 'instruction words stand: ' + w);
});

test('the game itself is embedded from /melee.html, tall and full width', () => {
  const html = page();
  assert.ok(html.includes('<iframe class="game" src="/melee.html"'), 'the iframe carries the locked game');
  assert.ok(html.includes('height:82vh'), 'the frame is tall (at least 78vh)');
  assert.ok(html.includes('width:100%'), 'the frame takes the full column width');
});

test('a sticky labelled exit stands above the game', () => {
  const html = page();
  const barAt = html.indexOf('class="gamebar"');
  const frameAt = html.indexOf('<iframe');
  assert.ok(barAt >= 0 && frameAt > barAt, 'the bar stands above the iframe');
  assert.ok(html.includes('.gamebar{position:sticky'), 'the bar is sticky');
  assert.ok(html.includes('<a class="btn btn-primary" href="/" data-i18n="gameLeave">Leave the game</a>'), 'the exit is a labelled link home');
  assert.ok(html.includes('Back to the porch'), 'a second way back stands below the game');
});

test('the stuck note says leaving loses nothing', () => {
  const html = page();
  assert.ok(html.includes('If you get stuck'), 'the stuck note is headed');
  assert.ok(html.includes('Leaving loses nothing, because your progress is saved in this browser.'), 'leaving is safe, in plain words');
  assert.ok(html.includes('the Black Gate asks for a password. That last step does not open anything yet.'), 'the end is explained honestly (lane W1 wording)');
  assert.ok(html.includes('winning does not unlock an app download'), 'the honest note stands: winning unlocks nothing (lane W1 wording)');
});

test('the page rides the five-language stone', () => {
  const html = page();
  assert.ok(html.includes('window.MACKSIE_PAGE_I18N'), 'the page teaches the stone its words');
  assert.ok(html.includes('<script src="/lang.js"></script>'), 'the stone stands on the page');
  for (const lang of ['EN', 'ES', 'FR', 'DE', 'PT']) assert.ok(html.includes(lang + ': {'), lang + ' words stand');
  for (const key of ['gameIntro', 'gameStep1', 'gameStep2', 'gameStep3', 'gameStep4', 'gameStep5', 'gameStep6', 'gameNotYet', 'gameLeave', 'gameStuck']) {
    const n = html.split(key + ':').length - 1;
    assert.ok(n >= 5, key + ' is translated in all five languages (found ' + n + ')');
  }
});

test('the page wears the professional system', () => {
  const html = page();
  const pro = pub('pro.css');
  assert.ok(html.includes('/pro.css'), 'the page loads the shared stylesheet');
  for (const token of ['--bg:#FAFAF7', '--surface:#FFFFFF', '--line:#D8DED9', '--ink:#1D2521', '--gold:#5E2B97']) {
    assert.ok(pro.includes(token), 'professional dress stands (pro.css): ' + token);
  }
  for (const token of ['id="wingGrad"', 'class="bfly"']) {
    assert.ok(html.includes(token), 'garden dress stands: ' + token);
  }
});

test('melee.html is byte-identical to its lock', () => {
  const buf = fs.readFileSync(path.join(__dirname, '..', 'public', 'melee.html'));
  const hash = crypto.createHash('sha256').update(buf).digest('hex');
  assert.equal(hash, 'e19fd8116c3942e01747ccbf99d06c7f62b113952d3751cf74aaf7e27e29d456', 'the locked game file is unchanged');
  assert.equal(buf.length, 46401, 'the locked game file keeps its size');
});

test('the server routes the wrapper at /game and /game.html, and the 404 points at it', () => {
  const server = fs.readFileSync(path.join(__dirname, '..', 'server.js'), 'utf8');
  assert.ok(server.includes("'/game.html'"), 'GAME_PAGES carries the wrapper');
  assert.ok(server.includes("'/game': '/game.html'"), 'CLEAN_PATHS carries the clean road');
  const nf = server.slice(server.indexOf('NOT_FOUND_HTML'), server.indexOf('function notFound'));
  assert.ok(nf.includes('href="/game.html"'), 'the composed 404 links to the wrapper');
  assert.ok(!nf.includes('href="/melee.html"'), 'the composed 404 no longer links straight at the locked game');
});

test('server-composed faces wear the professional system with one butterfly', () => {
  const server = fs.readFileSync(path.join(__dirname, '..', 'server.js'), 'utf8');
  const lives = fs.readFileSync(path.join(__dirname, '..', 'lives.js'), 'utf8');
  for (const [name, src] of [['server.js', server], ['lives.js', lives]]) {
    assert.ok(src.includes('#FAFAF7'), name + ': the flat professional ground stands');
    assert.ok(src.includes('#5E2B97'), name + ': the violet accent stands');
    assert.ok(src.includes('id="wingGrad"'), name + ': the wing mark stands');
    assert.ok(src.includes('class="bfly"'), name + ': a title butterfly stands');
  }
});
