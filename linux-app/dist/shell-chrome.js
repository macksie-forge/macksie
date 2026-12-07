"use strict";
/* Macksie shell chrome — the Crown's window controls and the dialog
 * way-out policy, as pure words-and-decisions the shell and the tests
 * share (STEP 2, founder feedback 2026-12-01).
 *
 * The founder met a fullscreen frameless window with no minimize or
 * close, and a sign-in dialog whose JOIN button sat below the fold
 * with no visible way out. The standing answers live here, once:
 *
 *   - The window starts windowed. The Crown carries MINIMIZE,
 *     FULLSCREEN-or-RESTORE, CLOSE, and EXIT in words, wired to the
 *     Rust window commands of the same names.
 *   - Every dialog opened through dp0OpenDialog gets a visible
 *     labelled CLOSE, backdrop dismissal, and overlay-level Escape.
 *     A dialog that would lose work by leaving is marked sticky by
 *     its caller (data-dialog-sticky="true"): the backdrop stops
 *     dismissing, and the dialog itself carries a note saying
 *     leaving finishes nothing. No dialog in the shell is sticky
 *     today — sign-in and the member surface lose nothing by
 *     leaving — but the road stands for the first one that is.
 */

const DIALOG_CLOSE_LABEL = "✕ CLOSE";

/** The way-out policy for one dialog. `kind` is the overlay's
 *  data-dialog-kind, `sticky` its data-dialog-sticky flag. */
function dialogPolicy(kind, sticky) {
  const isSticky = sticky === true || kind === "sticky";
  return {
    closeLabel: DIALOG_CLOSE_LABEL,
    backdropDismiss: !isSticky,
    escapeDismiss: true,
    sticky: isSticky,
  };
}

/** The fullscreen button's word: what the next click will do. */
function fullscreenWord(isFullscreen) {
  return isFullscreen ? "RESTORE" : "FULLSCREEN";
}

/** The Crown's window controls, in standing order: the word the
 *  member reads, the button that carries it, and the Rust command
 *  it invokes. CLOSE hides to the tray (Core keeps running); EXIT
 *  is the full stop. */
function windowControls() {
  return [
    { id: "sys-minimize", word: "MINIMIZE", command: "minimize_window" },
    { id: "sys-fullscreen", word: "FULLSCREEN", command: "toggle_fullscreen" },
    { id: "sys-close", word: "CLOSE", command: "close_window" },
    { id: "sys-quit", word: "EXIT", command: "quit_app" },
  ];
}

if (typeof window !== "undefined") {
  window.MacksieShellChrome = { DIALOG_CLOSE_LABEL, dialogPolicy, fullscreenWord, windowControls };
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = { DIALOG_CLOSE_LABEL, dialogPolicy, fullscreenWord, windowControls };
}
