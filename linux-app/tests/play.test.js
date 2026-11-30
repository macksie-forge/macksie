"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const play = require("../dist/play.js");

/* Fixtures shaped exactly as the Core's Play routes answer
 * (core/src/routes/play.rs): systems carry counts; a shelf carries
 * entries with state ready|dim and the Core's own dim_reason. */

const SYSTEMS = {
  member: "knight",
  systems: [
    { system: "n64", name: "Nintendo 64", total: 3, ready: 3, dim: 0 },
    { system: "dreamcast", name: "Dreamcast", total: 2, ready: 0, dim: 2 },
    { system: "pcgames", name: "PC Games", total: 2, ready: 1, dim: 1 },
  ],
};

const N64_SHELF = {
  member: "knight", system: "n64", name: "Nintendo 64",
  entries: [
    { id: "n64/Mario Kart 64 (USA).n64", system: "n64", title: "Mario Kart 64", state: "ready", has_media: true, last_played_unix: 1764000000, play_count: 4 },
    { id: "n64/F-Zero X (USA).n64", system: "n64", title: "F-Zero X", state: "ready", has_media: false },
  ],
};

const DC_SHELF = {
  member: "knight", system: "dreamcast", name: "Dreamcast",
  entries: [
    { id: "dreamcast/Sonic Adventure.chd", system: "dreamcast", title: "Sonic Adventure", state: "dim", dim_reason: "This desk has no Dreamcast BIOS (dc_boot.bin).", has_media: true },
  ],
};

test("shelf building from the systems answer: counts ride through, an all-dim shelf reads dim", () => {
  const shelves = play.buildShelves(SYSTEMS);
  assert.equal(shelves.length, 3);
  assert.deepEqual(shelves[0], { system: "n64", name: "Nintendo 64", total: 3, ready: 3, dim: 0, allDim: false, empty: false });
  assert.equal(shelves[1].allDim, true); // nothing ready: dim, never fake-lit
  assert.equal(shelves[1].dim, 2);
  assert.equal(shelves[2].allDim, false);
  assert.deepEqual(play.buildShelves(null), []);
  assert.deepEqual(play.buildShelves({}), []);
});

test("the dimming rule: a dim entry keeps the Core's own reason, a ready entry has none", () => {
  const [sonic] = play.shelfEntries(DC_SHELF);
  assert.equal(sonic.isDim, true);
  assert.equal(sonic.state, "dim");
  assert.equal(sonic.dimReason, "This desk has no Dreamcast BIOS (dc_boot.bin).");
  const [kart] = play.shelfEntries(N64_SHELF);
  assert.equal(kart.isDim, false);
  assert.equal(kart.dimReason, null);
  // A dim entry whose reason the Core somehow omitted still reads
  // dim with a plain fallback — never silently ready.
  const bare = play.entryView({ id: "x/y", system: "x", title: "Y", state: "dim", has_media: false });
  assert.equal(bare.isDim, true);
  assert.match(bare.dimReason, /cannot be played on this desk/);
});

test("launch request shaping: the Core's road and the entry_id body, nothing else", () => {
  assert.deepEqual(play.launchRequest("n64/Mario Kart 64 (USA).n64"), {
    method: "POST",
    path: "/api/v1/play/launch",
    body: { entry_id: "n64/Mario Kart 64 (USA).n64" },
  });
});

test("media path: wildcard segments encoded, slashes preserved", () => {
  assert.equal(play.mediaPath("n64/Mario Kart 64 (USA).n64"), "/api/v1/play/media/n64/Mario%20Kart%2064%20(USA).n64");
  assert.equal(play.mediaPath("pcgames/Kingdom Kart.sh"), "/api/v1/play/media/pcgames/Kingdom%20Kart.sh");
});

test("search walks the member's own shelves by title and system", () => {
  const shelves = [
    { shelf: play.buildShelf(SYSTEMS.systems[0]), entries: play.shelfEntries(N64_SHELF) },
    { shelf: play.buildShelf(SYSTEMS.systems[1]), entries: play.shelfEntries(DC_SHELF) },
  ];
  const hits = play.searchLibrary(shelves, "kart");
  assert.equal(hits.length, 1);
  assert.equal(hits[0].entry.title, "Mario Kart 64");
  assert.equal(play.searchLibrary(shelves, "dreamcast").length, 1); // by shelf/system too
  assert.deepEqual(play.searchLibrary(shelves, "  "), []);
  assert.deepEqual(play.searchLibrary(shelves, "zelda"), []);
});

test("Kingdom Kart is recognised as the citizen entry", () => {
  assert.equal(play.isKartEntry({ id: "pcgames/Kingdom Kart.sh", title: "Kingdom Kart" }), true);
  assert.equal(play.isKartEntry({ id: "n64/Mario Kart 64 (USA).n64", title: "Mario Kart 64" }), false);
  assert.equal(play.isKartEntry(null), false);
});

/* The session note as launch-kingdom-kart.sh writes it (the password
 * here is a fixture, not a real session word). */
const NOTE = [
  "game=Kingdom Kart",
  "mode=night",
  "night=night-20261129-133013",
  "track=Butterfly Circuit or Troll Hollow (pick in the lobby)",
  "host=192.168.1.138",
  "tailnet=100.83.0.94",
  "port=2760",
  "password=fixtureword",
  "started=2026-11-29T13:30:16-06:00",
  "log=/mnt/STORAGE/Macksie/kingdom-kart/server-logs/session-20261129-133013.log",
  "",
].join("\n");

test("Kart page host facts: the session note parses into what a joiner needs", () => {
  const facts = play.kartSessionFacts(NOTE);
  assert.equal(facts.hosting, true);
  assert.equal(facts.mode, "night");
  assert.equal(facts.night, "night-20261129-133013");
  assert.equal(facts.address, "192.168.1.138:2760");
  assert.equal(facts.tailnetAddress, "100.83.0.94:2760");
  assert.equal(facts.password, "fixtureword");
  assert.match(facts.track, /Butterfly Circuit/);
  // No note standing: the page must say nobody is hosting.
  assert.equal(play.kartSessionFacts("").hosting, false);
  assert.equal(play.kartSessionFacts(null).hosting, false);
});

test("Kart join shaping: address + session word, the kingdom port by default, plain refusals", () => {
  assert.deepEqual(play.kartJoinRequest("192.168.1.138", "fixtureword"), { ok: true, connectNow: "192.168.1.138:2760", serverPassword: "fixtureword" });
  assert.deepEqual(play.kartJoinRequest("100.83.0.94:2760", "fixtureword"), { ok: true, connectNow: "100.83.0.94:2760", serverPassword: "fixtureword" });
  assert.equal(play.kartJoinRequest("", "x").ok, false);
  assert.equal(play.kartJoinRequest("192.168.1.138", " ").ok, false);
  assert.match(play.kartJoinRequest("not an address!", "x").reason, /does not read as a host address/);
  assert.equal(play.kartJoinRequest("host:99999", "x").ok, false);
});

test("Kart board summary counts the keeper's record without touching it", () => {
  const board = {
    version: 1,
    tracks: {
      butterfly_circuit: { display: "Butterfly Circuit", races: [{ id: "a" }, { id: "b" }] },
      troll_hollow: { display: "Troll Hollow", races: [{ id: "c" }] },
    },
    nights: [{ id: "night-1" }],
    processed: ["x"],
  };
  assert.deepEqual(play.kartBoardSummary(board), {
    totalRaces: 3, nights: 1,
    tracks: [
      { id: "butterfly_circuit", display: "Butterfly Circuit", races: 2 },
      { id: "troll_hollow", display: "Troll Hollow", races: 1 },
    ],
  });
  assert.deepEqual(play.kartBoardSummary(null), { totalRaces: 0, nights: 0, tracks: [] });
});
