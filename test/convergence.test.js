'use strict';
/* WEBSITE ← DESKTOP CONVERGENCE (2026-12-07). Pins for the guest-check
   fixes and the shared look: the porch's centre circle answers a
   touch with a visible relight; Ivy's channel player stays out of
   sight until a channel is chosen (no empty "Unable to play media"
   box); the runic signs ship their own font so they never draw as
   boxes; Terms/Privacy links wait for real pages; the shared sheet
   wears the app's purple system. */
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const pub = (f) => fs.readFileSync(path.join(__dirname, '..', 'public', f), 'utf8');

test('porch: touching the centre of an awake butterfly relights the rooms', () => {
  const html = pub('index.html');
  const wake = html.slice(html.indexOf('function wake()'), html.indexOf('/* the entrance wave itself */'));
  assert.ok(wake.includes('bloom()'), 'the halo still blooms');
  assert.ok(/classList\.remove\("lit"\)/.test(wake) && /lightSpace\(n\)/.test(wake), 'awake: rooms rest, then light again one by one');
  assert.ok(html.includes('deva.addEventListener("click"'), 'the centre listens for a click');
});

test('ivy: the channel player is hidden until a channel plays; only fatal errors dim it', () => {
  const html = pub('ivy.html');
  assert.ok(/<video id="tv"[^>]* hidden>/.test(html), 'no empty player box before a channel is chosen');
  assert.ok(html.includes('tv.hidden = false;'), 'choosing a channel shows the player');
  assert.ok(html.includes('data.fatal'), 'a recoverable hls hiccup does not declare the channel dead');
});

test('glyphs: the runic signs ship a self-hosted font and the stray ⤒ is gone', async () => {
  const css = pub('pro.css');
  assert.ok(css.includes('"Macksie Runic"') && css.includes('unicode-range:U+16A0-16FF'), 'runic font face declared for the runic block only');
  assert.ok(fs.statSync(path.join(__dirname, '..', 'public', 'assets', 'noto-sans-runic.ttf')).size > 5000, 'the font file is bundled');
  assert.ok(/--sans:"Inter","Macksie Runic"/.test(css), 'the runic face rides the sans stack');
  for (const f of ['bank.html', 'meet.html', 'podcast.html', 'keepers.html', 'troll.html']) assert.ok(!pub(f).includes('⤒'), f + ' has no ⤒');
});

test('join/enter: Terms/Privacy links only if those pages exist', () => {
  const has = (n) => fs.existsSync(path.join(__dirname, '..', 'public', n + '.html'));
  const enter = pub('enter.html');
  for (const n of ['terms', 'privacy']) {
    if (has(n)) assert.ok(enter.includes('/' + n), 'enter links /' + n);
    else assert.ok(!enter.includes('href="/' + n + '"'), 'no link to a page that does not exist: /' + n);
  }
});

test('shared look: the purple system, lavender wash, 6px controls, focus ring, framed room', () => {
  const css = pub('pro.css');
  for (const s of ['--wash:#F3EEFA', '--wash-line:#DCCFF0', '#5E2B97', 'border-radius:6px', 'rgba(94,43,151,.28)', 'border-radius:12px']) assert.ok(css.includes(s), 'pro.css carries ' + s);
  assert.ok(!/teal|#0[0-9a-f]{2}[89a-f][0-9a-f]{2}\b.*accent/i.test(css.split('CONVERGENCE LAYER')[1]), 'no teal/green accent in the convergence layer');
  assert.ok(/body:not\(:has\(svg#grid\)\) main/.test(css), 'the framed room skips the porch');
});
