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
        music: { lit: true, count: 3, bytes: 9000 },
      };
    }
    if (path.startsWith("/api/v1/library/music")) {
      return {
        items: [
          { path: "band", name: "band", size: 2, modified: 9, kind: "other", folder: true, labels: [] },
          { path: "song.mp3", name: "song.mp3", size: 4000, modified: 8, kind: "audio", labels: [] },
          { path: "old.wma", name: "old.wma", size: 5000, modified: 7, kind: "audio", labels: [] },
        ],
        total: 3,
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
    if (path === "/api/v1/library/plaza") {
      return {
        items: [
          { id: "wall-1", path: "trip/lake.jpg", name: "lake.jpg", size: 1500, published_at: 30, by: "knight" },
        ],
        total: 1,
      };
    }
    if (path === "/api/v1/library/publish") {
      if (body && body.path === "phone.heic") {
        throw new Error('Core returned HTTP 400: {"error":"That kind of picture cannot be made safe for the Plaza wall. Only a JPEG or PNG can go up, with its location and camera notes stripped away."}');
      }
      return { id: "wall-2", path: body.path, name: "cat.png", size: 900, published_at: 40, by: "knight" };
    }
    if (path === "/api/v1/library/unpublish") {
      return { unpublished: { id: "wall-1", path: body.path, name: "lake.jpg", size: 1500, published_at: 30, by: "knight" } };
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
        : { member: "knight", tray: "t9", reason: "More than one shelf takes .bin files: name its shelf." };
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

test("library summary: the music shelf stands beside pictures and files", async () => {
  const { faces } = fakeWorld();
  const summary = await faces.librarySummary();
  assert.deepEqual(summary.music, { lit: true, count: 3, bytes: 9000, words: null });
});

test("music browse: folders first, an mp3 can play, a wma carries the honest words and no play promise", async () => {
  const { faces, calls } = fakeWorld();
  const music = await faces.libraryMusic("");
  assert.equal(calls.at(-1).path, "/api/v1/library/music?folder=");
  assert.equal(music.total, 3);
  assert.equal(music.items[0].isFolder, true);
  assert.equal(music.items[0].playable, false);
  const mp3 = music.items[1];
  assert.equal(mp3.format, "mp3");
  assert.equal(mp3.playable, true);
  assert.equal(mp3.unplayableWords, null);
  const wma = music.items[2];
  assert.equal(wma.format, "wma");
  assert.equal(wma.playable, false);
  assert.equal(wma.unplayableWords, Faces.MUSIC_WMA_WORDS);
  assert.match(wma.unplayableWords, /cannot play yet/);
  assert.equal(
    Faces.libraryBytesPath("music", "band/old.wma"),
    "/api/v1/library/bytes?shelf=music&path=band%2Fold.wma",
  );
});

test("music upload: the road carries shelf=music, like the files shelf", async () => {
  const { faces, calls } = fakeWorld();
  const bytes = Buffer.from("fake-mp3-bytes");
  const landed = await faces.libraryUpload("music", "song.mp3", bytes.toString("base64"), "band");
  assert.equal(landed.path, "trip/lake.jpg");
  const upload = calls.find((call) => call.path.startsWith("/api/v1/library/upload"));
  assert.equal(upload.path, "/api/v1/library/upload?shelf=music&name=song.mp3&folder=band");
  assert.equal(upload.byteCount, bytes.length);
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

test("talk thread view: an expired message is gone, no body, no place, no count", () => {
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

test("mail inbox view: an untied member's answer is honest: mail_set false, no letters, no address", () => {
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
  assert.equal(Faces.MAIL_CONTACT_WORDS, "You two are not connected in the family version, so you cannot send mail to each other.");
  assert.equal(
    Faces.MAIL_FROZEN_WORDS,
    "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table: the members who review safety cases: has reviewed it.",
  );
  assert.equal(Faces.MAIL_SENT_WORDS, "Sent. Your letter is on its way.");
});

/* ---------------- the 33 spaces (Wave 3 desktop grid) ---------------- */

test("spaces: the table is the canon: 33 spaces, numbered 1 to 33, in order", () => {
  assert.equal(Faces.SPACES.length, 33);
  assert.deepEqual(Faces.SPACES.map((s) => s.n), Array.from({ length: 33 }, (_, i) => i + 1));
});

// Space 10 wears its app's name, Tavern (founder, Dec 20: "Rooms is its old
// name"); the old #/rooms address still lands there.
test("spaces: every name is THIRTY-THREE.md's own name", () => {
  const canon = ["Talk","Mail","Melee","Lantern","Gifts","Invite","Photos","Herald","Library","Tavern","Ivy","Plaza","Table","Commons","Shops","Meetings","Forge","Workbench","Bank","Harp","Fair","Dù","Field","Office","Beacon","Wake","Sentry","Road","Meet","All Apps","Wall","Files"];
  for (const name of canon) assert.ok(Faces.SPACES.some((s) => s.name === name), name);
  assert.equal(Faces.spaceByNumber(33).name, "Centre");
  assert.match(Faces.spaceByNumber(33).line, /heaven and hell/i);
});

test("spaces: the working faces stand on their canonical spaces", () => {
  const route = (n) => Faces.spaceByNumber(n).route;
  assert.equal(route(1), "#/talk");
  assert.equal(route(2), "#/mail");
  assert.equal(route(3), "#/games");
  assert.equal(route(5), "#/ward/patronage"); // Patronage is the Gifts' treasure face
  assert.equal(route(7), "#/photos");
  assert.equal(route(8), "#/ward/herald");
  assert.equal(route(11), "#/ward/ivy");
  assert.equal(route(30), "#/apps");
  assert.equal(route(32), "#/files");
  assert.equal(route(33), "#/");
});

test("spaces: a space with no desktop face is honest, no route, and a note that says where it lives", () => {
  for (const space of Faces.SPACES) {
    if (space.route === null) {
      assert.ok(space.note && space.note.length > 20, `space ${space.n} needs its honest note`);
    } else {
      assert.ok(space.face, `space ${space.n} names the face it opens`);
    }
    assert.ok(space.line.length > 10, `space ${space.n} carries its plain line`);
  }
  // Dù is the settings door (founder 2026-12-18), and Kin has no hexagon of its own:
  assert.equal(Faces.spaceByNumber(22).route, "#/du");
  assert.ok(!Faces.SPACES.some((s) => s.name === "Kin"));
  assert.match(Faces.spaceByNumber(33).face, /Kin/);
});

test("spaces: a member layout re-hangs and quiets, but never renames, and never touches Dù or the Centre", () => {
  const resolved = Faces.resolveSpaces({ spaces: { 23: { route: "#/photos", face: "Photos, hung here" }, 4: { quiet: true }, 22: { route: "#/talk" }, 33: { route: "#/talk" }, 99: { route: "#/x" } } });
  assert.equal(resolved.length, 33);
  const field = resolved.find((s) => s.n === 23);
  assert.equal(field.route, "#/photos");
  assert.equal(field.name, "Field");
  assert.equal(resolved.find((s) => s.n === 4).quiet, true);
  assert.equal(resolved.find((s) => s.n === 22).route, "#/du", "a layout never re-hangs Dù");
  assert.equal(resolved.find((s) => s.n === 33).route, "#/");
  const plain = Faces.resolveSpaces(null);
  assert.ok(plain.every((s) => s.quiet === false));
});

test("spaces: search finds a space by name, line, or face: empty search is the whole butterfly", () => {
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
  await assert.rejects(() => faces.talkUploadVoice("QUJD", "audio/webm"), /m4a or ogg sound file/);
});

/* ---- Batch B (Wave 3B) — fixtures shaped from the actual Core
 * route bodies (core/src/routes/{boards,accounts,rooms,places,
 * directory,shops,meetings,work,papers,houses,market,wall}.rs) ---- */
function fakeBatchB() {
  const calls = [];
  const authedRequest = async (method, path, body) => {
    calls.push([method, path, body]);
    if (path === "/api/v1/boards") return { member: "knight", boards: [{ gift: "time", topic_id: "t-1", name: "The Long Road", inviter: "knight", invitee: "ana", founded_at_unix: 1795000000 }] };
    if (path === "/api/v1/boards/t-1" && method === "GET") return {
      member: "knight",
      board: { gift: "time", topic_id: "t-1", name: "The Long Road", inviter: "knight", invitee: "ana", founded_at_unix: 1795000000 },
      topic: { name: "The Long Road", rules: "Speak plainly." },
      posts: [
        { post_id: "p1", author: "ana", body: "First words.", created_at_unix: 1795000100, held: false, placed_by: null, refused_by: null },
        { post_id: "p2", author: "knight", body: "Held words.", created_at_unix: 1795000200, held: true, placed_by: null, refused_by: null },
      ],
    };
    if (path === "/api/v1/boards/t-1" && method === "POST") return { post_id: "p3", author: "knight", body: body.body, parent_post_id: body.parent_post_id || null, created_at_unix: 1795000300, held: false, placed_by: null, refused_by: null };
    if (path === "/api/v1/joining/first-comment" && method === "GET") return { member: "knight", required: true, done: false, ready: true, topic_id: "t-1", post_id: "p1", first_comment_id: null };
    if (path === "/api/v1/joining/first-comment" && method === "POST") return { member: "knight", required: false, done: true, comment: { comment_id: "c1", post_id: "p1", author: "knight", body: body.body, created_at_unix: 1795000400 }, completed_at_unix: 1795000400 };
    if (path === "/api/v1/accounts/me") return { account_name: "knight", invites_used: 1, invites_left: 2, is_family: false };
    if (path === "/api/v1/accounts/invite") return { inviter: "knight", invitee: body.invitee, code: "CODE-ONCE", code_expires_at_ms: 1795600000000 };
    if (path === "/api/v1/rooms") return { member: "knight", rooms: [{ topic_id: "t-1", name: "The Long Road", host: "ana", door: "public", invited: [], allow_trolls: false, slow_seconds: 30, open: true, kept_stretch: 50, presence: [{ member: "ana", worn_name: "ana", joined_at: 1795000000 }] }] };
    if (path === "/api/v1/rooms/t-1" && method === "GET") return { topic_id: "t-1", name: "The Long Road", host: "ana", door: "public", invited: [], allow_trolls: false, slow_seconds: 30, open: true, kept_stretch: 50, presence: [], messages: [{ id: 5, author: "ana", worn_name: "ana", body: "A line.", at: 1795000500, pinned: false }] };
    if (path === "/api/v1/rooms/t-1/posts") return { id: 6, author: "knight", worn_name: "knight", body: body.body, at: 1795000600 };
    if (path === "/api/v1/rooms/t-1/marks") return { placed: true, rise: 3 };
    if (path === "/api/v1/rooms/t-1/pin") return { post_id: "p9", author: "ana", body: "A line.", created_at_unix: 1795000700 };
    if (path === "/api/v1/rooms/t-1/join") return { topic_id: "t-1", member: "knight", worn_name: "knight", presence: [] };
    if (path.startsWith("/api/v1/places/tree")) return { pack_version: "v1", place: { id: "pl:EARTH", name: "Earth", level: "world", retired: false }, state: "lit", light: "lit", member_count: 3, ancestors: [], children: [{ id: "pl:US", name: "United States", level: "country", retired: false, state: "lit", light: "lit", member_count: 2, hands_raised: 0 }] };
    if (path === "/api/v1/places/pl%3AUS") return { place: { id: "pl:US", name: "United States", level: "country", retired: false, furniture: { businesses: { count: 7 } } }, state: "lit", light: "lit", member_count: 2, hands_raised: 1, chapter: { tier: "seedling", court: "held in trust by the founding Table", steward: null, welcome_words: "", chapter_stands: false } };
    if (path === "/api/v1/directory/coverage") return { total: 1453755, regions: [], words: "The directory." };
    if (path.startsWith("/api/v1/directory/search")) return { query: "bakery", place: null, count: 1, businesses: [{ id: "biz:US:FL:1", name: "Sunrise Bakery", basic_category: "bakery", address: { freeform: "1 Main St" }, anchor: { words: "in Crestview" }, thread: { founded: false } }] };
    if (path === "/api/v1/directory/businesses/biz%3AUS%3AFL%3A1") return { business: { id: "biz:US:FL:1", name: "Sunrise Bakery", basic_category: "bakery", address: { freeform: "1 Main St" }, phones: ["555-0100"], websites: [], brand: null, anchor: { place_id: "pl:US:FL:X", words: "in Crestview" }, sources: [{ dataset: "overture", id: null, license: "CDLA" }], retired: false }, thread: { founded: false }, corrections: 0 };
    if (path === "/api/v1/shops") return { shops: [{ member: "ana", sign: "Ana's Shelf", open: true, listings: [{ id: "l1", title: "Jam", words: "Plum.", price_cents: 450, kind: "goods" }] }] };
    if (path.startsWith("/api/v1/shops?member=")) return { member: "ana", sign: "Ana's Shelf", open: true, listings: [{ id: "l1", title: "Jam", words: "Plum.", price_cents: 450, kind: "goods" }] };
    if (path === "/api/v1/pulse") return { announcements: [{ id: 2, shop: "ana", title: "Jam day", words: "Fresh.", listing_id: "l1", at: 1795001000 }, { id: 1, shop: "ana", title: "Opened", words: "", listing_id: null, at: 1795000900 }] };
    if (path === "/api/v1/meetings") return { rooms: [{ id: "m1", name: "Council", host: "knight", house_id: null, members: ["knight", "ana"], placement: "hearth", cap: 8, sealed: false, persistent: true, scheduled_at: null, present: 1, stage: [], hands: [], voice: [], created_at: 1795000000 }] };
    if (path === "/api/v1/meetings/m1") return { id: "m1", name: "Council", host: "knight", members: ["knight", "ana"], placement: "hearth", cap: 8, sealed: false, persistent: true, scheduled_at: null, present: 1, stage: [], hands: [], voice: [], created_at: 1795000000, posts: [{ author: "ana", body: "Morrow.", at: 1795000100 }] };
    if (path === "/api/v1/lives") return { lives: [{ id: "lv1", host: "ana", title: "Morning", door: "public", members: [], stage: [], marks: {}, watchers: 3, cap: 100, started_at: 1795000000, ended_at: null, on_air: true }] };
    if (path === "/api/v1/work") return { posts: [{ id: "w1", author: "ana", house: null, kind: "offer", title: "Fix a fence", body: "Two panels.", price: "20 coins", where: "Crestview", when_text: "Saturday", state: "open", taken_by: null, close_pending_by: null, created_at: 1795000000, closed_at: null }] };
    if (path === "/api/v1/work/mine") return { posts: [], records: [{ id: "r1", post_id: "w0", house: null, poster: "knight", worker: "ana", title: "Old job", price: "5", receipt_ref: "", closed_at: 1794000000, prev_hash: "", hash: "h" }] };
    if (path === "/api/v1/papers") return { papers: [{ id: "pp1", owner: "knight", house: null, kind: "private", title: "Note", text: "Words.", other: null, grants: [], granted: false, grant_expires_at: null, signatures: [], signed: false, created_at: 1795000000, text_hash: "x" }] };
    if (path === "/api/v1/houses") return { houses: [{ id: "h1", name: "Rose House", owner: "knight", hands: ["ana"], created_at: 1795000000 }] };
    if (path === "/api/v1/market/storage/offers") return { offers: [{ member: "ana", gib_offered: 100, gib_free: 40, price: "1 coin", trickle_gib_day: 2, min_months: 3, created_at: 1795000000, holding: { months_held: 2, proofs_answered: 9, proofs_missed: 0 } }] };
    if (path === "/api/v1/market/compute/offers") return { offers: [{ member: "ana", class: "gpu", hardware: { cpu: "Ryzen", cores: 8, gpu: "1060" }, price: "2 coins", window: { start_hour: 22, end_hour: 6, words: "overnight" }, max_queue: 2, model: "m", state: "open", created_at: 1795000000, record: {} }] };
    if (path === "/api/v1/market/storage/contracts/mine") return { contracts: [{ id: "c1", buyer: "knight", holder: "ana", gib: 10, price: "1 coin", months: 3, trickle_gib_day: 2, state: "standing", envelope_id: null, envelope_chunks: 0, exit: null, settled_months: [] }] };
    if (path === "/api/v1/market/compute/jobs/mine") return { jobs: [{ id: "j1", buyer: "knight", seller: "ana", class: "gpu", privacy: "personal", input_ref: "", input_hash: "h", input_bytes: 10, price: "2 coins", model: "m", state: "proposed", metering: null, result: null }] };
    if (path === "/api/v1/wall") return { kits: [{ id: "kit-hands", name: "Hands", one_word: "share", sigil: "H", version: "1.0", maker: "macksie", tier: "house", tier_words: "A house kit: made by Macksie itself.", open: true, price: "", binding: {}, label: {}, source: {}, published_at: 1795000000 }], installed: [], index_hash: "abc" };
    if (path === "/api/v1/wall/install") return { installed: ["kit-hands"] };
    if (path === "/api/v1/wall/remove") return { installed: [] };
    throw new Error(`unexpected ${method} ${path}`);
  };
  const faces = Faces.createFaces({ authedRequest, rawRequest: async () => { throw new Error("no raw"); } });
  return { faces, calls };
}

test("batch B spaces: the nine new faces are doors in the SPACES table", () => {
  const doors = { 4: "#/know", 6: "#/invite", 10: "#/ward/tavern", 14: "#/ward/commons", 15: "#/shops", 16: "#/meetings", 18: "#/workbench", 21: "#/fair", 31: "#/wall" };
  for (const [n, route] of Object.entries(doors)) {
    const space = Faces.spaceByNumber(Number(n));
    assert.equal(space.route, route, `space ${n}`);
    assert.ok(space.face, `space ${n} names its face`);
  }
  assert.equal(Faces.spaceByNumber(22).route, "#/du", "Dù is the settings door");
  const doorCount = Faces.SPACES.filter((s) => s.route).length;
  assert.equal(doorCount, 28, "28 spaces carry a route (+ Dù settings and Office, 2026-12-18)");
});

test("know: board list, a board read with held posts marked, and the post road", async () => {
  const { faces, calls } = fakeBatchB();
  const list = await faces.boardsList();
  assert.equal(list.boards[0].topicId, "t-1");
  const read = await faces.boardRead("t-1");
  assert.equal(read.posts.length, 2);
  assert.match(read.posts[1].heldWords, /only you can see/);
  const posted = await faces.boardPost("t-1", "New words.");
  assert.equal(posted.postId, "p3");
  assert.deepEqual(calls[2], ["POST", "/api/v1/boards/t-1", { body: "New words." }]);
  assert.deepEqual(Faces.boardPostRequest(" x "), { body: " x " });
});

test("know replies: a reply names its parent in the view, the request, and the answer", async () => {
  const { faces, calls } = fakeBatchB();
  const read = await faces.boardRead("t-1");
  assert.equal(read.posts[0].parentPostId, null, "posts written before replies parse parentless");
  const posted = await faces.boardPost("t-1", "An hour on Saturday, then.", "p1");
  assert.equal(posted.parentPostId, "p1");
  assert.deepEqual(calls[1], ["POST", "/api/v1/boards/t-1", { body: "An hour on Saturday, then.", parent_post_id: "p1" }]);
  assert.deepEqual(Faces.boardPostRequest("words", "p1"), { body: "words", parent_post_id: "p1" });
  assert.deepEqual(Faces.boardPostRequest("words"), { body: "words" }, "a top-level request is unchanged");
  const reply = Faces.boardPostView({ post_id: "p9", parent_post_id: "p1", author: "ana", body: "Yes.", created_at_unix: 1, held: false, placed_by: null, refused_by: null });
  assert.equal(reply.parentPostId, "p1");
});

test("joining: the first-comment step reads the Core's word and posts through its road", async () => {
  const { faces, calls } = fakeBatchB();
  const step = await faces.joiningFirstComment();
  assert.deepEqual([step.required, step.done, step.ready], [true, false, true]);
  assert.equal(step.postId, "p1");
  const done = await faces.joiningPostFirstComment("Hello: I am new here.");
  assert.equal(done.done, true);
  assert.equal(done.commentId, "c1");
  assert.deepEqual(calls[1], ["POST", "/api/v1/joining/first-comment", { body: "Hello: I am new here." }]);
  const old = Faces.firstCommentView({ member: "max", required: false, done: true, ready: false, topic_id: null, post_id: null, first_comment_id: null });
  assert.equal(old.required, false, "a member who joined before the step is never asked");
  assert.equal(old.topicId, null);
});

test("invite: the standing reads the Core's own counts; a founder's null stays unnumbered", async () => {
  const { faces } = fakeBatchB();
  const standing = await faces.inviteStanding();
  assert.deepEqual([standing.invitesUsed, standing.invitesLeft], [1, 2]);
  assert.equal(standing.leftWords, "You have 2 invites left.");
  const founder = Faces.inviteStandingView({ account_name: "max", invites_used: 9, invites_left: null });
  assert.equal(founder.invitesLeft, null);
  assert.match(founder.leftWords, /unnumbered/);
  const issued = await faces.inviteIssue("newname");
  assert.equal(issued.code, "CODE-ONCE");
});

test("rooms: list and read shape, slow words whole, join/post/mark/pin roads", async () => {
  const { faces, calls } = fakeBatchB();
  const list = await faces.roomsList();
  assert.match(list.rooms[0].slowWords, /one line every 30 seconds/);
  assert.equal(list.rooms[0].keptStretch, 50);
  const room = await faces.roomRead("t-1");
  assert.equal(room.messages[0].body, "A line.");
  assert.deepEqual(Faces.roomJoinRequest(""), {});
  assert.deepEqual(Faces.roomJoinRequest("mask"), { worn_name: "mask" });
  const said = await faces.roomPost("t-1", "Hello room.");
  assert.equal(said.id, 6);
  const marked = await faces.roomMark("t-1", 5, "rise");
  assert.deepEqual(marked, { placed: true, rise: 3 });
  const pinned = await faces.roomPin("t-1", 5);
  assert.equal(pinned.postId, "p9");
  assert.equal(Faces.ROOMS_FAMILY_WORDS, "A family member cannot use Rooms. The family version has no chatrooms.");
  assert.ok(calls.some(([m, p]) => m === "POST" && p === "/api/v1/rooms/t-1/join") === false, "no join without the member's hand");
});

test("commons: tree walk, a place room with its businesses count, directory search and page", async () => {
  const { faces } = fakeBatchB();
  const tree = await faces.placesTree();
  assert.equal(tree.children[0].id, "pl:US");
  const room = await faces.placeRoom("pl:US");
  assert.equal(room.businessesCount, 7);
  const found = await faces.directorySearch("bakery", null);
  assert.equal(found.businesses[0].anchorWords, "in Crestview");
  const page = await faces.businessPage("biz:US:FL:1");
  assert.equal(page.retired, false);
  assert.deepEqual(page.phones, ["555-0100"]);
});

test("shops and pulse: a shop page prices in dollars; pulse keeps the Core's order", async () => {
  const { faces } = fakeBatchB();
  const list = await faces.shopsList();
  assert.equal(list.shops[0].listings[0].priceWords, "$4.50");
  const pulse = await faces.pulseList();
  assert.deepEqual(pulse.announcements.map((a) => a.id), [2, 1], "newest first, exactly as answered, never re-ranked");
});

test("meetings: rooms and lives shape; the join words say the desk does not join", async () => {
  const { faces } = fakeBatchB();
  const list = await faces.meetingsList();
  assert.equal(list.rooms[0].stateWords, "Standing now.");
  const lives = await faces.livesList();
  assert.equal(lives.lives[0].stateWords, "On air now.");
  assert.match(Faces.MEETINGS_JOIN_WORDS, /does not pretend to join/);
});

test("workbench: work, papers and houses views in the Android shape", async () => {
  const { faces } = fakeBatchB();
  const work = await faces.workList();
  assert.equal(work.posts[0].state, "open");
  const mine = await faces.workMine();
  assert.equal(mine.records[0].worker, "ana");
  const papers = await faces.papersList();
  assert.equal(papers.papers[0].signed, false);
  const houses = await faces.housesList();
  assert.deepEqual(houses.houses[0].hands, ["ana"]);
  assert.deepEqual(Faces.workCreateRequest("offer", "T", "B", "1", "W", "Sat"), { kind: "offer", title: "T", body: "B", price: "1", where: "W", when_text: "Sat" });
});

test("fair: storage and compute boards, and the member's own contracts and jobs", async () => {
  const { faces } = fakeBatchB();
  const storage = await faces.fairStorageOffers();
  assert.equal(storage.offers[0].gibFree, 40);
  const compute = await faces.fairComputeOffers();
  assert.equal(compute.offers[0].klass, "gpu");
  const mine = await faces.fairMine();
  assert.equal(mine.contracts[0].state, "standing");
  assert.equal(mine.jobs[0].privacy, "personal");
  assert.match(Faces.FAIR_SEALED_WORDS, /only lists jobs that both sides can see in full/);
});

test("wall: the shelf carries trust words, installed state, and hang as data", async () => {
  const { faces } = fakeBatchB();
  const shelf = await faces.wallShelf(null);
  assert.equal(shelf.kits[0].installed, false);
  assert.equal(shelf.kits[0].hang, null, "nothing hangs yet, and that is data, not a hardcode");
  assert.match(shelf.kits[0].tierWords, /house kit/);
  const hung = Faces.wallView({ kits: shelf.kits.map((k) => ({ id: k.id, name: k.name, one_word: k.oneWord, version: k.version, maker: k.maker, tier: k.tier, tier_words: k.tierWords, open: true, price: "" })), installed: ["kit-hands"], index_hash: "abc" }, { "kit-hands": { space: 10 } });
  assert.equal(hung.kits[0].installed, true);
  assert.deepEqual(hung.kits[0].hang, { space: 10 });
  const taken = await faces.wallInstall("kit-hands");
  assert.deepEqual(taken.installed, ["kit-hands"]);
  assert.equal(Faces.WALL_FAMILY_WORDS, "A family member cannot use the Wall in the family version.");
});

/* ---- Modules Plan Wave 1: the arrangement ---- */

const WAVE1_KITS = Faces.kitDirectory([
  { id: "sentry", name: "Sentry", homeSpace: 27 },
  { id: "road", name: "The Road", homeSpace: 28 },
  { id: "channels", name: "Channels", homeSpace: null },
]);

test("wave 1: resolveSpaces hangs a kit with the home room one flip behind", () => {
  const layout = { version: 1, spaces: { 23: { kit: "sentry", pinned: true }, 4: { quiet: true } }, devices: {} };
  const resolved = Faces.resolveSpaces(layout, WAVE1_KITS);
  const field = resolved.find((s) => s.n === 23);
  assert.equal(field.hungKit.name, "Sentry");
  assert.equal(field.homeRoom.name, "Field");
  assert.equal(field.pinned, true);
  assert.equal(field.name, "Field", "the space keeps its name: what lives in it is the member's call");
  const know = resolved.find((s) => s.n === 4);
  assert.equal(know.quiet, true);
  assert.equal(know.hungKit, undefined);
  // The frame in the face too: Du and the Centre never take an entry.
  const framed = Faces.resolveSpaces({ spaces: { 22: { kit: "sentry", quiet: true }, 33: { pinned: true } } }, WAVE1_KITS);
  assert.equal(framed.find((s) => s.n === 22).hungKit, undefined);
  assert.equal(framed.find((s) => s.n === 33).pinned, false);
  // An unknown kit falls back to the home room, honestly.
  const unknown = Faces.resolveSpaces({ spaces: { 23: { kit: "nope" } } }, WAVE1_KITS);
  assert.equal(unknown.find((s) => s.n === 23).hungKit, undefined);
});

test("wave 1: arrangement shaping, one-space changes, and the hang map", () => {
  const shaped = Faces.arrangementView({ arrangement: { version: 1, spaces: { "23": { kit: "sentry", pinned: true }, "4": { quiet: true }, "99": { quiet: true }, "5": {} }, devices: {} } });
  assert.deepEqual(Object.keys(shaped.spaces).sort(), ["23", "4"]);
  assert.deepEqual(Faces.arrangementRequest(shaped), { arrangement: shaped });
  const next = Faces.withSpaceEntry(shaped, 23, { kit: null, quiet: false, pinned: true });
  assert.deepEqual(next.spaces[23], { pinned: true });
  assert.equal(shaped.spaces[23].kit, "sentry", "the input is never mutated: undo holds it whole");
  const cleared = Faces.withSpaceEntry(next, 23, { kit: null, quiet: false, pinned: false });
  assert.equal(cleared.spaces[23], undefined, "a house-default entry leaves the file");
  assert.deepEqual(Faces.hangMapFromArrangement(shaped), { sentry: 23 });
  assert.deepEqual(Faces.arrangementEntry(shaped, 4), { kit: null, quiet: true, pinned: false });
  assert.deepEqual(Faces.defaultArrangement(), { version: 1, spaces: {}, devices: {} });
});

test("wave 1: the pinned row gathers pinned spaces in butterfly order", () => {
  const resolved = Faces.resolveSpaces({ spaces: { 9: { pinned: true }, 3: { pinned: true }, 33: { pinned: true } } }, WAVE1_KITS);
  assert.deepEqual(Faces.pinnedRow(resolved).map((s) => s.n), [3, 9]);
});

test("wave 1: the arrangement transports ride the Core's roads", async () => {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, path, body) => {
      calls.push({ method, path, body });
      if (path === "/api/v1/arrangement" && method === "GET") return { arrangement: { version: 1, spaces: { "23": { kit: "sentry" } }, devices: {} } };
      return { arrangement: { version: 1, spaces: {}, devices: {} } };
    },
    rawRequest: async () => { throw new Error("not used"); },
  });
  const read = await faces.arrangementRead();
  assert.deepEqual(read.spaces, { 23: { kit: "sentry" } });
  await faces.arrangementWrite(Faces.defaultArrangement());
  await faces.arrangementReset();
  assert.deepEqual(calls.map((c) => `${c.method} ${c.path}`), ["GET /api/v1/arrangement", "POST /api/v1/arrangement", "POST /api/v1/arrangement/reset"]);
  assert.deepEqual(calls[1].body, { arrangement: { version: 1, spaces: {}, devices: {} } });
});

test("wave 1: the Wall shelf carries where a kit hangs, from the arrangement", () => {
  const view = Faces.wallView({ kits: [{ id: "sentry", name: "Sentry", binding: { kind: "space", space: 27 } }], installed: ["sentry"], index_hash: "x" }, Faces.hangMapFromArrangement({ spaces: { 23: { kit: "sentry" } } }));
  assert.equal(view.kits[0].hang, 23);
  assert.equal(view.kits[0].homeSpace, 27);
});

/* ---- Modules Plan Wave 2: groupings, stacks, the picker, one search ---- */

const WAVE2_GROUPINGS = [
  { id: "play-faves", space: 3, name: "Favourites", items: ["Kingdom Kart", "Melee"] },
  { id: "album-trip", space: 7, name: "Trip", items: ["lake.jpg", "hill.jpg"] },
  { id: "album-cats", space: 7, name: "Cats", items: ["cat.png"] },
  { id: "grp-games", space: 30, name: "Games", items: ["Kart"] },
];

test("wave 2: grouping shaping keeps only stack-space groupings with plain ids", () => {
  assert.deepEqual(Faces.groupingView(WAVE2_GROUPINGS[1]), WAVE2_GROUPINGS[1]);
  assert.equal(Faces.groupingView({ id: "x", space: 9, name: "Nope", items: [] }), null, "space 9 holds no groupings");
  assert.equal(Faces.groupingView({ id: "has space", space: 7, name: "Bad", items: [] }), null, "a grouping id is a plain name");
  assert.equal(Faces.groupingView({ id: "", space: 7, name: "Bad", items: [] }), null);
  assert.equal(Faces.groupingView(null), null);
  assert.equal(Faces.groupingView("album-trip"), null);
  // Blank things are dropped from a grouping's items, never carried.
  assert.deepEqual(Faces.groupingView({ id: "a", space: 3, name: "A", items: ["one", "", "  ", "two"] }).items, ["one", "two"]);
  // A mixed answer keeps the sound groupings and drops the rest.
  const view = Faces.groupingsView({ groupings: [...WAVE2_GROUPINGS, { id: "bad", space: 4, name: "Bad", items: [] }, null] });
  assert.deepEqual(view.groupings.map((g) => g.id), ["play-faves", "album-trip", "album-cats", "grp-games"]);
  assert.deepEqual(Faces.groupingsForSpace(view.groupings, 7).map((g) => g.id), ["album-trip", "album-cats"]);
  assert.deepEqual(Faces.groupingsForSpace(view.groupings, 4), []);
  assert.equal(Faces.groupingsById(view.groupings)["album-trip"].name, "Trip");
  assert.deepEqual(Faces.STACK_SPACES, [3, 7, 30]);
  assert.equal(Faces.GROUPING_KIND_WORDS[7], "Photos album");
});

test("wave 2: the groupings transports ride the Core's roads in the Core's shapes", async () => {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, path, body) => {
      calls.push({ method, path, body });
      if (path === "/api/v1/groupings/remove") return { groupings: [WAVE2_GROUPINGS[0]] };
      return { groupings: WAVE2_GROUPINGS };
    },
    rawRequest: async () => { throw new Error("not used"); },
  });
  const read = await faces.groupingsRead();
  assert.deepEqual(read.groupings.map((g) => g.id), ["play-faves", "album-trip", "album-cats", "grp-games"]);
  const saved = await faces.groupingsSave({ id: "album-trip", space: 7, name: "Trip", items: ["lake.jpg"] });
  assert.equal(saved.groupings.length, 4);
  const afterRemove = await faces.groupingsRemove("album-cats");
  assert.deepEqual(afterRemove.groupings.map((g) => g.id), ["play-faves"]);
  assert.deepEqual(calls.map((c) => `${c.method} ${c.path}`), [
    "GET /api/v1/groupings",
    "POST /api/v1/groupings/save",
    "POST /api/v1/groupings/remove",
  ]);
  assert.deepEqual(calls[1].body, { grouping: { id: "album-trip", space: 7, name: "Trip", items: ["lake.jpg"] } });
  assert.deepEqual(calls[2].body, { id: "album-cats" });
  assert.deepEqual(Faces.groupingRequest(WAVE2_GROUPINGS[0]), { grouping: WAVE2_GROUPINGS[0] });
});

test("wave 2: a fresh grouping id comes from its name and never collides", () => {
  assert.equal(Faces.groupingIdFor("My Trip!", []), "my-trip");
  assert.equal(Faces.groupingIdFor("My Trip!", [{ id: "my-trip" }]), "my-trip-2");
  assert.equal(Faces.groupingIdFor("My Trip!", [{ id: "my-trip" }, { id: "my-trip-2" }]), "my-trip-3");
  assert.equal(Faces.groupingIdFor("", []), "grouping");
  assert.equal(Faces.groupingIdFor("!!!", []), "grouping");
});

test("wave 2: resolveSpaces lays a stack: the home room first, then the member's groupings in their stacked order", () => {
  const byId = Faces.groupingsById(WAVE2_GROUPINGS);
  const resolved = Faces.resolveSpaces({ version: 1, spaces: { 7: { stack: ["album-cats", "album-trip"] } }, devices: {} }, null, byId);
  const photos = resolved.find((s) => s.n === 7);
  assert.deepEqual(photos.stackCards.map((c) => c.kind), ["home", "group", "group"], "the home room is the first card; the groupings follow in the order the member stacked them: the hand-flip order");
  assert.equal(photos.stackCards[0].name, "Photos");
  assert.deepEqual(photos.stackCards.slice(1).map((c) => c.id), ["album-cats", "album-trip"]);
  assert.deepEqual(photos.stackCards[1].items, ["cat.png"]);
  // A stacked id whose grouping is gone is skipped, never a broken card.
  const gone = Faces.resolveSpaces({ spaces: { 7: { stack: ["gone", "album-trip"] } } }, null, byId);
  assert.deepEqual(gone.find((s) => s.n === 7).stackCards.map((c) => c.kind), ["home", "group"]);
  // No arrangement at all: the one home card stands.
  const plain = Faces.resolveSpaces(null, null, byId);
  assert.deepEqual(plain.find((s) => s.n === 7).stackCards.map((c) => c.kind), ["home"]);
});

test("wave 2: stacks live only on 3, 7 and 30: a grouping never becomes a card anywhere else", () => {
  const byId = Faces.groupingsById(WAVE2_GROUPINGS);
  // Space 4 names a Photos grouping in its stack: the grouping belongs
  // to space 7, so space 4's stack holds its home card alone.
  const resolved = Faces.resolveSpaces({ spaces: { 4: { stack: ["album-trip"] }, 3: { stack: ["play-faves"] } } }, null, byId);
  assert.deepEqual(resolved.find((s) => s.n === 4).stackCards.map((c) => c.kind), ["home"]);
  assert.deepEqual(resolved.find((s) => s.n === 3).stackCards.map((c) => c.kind), ["home", "group"]);
  // And a grouping for a non-stack space can never enter the map at all:
  // the shaping drops it before resolveSpaces could ever see it.
  assert.deepEqual(Faces.groupingsView({ groupings: [{ id: "x", space: 4, name: "X", items: [] }] }).groupings, []);
  // Dù's post and the Centre carry no stack, whatever the file says.
  const framed = Faces.resolveSpaces({ spaces: { 22: { stack: ["album-trip"] }, 33: { stack: ["album-trip"] } } }, null, byId);
  assert.deepEqual(framed.find((s) => s.n === 22).stackCards, []);
  assert.deepEqual(framed.find((s) => s.n === 33).stackCards, []);
});

test("wave 2: a hung kit stands in front of the stack, the home room one flip behind it", () => {
  const byId = Faces.groupingsById(WAVE2_GROUPINGS);
  const resolved = Faces.resolveSpaces({ spaces: { 7: { kit: "channels", stack: ["album-trip"] } } }, WAVE1_KITS, byId);
  const photos = resolved.find((s) => s.n === 7);
  assert.deepEqual(photos.stackCards.map((c) => c.kind), ["kit", "home", "group"]);
  assert.equal(photos.stackCards[1].name, "Photos", "the home room stays in the stack, labelled, one flip behind the kit");
  assert.equal(photos.stackCards[2].id, "album-trip");
});

test("wave 2: the arrangement carries a stack in the Core's shape: plain ids, deduped, at most ten", () => {
  const shaped = Faces.arrangementView({ version: 1, spaces: { "7": { stack: ["album-trip", "album-trip", "bad id!", "album-cats"] } }, devices: {} });
  assert.deepEqual(shaped.spaces[7], { stack: ["album-trip", "album-cats"] });
  const many = Faces.arrangementView({ spaces: { "30": { stack: Array.from({ length: 12 }, (_, i) => `grp-${i}`) } } });
  assert.equal(many.spaces[30].stack.length, 10, "the Core's cap of ten cards rides the shaping too");
  assert.deepEqual(Faces.arrangementEntry(shaped, 7), { kit: null, quiet: false, pinned: false, stack: ["album-trip", "album-cats"] });
  const stacked = Faces.withSpaceEntry(Faces.defaultArrangement(), 7, { kit: null, quiet: false, pinned: false, stack: ["album-trip"] });
  assert.deepEqual(stacked.spaces[7], { stack: ["album-trip"] }, "an entry that is only a stack still stands in the file");
  const unstacked = Faces.withSpaceEntry(stacked, 7, { kit: null, quiet: false, pinned: false, stack: [] });
  assert.equal(unstacked.spaces[7], undefined, "an emptied stack leaves the file, like every house-default entry");
  assert.deepEqual(stacked.spaces[7], { stack: ["album-trip"] }, "the input is never mutated");
});

test("wave 2: the picker is owed only to a member who never answered it and never arranged", () => {
  assert.equal(Faces.pickerNeeded(Faces.defaultArrangement()), true);
  assert.equal(Faces.pickerNeeded(null), true);
  assert.equal(Faces.pickerNeeded({ version: 1, spaces: {}, devices: {}, picked: true }), false, "an answered picker is never asked again");
  assert.equal(Faces.pickerNeeded({ version: 1, spaces: { 4: { quiet: true } }, devices: {} }), false, "a member who already arranged is never ambushed");
});

test("wave 2: begin blank quiets every unpicked pickable space and never touches the frame", () => {
  const blank = Faces.pickerBlankArrangement([3, 7]);
  assert.equal(blank.picked, true);
  assert.equal(blank.version, 1);
  assert.equal(blank.spaces[3], undefined, "a picked space stands, no entry at all");
  assert.equal(blank.spaces[7], undefined);
  assert.equal(blank.spaces[4].quiet, true);
  assert.equal(blank.spaces[30].quiet, true);
  for (const frame of [1, 13, 31, 32]) {
    assert.equal(blank.spaces[frame], undefined, `frame space ${frame} always stands: the picker never quiets it`);
  }
  assert.equal(blank.spaces[22], undefined, "Dù's post is never a space to pick");
  assert.equal(blank.spaces[33], undefined, "the Centre is never a space to pick");
  assert.deepEqual(Faces.PICKER_FRAME_SPACES, [1, 13, 31, 32]);
  // The answer survives the arrangement shaping, so it syncs with the file.
  assert.equal(Faces.arrangementView(blank).picked, true);
});

test("wave 2: the house set answer stands the canonical butterfly and records the pick", () => {
  assert.deepEqual(Faces.pickerHouseArrangement(), { version: 1, spaces: {}, devices: {}, picked: true });
  assert.deepEqual(Faces.arrangementRequest(Faces.pickerHouseArrangement()), { arrangement: { version: 1, spaces: {}, devices: {}, picked: true } });
  // Skip-when-default: an arrangement nobody picked carries no marker,
  // so a pre-picker member's file and wire shape never change.
  const unpicked = Faces.arrangementView({ version: 1, spaces: {}, devices: {} });
  assert.equal("picked" in unpicked, false);
});

test("wave 2: one search matches by name across modules, apps, people and files", () => {
  const sources = {
    modules: [
      { n: 30, name: "All-Apps", line: "The drawer: every app and kit the member keeps.", route: "#/apps" },
      { n: 3, name: "Play", line: "The games.", route: "#/games", hungKit: { name: "Kart" } },
      { n: 7, name: "Photos", line: "Photographs.", route: "#/photos" },
    ],
    apps: [{ name: "Kart Racer", path: "/apps/kart" }, { name: "Zoo", path: "/apps/zoo" }],
    people: [{ displayName: "Karl", name: "karl" }, { displayName: "Ana", name: "ana" }],
    files: [{ name: "Kart scores", isFolder: true }, { name: "notes.txt", isFolder: false }],
  };
  const found = Faces.unifiedSearch(sources, "ka");
  assert.equal(found.query, "ka");
  assert.deepEqual(found.groups.map((g) => g.kind), ["Modules", "Apps", "People", "Files"], "the groups stand in the one stated order");
  assert.deepEqual(found.groups[0].items.map((i) => i.label), ["Kart"], "a hung kit is found by its own name, as a module");
  assert.equal(found.groups[0].items[0].route, "#/games");
  assert.deepEqual(found.groups[1].items.map((i) => i.label), ["Kart Racer"]);
  assert.equal(found.groups[1].items[0].path, "/apps/kart");
  assert.deepEqual(found.groups[2].items.map((i) => i.label), ["Karl"]);
  assert.equal(found.groups[2].items[0].route, "#/kin");
  assert.deepEqual(found.groups[3].items.map((i) => i.label), ["Kart scores"]);
  // A space is found by its own name too.
  const bySpace = Faces.unifiedSearch(sources, "photo");
  assert.deepEqual(bySpace.groups[0].items.map((i) => i.label), ["Photos"]);
});

test("wave 2: one search is alphabetical inside each group: the one order, no ranking", () => {
  const sources = {
    apps: [{ name: "beta", path: "/b" }, { name: "Alpha", path: "/a" }, { name: "gamma", path: "/g" }],
    files: [{ name: "zebra.txt", isFolder: false }, { name: "apple.txt", isFolder: false }],
  };
  const found = Faces.unifiedSearch(sources, "a");
  assert.deepEqual(found.groups.map((g) => g.kind), ["Apps", "Files"], "a kind that was not passed in is not a group at all");
  assert.deepEqual(found.groups[0].items.map((i) => i.label), ["Alpha", "beta", "gamma"]);
  assert.deepEqual(found.groups[1].items.map((i) => i.label), ["apple.txt", "zebra.txt"]);
  assert.deepEqual(Faces.SEARCH_GROUP_ORDER, ["Modules", "Apps", "People", "Files"]);
});

test("wave 2: a source that could not answer is said in words in its own group, never a fake empty", () => {
  const found = Faces.unifiedSearch(
    { modules: [{ n: 3, name: "Play", line: "The games.", route: "#/games" }], errors: { apps: "The apps on this computer could not be read.", files: "Your files could not be read." } },
    "play",
  );
  assert.deepEqual(found.groups.map((g) => g.kind), ["Modules", "Apps", "Files"]);
  assert.equal(found.groups[0].error, null);
  assert.deepEqual(found.groups[0].items.map((i) => i.label), ["Play"]);
  const apps = found.groups[1];
  assert.equal(apps.error, "The apps on this computer could not be read.");
  assert.deepEqual(apps.items, [], "the error stands where the results would: the group is not silently empty");
  assert.equal(found.groups[2].error, "Your files could not be read.");
  // An empty search matches nothing, in every group that stands.
  const blank = Faces.unifiedSearch({ modules: [], apps: [] }, "  ");
  assert.equal(blank.query, "");
  assert.deepEqual(blank.groups.map((g) => g.items.length), [0, 0]);
});

test("plaza wall: the wall view shapes entries and the bytes road names the stripped copy", async () => {
  const { faces } = fakeWorld();
  const wall = await faces.libraryPlaza();
  assert.equal(wall.total, 1);
  assert.deepEqual(wall.items[0], {
    id: "wall-1", path: "trip/lake.jpg", name: "lake.jpg", size: 1500, publishedAt: 30, by: "knight",
  });
  assert.equal(Faces.plazaBytesPath("wall-1"), "/api/v1/library/plaza/bytes?id=wall-1");
  assert.equal(Faces.plazaBytesPath("a b"), "/api/v1/library/plaza/bytes?id=a%20b");
  assert.match(Faces.PLAZA_INTRO, /node's members/);
  assert.match(Faces.PLAZA_INTRO, /not on the open internet/);
  assert.match(Faces.PLAZA_EMPTY_WORDS, /^No pictures on the Plaza yet\./);
});

test("plaza publish: the request is the Core's {path} shape and the answer is the wall entry", async () => {
  const { faces, calls } = fakeWorld();
  assert.deepEqual(Faces.plazaPublishRequest("cat.png"), { path: "cat.png" });
  const entry = await faces.libraryPublish("cat.png");
  const call = calls.find((c) => c.path === "/api/v1/library/publish");
  assert.equal(call.method, "POST");
  assert.deepEqual(call.body, { path: "cat.png" });
  assert.deepEqual(entry, {
    id: "wall-2", path: "cat.png", name: "cat.png", size: 900, publishedAt: 40, by: "knight",
  });
});

test("plaza unpublish: the request is {path} and the {unpublished} answer unwraps to the entry", async () => {
  const { faces, calls } = fakeWorld();
  assert.deepEqual(Faces.plazaUnpublishRequest("trip/lake.jpg"), { path: "trip/lake.jpg" });
  const entry = await faces.libraryUnpublish("trip/lake.jpg");
  const call = calls.find((c) => c.path === "/api/v1/library/unpublish");
  assert.equal(call.method, "POST");
  assert.deepEqual(call.body, { path: "trip/lake.jpg" });
  assert.equal(entry.id, "wall-1");
  assert.equal(entry.path, "trip/lake.jpg");
});

test("plaza badge: a picture's standing comes from the wall data, matched by shelf path", async () => {
  const { faces } = fakeWorld();
  const wall = await faces.libraryPlaza();
  const on = Faces.plazaPhotoStanding({ path: "trip/lake.jpg", name: "lake.jpg", size: 2000, kind: "image" }, wall);
  assert.equal(on.published, true);
  assert.equal(on.badge, Faces.PLAZA_PUBLISHED_BADGE);
  assert.equal(on.plazaId, "wall-1");
  assert.equal(on.unstrippableWords, null);
  const off = Faces.plazaPhotoStanding({ path: "cat.png", name: "cat.png", size: 1000, kind: "image" }, wall);
  assert.equal(off.published, false);
  assert.equal(off.badge, null);
  assert.equal(off.plazaId, null);
  assert.equal(Faces.plazaPublishedForPath(wall, "nope.jpg"), null);
  assert.equal(Faces.plazaPublishedForPath(null, "trip/lake.jpg"), null);
});

test("plaza refusals: the Core's unstrippable sentence is carried whole, and known up front for HEIC/WebP/GIF", async () => {
  const { faces } = fakeWorld();
  await assert.rejects(
    () => faces.libraryPublish("phone.heic"),
    (error) => String(error.message).includes(Faces.PLAZA_UNSTRIPPABLE_WORDS),
  );
  for (const name of ["phone.heic", "scan.WEBP", "dance.gif", "kid.heif"]) {
    const standing = Faces.plazaPhotoStanding({ path: name, name, size: 10, kind: "image" }, { items: [], total: 0 });
    assert.equal(standing.unstrippableWords, Faces.PLAZA_UNSTRIPPABLE_WORDS, name);
    assert.equal(standing.published, false);
  }
  const jpeg = Faces.plazaPhotoStanding({ path: "a.jpg", name: "a.jpg", size: 10, kind: "image" }, null);
  assert.equal(jpeg.unstrippableWords, null);
});

/* ---- Modules Plan Wave 3: per-device copies ---- */

test("wave 3: the desk view shapes the Core's device answer: shared, copy, effective", () => {
  const view = Faces.deviceArrangementView({
    arrangement: { version: 1, spaces: { "4": { quiet: true }, "9": { pinned: true } }, devices: {} },
    shared: { version: 1, spaces: { "4": { quiet: true } }, devices: {} },
    device: { key: "lab-desk", copy: { version: 1, spaces: { "9": { pinned: true } }, devices: {} } },
  });
  assert.equal(view.key, "lab-desk");
  assert.deepEqual(view.copy.spaces, { 9: { pinned: true } });
  assert.deepEqual(view.shared.spaces, { 4: { quiet: true } });
  assert.deepEqual(view.effective.spaces, { 4: { quiet: true }, 9: { pinned: true } });
  const noCopy = Faces.deviceArrangementView({
    arrangement: { version: 1, spaces: {}, devices: {} },
    shared: { version: 1, spaces: {}, devices: {} },
    device: { key: "lab-desk", copy: null },
  });
  assert.equal(noCopy.copy, null);
});

test("wave 3: the standing words say which truth this desk lives under, and which truth Arrange edits", () => {
  assert.equal(Faces.ARRANGEMENT_DEVICE_FOLLOW_WORDS, "This desk follows your butterfly, the same on every device.");
  assert.equal(Faces.ARRANGEMENT_DEVICE_COPY_WORDS, "This desk has its own copy of your butterfly.");
  assert.equal(Faces.deskStandingWords({ key: "lab-desk", copy: null }), Faces.ARRANGEMENT_DEVICE_FOLLOW_WORDS);
  assert.equal(Faces.deskStandingWords({ key: "lab-desk", copy: { version: 1, spaces: {}, devices: {} } }), Faces.ARRANGEMENT_DEVICE_COPY_WORDS);
  assert.equal(Faces.arrangeTruthWords({ key: "lab-desk", copy: null }), Faces.ARRANGEMENT_TRUTH_SHARED_WORDS);
  assert.equal(Faces.arrangeTruthWords({ key: "lab-desk", copy: { version: 1, spaces: {}, devices: {} } }), Faces.ARRANGEMENT_TRUTH_COPY_WORDS);
  assert.equal(Faces.ARRANGEMENT_DEVICE_MAKE_WORDS, "Give this desk its own copy");
  assert.equal(Faces.ARRANGEMENT_DEVICE_DROP_WORDS, "Remove this desk's own copy: use my shared butterfly again");
});

test("wave 3: effective-layout resolution draws the desk's truth through the same resolveSpaces", () => {
  const view = Faces.deviceArrangementView({
    arrangement: { version: 1, spaces: { "4": { quiet: true }, "9": { pinned: true } }, devices: {} },
    shared: { version: 1, spaces: { "4": { quiet: true } }, devices: {} },
    device: { key: "lab-desk", copy: { version: 1, spaces: { "9": { pinned: true } }, devices: {} } },
  });
  const resolved = Faces.resolveSpaces(view.effective, WAVE1_KITS);
  assert.equal(resolved.find((s) => s.n === 9).pinned, true, "the copy's pin draws on this desk");
  assert.equal(resolved.find((s) => s.n === 4).quiet, true, "the shared quiet stands under the copy");
  const sharedResolved = Faces.resolveSpaces(view.shared, WAVE1_KITS);
  assert.equal(sharedResolved.find((s) => s.n === 9).pinned, false, "the shared truth has no pin to draw");
});

test("wave 3: a copy save carries only the differences: including the explicit default override", () => {
  const shared = { version: 1, spaces: { "4": { quiet: true }, "9": { pinned: true } }, devices: {} };
  // The member, editing this desk's effective truth, unquiets
  // 4 (back to the house default), unpins 9 (likewise), and
  // pins 3. Only those three spaces are differences; 9's and
  // 4's overrides ride as explicit empty entries.
  const effective = { version: 1, spaces: { "3": { pinned: true } }, devices: {} };
  const copy = Faces.deviceCopyFromEffective(shared, effective);
  assert.deepEqual(copy, { version: 1, spaces: { "3": { pinned: true }, "4": {}, "9": {} }, devices: {} });
  // No change at all: no differences.
  assert.deepEqual(Faces.deviceCopyFromEffective(shared, shared), { version: 1, spaces: {}, devices: {} });
});

test("wave 3: the desk transports ride the device roads with this desk's key", async () => {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, path, body) => {
      calls.push({ method, path, body });
      if (method === "GET") {
        return {
          arrangement: { version: 1, spaces: { "9": { pinned: true } }, devices: {} },
          shared: { version: 1, spaces: {}, devices: {} },
          device: { key: "lab-desk", copy: { version: 1, spaces: { "9": { pinned: true } }, devices: {} } },
        };
      }
      return {
        arrangement: { version: 1, spaces: {}, devices: {} },
        shared: { version: 1, spaces: {}, devices: {} },
        device: { key: "lab-desk", copy: null },
      };
    },
    rawRequest: async () => { throw new Error("not used"); },
    deviceKey: () => "lab-desk",
  });
  const read = await faces.arrangementDeskRead();
  assert.equal(read.key, "lab-desk");
  assert.equal(read.copy.spaces[9].pinned, true);
  await faces.arrangementDeskMake();
  await faces.arrangementDeskWrite({ version: 1, spaces: {}, devices: {} }, { version: 1, spaces: { "9": { pinned: true } }, devices: {} });
  await faces.arrangementDeskDrop();
  assert.deepEqual(calls.map((c) => `${c.method} ${c.path}`), [
    "GET /api/v1/arrangement?device=lab-desk",
    "POST /api/v1/arrangement/device",
    "POST /api/v1/arrangement/device",
    "POST /api/v1/arrangement/device/drop",
  ]);
  assert.deepEqual(calls[1].body, { device: "lab-desk", arrangement: { version: 1, spaces: {}, devices: {} } });
  assert.deepEqual(calls[2].body, { device: "lab-desk", arrangement: { version: 1, spaces: { "9": { pinned: true } }, devices: {} } });
  assert.deepEqual(calls[3].body, { device: "lab-desk" });
});

test("wave 3: with no device key the desk reads the shared arrangement and copy acts refuse in words", async () => {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, path, body) => {
      calls.push({ method, path, body });
      return { arrangement: { version: 1, spaces: { "4": { quiet: true } }, devices: {} } };
    },
    rawRequest: async () => { throw new Error("not used"); },
    deviceKey: () => null,
  });
  const read = await faces.arrangementDeskRead();
  assert.equal(read.key, null);
  assert.equal(read.copy, null);
  assert.deepEqual(read.effective.spaces, { 4: { quiet: true } });
  assert.deepEqual(calls.map((c) => `${c.method} ${c.path}`), ["GET /api/v1/arrangement"]);
  await assert.rejects(() => faces.arrangementDeskMake(), /cannot be named here/);
  await assert.rejects(() => faces.arrangementDeskDrop(), /cannot be named here/);
});

/* ---- the load gate (stability sweep, 2026-12-02) ---- */

test("loadGate: a face with no data and no failure loads freely", () => {
  const state = { loading: false, failed: false };
  assert.equal(Faces.loadGate(state, false, 1000), true);
});

test("loadGate: in-flight loads and standing data never re-fire", () => {
  assert.equal(Faces.loadGate({ loading: true, failed: false }, false, 1000), false);
  assert.equal(Faces.loadGate({ loading: false, failed: false }, true, 1000), false);
  assert.equal(Faces.loadGate(null, false, 1000), false);
});

test("loadGate: after a failure the gate stays shut for one quiet beat, then allows exactly one retry", () => {
  const state = { loading: false, failed: true };
  assert.equal(Faces.loadGate(state, false, 1000), false);
  assert.equal(state.retryAt, 1000 + Faces.LOAD_RETRY_MS);
  assert.equal(Faces.loadGate(state, false, 1000 + Faces.LOAD_RETRY_MS - 1), false);
  assert.equal(Faces.loadGate(state, false, 1000 + Faces.LOAD_RETRY_MS), true);
  assert.equal(state.failed, false);
  assert.equal(state.retryAt, 0);
});

test("loadGate: a retry that fails again re-latches the gate instead of spinning", () => {
  const state = { loading: false, failed: true };
  assert.equal(Faces.loadGate(state, false, 0), false);
  assert.equal(Faces.loadGate(state, false, Faces.LOAD_RETRY_MS), true);
  state.failed = true; // the retry failed, as the face's load records it
  assert.equal(Faces.loadGate(state, false, Faces.LOAD_RETRY_MS), false);
  assert.equal(state.retryAt, Faces.LOAD_RETRY_MS * 2);
});
