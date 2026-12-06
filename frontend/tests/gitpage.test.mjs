import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';

/* Run #9, Lane C: the /git page comes home. The route used to
 * render GitPage.jsx, a brochure for the retired Forgejo at
 * git.macksie.com — every link on it (explore, sign in, sign up,
 * create repository, even the printed clone URL) left Macksie.
 * Now /git renders the member's own Forge, the ForgePage the
 * member already uses, whose repos and git tokens live on their
 * own Core. This guard fails if a git.macksie.com link ever
 * returns to the member's faces. */

function sourceFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = `${dir}/${entry.name}`;
    return entry.isDirectory() ? sourceFiles(path) : [path];
  });
}

test('/git renders the own-Core Forge, not the retired Forgejo page', () => {
  const app = readFileSync(new URL('../src/App.jsx', import.meta.url), 'utf8');
  assert.ok(
    app.includes('if (path === "/git") return <ForgePage />'),
    '/git routes to ForgePage',
  );
  assert.ok(!app.includes('GitPage'), 'App.jsx no longer names the Forgejo page');
});

test('no git.macksie.com link stands anywhere in the frontend source', () => {
  const srcRoot = new URL('../src/', import.meta.url).pathname;
  for (const file of sourceFiles(srcRoot)) {
    const text = readFileSync(file, 'utf8');
    assert.ok(
      !text.includes('git.macksie.com'),
      `${file} carries a git.macksie.com link`,
    );
    assert.ok(!text.includes('Forgejo'), `${file} pitches the retired Forgejo`);
  }
});

test('the old Forgejo brochure page is gone', () => {
  const gitPage = new URL('../src/pages/GitPage.jsx', import.meta.url);
  assert.ok(!existsSync(gitPage), 'GitPage.jsx no longer exists');
});
