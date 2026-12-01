/* Macksie — Stage 2 faces: the pure heart of the Library (Photos +
 * Files), the Play upload/tray face, and the Sync face.
 *
 * Everything here is data shaping and road-building over the Core
 * roads exactly as the Core serves them:
 *
 *   GET  /api/v1/library                       -> {pictures:{lit,count,bytes}|{lit:false},
 *                                                  files: same}
 *   GET  /api/v1/library/photos?offset&limit&q -> {items:[{path,name,size,
 *                                                  modified,kind,labels}], total}
 *   GET  /api/v1/library/files?folder=         -> {items:[{path,name,size,
 *                                                  modified,kind,folder?,labels}], total}
 *   POST /api/v1/library/upload?shelf=pictures|files&name=&folder=
 *        (the raw request body IS the file)    -> {path, size, stripped}
 *   GET  /api/v1/library/bytes?shelf=&path=    -> the file's bytes
 *   POST /api/v1/play/uploads   (chunked: headers x-upload-name,
 *        x-upload-size, x-upload-system, x-upload-offset, x-upload-id)
 *                                                -> {member, upload_id, received, size}
 *   POST /api/v1/play/uploads/{id}/complete {system?}
 *                                                -> {member, shelved} or
 *                                                   {member, tray, reason}
 *   GET  /api/v1/play/tray                     -> {member, tray:[{id,filename,reason}]}
 *   POST /api/v1/play/tray/{id}/shelve {system} -> shelved or tray+reason
 *   DELETE /api/v1/play/tray/{id}              -> {member, taken_back:true}
 *   GET  /api/v1/accounts/me                   -> {backup:{held_by,
 *                                                  holds_for, last_run}, ...}
 *
 * Honesty rules, carried from the rooms before: a shelf the Core
 * calls unlit reads unlit in plain words; an upload the Core puts
 * in the tray stands in the tray WITH the Core's own reason; a
 * backup that has never run says so; Syncthing numbers are the
 * local Syncthing's own or the face says it could not be reached.
 * Nothing here invents a count, a state, or a success.
 *
 * Transports are injected ({authedRequest, rawRequest}) in the
 * session module's idiom, so Node tests drive all of it:
 *   authedRequest(method, path, body) -> Promise<any>   (JSON roads)
 *   rawRequest(method, path, {bodyBase64, headers}) -> Promise<any>
 *        (raw-byte roads; the shell wires this to the Rust bridge's
 *         session_raw_request, which carries the member token and
 *         the file's real bytes, never a JSON re-encoding of them)
 */
"use strict";

/** Play uploads move in 256 KiB chunks — the Core stages each one
 *  and answers how much stands, so a stopped upload can resume. */
const PLAY_CHUNK_BYTES = 256 * 1024;

/* ---------------- the Library ---------------- */

/** One shelf's standing, in plain words. An unlit shelf is not an
 *  empty shelf: the Core has no root for it on this node, and the
 *  face says exactly that. */
function shelfView(shelfAnswer) {
  if (!shelfAnswer || shelfAnswer.lit !== true) {
    return { lit: false, count: 0, bytes: 0, words: "This shelf is not set up on this node yet — the Core has no folder for it." };
  }
  return {
    lit: true,
    count: Number(shelfAnswer.count) || 0,
    bytes: Number(shelfAnswer.bytes) || 0,
    words: null,
  };
}

function librarySummaryView(answer) {
  return {
    pictures: shelfView(answer && answer.pictures),
    files: shelfView(answer && answer.files),
  };
}

/** One library entry as the browse lists render it. */
function libraryEntryView(item) {
  return {
    path: String((item && item.path) || ""),
    name: String((item && item.name) || (item && item.path) || ""),
    size: Number(item && item.size) || 0,
    modified: Number(item && item.modified) || 0,
    kind: String((item && item.kind) || "other"),
    isFolder: !!(item && item.folder),
    labels: Array.isArray(item && item.labels) ? item.labels.map(String) : [],
  };
}

function libraryListView(answer) {
  const items = ((answer && answer.items) || []).map(libraryEntryView);
  return { items, total: Number(answer && answer.total) || items.length };
}

/** The upload road for one file: shelf and name ride the query,
 *  the raw bytes ride the body — the Core strips picture metadata
 *  at its door and answers {path, size, stripped}. */
function libraryUploadPath(shelf, name, folder) {
  let path = `/api/v1/library/upload?shelf=${encodeURIComponent(shelf)}&name=${encodeURIComponent(name)}`;
  if (folder) path += `&folder=${encodeURIComponent(folder)}`;
  return path;
}

function libraryBytesPath(shelf, relPath) {
  return `/api/v1/library/bytes?shelf=${encodeURIComponent(shelf)}&path=${encodeURIComponent(relPath)}`;
}

/** The upload answer in plain words, carrying the Core's own
 *  stripped word untouched — the library store's StripOutcome
 *  words are "yes" (metadata stood there and is gone),
 *  "no-metadata", and "not-applicable". */
function libraryUploadView(answer) {
  return {
    path: String((answer && answer.path) || ""),
    size: Number(answer && answer.size) || 0,
    stripped: (answer && answer.stripped) || null,
  };
}

/* ---------------- Play: upload + tray ---------------- */

/** The headers one chunk carries. The first chunk names the file,
 *  its whole size, and the shelf the member chose (when they chose
 *  one); every chunk names its offset, and later chunks their
 *  upload. Header values are strings, as HTTP speaks them. */
function playChunkHeaders({ name, size, system, offset, uploadId }) {
  const headers = { "x-upload-offset": String(offset || 0) };
  if (uploadId) headers["x-upload-id"] = String(uploadId);
  if (!uploadId) {
    headers["x-upload-name"] = String(name || "");
    if (size != null) headers["x-upload-size"] = String(size);
    if (system) headers["x-upload-system"] = String(system);
  }
  return headers;
}

/** The complete answer in plain words: shelved onto a system, or
 *  waiting in the tray with the Core's own reason. Both are
 *  answers, not errors — this view never upgrades one into the
 *  other. */
function playOutcomeView(answer) {
  if (answer && answer.shelved) {
    return { shelved: String(answer.shelved), trayId: null, reason: null, words: `Shelved under ${answer.shelved}.` };
  }
  if (answer && answer.tray) {
    return {
      shelved: null,
      trayId: String(answer.tray),
      reason: String(answer.reason || "The Core put it in the tray."),
      words: `In the tray: ${answer.reason || "the Core put it there."}`,
    };
  }
  return { shelved: null, trayId: null, reason: null, words: "The Core gave no answer about that upload." };
}

function playTrayView(answer) {
  const items = ((answer && answer.tray) || []).map((item) => ({
    id: String((item && item.id) || ""),
    filename: String((item && item.filename) || ""),
    reason: String((item && item.reason) || ""),
  }));
  return { items };
}

/* ---------------- Sync: backup + mesh + Syncthing ---------------- */

/** The member-backup standing from /accounts/me's backup jewel:
 *  who holds this member's backup, who this member holds for, and
 *  the last run the node recorded. A jewel with no holder and no
 *  run reads as what it is — backup is not set up — never as
 *  "backed up". */
function backupView(me) {
  const jewel = (me && me.backup) || {};
  const lastRun = jewel.last_run
    ? {
        complete: !!jewel.last_run.complete,
        files: Number(jewel.last_run.files) || 0,
        snapshotId: jewel.last_run.snapshot_id || null,
      }
    : null;
  const heldBy = jewel.held_by || null;
  const holdsFor = jewel.holds_for || null;
  let words;
  if (!heldBy && !lastRun) words = "Member backup is not set up for this member on this node — no holder is paired and no backup run is recorded.";
  else if (lastRun && lastRun.complete) words = `Last backup run finished: ${lastRun.files} file${lastRun.files === 1 ? "" : "s"} in the snapshot.`;
  else if (lastRun) words = "The last backup run did not finish — its snapshot is marked incomplete.";
  else words = "A holder is paired, but no backup run is recorded yet.";
  return { heldBy, holdsFor, lastRun, words };
}

/** Mesh peers from /api/v1/mesh/peers, as the Sync face lists
 *  them: the peer's own fields, nothing added. */
function meshPeersView(answer) {
  const peers = Array.isArray(answer) ? answer : [];
  return peers.map((peer) => ({
    deviceId: String((peer && peer.device_id) || ""),
    address: String((peer && peer.address) || ""),
    lastSeen: (peer && (peer.last_seen_unix || peer.last_seen)) || null,
  }));
}

/** The Syncthing face's view of the Rust bridge's syncthing_status
 *  answer. When the bridge could not reach the local Syncthing,
 *  `reachable` is false and the face shows the bridge's own plain
 *  message — never borrowed numbers. Folder states are
 *  Syncthing's own words (idle, scanning, syncing, error, …),
 *  carried untouched. */
function syncthingView(answer) {
  if (!answer || answer.reachable !== true) {
    return {
      reachable: false,
      words: (answer && answer.message) || "Syncthing is not answering on this machine.",
      myId: null,
      version: null,
      folders: [],
      peers: [],
      errors: [],
    };
  }
  const folders = (answer.folders || []).map((folder) => ({
    id: String(folder.id || ""),
    label: String(folder.label || folder.id || ""),
    state: String(folder.state || "unknown"),
    needFiles: Number(folder.need_files) || 0,
    needBytes: Number(folder.need_bytes) || 0,
    globalBytes: Number(folder.global_bytes) || 0,
    localBytes: Number(folder.local_bytes) || 0,
    errors: Number(folder.errors) || 0,
    pullErrors: Number(folder.pull_errors) || 0,
  }));
  const peers = (answer.connections || []).map((peer) => ({
    deviceId: String(peer.device_id || ""),
    connected: !!peer.connected,
    address: String(peer.address || ""),
    type: String(peer.type || ""),
  }));
  return {
    reachable: true,
    words: null,
    myId: answer.my_id || null,
    version: answer.version || null,
    folders,
    peers,
    errors: (answer.errors || []).map(String),
  };
}

/* ---------------- Com key publication ---------------- */

/** What publishing the Com key really is: the desktop asks the
 *  Core to publish, and the Core fills in its OWN identity, device
 *  and exchange key and signs the publication (routes/com.rs
 *  publish_key replaces every field the caller sends). The honest
 *  ask is therefore an empty body, and the honest report is the
 *  key the Core answers with — never a key this face typed. */
function comPublishRequest() {
  return {};
}

function comPublishView(answer) {
  const key = String((answer && answer.exchange_public_key_base64) || "");
  return {
    published: !!key,
    identity: (answer && answer.identity) || null,
    keyPrefix: key ? key.slice(0, 16) : null,
    words: key
      ? "This Core published its own exchange key, signed by this device."
      : "The Core answered without a key — nothing was published.",
  };
}


/* ---------------- ALL-APPS: the launcher drawer (space 30) ---------------- */

/** One installed application as the drawer renders it. The
 *  bridge (src/launcher.rs) enumerates this computer's
 *  applications the freedesktop way and answers each with its
 *  name, its desktop-file path, and its icon as a data URI when
 *  one could be found. An app with no icon carries null, and the
 *  face draws the honest fallback — a tile with the app's
 *  initial — never a broken-image glyph. */
function launcherAppView(item) {
  const name = String((item && item.name) || "");
  return {
    id: String((item && item.id) || ""),
    name,
    path: String((item && item.path) || ""),
    icon: (item && item.icon) || null,
    initial: launcherInitial(name),
  };
}

/** The drawer's one order: alphabetical, case-insensitive, the
 *  bridge's order kept and re-pinned here so the face never
 *  depends on the road's manners. */
function launcherAppsView(answer) {
  const apps = ((answer && answer.apps) || []).map(launcherAppView);
  apps.sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()) || a.id.localeCompare(b.id));
  return { apps, count: apps.length };
}

/** The fallback tile's letter: the app's first letter, upper
 *  case — or "?" for a name with no letter in it at all. */
function launcherInitial(name) {
  const letter = String(name || "").trim().match(/[A-Za-z0-9]/);
  return letter ? letter[0].toUpperCase() : "?";
}

/** Search-first shaping: the drawer's search keeps the apps
 *  whose names carry the words typed, in the drawer's order.
 *  An empty search is the whole drawer. */
function launcherSearch(apps, query) {
  const words = String(query || "").trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return apps.slice();
  return apps.filter((app) => {
    const haystack = app.name.toLowerCase();
    return words.every((word) => haystack.includes(word));
  });
}

/** The launch answer in plain words: opened, by the road the
 *  bridge names — or not opened, with the bridge's own reason. */
function launcherLaunchView(answer) {
  if (answer && answer.launched) {
    return { launched: true, words: "Opened." };
  }
  return { launched: false, words: "That app did not open." };
}

/* ---------------- Kin: the people picker ----------------
 *
 * The road (core/src/routes/kin.rs):
 *   GET /api/v1/kin/people -> {people: [{name, display_name, identity,
 *     on_this_node, account_state, invited_by, relationship_state,
 *     relationship_label}], words}
 *
 * The road lists ONLY the people known to this node — the accounts
 * on this Core (the invite tree rides as invited_by) and the
 * counterparties already standing in its Kin world. No discovery,
 * no recommendations, no strangers, no ranking: the picker is the
 * road's plain name order, re-pinned here like the launcher's.
 * The propose road itself is unchanged; the picker only decides
 * whose identity goes into it, so nobody types one again. */

/** One person the picker may offer, as the face renders them. A
 *  person with no identity is not a person the picker can offer. */
function kinPersonView(person) {
  if (!person || !person.identity) return null;
  const identity = String(person.identity);
  const name = String(person.name || identity.split(".")[0]);
  return {
    name,
    displayName: String(person.display_name || name),
    identity,
    onThisNode: person.on_this_node === true,
    accountState: person.account_state ? String(person.account_state) : null,
    invitedBy: person.invited_by ? String(person.invited_by) : null,
    relationshipState: person.relationship_state ? String(person.relationship_state) : null,
    relationshipLabel: person.relationship_label ? String(person.relationship_label) : null,
  };
}

/** The picker's whole list: the road's people, de-duplicated by
 *  identity, in plain name order — the road's order re-pinned, the
 *  launcherAppsView discipline. */
function kinPeopleView(answer) {
  const seen = new Set();
  const people = [];
  for (const raw of (answer && answer.people) || []) {
    const person = kinPersonView(raw);
    if (!person || seen.has(person.identity)) continue;
    seen.add(person.identity);
    people.push(person);
  }
  people.sort(
    (a, b) =>
      a.displayName.toLowerCase().localeCompare(b.displayName.toLowerCase()) ||
      a.identity.localeCompare(b.identity),
  );
  return {
    people,
    count: people.length,
    words: answer && answer.words ? String(answer.words) : null,
  };
}

/** The propose request for a picked person: the unchanged road's
 *  own shape ({recipient_identity, proposer_label} — see
 *  core/src/routes/kin.rs), the identity taken from the pick, never
 *  typed. An empty label falls back to the person's name, the old
 *  form's own fallback. */
function kinProposeRequest(person, label) {
  const identity = String((person && person.identity) || "");
  const fallback = person
    ? String(person.displayName || person.name || identity.split(".")[0])
    : "";
  return {
    recipient_identity: identity,
    proposer_label: String(label || "").trim() || fallback,
  };
}

/* ---------------- Mail — the member's letters ----------------
 *
 * The member's letters, read and written through the home Core
 * (core/src/routes/mail.rs, core/src/mail.rs). The letters live
 * on the kingdom's mail server; the Core is only the road, and
 * this is the road's pure heart in the house idiom: the shapes a
 * list and a letter wear on this face, the send body the road
 * takes, and the Core's own sentences pinned whole.
 *
 *   GET  /api/v1/mail?folder=INBOX&limit=30
 *        -> {member, address, mail_set, folder, letters:[{uid,
 *           from, subject, date_unix, seen, has_attachment}]}
 *        A member whose mail is not tied answers mail_set:false
 *        with no letters — never invented ones.
 *   GET  /api/v1/mail/read?uid=N&folder=INBOX
 *        -> {member, uid, from, to, subject, date_unix, text,
 *           from_html} — reading marks the letter seen.
 *   POST /api/v1/mail/send {to, subject, body}
 *        -> {member, sent:true, from, to}
 * The folder is the road's own word: "INBOX" for letters in,
 * "Sent" for letters sent. There is no threading in the model;
 * a reply is a fresh letter back to the sender, addressed by
 * the helpers below. Refusals arrive as the Core's sentences
 * (the frozen words, the family contact words, the not-set
 * words) and the screen speaks them whole.
 */

const MAIL_UNSET_WORDS = "Mail is not set for this member.";
const MAIL_CONTACT_WORDS = "There is no road between you two in the family version.";
const MAIL_FROZEN_WORDS =
  "Your account stands frozen under a Hunt case. You may read, and you may appeal — but you may not speak until the Table has reviewed it.";
const MAIL_SENT_WORDS = "Sent. The letter is on the road.";
const MAIL_INTRO =
  "Your letters, read and written through your home. Reading a letter marks it read.";

/** One letter as the list speaks of it, its read state in
 *  plain words beside the colour it also wears. */
function mailSummaryView(letter) {
  if (!letter) return null;
  const seen = !!letter.seen;
  return {
    uid: Number(letter.uid) || 0,
    from: String(letter.from || ""),
    subject: String(letter.subject || ""),
    dateUnix: Number(letter.date_unix) || 0,
    seen,
    hasAttachment: !!letter.has_attachment,
    readWords: seen ? "Read" : "Not yet read",
  };
}

/** A whole list answer. An untied member's answer carries
 *  mail_set:false and no address; the view keeps that truth. */
function mailInboxView(answer) {
  const letters = ((answer && answer.letters) || []).map(mailSummaryView).filter(Boolean);
  return {
    member: String((answer && answer.member) || ""),
    mailSet: !!(answer && answer.mail_set),
    address: (answer && answer.address) || null,
    folder: String((answer && answer.folder) || "INBOX"),
    letters,
  };
}

/** One letter read whole. */
function mailLetterView(answer) {
  if (!answer) return null;
  return {
    uid: Number(answer.uid) || 0,
    from: String(answer.from || ""),
    to: String(answer.to || ""),
    subject: String(answer.subject || ""),
    dateUnix: Number(answer.date_unix) || 0,
    text: String(answer.text || ""),
    fromHtml: !!answer.from_html,
  };
}

/** The POST body for one letter send, exactly as the road
 *  takes it: {to, subject, body}. */
function mailSendRequest(to, subject, body) {
  return {
    to: String(to || "").trim(),
    subject: String(subject || ""),
    body: String(body || ""),
  };
}

/** The address a reply travels to: the bare address inside a
 *  "Name <address>" sender line, or the line itself when it
 *  already stands bare. */
function mailReplyAddress(from) {
  const line = String(from || "");
  const open = line.indexOf("<");
  const close = line.indexOf(">", open >= 0 ? open : 0);
  return open >= 0 && close > open ? line.slice(open + 1, close).trim() : line.trim();
}

/** The subject a reply carries: the letter's own, with the
 *  one plain prefix, never doubled. */
function mailReplySubject(subject) {
  const trimmed = String(subject || "").trim();
  if (!trimmed) return "Re: your letter";
  return trimmed.startsWith("Re:") ? trimmed : `Re: ${trimmed}`;
}

/** A letter's moment, spoken shortly and the same everywhere:
 *  "2026-11-28 12:00" (UTC, as the Core counts it). */
function mailDateWords(unix) {
  const seconds = Number(unix) || 0;
  if (!seconds) return "";
  return new Date(seconds * 1000).toISOString().replace("T", " ").slice(0, 16);
}

/* ---------------- the faces object ---------------- */

function createFaces(deps) {
  const authedRequest = deps.authedRequest; // (method, path, body) -> Promise<any>
  const rawRequest = deps.rawRequest; // (method, path, {bodyBase64, headers}) -> Promise<any>

  return {
    /* Library */
    async librarySummary() {
      return librarySummaryView(await authedRequest("GET", "/api/v1/library", null));
    },
    async libraryPhotos({ offset = 0, limit = 60, q = "" } = {}) {
      const query = `offset=${offset}&limit=${limit}&q=${encodeURIComponent(q)}`;
      return libraryListView(await authedRequest("GET", `/api/v1/library/photos?${query}`, null));
    },
    async libraryFiles(folder = "") {
      const path = `/api/v1/library/files?folder=${encodeURIComponent(folder)}`;
      return libraryListView(await authedRequest("GET", path, null));
    },
    async libraryUpload(shelf, name, bodyBase64, folder = "") {
      if (!rawRequest) throw new Error("This shell cannot carry file bytes to the Core.");
      const answer = await rawRequest("POST", libraryUploadPath(shelf, name, folder || undefined), {
        bodyBase64,
        headers: {},
      });
      return libraryUploadView(answer);
    },

    /* Play upload + tray. readChunk(offset, length) answers one
     * slice of the file as base64; the loop follows the Core's own
     * `received` count until the whole file stands staged, then
     * completes it. */
    async playUploadFile({ name, size, system, readChunk }) {
      if (!rawRequest) throw new Error("This shell cannot carry file bytes to the Core.");
      let uploadId = null;
      let received = 0;
      const total = Number(size) || 0;
      do {
        const length = Math.min(PLAY_CHUNK_BYTES, Math.max(0, total - received));
        const bodyBase64 = total === 0 ? "" : await readChunk(received, length);
        const answer = await rawRequest("POST", "/api/v1/play/uploads", {
          bodyBase64,
          headers: playChunkHeaders({ name, size: total, system, offset: received, uploadId }),
        });
        uploadId = answer.upload_id;
        received = Number(answer.received) || 0;
        if (!uploadId) throw new Error("The Core did not name that upload.");
        if (total > 0 && received <= 0) throw new Error("The Core staged none of that file.");
      } while (received < total);
      const done = await authedRequest("POST", `/api/v1/play/uploads/${encodeURIComponent(uploadId)}/complete`, {
        system: system || null,
      });
      return { uploadId, received, outcome: playOutcomeView(done) };
    },
    async playTray() {
      return playTrayView(await authedRequest("GET", "/api/v1/play/tray", null));
    },
    async playTrayShelve(id, system) {
      const answer = await authedRequest("POST", `/api/v1/play/tray/${encodeURIComponent(id)}/shelve`, { system });
      return playOutcomeView(answer);
    },
    async playTrayTakeBack(id) {
      const answer = await authedRequest("DELETE", `/api/v1/play/tray/${encodeURIComponent(id)}`, null);
      return { takenBack: !!(answer && answer.taken_back) };
    },

    /* Sync */
    async backupStanding() {
      return backupView(await authedRequest("GET", "/api/v1/accounts/me", null));
    },

    /* Mail */
    async mailInbox(folder = "INBOX") {
      const path = `/api/v1/mail?folder=${encodeURIComponent(folder)}&limit=30`;
      return mailInboxView(await authedRequest("GET", path, null));
    },
    async mailLetter(uid, folder = "INBOX") {
      const path = `/api/v1/mail/read?uid=${encodeURIComponent(uid)}&folder=${encodeURIComponent(folder)}`;
      return mailLetterView(await authedRequest("GET", path, null));
    },
    async mailSend(to, subject, body) {
      const answer = await authedRequest("POST", "/api/v1/mail/send", mailSendRequest(to, subject, body));
      return {
        sent: !!(answer && answer.sent),
        from: String((answer && answer.from) || ""),
        to: String((answer && answer.to) || ""),
      };
    },

    /* Talk */
    async talkThread(since = 0) {
      const path = since ? `/api/v1/talk?since=${encodeURIComponent(since)}` : "/api/v1/talk";
      return talkThreadView(await authedRequest("GET", path, null), Math.floor(Date.now() / 1000));
    },
    async talkSend(to, body, vanishAfterSeconds, attachment) {
      const answer = await authedRequest(
        "POST",
        "/api/v1/talk",
        talkSendRequest(to, body, vanishAfterSeconds, attachment),
      );
      return talkMessageView(answer, Math.floor(Date.now() / 1000));
    },
    async talkStanding() {
      return talkStandingView(await authedRequest("GET", "/api/v1/accounts/me", null));
    },
    async talkUploadVoice(bodyBase64, mime) {
      if (!rawRequest) throw new Error("This shell cannot carry a recording to the Core.");
      if (!talkVoiceMimeSupported(mime)) throw new Error(TALK_VOICE_MIME_WORDS);
      const answer = await rawRequest("POST", "/api/v1/talk/media", {
        bodyBase64,
        headers: { "Content-Type": String(mime) },
      });
      return {
        id: String((answer && answer.id) || ""),
        mime: String((answer && answer.mime) || mime),
        sizeBytes: Number(answer && answer.size_bytes) || 0,
      };
    },
  };
}

/* ---------------- Talk — vanishing (EXPANSION.md §1) ----------------
 *
 * The desktop shell has no Talk screen of its own yet (the
 * census stands in the lane report: linux-app carries Library,
 * Play, Sync, Kin, and the Launcher faces, and no Talk face) —
 * so this is the Talk face's pure heart, in the same idiom as
 * every other face here: the send body the road takes, the
 * fuse choices in plain words, and the shape a message wears
 * in a thread, ready for the screen that renders Talk and
 * proven by the node tests today.
 *
 * The road (core/src/routes/messages.rs):
 *   POST /api/v1/talk {to, body, vanish_after_seconds?}
 *   GET  /api/v1/talk -> {member, messages:[...], latest}
 * A vanishing message carries vanish_after_seconds (the fuse:
 * an hour, a day, or a week — nothing else is lit) and
 * vanishes_at_unix. Both sides see the fuse. A message whose
 * fuse has ended is GONE from the Core's answer; the view
 * below also drops one whose moment has passed, so a stale
 * answer can never show words the Core has already taken.
 * The family version offers no fuse: the Core refuses one
 * there, and a Talk screen in the family version shows no
 * picker — these choices are for the grown-up composer only.
 */

const TALK_VANISH_CHOICES = [
  { seconds: null, label: "Stays" },
  { seconds: 3600, label: "An hour" },
  { seconds: 86400, label: "A day" },
  { seconds: 604800, label: "A week" },
];

const TALK_VANISH_FUSE_WORDS =
  "A message can vanish after an hour, a day, or a week — or stay. No other fuse is lit.";

function talkVanishSupported(seconds) {
  return TALK_VANISH_CHOICES.some((choice) => choice.seconds === seconds && seconds !== null);
}

/** The fate of one message, in plain words; null if it stays. */
function talkVanishWords(message) {
  const seconds = message && message.vanish_after_seconds;
  if (seconds === 3600) return "This message vanishes after an hour.";
  if (seconds === 86400) return "This message vanishes after a day.";
  if (seconds === 604800) return "This message vanishes after a week.";
  if (seconds != null) return "This message will vanish.";
  return null;
}

/** The POST body for one Talk send. A fuse that is not one of
 *  the three is refused here in the Core's own sentence, before
 *  anything is sent. No fuse field at all when the message
 *  stays — the road reads it exactly as it did before. A voice
 *  note rides as `attachment`, naming the recording uploaded
 *  to /api/v1/talk/media first, so a note is never half-sent. */
function talkSendRequest(to, body, vanishAfterSeconds, attachment) {
  const request = { to: String(to || ""), body: String(body || "") };
  if (vanishAfterSeconds != null) {
    if (!talkVanishSupported(vanishAfterSeconds)) throw new Error(TALK_VANISH_FUSE_WORDS);
    request.vanish_after_seconds = vanishAfterSeconds;
  }
  if (attachment != null && String(attachment) !== "") {
    request.attachment = String(attachment);
  }
  return request;
}

/** One message as a thread renders it, or null when its fuse
 *  has ended by `nowUnix` — gone is gone, even in a stale
 *  answer. A Table-removed message keeps the house shape the
 *  Core gives it (its place and mark, its words withheld);
 *  vanishing leaves no such place at all. A voice note carries
 *  its recording's name, shape, and size; a system line (the
 *  bond's ending, in the Core's shape) and a proposal ride as
 *  their own kinds, exactly as the phone's wire reads them. */
function talkMessageView(message, nowUnix) {
  if (!message) return null;
  const vanishesAt = message.vanishes_at_unix;
  if (vanishesAt != null && Number(vanishesAt) <= Number(nowUnix || 0)) return null;
  const attachment = message.attachment && message.attachment.id
    ? {
        id: String(message.attachment.id),
        mime: String(message.attachment.mime || ""),
        sizeBytes: Number(message.attachment.size_bytes) || 0,
      }
    : null;
  const proposal = message.proposal && message.proposal.proposal_id
    ? { id: String(message.proposal.proposal_id), stone: String(message.proposal.stone || "") }
    : null;
  return {
    id: Number(message.id) || 0,
    from: String(message.from || ""),
    to: String(message.to || ""),
    body: String(message.body || ""),
    sentAtUnix: Number(message.sent_at_unix) || 0,
    removed: !!message.removed,
    collapsed: !!message.collapsed,
    system: !!message.system,
    attachment,
    proposal,
    vanishWords: talkVanishWords(message),
    vanishesAtUnix: vanishesAt != null ? Number(vanishesAt) : null,
  };
}

/** A whole conversation answer, vanished messages dropped. */
function talkThreadView(answer, nowUnix) {
  const items = (answer && answer.messages) || [];
  return {
    member: String((answer && answer.member) || ""),
    messages: items.map((m) => talkMessageView(m, nowUnix)).filter(Boolean),
    latest: Number(answer && answer.latest) || 0,
  };
}

/** The thread list a Talk screen leads with: the conversation
 *  grouped by the other person, newest conversation first.
 *  Each thread carries its messages in the order they were
 *  spoken and the last one's words for the list line. There is
 *  no ranking and no unread count theatre — the list is the
 *  conversations, newest last word first, nothing else. */
function talkThreadsView(thread, member) {
  const me = String(member || (thread && thread.member) || "");
  const byOther = new Map();
  for (const message of (thread && thread.messages) || []) {
    const other = message.from === me ? message.to : message.from;
    if (!other || other === me) continue;
    if (!byOther.has(other)) byOther.set(other, []);
    byOther.get(other).push(message);
  }
  const threads = [...byOther.entries()].map(([other, messages]) => {
    const last = messages[messages.length - 1];
    return {
      with: other,
      messages,
      count: messages.length,
      lastId: last ? last.id : 0,
      lastBody: last ? (last.attachment ? "A voice note." : last.body) : "",
      lastAtUnix: last ? last.sentAtUnix : 0,
      lastOutgoing: last ? last.from === me : false,
    };
  });
  threads.sort((a, b) => b.lastId - a.lastId);
  return threads;
}

/** The member's own standing for Talk, from /accounts/me: who
 *  they are on this node, and whether theirs is a family
 *  account. The fuse picker follows this — a family account
 *  never sees it, the way the phone's family Talk shows none. */
function talkStandingView(answer) {
  return {
    member: String((answer && answer.account_name) || ""),
    isFamily: !!(answer && answer.is_family),
  };
}

/** The download road for one voice note's bytes: the media id
 *  rides as a query parameter, the way the Core's door keeps
 *  it (one exact allowlist path). */
function talkMediaPath(mediaId) {
  return `/api/v1/talk/media?id=${encodeURIComponent(String(mediaId || ""))}`;
}

const TALK_VOICE_MIME_WORDS = "A voice note is spoken as m4a (audio/mp4) or ogg (audio/ogg).";

/** The shapes a voice note may be spoken in — the Core's own
 *  two (core/src/messages.rs voice_note_mime_supported). A
 *  parameter tail ("audio/ogg;codecs=opus") is the same shape
 *  wearing its codec, and reads as supported. */
function talkVoiceMimeSupported(mime) {
  const base = String(mime || "").split(";")[0].trim().toLowerCase();
  return base === "audio/mp4" || base === "audio/ogg";
}

const TALK_INTRO =
  "One person, spoken to directly — words and voice notes between you and one other member, through your home Core.";

const TALK_FAMILY_VANISH_WORDS =
  "Vanishing messages are not part of the family version. In the family version, words stay where they were spoken.";

/* ---------------- the 33 spaces — the desktop's map ----------------
 *
 * The canonical butterfly (THIRTY-THREE.md), as ONE declarative
 * table the desktop renders from: space -> name, the canon's
 * one plain line, the face route when a working face stands on
 * the space, and — when none does — an honest note saying what
 * the space is and where it lives instead. A space with no face
 * is NOT a door: the grid shows its name and line and the note,
 * and nothing about it pretends to open a room.
 *
 * This table is the DEFAULT arrangement, kept purely as data in
 * the porch's own lesson: a member's layout file (the Modules
 * Plan's Wave 1) replaces routes and quiets spaces through
 * resolveSpaces() without any renderer surgery — the renderer
 * only ever reads the resolved table.
 *
 * Re-homing of the faces that already worked under the old
 * 20 Wards (the audit's census, verified against the code):
 *   Talk (new screen) -> 1 · Mail -> 2 · Games + Melee -> 3 PLAY
 *   Patronage -> 5 THE GIFTS (campaigns are treasure-giving;
 *     Benevolence is where treasure moves, and Standing is
 *     earned there — the Ledger (19) keeps records, it does not
 *     host giving) · Portrait -> 7 PHOTOS (its face also carries
 *     the Library shelves and the Files browse) · Herald -> 8
 *   Ivy ward -> 11, and IPTV -> 11 IVY's channels side (the
 *     Core's own /iptv page, kept external as it already was)
 *   File Sync -> 32 FILES (the sync face is how the member's
 *     files stay in step across their machines)
 *   All Apps -> 30 · Kin -> NO space of its own: canon gives
 *     family and people to the Centre (33) — the member's own
 *     business — so Kin stays exactly as reachable as today
 *     (#/kin, the rail, and the Centre's detail line) and is
 *     named there, never forced onto a hexagon.
 */

const SPACES = [
  { n: 1, name: "Talk", line: "One person, spoken to directly — text, voice notes, and calls.", route: "#/talk", face: "Talk" },
  { n: 2, name: "Mail", line: "Letters: the member's own mailbox inside the kingdom.", route: "#/mail", face: "Mail" },
  { n: 3, name: "Play", line: "The games — Kingdom Kart, Kingdom Clash, Melee, and the road Teddy Quest starts on.", route: "#/games", face: "Play — shelves, Melee, Kart and Clash" },
  { n: 4, name: "Know", line: "The boards and their discussions — what the kingdom has learned, argued in the open.", route: null, note: "The boards stand on the website and in the phone app. No desktop face yet — this space is a name and a line here, not a door." },
  { n: 5, name: "The Gifts", line: "Benevolence: offers and asks of time, talent, and treasure; Standing is earned here.", route: "#/ward/patronage", face: "Patronage — campaigns and support, the Gifts' treasure side" },
  { n: 6, name: "Invite", line: "The member's invites — the door they hold open for their own people.", route: null, note: "Invites ride the account door: the member chip at the top carries device-join approvals. No separate desktop Invite face yet." },
  { n: 7, name: "Photos", line: "Photographs, kept by their owner; a Teddy specimen's pictures stand on its card here.", route: "#/ward/portrait", face: "Portrait — your photos, albums and grants" },
  { n: 8, name: "The Herald", line: "The news reader and the Soapbox — the kingdom's paper, written by its people.", route: "#/ward/herald", face: "Herald — drafts, publishing and RSS" },
  { n: 9, name: "The Library", line: "The shelf of kept works — books, sounds, and films anyone may read and keep. The Museum is this space's public face.", route: "#/ward/portrait", face: "The Library shelves stand inside the Portrait face, beside Photos and Files" },
  { n: 10, name: "Rooms", line: "Chatrooms — many voices in one room, talking as it happens.", route: null, note: "Rooms are built in the Core and stand beside the boards there. No desktop face yet." },
  { n: 11, name: "Ivy", line: "The video house: short, middle, and long films. Your own channels (your IPTV, your lists) are kept in this room.", route: "#/ward/ivy", face: "Ivy — films, and your own channels" },
  { n: 12, name: "The Plaza", line: "The town square — sealed work stands here where everyone can see it.", route: "#/ward/plaza", face: "Plaza — topics and sealed work" },
  { n: 13, name: "The Table", line: "The Round Table: the court. Cases, panels, appeals, and the public ledger of every judgement.", route: "#/ward/court", face: "The Court — proposals, voting, appeals" },
  { n: 14, name: "The Commons", line: "The common ground — every place's chapter stands here: its board, its steward, its raised hands.", route: null, note: "The Commons stands on the website and in the phone app. No desktop face yet." },
  { n: 15, name: "Shops", line: "Every member's shop, and Pulse — the announcements of the shops you follow, newest first, nothing boosted.", route: null, note: "Shops and Pulse stand in the phone app. No desktop face yet." },
  { n: 16, name: "Meetings", line: "Gatherings: one-to-one calls and rooms of many. A meeting is never recorded.", route: null, note: "Meetings live in the phone app, inside Talk's house. No desktop face yet — Talk (space 1) is this desk's speaking room." },
  { n: 17, name: "The Forge", line: "Where software is made and published — the kingdom's own workshop and storefront wall.", route: "#/ward/forge", face: "Forge — code and repos" },
  { n: 18, name: "The Workbench", line: "The member's own makings: what their hands have built, hung where they can tend it.", route: null, note: "The Workbench stands in the phone app. No desktop face yet." },
  { n: 19, name: "The Ledger", line: "Standing, shown plain, and the member's own record. The Bank is this space's face: the public watch-only treasury.", route: "#/ward/treasury", face: "Treasury — terms and splits; the Bank is its public face" },
  { n: 20, name: "The Strings", line: "The Harp: music and podcasts — and the member's tip strings, hung on the same wall.", route: "#/ward/harp", face: "Harp — music and podcasts" },
  { n: 21, name: "The Fair", line: "The market of storage and compute: members sell room and machine-time to members, in the open.", route: null, note: "The Fair stands in the phone app. (The old Faire ward was a different, foretold thing.) No desktop face yet." },
  { n: 22, name: "Dù", line: "The fairy's post. Dù the Macksie Fairy lives here — a companion, not a room; this space is never assigned to anything else.", route: null, note: "Dù is a companion, not a room — she is never a door, on any surface." },
  { n: 23, name: "The Field", line: "The GPS game: the world outside, played on foot.", route: null, note: "The Field is played on foot — it lives in the phone app." },
  { n: 24, name: "The Watchpost", line: "The first of the sensing three: the house's watch — what its devices notice, kept plain.", route: null, note: "The Watchpost is still being built — a design pass comes before any face, on every surface." },
  { n: 25, name: "The Beacon", line: "The mesh's voice: this device announcing itself to the kingdom's own network.", route: null, note: "This device's announcing stands in the Core's own evidence on the home page. Pairing and trust live under Kin, at the Centre. No separate desktop face." },
  { n: 26, name: "The Wake", line: "The knock that wakes a sleeping device when its person is wanted — a sound with nothing in it.", route: null, note: "The Wake is the phone's ear — a knock, not a room. No desktop face." },
  { n: 27, name: "Sentry", line: "A device standing guard: an old phone as a camera, its eye and its events the member's own.", route: null, note: "The camera node is not built yet, on any surface. What exists today is location sharing, in the phone app — it does not wear Sentry's name here." },
  { n: 28, name: "The Road", line: "Navigation: the kingdom's maps and the way home, working with no signal.", route: null, note: "The Road lives in the phone app, where the road is." },
  { n: 29, name: "Meet", line: "Courting and kindred: the ladder from a blurred card to a name, climbed only by two yeses.", route: null, note: "Meet stands on the website and in the phone app. No desktop face yet." },
  { n: 30, name: "All-Apps", line: "The drawer: every app and kit the member keeps, in one place.", route: "#/apps", face: "All Apps — every app on this computer" },
  { n: 31, name: "The Wall", line: "The Kit Wall — the Forge's shopfront for kits: take a kit down, hang it in a space, give it back.", route: null, note: "The Wall stands in the phone app. No desktop face yet." },
  { n: 32, name: "Files", line: "The member's files — everything they keep, named and findable.", route: "#/sync", face: "File Sync — Syncthing, backup and the mesh; your files also browse inside Portrait (space 7)" },
  { n: 33, name: "The Centre — Heaven and Hell", line: "The member themselves — their mark, their name, their keys and devices. The middle circle represents heaven and hell.", route: "#/", face: "Your own page — identity, devices, and Kin", centre: true },
];

/** One space by its canonical number, or null. */
function spaceByNumber(n) {
  return SPACES.find((space) => space.n === Number(n)) || null;
}

/** The table the renderer reads: the default arrangement above,
 *  with a member layout laid over it (the Modules Plan's Wave 1
 *  shape: {spaces: {<n>: {route, face, quiet}}}). A layout may
 *  re-hang a space's face or quiet the space; it may never
 *  rename a space, move it, or touch Dù's post (22) or the
 *  Centre (33) — those entries are returned untouched, exactly
 *  as the fixed frame demands. Unknown numbers are ignored. */
function resolveSpaces(layout) {
  const overrides = (layout && layout.spaces) || {};
  return SPACES.map((space) => {
    if (space.n === 22 || space.n === 33) return { ...space, quiet: false };
    const over = overrides[space.n] || overrides[String(space.n)];
    if (!over) return { ...space, quiet: false };
    return {
      ...space,
      route: over.route != null ? String(over.route) : space.route,
      face: over.face != null ? String(over.face) : space.face,
      quiet: !!over.quiet,
    };
  });
}

/** Search over the spaces, the module search's own discipline:
 *  the words typed must all appear in the space's name, line,
 *  or face. An empty search is the whole butterfly. */
function spacesSearch(spaces, query) {
  const words = String(query || "").trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return spaces.slice();
  return spaces.filter((space) => {
    const haystack = `${space.name} ${space.line} ${space.face || ""} ${space.note || ""}`.toLowerCase();
    return words.every((word) => haystack.includes(word));
  });
}

if (typeof window !== "undefined") {
  window.MacksieFaces = {
    createFaces, librarySummaryView, libraryListView, libraryEntryView,
    libraryUploadPath, libraryBytesPath, libraryUploadView,
    playChunkHeaders, playOutcomeView, playTrayView,
    backupView, meshPeersView, syncthingView,
    comPublishRequest, comPublishView, PLAY_CHUNK_BYTES,
    launcherAppView, launcherAppsView, launcherInitial, launcherSearch, launcherLaunchView,
    kinPersonView, kinPeopleView, kinProposeRequest,
    TALK_VANISH_CHOICES, TALK_VANISH_FUSE_WORDS, talkVanishSupported,
    talkVanishWords, talkSendRequest, talkMessageView, talkThreadView,
    talkThreadsView, talkStandingView, talkMediaPath, talkVoiceMimeSupported,
    TALK_INTRO, TALK_FAMILY_VANISH_WORDS, TALK_VOICE_MIME_WORDS,
    SPACES, spaceByNumber, resolveSpaces, spacesSearch,
    MAIL_UNSET_WORDS, MAIL_CONTACT_WORDS, MAIL_FROZEN_WORDS, MAIL_SENT_WORDS, MAIL_INTRO,
    mailSummaryView, mailInboxView, mailLetterView, mailSendRequest,
    mailReplyAddress, mailReplySubject, mailDateWords,
  };
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = {
    createFaces, librarySummaryView, libraryListView, libraryEntryView,
    libraryUploadPath, libraryBytesPath, libraryUploadView,
    playChunkHeaders, playOutcomeView, playTrayView,
    backupView, meshPeersView, syncthingView,
    comPublishRequest, comPublishView, PLAY_CHUNK_BYTES,
    launcherAppView, launcherAppsView, launcherInitial, launcherSearch, launcherLaunchView,
    kinPersonView, kinPeopleView, kinProposeRequest,
    TALK_VANISH_CHOICES, TALK_VANISH_FUSE_WORDS, talkVanishSupported,
    talkVanishWords, talkSendRequest, talkMessageView, talkThreadView,
    talkThreadsView, talkStandingView, talkMediaPath, talkVoiceMimeSupported,
    TALK_INTRO, TALK_FAMILY_VANISH_WORDS, TALK_VOICE_MIME_WORDS,
    SPACES, spaceByNumber, resolveSpaces, spacesSearch,
    MAIL_UNSET_WORDS, MAIL_CONTACT_WORDS, MAIL_FROZEN_WORDS, MAIL_SENT_WORDS, MAIL_INTRO,
    mailSummaryView, mailInboxView, mailLetterView, mailSendRequest,
    mailReplyAddress, mailReplySubject, mailDateWords,
  };
}
