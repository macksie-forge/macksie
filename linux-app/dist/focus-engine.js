/* Macksie DP0 — the gamepad focus engine.
 *
 * Built once, inherited by every room in the Big Picture shell.
 * The engine is spatial: focusable elements carry rectangles, and a
 * direction press moves focus to the best candidate in that direction
 * (nearest on the primary axis, least drift on the cross axis). It knows
 * nothing about the DOM — the shell feeds it rectangles and applies the
 * result — so the whole discipline is testable headlessly in Node.
 *
 * Discipline (Steam Big Picture's, adopted as law here):
 *   D-pad / left stick  move focus
 *   A (button 0)        open / confirm
 *   B (button 1)        back — dialog first, then drawer, then room
 * A visible focus state is mandatory: the shell draws a ring + stone
 * marker, never colour alone (see bigpicture.css .bp-focused).
 * Focus memory is per room: leaving a room and returning restores the
 * element that held focus when you left.
 * Dialogs trap focus: while a trap is pushed, movement cannot leave
 * the trapped set, and B pops the trap (the shell closes the dialog).
 */
"use strict";

function center(rect) {
  return { x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 };
}

/** Score a candidate for a move from `from` in direction `dir`.
 *  Returns null when the candidate is not in that direction at all. */
function scoreCandidate(from, candidate, dir) {
  const a = center(from);
  const b = center(candidate);
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  let primary;
  let cross;
  if (dir === "right") { primary = dx; cross = Math.abs(dy); }
  else if (dir === "left") { primary = -dx; cross = Math.abs(dy); }
  else if (dir === "down") { primary = dy; cross = Math.abs(dx); }
  else if (dir === "up") { primary = -dy; cross = Math.abs(dx); }
  else return null;
  if (primary <= 1) return null; // not actually that way (1px of slack)
  // Primary distance dominates; cross drift is priced double so focus
  // prefers to stay in its row/column, like every ten-foot UI must.
  return primary + cross * 2;
}

function createFocusEngine(hooks) {
  const onFocus = (hooks && hooks.onFocus) || function () {};
  const onActivate = (hooks && hooks.onActivate) || function () {};
  const onBack = (hooks && hooks.onBack) || function () {};

  let room = "home";
  let items = []; // [{id, rect, data}]
  let currentId = null;
  const memory = new Map(); // room -> last focused id
  const traps = []; // stack of {ids:Set, onClose}

  function visibleItems() {
    if (!traps.length) return items;
    const trap = traps[traps.length - 1];
    return items.filter((item) => trap.ids.has(item.id));
  }

  function setCurrent(id, why) {
    currentId = id;
    if (!traps.length) memory.set(room, id);
    const item = items.find((entry) => entry.id === id) || null;
    onFocus(item, why || "move");
    return item;
  }

  const engine = {
    /** Register the focusable set for a room. Restores the room's
     *  remembered focus when `restore` is not false. */
    setRoom(nextRoom, nextItems, restore) {
      if (currentId) memory.set(room, currentId);
      room = nextRoom;
      items = Array.isArray(nextItems) ? nextItems.slice() : [];
      const pool = visibleItems();
      let target = null;
      if (restore !== false && memory.has(room)) {
        target = pool.find((item) => item.id === memory.get(room)) || null;
      }
      if (!target) target = pool[0] || null;
      currentId = null;
      if (target) setCurrent(target.id, "room");
      else onFocus(null, "room");
      return target;
    },

    current() {
      return items.find((entry) => entry.id === currentId) || null;
    },

    room() { return room; },

    focus(id) {
      const pool = visibleItems();
      const item = pool.find((entry) => entry.id === id);
      if (!item) return null;
      return setCurrent(id, "direct");
    },

    move(dir) {
      const from = engine.current();
      const pool = visibleItems();
      if (!from) {
        if (pool[0]) return setCurrent(pool[0].id, "move");
        return null;
      }
      let best = null;
      let bestScore = Infinity;
      for (const candidate of pool) {
        if (candidate.id === from.id) continue;
        const score = scoreCandidate(from.rect, candidate.rect, dir);
        if (score === null) continue;
        if (score < bestScore) { bestScore = score; best = candidate; }
      }
      if (best) return setCurrent(best.id, "move");
      return from; // edge of the world: focus stays, honestly
    },

    activate() {
      const item = engine.current();
      if (item) onActivate(item);
      return item;
    },

    /** Push a focus trap (a dialog). Movement is confined to `ids`
     *  until the trap is popped; B pops it and calls onClose. */
    pushTrap(ids, onClose) {
      traps.push({ ids: new Set(ids), onClose: onClose || null });
      const pool = visibleItems();
      if (pool[0]) setCurrent(pool[0].id, "trap");
      return traps.length;
    },

    popTrap() {
      const trap = traps.pop();
      if (trap && trap.onClose) trap.onClose();
      const remembered = memory.get(room);
      const pool = visibleItems();
      const target = pool.find((item) => item.id === remembered) || pool[0] || null;
      currentId = null;
      if (target) setCurrent(target.id, "untrap");
      return traps.length;
    },

    trapDepth() { return traps.length; },

    /** The one back discipline, everywhere: an open dialog closes
     *  first; otherwise the shell's own back hook decides. */
    back() {
      if (traps.length) { engine.popTrap(); return "trap"; }
      onBack();
      return "shell";
    },

    /** Feed one abstract pad/key action: up|down|left|right|confirm|back. */
    handleAction(action) {
      if (action === "confirm") return engine.activate();
      if (action === "back") return engine.back();
      if (["up", "down", "left", "right"].includes(action)) return engine.move(action);
      return null;
    },
  };
  return engine;
}

/* ------------------------------------------------------------------ *
 *  Gamepad polling — the standard mapping (W3C Gamepad API).
 *  Buttons: 12/13/14/15 = D-pad, 0 = A, 1 = B. Axes 0/1 = left stick,
 *  with a 0.55 dead-zone exit and a held-repeat cadence. Edge-triggered:
 *  a held button fires once, then repeats on the repeat clock.
 * ------------------------------------------------------------------ */
const PAD_REPEAT_FIRST_MS = 380;
const PAD_REPEAT_MS = 140;

function createGamepadPoller(engine, nav) {
  const getGamepads = (nav && nav.getGamepads)
    ? () => nav.getGamepads()
    : () => (typeof navigator !== "undefined" && navigator.getGamepads ? navigator.getGamepads() : []);
  const held = new Map(); // action -> {since, lastFired}
  let raf = null;
  let lastTime = 0;

  function readActions(pad) {
    const actions = [];
    if (!pad) return actions;
    const pressed = (index) => !!(pad.buttons && pad.buttons[index] && pad.buttons[index].pressed);
    if (pressed(12)) actions.push("up");
    if (pressed(13)) actions.push("down");
    if (pressed(14)) actions.push("left");
    if (pressed(15)) actions.push("right");
    if (pressed(0)) actions.push("confirm");
    if (pressed(1)) actions.push("back");
    const ax = (pad.axes && pad.axes[0]) || 0;
    const ay = (pad.axes && pad.axes[1]) || 0;
    if (ay < -0.55) actions.push("up");
    else if (ay > 0.55) actions.push("down");
    if (ax < -0.55) actions.push("left");
    else if (ax > 0.55) actions.push("right");
    return actions;
  }

  function tick(now) {
    lastTime = now;
    const pads = getGamepads() || [];
    let pad = null;
    for (const candidate of pads) { if (candidate) { pad = candidate; break; } }
    const active = new Set(readActions(pad));
    // Confirm/back never auto-repeat — a held A must not machine-gun.
    for (const [action, state] of Array.from(held.entries())) {
      if (!active.has(action)) held.delete(action);
      void state;
    }
    for (const action of active) {
      const state = held.get(action);
      if (!state) {
        held.set(action, { since: now, lastFired: now });
        engine.handleAction(action);
      } else if (action !== "confirm" && action !== "back") {
        const sincePress = now - state.since;
        const sinceFire = now - state.lastFired;
        if ((sincePress >= PAD_REPEAT_FIRST_MS && sinceFire >= PAD_REPEAT_MS)) {
          state.lastFired = now;
          engine.handleAction(action);
        }
      }
    }
    raf = requestAnimationFrame(tick);
  }

  return {
    start() {
      if (raf !== null) return;
      raf = requestAnimationFrame(tick);
    },
    stop() {
      if (raf !== null && typeof cancelAnimationFrame === "function") cancelAnimationFrame(raf);
      raf = null;
      held.clear();
    },
    /** One manual poll step — the headless test driver uses this with a
     *  scripted fake pad, because real input injection is impractical
     *  under a virtual display. */
    step(now, pad) {
      const fakeNav = { getGamepads: () => [pad || null] };
      const actions = readActions(pad || null);
      void fakeNav;
      for (const action of actions) engine.handleAction(action);
      return actions;
    },
    readActions,
    lastTime: () => lastTime,
  };
}

/** Keyboard parity: arrows move, Enter/Space confirm, Escape = B.
 *  Returns the abstract action for a key, or null. Typing fields keep
 *  their keys — the shell checks the event target before calling this
 *  for anything except Escape/arrows it deliberately claims. */
function keyToAction(key) {
  switch (key) {
    case "ArrowUp": return "up";
    case "ArrowDown": return "down";
    case "ArrowLeft": return "left";
    case "ArrowRight": return "right";
    case "Enter": return "confirm";
    case "Escape": return "back";
    default: return null;
  }
}

if (typeof window !== "undefined") {
  window.MacksieFocus = { createFocusEngine, createGamepadPoller, keyToAction, scoreCandidate };
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = { createFocusEngine, createGamepadPoller, keyToAction, scoreCandidate };
}
