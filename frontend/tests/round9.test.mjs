import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { avatarInitials } from '../src/avatar.js';

const here = path.dirname(fileURLToPath(import.meta.url));
const read = (...p) => readFileSync(path.join(here, '../src', ...p), 'utf8');

test('avatar initials: names give letters, nothing gives empty (so Xu shows)', () => {
  assert.equal(avatarInitials('Maxwell'), 'M');
  assert.equal(avatarInitials('Ada Lovelace'), 'AL');
  assert.equal(avatarInitials('ada.macksie.com'), 'AC');
  assert.equal(avatarInitials('  '), '');
  assert.equal(avatarInitials(undefined), '');
});

test('topbar profile link never renders a blank avatar box', () => {
  const src = read('components', 'MacksieShell.jsx');
  assert.match(src, /className="m-avatar"/);
  assert.match(src, /initials \? initials : <XuMark/);
  const css = read('styles', 'MacksieShell.css');
  assert.match(css, /\.m-avatar \{[^}]*var\(--m-wash\)/);
  assert.match(css, /\.m-top-actions button \{\s*padding: 0;/);
});

test('dashboard grid is 12-track with no orphan cells', () => {
  const css = read('styles', 'DashboardPage.css');
  assert.match(css, /grid-template-columns: repeat\(12, minmax\(0, 1fr\)\)/);
  assert.match(css, /\.dash-card\.stat \{\s*grid-column: span 3;/);
  assert.doesNotMatch(css, /auto-fit, minmax\(320px/);
  const jsx = read('pages', 'DashboardPage.jsx');
  for (const t of ['Health', 'Identity', 'Device', 'Network']) assert.match(jsx, new RegExp(`<Card title="${t}" stat>`));
});

test('round 9 room polish: purple primary, purple timeline, no brass washes', () => {
  assert.doesNotMatch(read('styles', 'SentinelPage.css'), /sentinel-primary[^}]*#B3261E/);
  assert.doesNotMatch(read('styles', 'ChroniclePage.css'), /border: 2px solid #1D2521|rgba\(255,255,255,\.06\)/);
  for (const f of ['DashboardPage', 'ChroniclePage', 'SentinelPage', 'GuildPage', 'ForgePage', 'MacksieShell']) {
    assert.doesNotMatch(read('styles', f + '.css'), /154, ?123, ?36|#9A7B24/i);
  }
});
