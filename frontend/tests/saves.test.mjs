import test from "node:test";
import assert from "node:assert/strict";
import {
  SAVES_GAMES_ROAD, SAVES_MULTIPLAYER_ROAD, SAVES_PRETENDO_ROAD, SAVES_RESTORE_ROAD,
  backupsView, fetchGames, fetchMultiplayer, gamesView, localSetupRequest, multiplayerView,
  restoreRequest, selectPretendoRequest, statusView, SAVES_INTRO,
} from "../src/api/saves.js";

/* Run #15: the Game saves face — wire shaping, the spec's plain
 * words per multiplayer state, and the roads, driven through the
 * same Tauri invoke mock as the Bank suite. */

function mockInvoke(answer) {
  const calls = [];
  globalThis.window = {
    __TAURI_INTERNALS__: {
      invoke: async (command, args) => { calls.push({ command, args }); return answer; },
    },
  };
  return calls;
}

test("saves intro names the personal account for save sync (run #18)", () => {
  assert.match(SAVES_INTRO, /personal account, maxwell/);
  assert.match(SAVES_INTRO, /activate maxwell/);
  assert.match(SAVES_INTRO, /Knight is a public account/);
});

test("saves games view parses the wired games", () => {
  const view = gamesView({ games: [{ id: "mario-kart-8-wiiu", name: "Mario Kart 8", platform: "Wii U (Cemu)", emulator: "Cemu" }] });
  assert.equal(view.games[0].name, "Mario Kart 8");
  assert.equal(view.games[0].platform, "Wii U (Cemu)");
});

test("saves status view words carry stamp, device and file count", () => {
  const view = statusView({ games: [{ game_id: "mario-kart-8-wiiu", has_save: true, stamp: 1796000000, origin_device: "megadesk", file_count: 3, total_bytes: 2048, backups: 2, cemu_found: true }] });
  const entry = view.byGame["mario-kart-8-wiiu"];
  assert.equal(entry.hasSave, true);
  assert.match(entry.words, /Progress saved /);
  assert.match(entry.words, /From: megadesk\. 3 files, kept in sync automatically\./);
});

test("saves status without a device falls back to plain words", () => {
  const view = statusView({ games: [{ game_id: "g", has_save: true, stamp: 1796000000, origin_device: null, file_count: 1 }] });
  assert.match(view.byGame.g.words, /From: one of your computers\./);
});

test("saves backups view words carry date, device and size", () => {
  const view = backupsView({ backups: [{ id: "b1", stamp: 1795900000, origin_device: "minidesk", file_count: 3, total_bytes: 2048 }] });
  assert.match(view.backups[0].words, /From: minidesk · 2 KB/);
});

test("multiplayer view: words per setup_state, never claiming a race works", () => {
  assert.match(multiplayerView({ setup_state: "no_cemu" }).words, /Cemu was not found/);
  assert.match(multiplayerView({ setup_state: "missing_console_files" }).words, /otp\.bin and seeprom\.bin/);
  assert.match(multiplayerView({ setup_state: "missing_account" }).words, /Pretendo account file/);
  const needs = multiplayerView({ setup_state: "needs_pretendo_selected" });
  assert.equal(needs.canSelectPretendo, true);
  assert.match(multiplayerView({ setup_state: "ready_unproven" }).words, /only counts as working once you have really signed in and raced/);
  for (const s of ["no_cemu", "missing_console_files", "missing_account", "needs_pretendo_selected", "ready_unproven"]) {
    assert.ok(!multiplayerView({ setup_state: s }).words.includes("online play works"));
  }
});

test("saves request builders follow the contract", () => {
  assert.deepEqual(restoreRequest("mario-kart-8-wiiu", "b1"), { method: "POST", path: SAVES_RESTORE_ROAD, body: { game_id: "mario-kart-8-wiiu", backup_id: "b1" } });
  assert.equal(selectPretendoRequest().path, SAVES_PRETENDO_ROAD);
  assert.deepEqual(localSetupRequest("  /home/x/cemu  ").body, { cemu_data_dir: "/home/x/cemu" });
});

test("saves roads: fetchGames and fetchMultiplayer hit the contract roads", async () => {
  const calls = mockInvoke({ games: [] });
  await fetchGames();
  assert.deepEqual(calls.map((c) => [c.args.method || "GET", c.args.path]), [["GET", SAVES_GAMES_ROAD]]);
  const calls2 = mockInvoke({ setup_state: "ready_unproven", cemu_found: true });
  const view = await fetchMultiplayer();
  assert.equal(view.setupState, "ready_unproven");
  assert.deepEqual(calls2.map((c) => [c.args.method || "GET", c.args.path]), [["GET", SAVES_MULTIPLAYER_ROAD]]);
});
