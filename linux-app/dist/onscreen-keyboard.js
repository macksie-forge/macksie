/* Macksie DP0 — the on-screen keyboard.
 *
 * Serves every search and naming field in the shell. Controller-typed:
 * the D-pad walks the key grid, A presses the key, and the text being
 * built stays visible in the keyboard's own readout as well as in the
 * field itself. The keyboard is a pure model plus a thin DOM builder;
 * the model is what the tests drive.
 *
 * Layout is a grid of rows; the focus engine walks it spatially like
 * any other room, inside a focus trap pushed by the shell, so B (or
 * the ✕ key) closes it and focus returns to the field that summoned it.
 */
"use strict";

const OSK_ROWS = [
  ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
  ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
  ["a", "s", "d", "f", "g", "h", "j", "k", "l"],
  ["z", "x", "c", "v", "b", "n", "m", "-", "_", "."],
  ["⌫", "SPACE", "✓", "✕"],
];

const OSK_WIDE = { "⌫": 1.6, SPACE: 3.4, "✓": 1.6, "✕": 1.6 };

/** Pure keyboard model: holds the text, applies one key at a time.
 *  `press` returns "type" | "done" | "cancel". */
function createKeyboardModel(initial, hooks) {
  const onChange = typeof hooks === "function" ? hooks : (hooks && hooks.onChange) || function () {};
  let text = String(initial || "");
  return {
    text: () => text,
    setText(next) { text = String(next || ""); onChange(text); },
    press(key) {
      if (key === "✓") return "done";
      if (key === "✕") return "cancel";
      if (key === "⌫") text = text.slice(0, -1);
      else if (key === "SPACE") text += " ";
      else if (typeof key === "string" && key.length === 1) text += key;
      else return "type";
      onChange(text);
      return "type";
    },
    /** Flat list of keys with grid rectangles (unit = one key cell),
     *  in the exact geometry the DOM builder renders, so the focus
     *  engine's spatial walk matches what the eye sees. */
    layout() {
      const keys = [];
      OSK_ROWS.forEach((row, y) => {
        let x = 0;
        for (const key of row) {
          const w = OSK_WIDE[key] || 1;
          keys.push({ key, rect: { x: x * 10, y: y * 10, w: w * 10, h: 10 } });
          x += w;
        }
      });
      return keys;
    },
  };
}

/** DOM builder. `mount` is the element the overlay is appended to;
 *  `registerKeys(keys)` is called with [{id, key, rect, el}] so the
 *  shell can hand the grid to the focus engine inside a trap. */
function buildKeyboardDom(doc, model, registerKeys) {
  const overlay = doc.createElement("div");
  overlay.className = "osk-overlay";
  overlay.innerHTML = "";
  const panel = doc.createElement("section");
  panel.className = "osk-panel";
  panel.setAttribute("role", "dialog");
  panel.setAttribute("aria-modal", "true");
  panel.setAttribute("aria-label", "On-screen keyboard");
  const readout = doc.createElement("div");
  readout.className = "osk-readout";
  readout.setAttribute("aria-live", "polite");
  readout.textContent = model.text() || " ";
  panel.appendChild(readout);
  const grid = doc.createElement("div");
  grid.className = "osk-grid";
  const registered = [];
  model.layout().forEach(({ key, rect }, index) => {
    const button = doc.createElement("button");
    button.type = "button";
    button.className = "osk-key";
    button.dataset.oskKey = key;
    button.id = `osk-key-${index}`;
    button.textContent = key === "SPACE" ? "␣ space" : key;
    button.style.gridColumn = "auto";
    grid.appendChild(button);
    registered.push({ id: button.id, key, rect, el: button });
  });
  panel.appendChild(grid);
  overlay.appendChild(panel);
  return {
    overlay,
    readout,
    keys: registered,
    sync() { readout.textContent = model.text() || " "; },
  };
}

if (typeof window !== "undefined") {
  window.MacksieOSK = { createKeyboardModel, buildKeyboardDom, OSK_ROWS };
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = { createKeyboardModel, buildKeyboardDom, OSK_ROWS };
}
