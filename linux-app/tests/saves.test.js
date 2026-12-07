"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const Faces = require("../dist/faces.js");

/* Run #15 lane B — the Game saves face on the desktop shell:
 * the same words and shaping as the frontend face, pinned here. */

test("saves intro names the personal account for save sync (run #18)", () => {
  assert.match(Faces.SAVES_INTRO, /personal account, maxwell/);
  assert.match(Faces.SAVES_INTRO, /activate maxwell/);
  assert.match(Faces.SAVES_INTRO, /Knight is a public account/);
});

test("saves games view parses the wired games", () => {
  const view = Faces.savesGamesView({ games: [{ id: "mario-kart-8-wiiu", name: "Mario Kart 8", platform: "Wii U (Cemu)", emulator: "Cemu" }] });
  assert.equal(view.games[0].name, "Mario Kart 8");
  assert.equal(Faces.SAVES_GAMES_ROAD, "/api/v1/saves/games");
});

test("saves status words carry stamp, device and file count", () => {
  const view = Faces.savesStatusView({ games: [{ game_id: "mario-kart-8-wiiu", has_save: true, stamp: 1796000000, origin_device: "megadesk", file_count: 3, total_bytes: 2048, backups: 2, cemu_found: true }] });
  assert.match(view.byGame["mario-kart-8-wiiu"].words, /From: megadesk\. 3 files, kept in sync automatically\./);
  const bare = Faces.savesStatusView({ games: [{ game_id: "g", has_save: true, stamp: 1796000000, origin_device: null, file_count: 1 }] });
  assert.match(bare.byGame.g.words, /From: one of your computers\./);
});

test("saves backups words carry date, device and size", () => {
  const view = Faces.savesBackupsView({ backups: [{ id: "b1", stamp: 1795900000, origin_device: "minidesk", file_count: 3, total_bytes: 2048 }] });
  assert.match(view.backups[0].words, /From: minidesk · 2 KB/);
});

test("saves multiplayer words per state, never claiming a race works", () => {
  assert.match(Faces.savesMultiplayerView({ setup_state: "no_cemu" }).words, /Cemu was not found/);
  assert.match(Faces.savesMultiplayerView({ setup_state: "missing_console_files" }).words, /otp\.bin and seeprom\.bin/);
  assert.match(Faces.savesMultiplayerView({ setup_state: "missing_account" }).words, /Pretendo account file/);
  assert.equal(Faces.savesMultiplayerView({ setup_state: "needs_pretendo_selected" }).canSelectPretendo, true);
  assert.match(Faces.savesMultiplayerView({ setup_state: "ready_unproven" }).words, /only counts as working once you have really signed in and raced/);
});

test("saves request builders follow the contract", () => {
  assert.deepEqual(Faces.savesRestoreRequest("mario-kart-8-wiiu", "b1"), { method: "POST", path: Faces.SAVES_RESTORE_ROAD, body: { game_id: "mario-kart-8-wiiu", backup_id: "b1" } });
  assert.equal(Faces.savesSelectPretendoRequest().path, "/api/v1/saves/multiplayer/select-pretendo");
  assert.deepEqual(Faces.savesLocalSetupRequest("  /home/x/cemu ").body, { cemu_data_dir: "/home/x/cemu" });
});

test("createFaces walks the saves roads", async () => {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, path, body) => {
      calls.push([method, path, body]);
      if (path === Faces.SAVES_GAMES_ROAD) return { games: [{ id: "mario-kart-8-wiiu", name: "Mario Kart 8" }] };
      if (path === Faces.SAVES_STATUS_ROAD) return { games: [] };
      if (path.startsWith(Faces.SAVES_BACKUPS_ROAD)) return { backups: [] };
      if (path === Faces.SAVES_MULTIPLAYER_ROAD) return { setup_state: "ready_unproven" };
      return {};
    },
    rawRequest: async () => ({}),
  });
  assert.equal((await faces.savesGames()).games[0].name, "Mario Kart 8");
  await faces.savesStatus();
  await faces.savesBackups("mario-kart-8-wiiu");
  assert.equal((await faces.savesMultiplayer()).setupState, "ready_unproven");
  await faces.savesRestore("mario-kart-8-wiiu", "b1");
  await faces.savesSyncNow();
  await faces.savesSelectPretendo();
  await faces.savesLocalSetup("/home/x/cemu");
  assert.deepEqual(calls.map((c) => c[1]), [
    Faces.SAVES_GAMES_ROAD, Faces.SAVES_STATUS_ROAD,
    "/api/v1/saves/backups?game=mario-kart-8-wiiu", Faces.SAVES_MULTIPLAYER_ROAD,
    Faces.SAVES_RESTORE_ROAD, Faces.SAVES_SYNC_ROAD, Faces.SAVES_PRETENDO_ROAD, Faces.SAVES_LOCAL_SETUP_ROAD,
  ]);
});
