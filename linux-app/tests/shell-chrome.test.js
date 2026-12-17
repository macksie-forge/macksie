"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");

const { DIALOG_CLOSE_LABEL, dialogPolicy, fullscreenWord, windowControls } = require("../dist/shell-chrome.js");

const read = (rel) => fs.readFileSync(path.join(__dirname, rel), "utf8");

test("every dialog gets a labelled close and a backdrop way out", () => {
  const policy = dialogPolicy(undefined, false);
  assert.equal(policy.closeLabel, DIALOG_CLOSE_LABEL);
  assert.match(policy.closeLabel, /CLOSE/);
  assert.equal(policy.backdropDismiss, true);
  assert.equal(policy.escapeDismiss, true);
  assert.equal(policy.sticky, false);
});

test("a sticky dialog keeps dismissal deliberate and says so", () => {
  for (const policy of [dialogPolicy("sticky", false), dialogPolicy(undefined, true)]) {
    assert.equal(policy.sticky, true);
    assert.equal(policy.backdropDismiss, false);
    // The labelled CLOSE never goes away — deliberate is not trapped.
    assert.equal(policy.closeLabel, DIALOG_CLOSE_LABEL);
    assert.equal(policy.escapeDismiss, true);
  }
});

test("the fullscreen word names what the next click does", () => {
  assert.equal(fullscreenWord(false), "FULLSCREEN");
  assert.equal(fullscreenWord(true), "RESTORE");
});

test("the Crown's window controls are words wired to real commands", () => {
  assert.deepEqual(windowControls().map((c) => c.word), ["MINIMIZE", "FULLSCREEN", "CLOSE", "EXIT"]);
  const html = read("../dist/index.html");
  const main = read("../src/main.rs");
  for (const control of windowControls()) {
    assert.ok(html.includes(`id="${control.id}"`), `index.html carries #${control.id}`);
    assert.ok(html.includes(`>${control.word}<`) || control.word === "FULLSCREEN", `the word ${control.word} is visible in the Crown`);
    assert.ok(main.includes(`fn ${control.command}`), `main.rs defines ${control.command}`);
    assert.ok(main.includes(control.command + ","), `${control.command} is registered with the shell`);
  }
});

test("the window starts fullscreen like a regular app, and the way out is always one menu away (founder 2026-12-16)", () => {
  const conf = JSON.parse(read("../tauri.conf.json"));
  const win = conf.app.windows[0];
  assert.equal(win.fullscreen, true);
  assert.equal(win.resizable, true);
  const html = read("../dist/index.html");
  const panel = html.slice(html.indexOf('id="sys-menu-panel"'), html.indexOf("</header>"));
  for (const id of ["sys-minimize", "sys-fullscreen", "sys-close", "sys-quit"]) assert.ok(panel.includes(`id="${id}"`), `${id} lives in the menu`);
  assert.match(read("../dist/v2.js"), /pressed\);?|buttons\[i\]/, "the controller can open the menu");
});

test("the dialog choke point wires the way out for every caller", () => {
  const app = read("../dist/app.js");
  assert.ok(app.includes("dp0-dialog-close"), "dp0OpenDialog adds the labelled close control");
  assert.ok(app.includes("event.target === overlay && policy.backdropDismiss"), "backdrop click dismisses a non-sticky dialog");
  assert.ok(app.includes('event.key === "Escape"'), "the overlay itself answers Escape, field focus or not");
  const css = read("../dist/bigpicture.css");
  assert.ok(css.includes("max-height: calc(100vh - 48px)"), "no dialog can outgrow the window");
  assert.ok(css.includes("overflow-y: auto"), "what does not fit scrolls inside the dialog");
});

test("the Crown butterfly is the one always-there home anchor", () => {
  const html = read("../dist/index.html");
  assert.ok(html.includes('id="crown-butterfly"'), "the Crown carries the butterfly anchor");
  assert.ok(html.includes('href="#/"'), "the butterfly leads home");
  assert.equal((html.match(/id="crown-butterfly"/g) || []).length, 1, "one butterfly anchor, never a swarm");
  const css = read("../dist/bigpicture.css");
  assert.ok(css.includes("bfly-drift"), "the butterfly keeps its gentle idle life");
  assert.ok(css.includes("prefers-reduced-motion"), "reduced motion stills it");
});

test("the de-klunk guards stand in the shell", () => {
  const app = read("../dist/app.js");
  assert.ok(app.includes("typingInPage"), "the ten-second refresh no longer rebuilds the page under the member's typing");
  assert.ok(app.includes("checkVisibility"), "focus collection takes the native visibility fast path");
  const hashchangeAt = app.indexOf('addEventListener("hashchange"');
  assert.ok(hashchangeAt >= 0 && !app.slice(hashchangeAt, hashchangeAt + 300).includes("loader"), "no Loading flash on room walks");
  assert.ok(app.includes("renderWardRail._last"), "the standing rails are not rebuilt on every render");
});
