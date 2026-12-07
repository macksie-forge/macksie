import { coreRequest } from "./coreClient.js";

/* Game saves (run #15): the member's wired games and their synced
 * progress, read from Core's saves roads:
 *   GET  /api/v1/saves/games                       -> {games:[{id,name,platform,emulator}]}
 *   GET  /api/v1/saves/status                      -> {games:[{game_id,has_save,stamp,origin_device,file_count,total_bytes,backups,cemu_found}]}
 *   GET  /api/v1/saves/backups?game=<id>           -> {backups:[{id,stamp,origin_device,file_count,total_bytes}]}
 *   POST /api/v1/saves/restore {game_id, backup_id}
 *   POST /api/v1/saves/sync-now                    -> status + note
 *   GET  /api/v1/saves/multiplayer                 -> {cemu_found,...,setup_state}
 *   POST /api/v1/saves/multiplayer/select-pretendo
 *   POST /api/v1/saves/local-setup {cemu_data_dir}   (this desktop only)
 * (The contract names these roads as /saves/...; every member road
 * here rides under /api/v1, exactly as the Bank road is
 * /api/v1/bank/info.) The desktop shell's faces.js carries the same
 * words and shaping — one face, two surfaces. Nothing here claims
 * online play works. */

export const SAVES_GAMES_ROAD = "/api/v1/saves/games";
export const SAVES_STATUS_ROAD = "/api/v1/saves/status";
export const SAVES_BACKUPS_ROAD = "/api/v1/saves/backups";
export const SAVES_RESTORE_ROAD = "/api/v1/saves/restore";
export const SAVES_SYNC_ROAD = "/api/v1/saves/sync-now";
export const SAVES_MULTIPLAYER_ROAD = "/api/v1/saves/multiplayer";
export const SAVES_PRETENDO_ROAD = "/api/v1/saves/multiplayer/select-pretendo";
export const SAVES_LOCAL_SETUP_ROAD = "/api/v1/saves/local-setup";

export const SAVES_TITLE = "Game saves";
export const SAVES_INTRO =
  "Games wired for save sync keep your progress the same on all your own computers and your phone. Play on any of them; the newest progress wins, and the progress it replaces is kept for you below. Save sync runs under your personal account, maxwell: your saves start syncing after you activate maxwell on this device. Knight is a public account and does not carry your saves.";
export const SAVES_BACKUPS_HEADING = "Older saves kept for you";
export const SAVES_RESTORE_CONFIRM =
  "This replaces your current progress. Your current progress is kept as a backup first.";
export const SAVES_RESTORED = "That save is now your current progress.";
export const SAVES_CEMU_NOT_FOUND = "Cemu was not found on this computer";
export const SAVES_MULTIPLAYER_HEADING = "Playing Mario Kart 8 with other people";
export const SAVES_SPLIT_SCREEN =
  "On one screen: split-screen racing already works — up to four players on one machine, no setup needed.";
export const SAVES_PRETENDO_EXPLAINER =
  "Online races run on Pretendo, a free fan-run service that replaced Nintendo's closed one. Cemu needs two things only you can give it: your own Pretendo account (called a PNID), made on a real Wii U you own, and a small set of files copied from that same Wii U with the free Dumpling tool. Those files are your console's identity — Macksie cannot make them for you, and you should never share them or use anyone else's.";
export const SAVES_PRETENDO_SELECTED =
  "Done — restart Cemu, then open Mario Kart 8 and sign in with your PNID. Macksie cannot promise a race works until you have actually played one.";

export function formatStamp(stampSeconds) {
  const stamp = Number(stampSeconds) || 0;
  if (stamp <= 0) return "an unknown time";
  return new Date(stamp * 1000).toLocaleString(undefined, {
    day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit",
  });
}

export function formatBytes(bytes) {
  const n = Number(bytes) || 0;
  if (n < 1024) return `${n} bytes`;
  if (n < 1024 * 1024) return `${Math.floor(n / 1024)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function originWords(origin) {
  return typeof origin === "string" && origin.trim() !== "" ? origin.trim() : "one of your computers";
}

export function gamesView(answer) {
  return {
    games: ((answer && answer.games) || []).filter((g) => g && g.id).map((g) => ({
      id: String(g.id), name: String(g.name || g.id),
      platform: String(g.platform || ""), emulator: String(g.emulator || ""),
    })),
  };
}

export function statusView(answer) {
  const byGame = {};
  for (const s of (answer && answer.games) || []) {
    if (!s || !s.game_id) continue;
    const hasSave = !!s.has_save;
    byGame[s.game_id] = {
      gameId: String(s.game_id), hasSave,
      stamp: Number(s.stamp) || 0,
      originDevice: typeof s.origin_device === "string" && s.origin_device !== "" ? s.origin_device : null,
      fileCount: Number(s.file_count) || 0,
      totalBytes: Number(s.total_bytes) || 0,
      backups: Number(s.backups) || 0,
      cemuFound: !!s.cemu_found,
      words: null,
    };
    const entry = byGame[s.game_id];
    entry.words = hasSave
      ? `Progress saved ${formatStamp(entry.stamp)}. From: ${originWords(entry.originDevice)}. ${entry.fileCount} files, kept in sync automatically.`
      : null;
  }
  return { byGame };
}

export function noSaveWords(gameName) {
  return `No save found yet. Play ${gameName} in Cemu on one of your computers and your progress will appear here.`;
}

export function backupsView(answer) {
  return {
    backups: ((answer && answer.backups) || []).filter((b) => b && b.id).map((b) => ({
      id: String(b.id), stamp: Number(b.stamp) || 0,
      originDevice: typeof b.origin_device === "string" && b.origin_device !== "" ? b.origin_device : null,
      fileCount: Number(b.file_count) || 0, totalBytes: Number(b.total_bytes) || 0,
    })).map((b) => ({ ...b, words: `${formatStamp(b.stamp)} · From: ${originWords(b.originDevice)} · ${formatBytes(b.totalBytes)}` })),
  };
}

export function multiplayerView(answer) {
  const a = answer || {};
  const setupState = typeof a.setup_state === "string" && a.setup_state !== "" ? a.setup_state : "no_cemu";
  const wordsByState = {
    no_cemu: "Cemu was not found on this computer, so online setup cannot be checked here.",
    missing_console_files: "This computer's Cemu does not have the console files yet (otp.bin and seeprom.bin from your Wii U).",
    missing_account: "Console files are in place. The Pretendo account file from your Wii U is still missing.",
    needs_pretendo_selected: "Console files and account are in place. One step left: point Cemu at Pretendo.",
    ready_unproven: "Everything Macksie can check is in place and Cemu is pointed at Pretendo. It still only counts as working once you have really signed in and raced — Macksie has not seen that yet.",
  };
  return {
    cemuFound: !!a.cemu_found, settingsFound: !!a.settings_found, onlineEnabled: !!a.online_enabled,
    activeServiceRaw: a.active_service_raw ?? null, activeServiceLabel: a.active_service_label ?? null,
    otpPresent: !!a.otp_present, seepromPresent: !!a.seeprom_present, accountPresent: !!a.account_present,
    setupState, words: wordsByState[setupState] || wordsByState.no_cemu,
    canSelectPretendo: setupState === "needs_pretendo_selected",
  };
}

export function restoreRequest(gameId, backupId) {
  return { method: "POST", path: SAVES_RESTORE_ROAD, body: { game_id: String(gameId), backup_id: String(backupId) } };
}
export function selectPretendoRequest() {
  return { method: "POST", path: SAVES_PRETENDO_ROAD, body: {} };
}
export function localSetupRequest(cemuDataDir) {
  return { method: "POST", path: SAVES_LOCAL_SETUP_ROAD, body: { cemu_data_dir: String(cemuDataDir || "").trim() } };
}

async function call(request) {
  const options = { method: request.method };
  if (request.body != null) {
    options.headers = { "Content-Type": "application/json" };
    options.body = JSON.stringify(request.body);
  }
  return coreRequest(request.path, options);
}

export async function fetchGames() { return gamesView(await coreRequest(SAVES_GAMES_ROAD)); }
export async function fetchStatus() { return statusView(await coreRequest(SAVES_STATUS_ROAD)); }
export async function fetchBackups(gameId) {
  return backupsView(await coreRequest(`${SAVES_BACKUPS_ROAD}?game=${encodeURIComponent(gameId)}`));
}
export async function restoreSave(gameId, backupId) { return call(restoreRequest(gameId, backupId)); }
export async function syncNow() { return coreRequest(SAVES_SYNC_ROAD, { method: "POST", headers: { "Content-Type": "application/json" }, body: "{}" }); }
export async function fetchMultiplayer() { return multiplayerView(await coreRequest(SAVES_MULTIPLAYER_ROAD)); }
export async function selectPretendo() { return multiplayerView(await call(selectPretendoRequest())); }
export async function localSetup(cemuDataDir) { return call(localSetupRequest(cemuDataDir)); }
