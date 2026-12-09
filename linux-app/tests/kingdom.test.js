"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const play = require("../dist/play.js");

/* DP4 — the kingdom layer's pure logic. Fixtures are shaped exactly
 * as the real stores stand: kingdom-kart/leaderboard.json (the
 * keeper's version-1 record, KINGDOM-KART §11) and
 * kingdom-arena/leaderboard/leaderboard.json (matches + per-mode
 * stats, KINGDOM-ARENA). Names and numbers here are fixture data. */

const KART_BOARD = {
  version: 1,
  tracks: {
    butterfly_circuit: {
      display: "Butterfly Circuit",
      races: [
        {
          id: "race-fixture-1", ts: "2026-11-29T20:00:00", track: "butterfly_circuit",
          laps: 3, night: "night-fixture",
          fastest_lap: { seconds: 47.912, by: "maxwell" },
          entries: [
            { pos: 1, name: "maxwell", kart: "Knight", time: 152.31 },
            { pos: 2, name: "scarlett", kart: "Dame", time: 158.02 },
          ],
        },
      ],
    },
    troll_hollow: { display: "Troll Hollow", races: [] },
  },
  nights: [
    {
      id: "night-fixture", date: "2026-11-29", race_count: 1,
      standings: [
        { name: "maxwell", points: 10, wins: 1, races: 1 },
        { name: "scarlett", points: 8, wins: 0, races: 1 },
      ],
      winner: "maxwell",
    },
  ],
  processed: ["fixturehash"],
};

/* The real store's shape today: one night, no finished races. */
const KART_BOARD_EMPTY_NIGHT = {
  version: 1,
  tracks: {},
  nights: [{ id: "night-20261129-133013", date: "2026-11-29", race_count: 0, standings: [], winner: null }],
  processed: [],
};

test("Kart board view: every race row rides through in the store's order", () => {
  const view = play.kartBoardView(KART_BOARD);
  assert.equal(view.empty, false);
  assert.equal(view.totalRaces, 1);
  assert.equal(view.tracks.length, 2);
  const [race] = view.tracks[0].races;
  assert.equal(race.laps, 3);
  assert.equal(race.night, "night-fixture");
  assert.deepEqual(race.fastestLap, { seconds: 47.912, by: "maxwell" });
  assert.deepEqual(race.entries[0], { pos: 1, name: "maxwell", kart: "Knight", time: 152.31 });
  assert.equal(view.tracks[1].races.length, 0); // an unraced track stands, empty
  assert.deepEqual(view.nights[0].standings[0], { name: "maxwell", points: 10, wins: 1, races: 1 });
  assert.equal(view.nights[0].winner, "maxwell");
});

test("Kart board view: a night with no finished races reads as no winner, not as data", () => {
  const view = play.kartBoardView(KART_BOARD_EMPTY_NIGHT);
  assert.equal(view.totalRaces, 0);
  assert.equal(view.nights.length, 1);
  assert.equal(view.nights[0].raceCount, 0);
  assert.equal(view.nights[0].winner, null);
  assert.deepEqual(view.nights[0].standings, []);
  assert.deepEqual(play.kartBoardView(null), { empty: true, totalRaces: 0, tracks: [], nights: [] });
  assert.equal(play.kartBoardView({ version: 1, tracks: {}, nights: [], processed: [] }).empty, true);
});

test("race times print the keeper's way", () => {
  assert.equal(play.formatRaceTime(48.22), "48.220s");
  assert.equal(play.formatRaceTime(96.76), "1:36.760");
  assert.equal(play.formatRaceTime(152.31), "2:32.310");
  assert.equal(play.formatRaceTime(null), "—");
  assert.equal(play.formatClock(376), "6:16");
  assert.equal(play.formatPlaytime(427), "7m");
});

/* The arena session note as launch-kingdom-clash.sh writes it —
 * note there is no password line, because there is none to write. */
const ARENA_NOTE = [
  "game=Kingdom Clash",
  "mode=session",
  "host=192.168.1.138",
  "tailnet=100.83.0.94",
  "port=26000",
  "map=butterfly_court (The Butterfly Court)",
  "started=2026-11-29T13:56:41-06:00",
  "log=/mnt/STORAGE/Macksie/kingdom-arena/server-logs/session-20261129-135637.log",
  "",
].join("\n");

test("arena session facts: address and map, and no word is invented", () => {
  const facts = play.arenaSessionFacts(ARENA_NOTE);
  assert.equal(facts.hosting, true);
  assert.equal(facts.address, "192.168.1.138:26000");
  assert.equal(facts.tailnetAddress, "100.83.0.94:26000");
  assert.equal(facts.map, "butterfly_court (The Butterfly Court)");
  assert.equal("password" in facts, false);
  assert.equal(play.arenaSessionFacts("").hosting, false);
  assert.equal(play.arenaSessionFacts(null).hosting, false);
});

const ARENA_BOARD = {
  matches: [
    {
      gametype: "dm", map: "butterfly_court", runtime: 376,
      players: [
        { name: "Hollow", team: "-1", playtime: 370, frags: 1, kills: 1, deaths: 1 },
        { name: "Du", team: "-1", playtime: 370, frags: 3, kills: 3, deaths: 2 },
        { name: "Cressida", team: "-1", playtime: 370, frags: 3, kills: 3, deaths: 4 },
      ],
    },
  ],
  stats: {
    dm: {
      Hollow: { matches: 1, wins: 0, frags: 1, deaths: 1, playtime: 370 },
      Du: { matches: 1, wins: 1, frags: 3, deaths: 2, playtime: 370 },
      Cressida: { matches: 1, wins: 1, frags: 3, deaths: 4, playtime: 370 },
    },
  },
};

test("arena board view: the keeper's sort — wins, then frags, then fewest deaths", () => {
  const view = play.arenaBoardView(ARENA_BOARD);
  assert.equal(view.empty, false);
  assert.equal(view.totalMatches, 1);
  assert.equal(view.modes.length, 1);
  // Du and Cressida tie on wins and frags; Du's fewer deaths lead.
  assert.deepEqual(view.modes[0].players.map((p) => p.name), ["Du", "Cressida", "Hollow"]);
  assert.equal(view.modes[0].players[0].kd, 1.5);
  // The latest match's rows sort by frags, as the keeper prints them.
  assert.deepEqual(view.matches[0].players.map((p) => p.name), ["Du", "Cressida", "Hollow"]);
  assert.equal(view.matches[0].runtime, 376);
});

test("arena board view: an empty store reads empty", () => {
  assert.deepEqual(play.arenaBoardView(null), { empty: true, totalMatches: 0, modes: [], matches: [] });
  assert.equal(play.arenaBoardView({ matches: [], stats: {} }).empty, true);
});

test("Kingdom Clash is recognised as the citizen entry", () => {
  assert.equal(play.isArenaEntry({ id: "pcgames/Kingdom Clash.sh", title: "Kingdom Clash" }), true);
  assert.equal(play.isArenaEntry({ id: "pcgames/Kingdom Kart.sh", title: "Kingdom Kart" }), false);
  assert.equal(play.isArenaEntry(null), false);
});
