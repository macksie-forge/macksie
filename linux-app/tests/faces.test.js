"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const Faces = require("../dist/faces.js");

/* A fake Core speaking the library, play-upload/tray, and accounts
 * roads exactly as core/src/routes/{library,play,accounts}.rs shape
 * them. Raw requests are recorded with their headers and byte
 * counts so the chunk loop can be proven without a live Core. */
function fakeWorld() {
  const calls = [];
  const staged = new Map(); // upload_id -> received bytes
  let uploadSeq = 0;
  const authedRequest = async (method, path, body) => {
    calls.push({ method, path, body });
    if (path === "/api/v1/library") {
      return {
        pictures: { lit: true, count: 2, bytes: 3000 },
        files: { lit: false },
      };
    }
    if (path.startsWith("/api/v1/library/photos")) {
      return {
        items: [
          { path: "trip/lake.jpg", name: "lake.jpg", size: 2000, modified: 20, kind: "image", labels: ["trip"] },
          { path: "cat.png", name: "cat.png", size: 1000, modified: 10, kind: "image", labels: [] },
        ],
        total: 2,
      };
    }
    if (path.startsWith("/api/v1/library/files")) {
      return {
        items: [
          { path: "notes", name: "notes", size: 3, modified: 9, kind: "other", folder: true, labels: [] },
          { path: "list.txt", name: "list.txt", size: 40, modified: 8, kind: "text", labels: [] },
        ],
        total: 2,
      };
    }
    if (path === "/api/v1/play/tray") {
      return { member: "knight", tray: [{ id: "t1", filename: "Mystery.bin", reason: "No shelf on this desk takes .bin files." }] };
    }
    if (path === "/api/v1/play/tray/t1/shelve") {
      return { member: "knight", shelved: "gb" };
    }
    if (path === "/api/v1/play/tray/t1" && method === "DELETE") {
      return { member: "knight", taken_back: true };
    }
    const complete = path.match(/^\/api\/v1\/play\/uploads\/(.+)\/complete$/);
    if (complete) {
      // The gb upload shelves; anything else waits in the tray.
      return staged.get(complete[1]).shelve
        ? { member: "knight", shelved: "gb" }
        : { member: "knight", tray: "t9", reason: "More than one shelf takes .bin files — name its shelf." };
    }
    if (path === "/api/v1/accounts/me") {
      return {
        account_name: "knight",
        backup: { held_by: "scarlett", holds_for: null, last_run: { snapshot_id: "snap-1", complete: true, files: 12 } },
      };
    }
    if (path.startsWith("/api/v1/mail/read")) {
      return {
        member: "knight", uid: 2, from: "Dame <dame@macksie.com>", to: "knight@macksie.com",
        subject: "The road is open", date_unix: 1795867200,
        text: "Good morrow.\n\nThe road is open.", from_html: false,
      };
    }
    if (path === "/api/v1/mail/send") {
      return { member: "knight", sent: true, from: "knight@macksie.com", to: body.to };
    }
    if (path.startsWith("/api/v1/mail")) {
      return {
        member: "knight", address: "knight@macksie.com", mail_set: true, folder: "INBOX",
        letters: [
          { uid: 2, from: "Dame <dame@macksie.com>", subject: "The road is open", date_unix: 1795867200, seen: false, has_attachment: false },
          { uid: 1, from: "Dame <dame@macksie.com>", subject: "A first letter, testing the road.", date_unix: 1795000000, seen: true, has_attachment: true },
        ],
      };
    }
    throw new Error(`unexpected ${method} ${path}`);
  };
  const rawRequest = async (method, path, { bodyBase64, headers }) => {
    const byteCount = bodyBase64 ? Buffer.from(bodyBase64, "base64").length : 0;
    calls.push({ method, path, headers, byteCount });
    if (path.startsWith("/api/v1/library/upload")) {
      return { path: "trip/lake.jpg", size: byteCount, stripped: "yes" };
    }
    if (path === "/api/v1/play/uploads") {
      let id = headers["x-upload-id"];
      if (!id) {
        uploadSeq += 1;
        id = `up-${uploadSeq}`;
        staged.set(id, {
          received: 0,
          shelve: (headers["x-upload-name"] || "").endsWith(".gb"),
        });
      }
      const record = staged.get(id);
      const offset = Number(headers["x-upload-offset"]) || 0;
      assert.equal(offset, record.received, "each chunk must start where the last one ended");
      record.received += byteCount;
      return { member: "knight", upload_id: id, received: record.received, size: Number(headers["x-upload-size"]) || record.received };
    }
    throw new Error(`unexpected raw ${method} ${path}`);
  };
  const faces = Faces.createFaces({ authedRequest, rawRequest });
  return { faces, calls, staged };
}

test("library summary: a lit shelf counts, an unlit shelf says so in plain words", async () => {
  const { faces } = fakeWorld();
  const summary = await faces.librarySummary();
  assert.deepEqual(summary.pictures, { lit: true, count: 2, bytes: 3000, words: null });
  assert.equal(summary.files.lit, false);
  assert.match(summary.files.words, /not set up on this node/);
});

test("library browse: photos and files arrive as plain entry views", async () => {
  const { faces } = fakeWorld();
  const photos = await faces.libraryPhotos();
  assert.equal(photos.total, 2);
  assert.equal(photos.items[0].name, "lake.jpg");
  assert.deepEqual(photos.items[0].labels, ["trip"]);
  const files = await faces.libraryFiles("");
  assert.equal(files.items[0].isFolder, true);
  assert.equal(files.items[1].isFolder, false);
});

test("library upload: the road carries shelf and name in the query and the bytes in the body", async () => {
  const { faces, calls } = fakeWorld();
  const bytes = Buffer.from("fake-jpeg-bytes");
  const landed = await faces.libraryUpload("pictures", "lake.jpg", bytes.toString("base64"), "trip");
  assert.equal(landed.path, "trip/lake.jpg");
  assert.equal(landed.stripped, "yes");
  const upload = calls.find((call) => call.path.startsWith("/api/v1/library/upload"));
  assert.equal(upload.path, "/api/v1/library/upload?shelf=pictures&name=lake.jpg&folder=trip");
  assert.equal(upload.byteCount, bytes.length);
  assert.equal(
    Faces.libraryBytesPath("pictures", "trip/lake.jpg"),
    "/api/v1/library/bytes?shelf=pictures&path=trip%2Flake.jpg",
  );
});

test("play upload: a file bigger than one chunk moves in order, then completes onto its shelf", async () => {
  const { faces, calls } = fakeWorld();
  const size = Faces.PLAY_CHUNK_BYTES + 10;
  const data = Buffer.alloc(size, 7);
  const readChunk = async (offset, length) => data.subarray(offset, offset + length).toString("base64");
  const done = await faces.playUploadFile({ name: "Game.gb", size, system: null, readChunk });
  assert.equal(done.received, size);
  assert.equal(done.outcome.shelved, "gb");
  const chunks = calls.filter((call) => call.path === "/api/v1/play/uploads");
  assert.equal(chunks.length, 2);
  assert.equal(chunks[0].headers["x-upload-name"], "Game.gb");
  assert.equal(chunks[0].headers["x-upload-size"], String(size));
  assert.equal(chunks[1].headers["x-upload-id"], done.uploadId);
  assert.equal(chunks[1].headers["x-upload-offset"], String(Faces.PLAY_CHUNK_BYTES));
});

test("play upload: when the Core cannot place a file, the tray answer stands with its reason", async () => {
  const { faces } = fakeWorld();
  const data = Buffer.from("mystery");
  const readChunk = async (offset, length) => data.subarray(offset, offset + length).toString("base64");
  const done = await faces.playUploadFile({ name: "Mystery.bin", size: data.length, system: null, readChunk });
  assert.equal(done.outcome.shelved, null);
  assert.equal(done.outcome.trayId, "t9");
  assert.match(done.outcome.reason, /More than one shelf/);
});

test("play tray: list, shelve by name, and take back all speak the Core's answers", async () => {
  const { faces } = fakeWorld();
  const tray = await faces.playTray();
  assert.equal(tray.items.length, 1);
  assert.equal(tray.items[0].filename, "Mystery.bin");
  const shelved = await faces.playTrayShelve("t1", "gb");
  assert.equal(shelved.shelved, "gb");
  const back = await faces.playTrayTakeBack("t1");
  assert.equal(back.takenBack, true);
});

test("backup standing: a finished run with a holder reads plainly; no setup never reads as backed up", async () => {
  const { faces } = fakeWorld();
  const standing = await faces.backupStanding();
  assert.equal(standing.heldBy, "scarlett");
  assert.equal(standing.lastRun.complete, true);
  assert.equal(standing.lastRun.files, 12);
  const bare = Faces.backupView({ backup: { held_by: null, holds_for: null, last_run: null } });
  assert.match(bare.words, /not set up/);
  const incomplete = Faces.backupView({ backup: { held_by: "x", holds_for: null, last_run: { complete: false, files: 3 } } });
  assert.match(incomplete.words, /did not finish/);
});

test("syncthing view: unreachable says so with no borrowed numbers; reachable carries its own", () => {
  const down = Faces.syncthingView({ reachable: false, message: "Syncthing is not answering on this machine." });
  assert.equal(down.reachable, false);
  assert.equal(down.folders.length, 0);
  assert.match(down.words, /not answering/);
  const up = Faces.syncthingView({
    reachable: true,
    my_id: "DEV-1",
    version: "v2.1.7",
    folders: [{ id: "pics", label: "Pictures", state: "idle", need_files: 0, need_bytes: 0, global_bytes: 10, local_bytes: 10, errors: 0, pull_errors: 0 }],
    connections: [{ device_id: "DEV-2", connected: true, address: "192.168.1.239:22000", type: "tcp-client" }],
    errors: [],
  });
  assert.equal(up.folders[0].label, "Pictures");
  assert.equal(up.peers[0].connected, true);
});

test("mesh peers: the Core's list passes through with nothing added", () => {
  const peers = Faces.meshPeersView([{ device_id: "peer-1", address: "http://192.168.1.10:7331", last_seen_unix: 42 }]);
  assert.deepEqual(peers, [{ deviceId: "peer-1", address: "http://192.168.1.10:7331", lastSeen: 42 }]);
  assert.deepEqual(Faces.meshPeersView(null), []);
});

test("com publish: the ask is empty on purpose and the report is the Core's own key", () => {
  assert.deepEqual(Faces.comPublishRequest(), {});
  const view = Faces.comPublishView({ identity: "maxwell.macksie.com", exchange_public_key_base64: "ABCDEFGHIJKLMNOPQRSTUVWXYZ" });
  assert.equal(view.published, true);
  assert.equal(view.keyPrefix, "ABCDEFGHIJKLMNOP");
  assert.match(view.words, /its own exchange key/);
  assert.equal(Faces.comPublishView({}).published, false);
});

/* ---------------- ALL-APPS: the launcher drawer (space 30) ---------------- */

test("launcher view: the bridge's apps stand alphabetical with initials and honest icon nulls", () => {
  const view = Faces.launcherAppsView({
    count: 3,
    apps: [
      { id: "zeta.desktop", name: "Zeta", path: "/usr/share/applications/zeta.desktop", icon: null },
      { id: "calc.desktop", name: "calculator", path: "/usr/share/applications/calc.desktop", icon: "data:image/png;base64,AAAA" },
      { id: "alpha.desktop", name: "Alpha", path: "/home/x/.local/share/applications/alpha.desktop", icon: null },
    ],
  });
  assert.equal(view.count, 3);
  assert.deepEqual(view.apps.map((a) => a.name), ["Alpha", "calculator", "Zeta"]);
  assert.equal(view.apps[0].icon, null);
  assert.equal(view.apps[0].initial, "A");
  assert.equal(view.apps[1].icon, "data:image/png;base64,AAAA");
  assert.equal(view.apps[1].initial, "C");
});

test("launcher initial: first letter or digit, upper case; a nameless app reads ?", () => {
  assert.equal(Faces.launcherInitial("text editor"), "T");
  assert.equal(Faces.launcherInitial("7zip"), "7");
  assert.equal(Faces.launcherInitial("  spaced"), "S");
  assert.equal(Faces.launcherInitial(""), "?");
  assert.equal(Faces.launcherInitial("!!!"), "?");
});

test("launcher search: empty search is the whole drawer; words must all match the name", () => {
  const apps = Faces.launcherAppsView({
    apps: [
      { id: "a", name: "Text Editor", path: "/a" },
      { id: "b", name: "Text Viewer", path: "/b" },
      { id: "c", name: "Calculator", path: "/c" },
    ],
  }).apps;
  assert.equal(Faces.launcherSearch(apps, "").length, 3);
  assert.equal(Faces.launcherSearch(apps, "  ").length, 3);
  assert.deepEqual(Faces.launcherSearch(apps, "text").map((a) => a.name), ["Text Editor", "Text Viewer"]);
  assert.deepEqual(Faces.launcherSearch(apps, "TEXT ED").map((a) => a.name), ["Text Editor"]);
  assert.deepEqual(Faces.launcherSearch(apps, "nope"), []);
});

test("launcher launch view: opened stands opened; silence never reads as opened", () => {
  assert.deepEqual(Faces.launcherLaunchView({ launched: true, via: "gio" }), { launched: true, words: "Opened." });
  assert.equal(Faces.launcherLaunchView(null).launched, false);
  assert.equal(Faces.launcherLaunchView({}).launched, false);
});

/* ---------------- KIN: the people picker (founder fix 2026-12-01) ---------------- */

test("kin people view: only the road's people, de-duplicated, in plain name order", () => {
  const view = Faces.kinPeopleView({
    people: [
      { name: "zoe", display_name: "zoe", identity: "zoe.macksie.example", on_this_node: false, account_state: null, invited_by: null, relationship_state: "proposed", relationship_label: "friend" },
      { name: "ada", display_name: "ada", identity: "ada.macksie.local", on_this_node: true, account_state: "active", invited_by: null, relationship_state: null, relationship_label: null },
      { name: "bob", display_name: "bob", identity: "bob.macksie.local", on_this_node: true, account_state: "pending", invited_by: "ada", relationship_state: null, relationship_label: null },
      { name: "ada-again", display_name: "ada", identity: "ada.macksie.local", on_this_node: true, account_state: "active", invited_by: null, relationship_state: null, relationship_label: null },
      { name: "ghost", display_name: "ghost", identity: "", on_this_node: false },
    ],
    words: "People on this node and people already in your Kin world.",
  });
  assert.equal(view.count, 3);
  assert.deepEqual(view.people.map((person) => person.name), ["ada", "bob", "zoe"]);
  assert.equal(view.people[1].invitedBy, "ada");
  assert.equal(view.people[1].accountState, "pending");
  assert.equal(view.people[2].onThisNode, false);
  assert.equal(view.people[2].relationshipState, "proposed");
  assert.ok(view.words.includes("Kin world"));
});

test("kin people view: an empty road answer is an honest empty picker", () => {
  assert.deepEqual(Faces.kinPeopleView({ people: [] }), { people: [], count: 0, words: null });
  assert.deepEqual(Faces.kinPeopleView(null), { people: [], count: 0, words: null });
  assert.deepEqual(Faces.kinPeopleView(undefined), { people: [], count: 0, words: null });
});

test("kin propose request: the identity comes from the pick, never typed; the label falls back to the name", () => {
  const person = Faces.kinPersonView({
    name: "bob", display_name: "bob", identity: "bob.macksie.local", on_this_node: true,
  });
  assert.deepEqual(Faces.kinProposeRequest(person, "child"), {
    recipient_identity: "bob.macksie.local",
    proposer_label: "child",
  });
  assert.deepEqual(Faces.kinProposeRequest(person, "  "), {
    recipient_identity: "bob.macksie.local",
    proposer_label: "bob",
  });
  assert.deepEqual(Faces.kinProposeRequest(person, ""), {
    recipient_identity: "bob.macksie.local",
    proposer_label: "bob",
  });
});

/* ---------------- Talk — vanishing (EXPANSION.md §1) ---------------- */

test("talk send request: a staying message carries no fuse field, as before", () => {
  assert.deepEqual(Faces.talkSendRequest("dame", "I stay."), { to: "dame", body: "I stay." });
  assert.deepEqual(Faces.talkSendRequest("dame", "I stay.", null), { to: "dame", body: "I stay." });
});

test("talk send request: the three fuses ride, and no other fuse is lit", () => {
  for (const seconds of [3600, 86400, 604800]) {
    assert.deepEqual(Faces.talkSendRequest("dame", "Gone.", seconds), {
      to: "dame", body: "Gone.", vanish_after_seconds: seconds,
    });
  }
  assert.throws(() => Faces.talkSendRequest("dame", "Gone.", 300), /an hour, a day, or a week/);
  assert.equal(Faces.TALK_VANISH_CHOICES.length, 4);
});

test("talk message view: a vanishing message shows its fate to both sides", () => {
  const view = Faces.talkMessageView(
    { id: 5, from: "knight", to: "dame", body: "Gone in a day.", sent_at_unix: 100, vanish_after_seconds: 86400, vanishes_at_unix: 86500 },
    200,
  );
  assert.equal(view.body, "Gone in a day.");
  assert.equal(view.vanishWords, "This message vanishes after a day.");
  const plain = Faces.talkMessageView(
    { id: 6, from: "dame", to: "knight", body: "I stay.", sent_at_unix: 100 }, 200,
  );
  assert.equal(plain.vanishWords, null);
});

test("talk thread view: an expired message is gone — no body, no place, no count", () => {
  const view = Faces.talkThreadView(
    {
      member: "knight", latest: 7,
      messages: [
        { id: 5, from: "knight", to: "dame", body: "Gone in a day.", sent_at_unix: 100, vanish_after_seconds: 86400, vanishes_at_unix: 86500 },
        { id: 6, from: "dame", to: "knight", body: "I stay.", sent_at_unix: 200 },
        { id: 7, from: "dame", to: "knight", body: "", sent_at_unix: 300, removed: true },
      ],
    },
    86500,
  );
  assert.deepEqual(view.messages.map((m) => m.id), [6, 7]);
  // A removed message keeps its place and mark, words withheld —
  // the house shape vanishing deliberately does NOT take.
  assert.equal(view.messages[1].removed, true);
  assert.equal(view.messages[1].body, "");
});

/* ---------------- Mail: the member's letters ----------------
 * Fixture bodies in the Core's own shape (core/src/routes/mail.rs):
 * the list answer with an unread and a read letter, the read
 * answer whole, the send answer, and the untied member's honest
 * mail_set:false — plus the Core's sentences pinned whole. */

test("mail inbox view: letters stand with sender, subject, moment, and read state in plain words", async () => {
  const { faces, calls } = fakeWorld();
  const view = await faces.mailInbox();
  assert.equal(calls[0].path, "/api/v1/mail?folder=INBOX&limit=30");
  assert.equal(view.mailSet, true);
  assert.equal(view.address, "knight@macksie.com");
  assert.equal(view.folder, "INBOX");
  assert.equal(view.letters.length, 2);
  assert.equal(view.letters[0].from, "Dame <dame@macksie.com>");
  assert.equal(view.letters[0].readWords, "Not yet read");
  assert.equal(view.letters[1].readWords, "Read");
  assert.equal(view.letters[1].hasAttachment, true);
  assert.equal(Faces.mailDateWords(view.letters[0].dateUnix), "2026-11-28 12:00");
});

test("mail inbox view: the Sent folder is asked for by its own name", async () => {
  const { faces, calls } = fakeWorld();
  await faces.mailInbox("Sent");
  assert.equal(calls[0].path, "/api/v1/mail?folder=Sent&limit=30");
});

test("mail inbox view: an untied member's answer is honest — mail_set false, no letters, no address", () => {
  const view = Faces.mailInboxView({ member: "knight", mail_set: false, letters: [] });
  assert.equal(view.mailSet, false);
  assert.equal(view.address, null);
  assert.deepEqual(view.letters, []);
});

test("mail letter view: a letter read whole carries its words and its sender", async () => {
  const { faces, calls } = fakeWorld();
  const letter = await faces.mailLetter(2);
  assert.equal(calls[0].path, "/api/v1/mail/read?uid=2&folder=INBOX");
  assert.equal(letter.from, "Dame <dame@macksie.com>");
  assert.equal(letter.to, "knight@macksie.com");
  assert.equal(letter.subject, "The road is open");
  assert.equal(letter.text, "Good morrow.\n\nThe road is open.");
  assert.equal(letter.fromHtml, false);
});

test("mail send: the body is the road's own shape and the answer stands sent", async () => {
  const { faces, calls } = fakeWorld();
  const answer = await faces.mailSend("dame@macksie.com", "The road is open", "Good morrow.");
  assert.equal(calls[0].method, "POST");
  assert.equal(calls[0].path, "/api/v1/mail/send");
  assert.deepEqual(calls[0].body, { to: "dame@macksie.com", subject: "The road is open", body: "Good morrow." });
  assert.equal(answer.sent, true);
  assert.equal(answer.from, "knight@macksie.com");
});

test("mail reply helpers: the address comes out of the sender line and the prefix never doubles", () => {
  assert.equal(Faces.mailReplyAddress("Dame <dame@macksie.com>"), "dame@macksie.com");
  assert.equal(Faces.mailReplyAddress("dame@macksie.com"), "dame@macksie.com");
  assert.equal(Faces.mailReplySubject("The road is open"), "Re: The road is open");
  assert.equal(Faces.mailReplySubject("Re: The road is open"), "Re: The road is open");
  assert.equal(Faces.mailReplySubject(""), "Re: your letter");
});

test("mail sentences: the Core's own words, pinned whole", () => {
  assert.equal(Faces.MAIL_UNSET_WORDS, "Mail is not set for this member.");
  assert.equal(Faces.MAIL_CONTACT_WORDS, "There is no road between you two in the family version.");
  assert.equal(
    Faces.MAIL_FROZEN_WORDS,
    "Your account stands frozen under a Hunt case. You may read, and you may appeal — but you may not speak until the Table has reviewed it.",
  );
  assert.equal(Faces.MAIL_SENT_WORDS, "Sent. The letter is on the road.");
});

/* ---------------- the 33 spaces (Wave 3 desktop grid) ---------------- */

test("spaces: the table is the canon — 33 spaces, numbered 1 to 33, in order", () => {
  assert.equal(Faces.SPACES.length, 33);
  assert.deepEqual(Faces.SPACES.map((s) => s.n), Array.from({ length: 33 }, (_, i) => i + 1));
});

test("spaces: every name is THIRTY-THREE.md's own name", () => {
  const canon = ["Talk","Mail","Play","Know","The Gifts","Invite","Photos","The Herald","The Library","Rooms","Ivy","The Plaza","The Table","The Commons","Shops","Meetings","The Forge","The Workbench","The Ledger","The Strings","The Fair","Dù","The Field","The Watchpost","The Beacon","The Wake","Sentry","The Road","Meet","All-Apps","The Wall","Files"];
  for (const name of canon) assert.ok(Faces.SPACES.some((s) => s.name === name), name);
  assert.equal(Faces.spaceByNumber(33).name, "The Centre — Heaven and Hell");
  assert.match(Faces.spaceByNumber(33).line, /heaven and hell/i);
});

test("spaces: the working faces stand on their canonical spaces", () => {
  const route = (n) => Faces.spaceByNumber(n).route;
  assert.equal(route(1), "#/talk");
  assert.equal(route(2), "#/mail");
  assert.equal(route(3), "#/games");
  assert.equal(route(5), "#/ward/patronage"); // Patronage is the Gifts' treasure face
  assert.equal(route(7), "#/ward/portrait");
  assert.equal(route(8), "#/ward/herald");
  assert.equal(route(11), "#/ward/ivy");
  assert.equal(route(30), "#/apps");
  assert.equal(route(32), "#/sync");
  assert.equal(route(33), "#/");
});

test("spaces: a space with no desktop face is honest — no route, and a note that says where it lives", () => {
  for (const space of Faces.SPACES) {
    if (space.route === null) {
      assert.ok(space.note && space.note.length > 20, `space ${space.n} needs its honest note`);
    } else {
      assert.ok(space.face, `space ${space.n} names the face it opens`);
    }
    assert.ok(space.line.length > 10, `space ${space.n} carries its plain line`);
  }
  // Dù's post is never a door, and Kin has no hexagon of its own:
  assert.equal(Faces.spaceByNumber(22).route, null);
  assert.ok(!Faces.SPACES.some((s) => s.name === "Kin"));
  assert.match(Faces.spaceByNumber(33).face, /Kin/);
});

test("spaces: a member layout re-hangs and quiets — but never renames, and never touches Dù or the Centre", () => {
  const resolved = Faces.resolveSpaces({ spaces: { 23: { route: "#/ward/portrait", face: "Photos, hung here" }, 4: { quiet: true }, 22: { route: "#/talk" }, 33: { route: "#/talk" }, 99: { route: "#/x" } } });
  assert.equal(resolved.length, 33);
  const field = resolved.find((s) => s.n === 23);
  assert.equal(field.route, "#/ward/portrait");
  assert.equal(field.name, "The Field");
  assert.equal(resolved.find((s) => s.n === 4).quiet, true);
  assert.equal(resolved.find((s) => s.n === 22).route, null);
  assert.equal(resolved.find((s) => s.n === 33).route, "#/");
  const plain = Faces.resolveSpaces(null);
  assert.ok(plain.every((s) => s.quiet === false));
});

test("spaces: search finds a space by name, line, or face — empty search is the whole butterfly", () => {
  assert.equal(Faces.spacesSearch(Faces.SPACES, "").length, 33);
  assert.deepEqual(Faces.spacesSearch(Faces.SPACES, "voice notes").map((s) => s.n), [1]);
  assert.deepEqual(Faces.spacesSearch(Faces.SPACES, "patronage").map((s) => s.n), [5]);
});

/* ---------------- Talk — the screen's heart (Wave 3) ---------------- */

test("talk send request: a voice note rides as its attachment, with or without a fuse", () => {
  assert.deepEqual(Faces.talkSendRequest("dame", "", null, "media-1"), { to: "dame", body: "", attachment: "media-1" });
  assert.deepEqual(Faces.talkSendRequest("dame", "hear this", 86400, "media-1"), {
    to: "dame", body: "hear this", vanish_after_seconds: 86400, attachment: "media-1",
  });
  assert.deepEqual(Faces.talkSendRequest("dame", "plain"), { to: "dame", body: "plain" });
});

test("talk message view: voice, system, proposal, and collapsed ride in their own shapes", () => {
  const voice = Faces.talkMessageView({ id: 3, from: "a", to: "b", body: "", sent_at_unix: 10, attachment: { id: "m1", mime: "audio/ogg", size_bytes: 42 } }, 100);
  assert.deepEqual(voice.attachment, { id: "m1", mime: "audio/ogg", sizeBytes: 42 });
  const sys = Faces.talkMessageView({ id: 4, from: "a", to: "b", body: "The bond is ended.", sent_at_unix: 11, system: true }, 100);
  assert.equal(sys.system, true);
  const prop = Faces.talkMessageView({ id: 5, from: "a", to: "b", body: "letter", sent_at_unix: 12, proposal: { proposal_id: "p1", stone: "oak" } }, 100);
  assert.deepEqual(prop.proposal, { id: "p1", stone: "oak" });
  const col = Faces.talkMessageView({ id: 6, from: "a", to: "b", body: "words", sent_at_unix: 13, collapsed: true }, 100);
  assert.equal(col.collapsed, true);
});

test("talk threads view: conversations group by the other person, newest last word first", () => {
  const thread = Faces.talkThreadView({ member: "me", messages: [
    { id: 1, from: "me", to: "ana", body: "hi ana", sent_at_unix: 10 },
    { id: 2, from: "bob", to: "me", body: "hi me", sent_at_unix: 20 },
    { id: 3, from: "ana", to: "me", body: "hi back", sent_at_unix: 30 },
  ], latest: 3 }, 1000);
  const threads = Faces.talkThreadsView(thread, "me");
  assert.deepEqual(threads.map((t) => t.with), ["ana", "bob"]);
  assert.equal(threads[0].count, 2);
  assert.equal(threads[0].lastBody, "hi back");
  assert.equal(threads[1].lastOutgoing, false);
});

test("talk standing: the family flag rides /accounts/me's own fields", () => {
  assert.deepEqual(Faces.talkStandingView({ account_name: "kid", is_family: true }), { member: "kid", isFamily: true });
  assert.deepEqual(Faces.talkStandingView({ account_name: "grown", is_family: false }), { member: "grown", isFamily: false });
  assert.equal(Faces.TALK_FAMILY_VANISH_WORDS, "Vanishing messages are not part of the family version. In the family version, words stay where they were spoken.");
});

test("talk voice shapes: only m4a and ogg are spoken, and the media road is one exact path", () => {
  assert.equal(Faces.talkVoiceMimeSupported("audio/mp4"), true);
  assert.equal(Faces.talkVoiceMimeSupported("audio/ogg;codecs=opus"), true);
  assert.equal(Faces.talkVoiceMimeSupported("audio/webm"), false);
  assert.equal(Faces.talkMediaPath("m 1"), "/api/v1/talk/media?id=m%201");
});

test("talk roads: createFaces speaks the live Core roads in their exact shapes", async () => {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, path, body) => {
      calls.push([method, path, body]);
      if (path === "/api/v1/talk" && method === "GET") return { member: "me", messages: [], latest: 0 };
      if (path === "/api/v1/accounts/me") return { account_name: "me", is_family: false };
      return { id: 7, from: "me", to: "ana", body: "hi", sent_at_unix: 50 };
    },
    rawRequest: async (method, path, opts) => {
      calls.push([method, path, opts]);
      return { id: "media-9", mime: "audio/mp4", size_bytes: 12 };
    },
  });
  await faces.talkThread();
  const sent = await faces.talkSend("ana", "hi", 3600, null);
  assert.equal(sent.id, 7);
  assert.deepEqual(calls[1], ["POST", "/api/v1/talk", { to: "ana", body: "hi", vanish_after_seconds: 3600 }]);
  const standing = await faces.talkStanding();
  assert.deepEqual(standing, { member: "me", isFamily: false });
  const up = await faces.talkUploadVoice("QUJD", "audio/mp4");
  assert.deepEqual(up, { id: "media-9", mime: "audio/mp4", sizeBytes: 12 });
  assert.deepEqual(calls[3], ["POST", "/api/v1/talk/media", { bodyBase64: "QUJD", headers: { "Content-Type": "audio/mp4" } }]);
  await assert.rejects(() => faces.talkUploadVoice("QUJD", "audio/webm"), /m4a \(audio\/mp4\) or ogg/);
});
