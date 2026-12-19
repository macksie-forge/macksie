// Photos / Files split (app-gaps brief 8): two faces, two routes,
// the old combined address redirects, and the separation is real.
// Function source is sliced out of app.js into a vm sandbox.
"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const faces = require("../dist/faces.js");

const appJs = fs.readFileSync(path.join(__dirname, "../dist/app.js"), "utf8");

function slice(name) {
  const at = appJs.indexOf(`function ${name}(`);
  assert.ok(at >= 0, `${name} stands in app.js`);
  const start = appJs.slice(at - 6, at) === "async " ? at - 6 : at;
  return appJs.slice(start, appJs.indexOf("\n}\n", at) + 3);
}

function world() {
  const box = {
    FacesLib: faces,
    state: { album: { album_id: "a1", title: "Test album", owner_identity: "me" }, grants: [], errors: {}, identity: { identity: "me" } },
    libState: {
      summary: { pictures: { count: 0, lit: true }, files: { count: 1, lit: true }, music: { count: 0, lit: true } },
      photos: { items: [], total: 0 }, music: { items: [], total: 0 },
      files: { items: [{ name: "Letters", path: "Letters", isFolder: true, size: 2 }], total: 1 },
      folder: "", musicFolder: "", error: null, note: "", noteTone: "",
    },
    escapeHtml: (s) => String(s),
    emptyStateHtml: (s) => String(s),
    roomErrorHtml: (s) => `<div class="banner bad">${s}</div>`,
    formatBytes: (n) => `${n} B`,
    grantRevokedState: () => ({ revoked: false }),
    short: (s) => s,
    capabilitySentence: () => "",
    capLabel: () => "",
  };
  vm.createContext(box);
  for (const name of ["renderPhotosFace", "renderFilesFace", "renderLibraryPhotosSection", "renderLibraryFilesSection", "renderLibraryMusicSection"]) {
    vm.runInContext(slice(name), box);
  }
  return box;
}

test("Photos stands with its own eyebrow and heading", () => {
  const html = world().renderPhotosFace();
  assert.doesNotMatch(html, /SPACE \d+/, "no numbered space labels (UI v2)");
  assert.match(html, /<h1[^>]*>Photos<\/h1>/);
});

test("Vault (files) stands with its own heading, and links to Passwords and Sync", () => {
  const html = world().renderFilesFace();
  assert.doesNotMatch(html, /SPACE \d+/, "no numbered space labels (UI v2)");
  assert.match(html, /<h1[^>]*>Vault<\/h1>/, "founder 2026-12-18: Vault, the Strongroom, holds files and passwords");
  assert.match(html, /href="#\/ward\/passwords"/);
  assert.match(html, /href="#\/sync"/);
});

test("Photos shows no Files list; Files shows no album controls", () => {
  const box = world();
  const photos = box.renderPhotosFace();
  assert.doesNotMatch(photos, /Your files|lib-file-upload|data-lib-folder/);
  assert.match(photos, /lib-photo-upload/);
  assert.match(photos, /lib-music-upload/, "the music shelf stays where it was");
  assert.doesNotMatch(photos, /grant-form|test album|test flow|pic\.album\.read/i, "the old test-album prototype is gone");
  const files = box.renderFilesFace();
  assert.match(files, /lib-file-upload/);
  assert.match(files, /data-lib-folder="Letters"/);
  assert.doesNotMatch(files, /grant-form|album|lib-photo-upload|data-revoke|data-action="revoke"/i);
});

test("Files says so while fetching, and when the shelves cannot be read", () => {
  const box = world();
  box.libState.summary = null;
  assert.match(box.renderFilesFace(), /Fetching your shelves/);
  box.libState.error = "The Core is not answering.";
  assert.match(box.renderFilesFace(), /The Core is not answering\./);
});

test("both routes are in the route chain, the title map and the rail", () => {
  assert.match(appJs, /route === "profile" \|\| route === "photos"\) pageChanged = setPageHtml\(el, routine, renderPhotosFace\(\)/);
  assert.match(appJs, /route === "files"\) pageChanged = setPageHtml\(el, routine, renderFilesFace\(\)/);
  assert.match(appJs, /\? "Photos"/);
  assert.match(appJs, /\? "Files"/);
  assert.match(appJs, /\["portrait", "Photos",[^\]]*"#\/photos"/);
  assert.match(appJs, /\["filesync", "Vault",[^\]]*"#\/files"/); // Files is the Vault app (2026-12-18)
});

test("#/ward/portrait redirects to #/photos", () => {
  const replaced = [];
  const box = {
    window: { history: { replaceState: (a, b, url) => replaced.push(url) } },
    currentPage: () => "ward/portrait",
  };
  const line = appJs.split("\n").find((l) => l.includes('=== "ward/portrait") window.history.replaceState'));
  assert.ok(line, "the redirect stands in render()");
  assert.ok(slice("render").includes(line), "and it is inside render()");
  vm.createContext(box);
  vm.runInContext(line, box);
  assert.deepEqual(replaced, ["#/photos"]);
});

test("spaces 7 and 32 carry the new routes; every door keeps its place", () => {
  assert.equal(faces.spaceByNumber(7).route, "#/photos");
  assert.equal(faces.spaceByNumber(32).route, "#/files");
  assert.equal(faces.SPACES.length, 33);
  assert.equal(faces.SPACES.filter((s) => s.route).length, 28); // + Dù (settings) and Office, 2026-12-18
  assert.ok(faces.SPACES.every((s) => !/Portrait|ward\/portrait/.test(`${s.face || ""} ${s.route || ""}`)));
});

test("a member's pinned layout survives the moved route", () => {
  const resolved = faces.resolveSpaces({ spaces: { 7: { pinned: true }, 32: { pinned: true } } });
  assert.equal(resolved.find((s) => s.n === 7).route, "#/photos");
  assert.equal(resolved.find((s) => s.n === 7).pinned, true);
  assert.equal(resolved.find((s) => s.n === 32).route, "#/files");
});

test("no two functions in app.js share a name, so each face binds its own", () => {
  const names = [...appJs.matchAll(/^(?:async )?function (\w+)\(/gm)].map((m) => m[1]);
  assert.deepEqual(names.filter((n, i) => names.indexOf(n) !== i), []);
  assert.match(slice("bindPage"), /page === "files"\) bindMemberShelves\(\)/);
});
