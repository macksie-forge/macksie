import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';

const html = fs.readFileSync(new URL('../public/melee-runtime.html', import.meta.url), 'utf8');
const script = html.match(/<script>([\s\S]*?)<\/script>/)[1];
function player() {
  const listeners = {}, reports = [], loaders = [], revoked = [];
  class File { constructor(name = 'game.nes') { this.name = name; } }
  const parent = { postMessage: (message) => reports.push(message) };
  const window = { addEventListener: (name, fn) => { listeners[name] = fn; } };
  const context = { window, parent, File, URL: { createObjectURL: () => 'blob:local-game', revokeObjectURL: url => revoked.push(url) }, document: { createElement: () => ({}), body: { appendChild: script => loaders.push(script) } }, setTimeout: () => 1, clearTimeout: () => {} };
  vm.runInNewContext(script, context);
  return { window, parent, File, listeners, reports, loaders, revoked };
}

test('arcade accepts a game only from its parent, once per frame', () => {
  const p = player(), file = new p.File();
  p.listeners.message({ source: {}, data: { type: 'melee-load', file, system: 'nes' } });
  p.listeners.message({ source: p.parent, data: { type: 'melee-load', file, system: 'unknown' } });
  assert.equal(p.loaders.length, 0);
  p.listeners.message({ source: p.parent, data: { type: 'melee-load', file, system: 'nes' } });
  p.listeners.message({ source: p.parent, data: { type: 'melee-load', file, system: 'nes' } });
  assert.equal(p.loaders.length, 1);
  assert.equal(p.window.EJS_gameUrl, 'blob:local-game');
  assert.equal(p.window.EJS_core, 'nes');
  assert.equal(p.window.EJS_startOnLoaded, false);
  p.window.EJS_ready();
  p.window.EJS_onGameStart();
  assert.equal(p.reports[0].type, 'melee-ready');
  assert.equal(p.reports[1].type, 'melee-started');
});

test('arcade reports CDN failure and releases the game blob when closed', () => {
  const p = player();
  p.listeners.message({ source: p.parent, data: { type: 'melee-load', file: new p.File(), system: 'nes' } });
  p.loaders[0].onerror();
  assert.equal(p.reports[0].type, 'melee-error');
  p.listeners.pagehide();
  assert.deepEqual(p.revoked, ['blob:local-game']);
});
