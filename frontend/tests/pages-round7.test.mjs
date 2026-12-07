import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

/* Round 7: Patronage in the purple system, and the populated-state fixes
   found by rendering Guild, Court, Portrait, Treasury and friends with data. */
const here = path.dirname(fileURLToPath(import.meta.url));
const src = path.join(here, '../src');
const read = (...p) => readFileSync(path.join(src, ...p), 'utf8');
const room = read('styles', 'room.css');
const patronageCss = read('styles', 'PatronagePage.css');
const patronageJsx = read('pages', 'PatronagePage.jsx');

test('Patronage: a lavender heading, white 12px tiles and a two-column layout', () => {
  assert.match(patronageCss, /\.patronage-heading\s*\{[^}]*var\(--m-wash\)/);
  assert.match(patronageCss, /\.patronage-card\s*\{[^}]*border-radius: 12px/);
  assert.match(patronageCss, /\.patronage-card\s*\{[^}]*var\(--m-tile-shadow\)/);
  assert.match(patronageCss, /\.patronage-layout\s*\{[^}]*grid-template-columns/);
});

test('Patronage: purple only — no brass, no green hex, no white hairlines', () => {
  assert.doesNotMatch(patronageCss, /9a7b24|rgba\(\s*154,\s*123,\s*36/i);
  assert.doesNotMatch(patronageCss, /#1E7B34/i);
  assert.doesNotMatch(patronageCss, /solid #FFFFFF/i);
  assert.doesNotMatch(patronageCss, /teal|#(?:0[89a-f]|1[0-9a-f])[89a-f][0-9a-f]{3}\b/i);
  assert.match(patronageCss, /\.patronage-status\.status-open\s*\{[^}]*var\(--m-gold\)/);
});

test('Patronage: secondary actions are quiet, only the main action is solid purple, words are plain', () => {
  assert.match(patronageCss, /button\.secondary\s*\{[^}]*var\(--m-panel\)/);
  assert.match(patronageJsx, /className="secondary"[^>]*>Export campaigns/);
  assert.match(patronageJsx, /Publish to your network/);
  assert.match(patronageJsx, /Pause publishing/);
  assert.match(patronageJsx, /Post update/);
  assert.doesNotMatch(patronageJsx, /Publish to LAN|Pause publication|Post signed update/);
});

test('Patronage: the empty state still wears Xu and says what to do next', () => {
  assert.match(patronageJsx, /<XuEmpty className="xu-empty--compact" title="No campaigns yet"/);
});

test('Guild: the task signature is no longer white on white', () => {
  assert.match(room, /\.guild-task-grid article > header small\s*\{[^}]*color: var\(--m-muted\)/);
});

test('Court: appeals tile uses real tokens and a plural-safe vote count', () => {
  assert.match(room, /\.court-appeals\s*\{[^}]*border: 1px solid var\(--m-line\)[^}]*border-radius: 12px/);
  assert.match(read('pages', 'CourtPage.jsx'), /=== 1 \? "vote" : "votes"/);
});

test('Portrait: albums are lavender not danger-red; backup bytes are human; phone buttons are spaced', () => {
  assert.match(room, /\.portrait-album\s*\{[^}]*background: var\(--m-wash\)/);
  assert.match(read('pages', 'PortraitPage.jsx'), /formatCopied\(status\.bytes_copied_today\)/);
  assert.match(room, /\.portrait-panel > button\s*\{[^}]*margin:/);
});

test('Treasury, Saves and Forge are padded off the window edge like the other rooms', () => {
  assert.match(room, /\.treasury-page \.m-shell-content\s*\{[^}]*padding: 0 var\(--m-s5\)/);
  assert.match(room, /\.saves-page \.m-shell-content, \.forge-page \.m-shell-content\s*\{[^}]*padding: 0 var\(--m-s5\)/);
});

test('Sentinel keeps its red New report button (accepted judgement call); identities are not title-cased', () => {
  assert.match(read('styles', 'SentinelPage.css'), /\.sentinel-primary/);
  assert.match(room, /\.sentinel-decision strong\s*\{[^}]*text-transform: none/);
});

test('Round 7 touched stylesheets carry no teal and no brass outside tokens.css', () => {
  const styles = path.join(src, 'styles');
  for (const f of readdirSync(styles).filter((n) => n.endsWith('.css'))) {
    const css = readFileSync(path.join(styles, f), 'utf8');
    assert.doesNotMatch(css, /rgba\(\s*154,\s*123,\s*36/, `${f} brass tint`);
    if (f !== 'tokens.css') assert.doesNotMatch(css, /9a7b24/i, `${f} names brass`);
  }
});

test('Com: the open thread avatar letter is paper-on-purple, not error red; Forge token scope is styled', () => {
  assert.match(room, /\.com-thread > header > \.com-contact-mark\s*\{[^}]*color: var\(--m-paper-ink\)/);
  assert.match(room, /\.forge-token-scope label\s*\{[^}]*display: flex/);
});

test('Sanctuary, Chronicle and Court tiles join the 12px system; chronicle tags are lavender pills', () => {
  assert.match(room, /\.chronicle-tags span\s*\{[^}]*border-radius: 999px/);
  assert.match(room, /\.court-list, \.court-detail, \.court-evidence\s*\{[^}]*border-radius: 12px/);
  assert.match(room, /\.sanctuary-settings, \.sanctuary-feed[^{]*\{[^}]*border-radius: 12px/);
  assert.match(room, /\.court-appeals\s*\{\s*margin: var\(--m-s5\) var\(--m-s4\)/);
});
