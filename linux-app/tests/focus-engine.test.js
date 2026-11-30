"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const { createFocusEngine, createGamepadPoller, keyToAction } = require("../dist/focus-engine.js");

// A 3x3 grid of rooms'-worth of focusables, 100px cells.
function grid() {
  const items = [];
  for (let y = 0; y < 3; y++) for (let x = 0; x < 3; x++)
    items.push({ id: `c${x}${y}`, rect: { x: x * 100, y: y * 100, w: 90, h: 90 } });
  return items;
}

test("spatial walk: right/down/left/up move to the geometric neighbour", () => {
  const engine = createFocusEngine({});
  engine.setRoom("home", grid());
  assert.equal(engine.current().id, "c00");
  engine.move("right"); assert.equal(engine.current().id, "c10");
  engine.move("down"); assert.equal(engine.current().id, "c11");
  engine.move("left"); assert.equal(engine.current().id, "c01");
  engine.move("up"); assert.equal(engine.current().id, "c00");
});

test("the edge of the world holds focus instead of wrapping or losing it", () => {
  const engine = createFocusEngine({});
  engine.setRoom("home", grid());
  engine.move("left"); engine.move("up");
  assert.equal(engine.current().id, "c00");
});

test("focus memory is per room: leaving and returning restores the last focus", () => {
  const engine = createFocusEngine({});
  engine.setRoom("home", grid());
  engine.move("right"); engine.move("down"); // c11
  engine.setRoom("games", grid());
  assert.equal(engine.current().id, "c00"); // a new room starts at its first
  engine.move("right"); // c10 in games
  engine.setRoom("home", grid());
  assert.equal(engine.current().id, "c11"); // home remembered
  engine.setRoom("games", grid());
  assert.equal(engine.current().id, "c10"); // games remembered too
});

test("A activates the focused element; B falls to the shell hook", () => {
  const seen = [];
  const engine = createFocusEngine({
    onActivate: (item) => seen.push(["activate", item.id]),
    onBack: () => seen.push(["back"]),
  });
  engine.setRoom("home", grid());
  engine.handleAction("confirm");
  engine.handleAction("back");
  assert.deepEqual(seen, [["activate", "c00"], ["back"]]);
});

test("a focus trap confines movement and B pops the trap, not the room", () => {
  let closed = 0;
  const engine = createFocusEngine({ onBack: () => { throw new Error("shell back must not fire under a trap"); } });
  engine.setRoom("home", grid());
  engine.focus("c22");
  engine.pushTrap(["c00", "c10"], () => { closed += 1; });
  assert.equal(engine.current().id, "c00");
  engine.move("down"); // c01 is outside the trap — focus must stay
  assert.equal(engine.current().id, "c00");
  engine.move("right");
  assert.equal(engine.current().id, "c10");
  assert.equal(engine.back(), "trap");
  assert.equal(closed, 1);
  assert.equal(engine.current().id, "c22"); // the room's focus is restored
});

test("gamepad mapping: D-pad buttons and stick axes become actions", () => {
  const fired = [];
  const engine = createFocusEngine({});
  engine.setRoom("home", grid());
  const recording = { handleAction: (a) => { fired.push(a); return engine.handleAction(a); } };
  const poller = createGamepadPoller(recording, null);
  const pad = (buttons, axes) => ({
    buttons: Array.from({ length: 16 }, (_, i) => ({ pressed: buttons.includes(i) })),
    axes,
  });
  assert.deepEqual(poller.readActions(pad([15], [0, 0])), ["right"]);
  assert.deepEqual(poller.readActions(pad([0], [0, 0])), ["confirm"]);
  assert.deepEqual(poller.readActions(pad([1], [0, 0])), ["back"]);
  assert.deepEqual(poller.readActions(pad([], [0, -0.9])), ["up"]);
  assert.deepEqual(poller.readActions(pad([], [0.2, 0.2])), []); // dead zone
  poller.step(0, pad([15], [0, 0]));
  assert.equal(engine.current().id, "c10");
});

test("keyboard parity mapping", () => {
  assert.equal(keyToAction("ArrowRight"), "right");
  assert.equal(keyToAction("Enter"), "confirm");
  assert.equal(keyToAction("Escape"), "back");
  assert.equal(keyToAction("x"), null);
});
