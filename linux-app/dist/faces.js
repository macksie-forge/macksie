/* Macksie — Stage 2 faces: the pure heart of the Library (Photos +
 * Files), the Play upload/tray face, and the Sync face.
 *
 * Everything here is data shaping and road-building over the Core
 * roads exactly as the Core serves them:
 *
 *   GET  /api/v1/library                       -> {pictures:{lit,count,bytes}|{lit:false},
 *                                                  files: same, music: same}
 *   GET  /api/v1/library/photos?offset&limit&q -> {items:[{path,name,size,
 *                                                  modified,kind,labels}], total}
 *   GET  /api/v1/library/files?folder=         -> {items:[{path,name,size,
 *                                                  modified,kind,folder?,labels}], total}
 *   GET  /api/v1/library/music?folder=         -> the files road's shape,
 *                                                  over the music shelf
 *   POST /api/v1/library/upload?shelf=pictures|files&name=&folder=
 *        (the raw request body IS the file)    -> {path, size, stripped}
 *   GET  /api/v1/library/bytes?shelf=&path=    -> the file's bytes
 *   POST /api/v1/library/publish {path}        -> the wall entry
 *                                                  {id,path,name,published_at,by,size}
 *   POST /api/v1/library/unpublish {path}      -> {unpublished: the wall entry}
 *   GET  /api/v1/library/plaza                 -> {items:[wall entries], total}
 *   GET  /api/v1/library/plaza/bytes?id=       -> the stripped copy's bytes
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
    return { lit: false, count: 0, bytes: 0, words: "This shelf is not set up on this node yet: the Core has no folder for it." };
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
    music: shelfView(answer && answer.music),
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

/* ---------------- the Music shelf ----------------
 *
 * The music shelf walks folders like the files shelf, but its
 * files are songs, and a song's face turns on one honest
 * question: can this app actually play it? The desktop's sound
 * machinery (the same <audio> the Talk face's voice notes ride)
 * decodes mp3, m4a, flac, ogg, opus and wav. It does NOT decode
 * WMA — over half the house library stands in that shape — so a
 * wma track lists and browses like any other, carries the plain
 * words below, and never wears a play control that would fail
 * in silence. Playing wma needs a conversion step the house
 * does not have yet; that is the founder's call, not this
 * face's. */

const MUSIC_PLAYABLE_EXTENSIONS = ["mp3", "m4a", "flac", "ogg", "opus", "wav"];

const MUSIC_WMA_WORDS =
  "This song is in the WMA shape, which this app cannot play yet. " +
  "It stands on your shelf and syncs like the rest: it just cannot sing here for now.";

/** A name's ending, lower-cased, without the dot — the shape
 *  word the play question turns on. */
function musicExtension(nameOrPath) {
  const name = String(nameOrPath || "");
  const dot = name.lastIndexOf(".");
  if (dot < 0 || dot === name.length - 1) return "";
  return name.slice(dot + 1).toLowerCase();
}

/** One music entry as the browse list renders it: the plain
 *  library entry, plus its shape word and the play verdict.
 *  Folders carry no verdict; a playable track says so; a wma
 *  track carries the honest words and no play promise. Any
 *  other file (cover art, a playlist) stands plainly, with no
 *  play control and no apology — it was never a song. */
function musicTrackView(item) {
  const entry = libraryEntryView(item);
  const format = entry.isFolder ? "" : musicExtension(entry.name || entry.path);
  const playable = !entry.isFolder && MUSIC_PLAYABLE_EXTENSIONS.includes(format);
  return {
    ...entry,
    format,
    playable,
    unplayableWords: !entry.isFolder && format === "wma" ? MUSIC_WMA_WORDS : null,
  };
}

function libraryMusicView(answer) {
  const items = ((answer && answer.items) || []).map(musicTrackView);
  return {
    items,
    total: Number(answer && answer.total) || items.length,
    // Run 14 lane D: content payloads may carry the Bank's address
    // as tip_btc_address; the tip line under the shelf reads it.
    tipBtcAddress:
      answer && answer.tip && typeof answer.tip.bitcoin_address === "string" && answer.tip.bitcoin_address !== ""
        ? answer.tip.bitcoin_address
        : answer && typeof answer.tip_btc_address === "string" && answer.tip_btc_address !== ""
        ? answer.tip_btc_address
        : null,
  };
}

/* ---------------- the Plaza wall (space 12) ----------------
 *
 * Pictures are private by default. The owner alone picks one
 * from the pictures shelf and puts it on the Plaza wall; at
 * that moment the Core strips a COPY (location and camera
 * notes gone) and the wall serves only that copy — the
 * original in the library is never modified and never served
 * by the wall. Taking a picture down removes the mark and
 * deletes the copy. The wall's v1 reach, in plain words:
 * public INSIDE this house's Macksie world — the node's
 * members can read it; it is not the open internet. A kind
 * the strip cannot cover (HEIC, WebP, GIF) is refused by the
 * Core in the plain sentence below, carried whole wherever
 * the act was tried; the face also knows that sentence up
 * front from a picture's ending, so it can say it before the
 * owner tries. */

const PLAZA_INTRO =
  "The owner's public picture wall inside this house's Macksie world: " +
  "the node's members can see these pictures here; they are not on the open internet.";

const PLAZA_EMPTY_WORDS =
  "No pictures on the Plaza yet. Pictures the owner puts up from Photos will stand here.";

const PLAZA_UNSTRIPPABLE_WORDS =
  "That kind of picture cannot be made safe for the Plaza wall. Only a JPEG or PNG can go up, with its location and camera notes stripped away.";

const PLAZA_PUBLISHED_BADGE = "On your Plaza";

/** The publish and unpublish roads both take the picture's
 *  shelf path, in the Core's own {path} shape. */
function plazaPublishRequest(relPath) {
  return { path: String(relPath || "") };
}

function plazaUnpublishRequest(relPath) {
  return { path: String(relPath || "") };
}

/** One wall entry as the faces render it. */
function plazaEntryView(item) {
  return {
    id: String((item && item.id) || ""),
    path: String((item && item.path) || ""),
    name: String((item && item.name) || (item && item.path) || ""),
    size: Number(item && item.size) || 0,
    publishedAt: Number(item && item.published_at) || 0,
    by: String((item && item.by) || ""),
  };
}

function plazaWallView(answer) {
  const items = ((answer && answer.items) || []).map(plazaEntryView);
  return { items, total: Number(answer && answer.total) || items.length };
}

/** The wall bytes road for one wall id: the stripped copy's
 *  bytes, never the original's. */
function plazaBytesPath(id) {
  return `/api/v1/library/plaza/bytes?id=${encodeURIComponent(String(id || ""))}`;
}

/** The wall entry standing for one shelf path, or null when
 *  that picture is not on the wall. The wall may arrive as a
 *  shaped wall view or as the Core's raw answer. */
function plazaPublishedForPath(wall, relPath) {
  const items = (wall && wall.items) || [];
  const path = String(relPath || "");
  for (const item of items) {
    const entry = item && item.publishedAt !== undefined ? item : plazaEntryView(item);
    if (entry.path === path) return entry;
  }
  return null;
}

/** A picture's standing on the wall, for its Photos detail:
 *  the badge word when it stands there, its wall entry, and
 *  the honest up-front words for a kind the strip cannot
 *  cover (known from the picture's ending, as the music face
 *  knows WMA). A JPEG or PNG carries no up-front refusal —
 *  the Core still has the last word at publish time. */
function plazaPhotoStanding(item, wall) {
  const entry = libraryEntryView(item);
  const published = plazaPublishedForPath(wall, entry.path);
  const format = musicExtension(entry.name || entry.path);
  const unstrippableWords = ["heic", "heif", "webp", "gif"].includes(format)
    ? PLAZA_UNSTRIPPABLE_WORDS
    : null;
  return {
    ...entry,
    published: !!published,
    badge: published ? PLAZA_PUBLISHED_BADGE : null,
    plazaId: published ? published.id : null,
    plazaEntry: published,
    unstrippableWords,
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
  if (!heldBy && !lastRun) words = "Member backup is not set up for this member on this node, no holder is paired and no backup run is recorded.";
  else if (lastRun && lastRun.complete) words = `Last backup run finished: ${lastRun.files} file${lastRun.files === 1 ? "" : "s"} in the snapshot.`;
  else if (lastRun) words = "The last backup run did not finish: its snapshot is marked incomplete.";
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
      : "The Core answered without a key, nothing was published.",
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
const MAIL_CONTACT_WORDS = "You two are not connected in the family version, so you cannot send mail to each other.";
const MAIL_FROZEN_WORDS =
  "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table: the members who review safety cases: has reviewed it.";
const MAIL_SENT_WORDS = "Sent. Your letter is on its way.";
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

/* ---------------- Batch B — the nine new doors (Wave 3B) ----------------
 *
 * Real faces over Core roads that already stand, in the Mail/Talk
 * idiom: pure shaping + wire here, rendering in app.js, the Core's
 * own sentences carried whole as constants. Roads (verified
 * against core/src/routes/ on 2026-12-01):
 *   Know (4):    GET /api/v1/boards -> {member, boards:[{gift,
 *                topic_id, name, inviter, invitee, founded_at_unix}]}
 *                GET /api/v1/boards/{topic_id} -> {member, board,
 *                topic:{name, rules}, posts:[{post_id, author, body,
 *                created_at_unix, held, placed_by, refused_by}]}
 *                POST /api/v1/boards/{topic_id} {body} -> the post
 *   Invite (6):  GET /api/v1/accounts/me -> {..., invites_used,
 *                invites_left (null = a founder's unnumbered giving)}
 *                POST /api/v1/accounts/invite {invitee} ->
 *                {inviter, invitee, code, code_expires_at_ms}
 *   Rooms (10):  GET /api/v1/rooms -> {member, rooms:[room]}
 *                GET /api/v1/rooms/{topic_id} -> room + messages
 *                POST .../open {door, invited, allow_trolls,
 *                slow_seconds} · .../close · .../settings
 *                {slow_seconds?, allow_trolls?} · .../join
 *                {worn_name?} · .../leave · .../heartbeat ·
 *                .../posts {body} · .../marks {message_id, mark} ·
 *                .../pin {message_id} · .../report {from_id?, to_id?}
 *                room = {topic_id, name, host, door, invited,
 *                allow_trolls, slow_seconds, open, kept_stretch,
 *                presence:[{member, worn_name, joined_at}],
 *                messages?:[{id, author, worn_name, body, at, pinned}]}
 *   Commons (14): GET /api/v1/places/tree?from= -> {pack_version,
 *                place, state, light, member_count, ancestors,
 *                children} · GET /api/v1/places/{id} -> the room
 *                GET /api/v1/directory/coverage · /directory/search
 *                ?q=&place= · /directory/places/{place_id} ·
 *                /directory/businesses/{biz_id}
 *   Shops (15):  GET /api/v1/shops -> {shops:[{member, sign, open,
 *                listings:[{id, title, words, price_cents, kind}]}]}
 *                GET /api/v1/shops?member= -> one shop's page
 *                GET /api/v1/pulse -> {announcements:[{id, shop,
 *                title, words, listing_id, at}]} (the member's own
 *                follows only, newest first — the Core's order is
 *                kept, never re-ranked here)
 *   Meetings (16): GET /api/v1/meetings -> {rooms:[door]} ·
 *                GET /api/v1/meetings/{id} -> door + posts ·
 *                POST /api/v1/meetings {name, members, scheduled_at?,
 *                ...} · POST /api/v1/meetings/{id}/join -> {url,
 *                token, sealed, stage, voice} — a LiveKit stand:
 *                the desktop face does NOT join the call itself (no
 *                LiveKit client stands in this shell); it shows the
 *                stand in words and never fakes a join. Lives:
 *                GET /api/v1/lives -> {lives:[live]}.
 *   Workbench (18): GET /api/v1/work -> {posts} · /work/mine ->
 *                {posts, records} · POST /work {kind, title, body,
 *                price, where, when_text} · /work/{id}/take|close|
 *                withdraw · GET /api/v1/papers -> {papers} ·
 *                GET /api/v1/houses -> {houses}
 *   The Fair (21): GET /api/v1/market/storage/offers -> {offers} ·
 *                /storage/contracts/mine -> {contracts} ·
 *                /compute/offers -> {offers} · /compute/jobs/mine
 *                -> {jobs}. A SEALED compute job is refused by the
 *                Core itself; this face never offers one.
 *   The Wall (31): GET /api/v1/wall -> {kits, installed, index_hash}
 *                POST /wall/install {kit} · /wall/remove {kit} ->
 *                {installed}. Each kit carries a `hang` field in
 *                the view below — data, not hardcode: Wave 1 of the
 *                Modules Plan reads/writes where a kit hangs from
 *                this same shape.
 */

const FROZEN_WORDS =
  "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table: the members who review safety cases: has reviewed it.";
const ROOMS_FAMILY_WORDS = "A family member cannot use Rooms. The family version has no chatrooms.";
const WALL_FAMILY_WORDS = "A family member cannot use the Wall in the family version.";
const COMMONS_FAMILY_WORDS =
  "A family member's words stay inside the family. The family version has no business directory.";
const ROOMS_INTRO =
  "A chat room where many members talk together, as it happens. Only the newest messages are kept: pin a message to the board if you want to keep it.";
const ROOMS_PUBLIC_WORDS =
  "This is a public room: anyone can read it, with or without an account. Speaking needs a saved account: a name and a password, nothing more.";
const MEETINGS_JOIN_WORDS =
  "Joining the call itself happens in the phone app or a LiveKit room: this desk shows the meeting, its people and its words, and does not pretend to join.";
const FAIR_SEALED_WORDS = "The Fair only lists jobs that both sides can see in full. A job with hidden parts cannot be listed here.";

/* ---- Know (4) ---- */
function boardSummaryView(board) {
  if (!board) return null;
  return {
    gift: String(board.gift || ""),
    topicId: String(board.topic_id || ""),
    name: board.name != null ? String(board.name) : null,
    inviter: String(board.inviter || ""),
    invitee: String(board.invitee || ""),
    foundedAtUnix: board.founded_at_unix != null ? Number(board.founded_at_unix) : null,
  };
}
function boardsListView(answer) {
  return {
    member: String((answer && answer.member) || ""),
    boards: ((answer && answer.boards) || []).map(boardSummaryView).filter(Boolean),
  };
}
function boardPostView(post) {
  if (!post) return null;
  return {
    postId: String(post.post_id || ""),
    parentPostId: post.parent_post_id != null ? String(post.parent_post_id) : null,
    author: String(post.author || ""),
    body: String(post.body || ""),
    createdAtUnix: Number(post.created_at_unix) || 0,
    held: !!post.held,
    heldWords: post.held ? "Held, only you can see this post until the Table places it." : null,
    placedBy: post.placed_by != null ? String(post.placed_by) : null,
    refusedBy: post.refused_by != null ? String(post.refused_by) : null,
  };
}
function boardReadView(answer) {
  if (!answer) return null;
  return {
    member: String(answer.member || ""),
    board: boardSummaryView(answer.board),
    topicName: String((answer.topic && answer.topic.name) || ""),
    topicRules: String((answer.topic && answer.topic.rules) || ""),
    posts: ((answer.posts) || []).map(boardPostView).filter(Boolean),
  };
}
function boardPostRequest(body, parentPostId) {
  const request = { body: String(body || "") };
  if (parentPostId) request.parent_post_id = String(parentPostId);
  return request;
}

/* ---- Joining — the first-comment step (Run #10, Lane C) ----
 * GET  /api/v1/joining/first-comment -> {member, required, done,
 *      ready, topic_id, post_id, first_comment_id}
 * POST /api/v1/joining/first-comment {body} -> the completed step.
 * `required` is the Core's word: false for every member who
 * joined before the step existed — they are never asked. */
const FIRST_COMMENT_WORDS =
  "Your account is open and your first board is ready. Leave a comment on its first post: say hello, and your joining is finished.";
function firstCommentView(answer) {
  if (!answer) return null;
  return {
    member: String(answer.member || ""),
    required: !!answer.required,
    done: !!answer.done,
    ready: !!answer.ready,
    topicId: answer.topic_id != null ? String(answer.topic_id) : null,
    postId: answer.post_id != null ? String(answer.post_id) : null,
    firstCommentId: answer.first_comment_id != null ? String(answer.first_comment_id) : null,
  };
}
function firstCommentRequest(body) {
  return { body: String(body || "") };
}

/* ---- Benevolence (5, the Gifts) ----
 * GET /api/v1/benevolence/boards -> {places: [{place, open, cards, unmet_needs}]}
 * GET /api/v1/benevolence/boards/{place} -> {place, words, emergency,
 *     cards: [card], unmet_needs, composted: [card]}
 * card: {id, author, board, hearth, kind ("offer"|"ask"), family, gift,
 *     title, words, band, risky, risk_note, state, expires_at, ...}
 * Read-only here: the numbers are the Core's own, the kind and the
 * state are spoken in the Core's own words, nothing is invented. */
const BENEVOLENCE_INTRO =
  "The boards are where members post offers and asks of time, talent, and treasure, sorted by place. You can read the boards here; posting from this face is not built yet.";
function benevolenceBoardsView(answer) {
  const places = (answer && Array.isArray(answer.places)) ? answer.places : [];
  return places.map((p) => ({
    place: String((p && p.place) || ""),
    open: Number(p && p.open) || 0,
    cards: Number(p && p.cards) || 0,
    unmetNeeds: Number(p && p.unmet_needs) || 0,
  })).filter((p) => p.place);
}
function benevolenceCardView(card) {
  if (!card) return null;
  return {
    id: String(card.id || ""),
    author: String(card.author || ""),
    kind: String(card.kind || ""),
    title: String(card.title || ""),
    words: String(card.words || ""),
    state: String(card.state || ""),
    band: String(card.band || ""),
    risky: !!card.risky,
    riskNote: card.risk_note ? String(card.risk_note) : "",
    hearthName: card.hearth && card.hearth.name ? String(card.hearth.name) : "",
    expiresAt: card.expires_at != null ? Number(card.expires_at) : null,
  };
}
function benevolenceBoardView(answer) {
  if (!answer) return null;
  return {
    place: String(answer.place || ""),
    words: String(answer.words || ""),
    emergency: String(answer.emergency || ""),
    unmetNeeds: Number(answer.unmet_needs) || 0,
    cards: (Array.isArray(answer.cards) ? answer.cards : []).map(benevolenceCardView).filter(Boolean),
    composted: (Array.isArray(answer.composted) ? answer.composted : []).map(benevolenceCardView).filter(Boolean),
  };
}

/* ---- Invite (6) ---- */
/** The member's invite standing, from /accounts/me. The numbers
 *  are the Core's own counts — invites_left null is a founder's
 *  unnumbered giving, spoken as such, never as a made-up cap. */
function inviteStandingView(answer) {
  const left = answer && answer.invites_left;
  return {
    member: String((answer && answer.account_name) || ""),
    invitesUsed: Number(answer && answer.invites_used) || 0,
    invitesLeft: left == null ? null : Number(left),
    leftWords: left == null
      ? "Your giving is unnumbered: you are a founding member."
      : Number(left) === 1 ? "You have 1 invite left." : `You have ${Number(left)} invites left.`,
  };
}
function inviteRequest(invitee) {
  return { invitee: String(invitee || "").trim() };
}
function inviteIssueView(answer) {
  if (!answer) return null;
  const view = {
    inviter: String(answer.inviter || ""),
    invitee: String(answer.invitee || ""),
    code: String(answer.code || ""),
    codeExpiresAtMs: Number(answer.code_expires_at_ms) || 0,
  };
  if (answer.pass && answer.pass.link) {
    view.passLink = String(answer.pass.link);
    view.passId = String(answer.pass.pass?.pass_id || "");
  }
  return view;
}

/* ---- Invite waiting list (6) — the Scroll, founders' read-only ---- */
const WAITING_WORDS =
  "These people asked to join on the porch. Giving an invite below is still your own act \u2014 nothing here sends one. " +
  "The list can trail the porch by up to five minutes, so a new person may take a little while to show.";
const WAITING_EMPTY_WORDS = "No one is waiting that this computer can see.";
/** GET /joining/waiting -> { waiting: [ { name, place, created_at } ] },
 *  newest first. created_at is an ISO time; createdAtUnix feeds mailDateWords. */
function waitingView(answer) {
  const rows = answer && Array.isArray(answer.waiting) ? answer.waiting : [];
  return rows.filter((r) => r && typeof r === "object").map((r) => {
    const ms = Date.parse(String(r.created_at || ""));
    return {
      name: String(r.name || ""),
      place: String(r.place || ""),
      createdAtUnix: Number.isFinite(ms) ? Math.floor(ms / 1000) : 0,
    };
  });
}

/* ---- Rooms (10) ---- */
function roomPresenceView(person) {
  return {
    member: String((person && person.member) || ""),
    wornName: String((person && person.worn_name) || (person && person.member) || ""),
    joinedAt: Number(person && person.joined_at) || 0,
  };
}
function roomMessageView(message) {
  if (!message) return null;
  return {
    id: Number(message.id) || 0,
    author: String(message.author || ""),
    wornName: String(message.worn_name || message.author || ""),
    body: String(message.body || ""),
    at: Number(message.at) || 0,
    pinned: !!message.pinned,
  };
}
function roomView(room) {
  if (!room) return null;
  return {
    topicId: String(room.topic_id || ""),
    name: String(room.name || ""),
    host: String(room.host || ""),
    door: String(room.door || ""),
    isPublic: String(room.door || "") === "public",
    link: String(room.link || (room.topic_id ? `/rooms/${room.topic_id}` : "")),
    invited: Array.isArray(room.invited) ? room.invited.map(String) : [],
    allowTrolls: !!room.allow_trolls,
    slowSeconds: Number(room.slow_seconds) || 0,
    slowWords: Number(room.slow_seconds) > 0
      ? `Slow mode stands: one line every ${Number(room.slow_seconds)} seconds.`
      : "No slow mode stands in this room.",
    trollWords: room.allow_trolls
      ? "Troll costumes are allowed in this room."
      : "No troll costumes in this room: everyone stands under a name.",
    open: !!room.open,
    keptStretch: Number(room.kept_stretch) || 50,
    presence: ((room.presence) || []).map(roomPresenceView),
    messages: Array.isArray(room.messages) ? room.messages.map(roomMessageView).filter(Boolean) : null,
  };
}
function roomsListView(answer) {
  return {
    member: String((answer && answer.member) || ""),
    rooms: ((answer && answer.rooms) || []).map(roomView).filter(Boolean),
  };
}
function roomJoinRequest(wornName) {
  const worn = String(wornName || "").trim();
  return worn ? { worn_name: worn } : {};
}
function roomPostRequest(body) {
  return { body: String(body || "") };
}
function roomMarkRequest(messageId, mark) {
  return { message_id: Number(messageId) || 0, mark: String(mark || "") };
}
function roomPinRequest(messageId) {
  return { message_id: Number(messageId) || 0 };
}
function roomOpenRequest(door, invited, allowTrolls, slowSeconds) {
  return {
    door: String(door || "public"),
    invited: Array.isArray(invited) ? invited.map((n) => String(n).trim()).filter(Boolean) : [],
    allow_trolls: !!allowTrolls,
    slow_seconds: Number(slowSeconds) || 0,
  };
}

/* ---- Commons (14) ---- */
function placeDoorView(place) {
  if (!place) return null;
  return {
    id: String(place.id || ""),
    name: String(place.name || ""),
    level: String(place.level || ""),
    retired: !!place.retired,
    state: place.state != null ? String(place.state) : null,
    light: place.light != null ? String(place.light) : null,
    memberCount: place.member_count != null ? Number(place.member_count) : null,
    handsRaised: place.hands_raised != null ? Number(place.hands_raised) : null,
  };
}
function placesTreeView(answer) {
  if (!answer) return null;
  return {
    packVersion: String(answer.pack_version || ""),
    place: placeDoorView(answer.place),
    state: String(answer.state || ""),
    light: String(answer.light || ""),
    memberCount: Number(answer.member_count) || 0,
    ancestors: ((answer.ancestors) || []).map(placeDoorView).filter(Boolean),
    children: ((answer.children) || []).map(placeDoorView).filter(Boolean),
  };
}
function placeRoomView(answer) {
  if (!answer) return null;
  const chapter = answer.chapter || {};
  const furniture = (answer.place && answer.place.furniture) || answer.furniture || {};
  return {
    place: placeDoorView(answer.place),
    state: String(answer.state || ""),
    light: String(answer.light || ""),
    memberCount: Number(answer.member_count) || 0,
    handsRaised: answer.hands_raised != null ? Number(answer.hands_raised) : null,
    chapter: {
      tier: String(chapter.tier || ""),
      court: String(chapter.court || ""),
      steward: chapter.steward != null ? String(chapter.steward) : null,
      welcomeWords: String(chapter.welcome_words || ""),
      chapterStands: !!chapter.chapter_stands,
    },
    businessesCount: furniture.businesses && furniture.businesses.count != null
      ? Number(furniture.businesses.count) : null,
  };
}
// The public shelf's shape (app-gaps brief 5): the Core's cached
// reader answers the porch's rows; the view keeps the count the
// shelf itself reports.
// Aerial's shapes (Phase 8): the channel grid and the guide,
// read off the Core's Aerial roads. No address, no credential —
// the Core keeps those; the face holds names and tokens only.
function aerialChannelsView(answer) {
  if (!answer) return null;
  return {
    configured: !!answer.configured,
    failed: !!answer.failed,
    words: String(answer.words || ""),
    channels: (Array.isArray(answer.channels) ? answer.channels : []).map((c) => ({
      refId: String((c && c.ref_id) || ""),
      name: String((c && c.name) || ""),
      group: String((c && c.group) || ""),
      logo: String((c && c.logo) || ""),
    })),
  };
}

function aerialGuideView(answer) {
  if (!answer) return null;
  return {
    listings: (Array.isArray(answer.listings) ? answer.listings : []).map((l) => ({
      title: String((l && l.title) || ""),
      start: String((l && l.start) || ""),
      end: String((l && l.end) || ""),
    })),
  };
}

function publicShelfView(answer) {
  if (!answer) return null;
  const rows = (Array.isArray(answer.shelf) ? answer.shelf : []).map((row) => ({
    id: String((row && row.id) || ""),
    kind: String((row && row.kind) || ""),
    title: String((row && row.title) || ""),
    author: String((row && row.author) || ""),
    year: row && row.year != null ? Number(row.year) : null,
    license: String((row && row.license) || ""),
    source: String((row && row.source) || ""),
    sourceName: String((row && row.source_name) || ""),
  }));
  return {
    about: String(answer.about || ""),
    count: Number(answer.count) || rows.length,
    rows,
  };
}

function directoryCoverageView(answer) {
  if (!answer) return null;
  // The Core's real shape (core/src/routes/directory.rs): the old
  // view read `total` and `words`, which the Core never sends — the
  // Commons face therefore always showed "0 businesses".
  const regions = (Array.isArray(answer.regions) ? answer.regions : []).map((r) => ({
    region: String((r && r.region) || ""),
    count: Number(r && r.count) || 0,
    packVersion: r && r.pack_version != null ? String(r.pack_version) : "",
    overtureRelease: String((r && r.overture_release) || ""),
    ingestedAt: String((r && r.ingested_at) || ""),
  }));
  return {
    totalBusinesses: Number(answer.total_businesses) || 0,
    totalRecords: Number(answer.total_records) || 0,
    regions,
    about: String(answer.about || ""),
    attribution: String(answer.attribution || ""),
    raw: answer,
  };
}

// "2026-12-01" -> "1 Dec 2026"; anything else rides as written.
function commonsDateWords(iso) {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(String(iso || ""));
  if (!m) return String(iso || "");
  const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const month = months[Number(m[2]) - 1];
  if (!month) return String(iso || "");
  return `${Number(m[3])} ${month} ${m[1]}`;
}

function commonsCountWords(n) {
  return Number(n || 0).toLocaleString("en-US");
}
function businessSummaryView(biz) {
  if (!biz) return null;
  return {
    id: String(biz.id || ""),
    name: String(biz.name || ""),
    category: String(biz.basic_category || biz.category || ""),
    addressWords: String((biz.address && biz.address.freeform) || biz.address_words || ""),
    anchorWords: String((biz.anchor && biz.anchor.words) || ""),
    threadFounded: !!(biz.thread && biz.thread.founded),
  };
}
function businessListView(answer) {
  return {
    count: Number(answer && answer.count) || 0,
    businesses: ((answer && answer.businesses) || []).map(businessSummaryView).filter(Boolean),
  };
}
function businessPageView(answer) {
  if (!answer) return null;
  if (answer.business && answer.business.retired) {
    return { retired: true, id: String(answer.business.id || ""), words: String(answer.words || ""), thread: answer.thread || null };
  }
  const biz = answer.business || {};
  return {
    retired: false,
    id: String(biz.id || ""),
    name: String(biz.name || ""),
    category: String(biz.basic_category || ""),
    address: biz.address || {},
    phones: Array.isArray(biz.phones) ? biz.phones.map(String) : [],
    websites: Array.isArray(biz.websites) ? biz.websites.map(String) : [],
    brand: biz.brand != null ? String(biz.brand) : null,
    anchorWords: String((biz.anchor && biz.anchor.words) || ""),
    anchorPlaceId: String((biz.anchor && biz.anchor.place_id) || ""),
    sources: Array.isArray(biz.sources) ? biz.sources : [],
    thread: answer.thread || null,
    corrections: Number(answer.corrections) || 0,
  };
}

/* ---- Shops (15) ---- */
// The Shops standing sentence (app-gaps brief 6a): on every shop
// page, always. Macksie holds no till — an order is an ask, and
// the money moves between the two people, never through here.
const PAYMENT_WORDS = "Macksie does not take payment. An order here is an ask: you and the seller settle up between yourselves, and Macksie takes no cut.";

function shopListingView(listing) {
  return {
    id: String((listing && listing.id) || ""),
    title: String((listing && listing.title) || ""),
    words: String((listing && listing.words) || ""),
    priceCents: Number(listing && listing.price_cents) || 0,
    priceWords: `$${((Number(listing && listing.price_cents) || 0) / 100).toFixed(2)}`,
    kind: String((listing && listing.kind) || ""),
  };
}
function shopView(shop) {
  if (!shop) return null;
  return {
    member: String(shop.member || ""),
    sign: String(shop.sign || ""),
    open: !!shop.open,
    payWords: String(shop.pay_words || ""),
    listings: ((shop.listings) || []).map(shopListingView),
  };
}
function shopsListView(answer) {
  return { shops: ((answer && answer.shops) || []).map(shopView).filter(Boolean) };
}
function pulseView(answer) {
  // Chronological, exactly as the Core answers (newest first,
  // from the member's own follows only). No re-ranking, no counts.
  const announcements = ((answer && answer.announcements) || []).map((a) => ({
    id: Number(a && a.id) || 0,
    shop: String((a && a.shop) || ""),
    title: String((a && a.title) || ""),
    words: String((a && a.words) || ""),
    listingId: a && a.listing_id != null ? String(a.listing_id) : null,
    at: Number(a && a.at) || 0,
  }));
  return { announcements };
}

/* ---- Meetings (16) ---- */
function meetingRoomView(room) {
  if (!room) return null;
  return {
    id: String(room.id || ""),
    name: String(room.name || ""),
    host: String(room.host || ""),
    members: Array.isArray(room.members) ? room.members.map(String) : [],
    placement: String(room.placement || ""),
    cap: Number(room.cap) || 0,
    sealed: !!room.sealed,
    persistent: !!room.persistent,
    scheduledAt: room.scheduled_at != null ? Number(room.scheduled_at) : null,
    present: room.present != null ? Number(room.present) : null,
    createdAt: Number(room.created_at) || 0,
    posts: Array.isArray(room.posts) ? room.posts : null,
    stateWords: room.scheduled_at != null && Number(room.scheduled_at) > 0
      ? "Scheduled: it stands at its named time."
      : "Standing now.",
  };
}
// The media server's standing, in words (app-gaps brief 3). The
// Core answers a state word and a sentence; an unknown state
// shows nothing rather than a guess.
// The wake server's standing, in words (app-gaps brief 4). The
// Core answers a state word, a sentence, and the honest limit;
// an unknown state shows nothing.
function wakeStatusView(answer) {
  if (!answer) return null;
  const state = String(answer.state || "");
  if (!["not_set_up", "answering", "key_not_accepted", "not_answering"].includes(state)) return null;
  return {
    state,
    words: String(answer.words || ""),
    limit: String(answer.limit || ""),
  };
}

function meetingsMediaView(answer) {
  if (!answer) return null;
  const state = String(answer.state || "");
  if (!["not_set_up", "answering", "not_answering"].includes(state)) return null;
  return {
    state,
    words: String(answer.words || ""),
    relayWords: String(answer.relay_words || ""),
  };
}

function meetingsListView(answer) {
  return { rooms: ((answer && answer.rooms) || []).map(meetingRoomView).filter(Boolean) };
}
function liveView(live) {
  if (!live) return null;
  return {
    id: String(live.id || ""),
    host: String(live.host || ""),
    title: String(live.title || ""),
    door: String(live.door || ""),
    onAir: !!live.on_air,
    startedAt: Number(live.started_at) || 0,
    endedAt: live.ended_at != null ? Number(live.ended_at) : null,
    watchers: live.watchers != null ? Number(live.watchers) : null,
    stateWords: live.on_air ? "On air now." : "Off air.",
  };
}
function livesListView(answer) {
  return { lives: ((answer && answer.lives) || []).map(liveView).filter(Boolean) };
}
function meetingCreateRequest(name, members, scheduledAt) {
  const request = { name: String(name || "").trim(), members: Array.isArray(members) ? members : [] };
  if (scheduledAt) request.scheduled_at = Number(scheduledAt);
  return request;
}

/* ---- Workbench (18) ---- */
function workPostView(post) {
  if (!post) return null;
  return {
    id: String(post.id || ""),
    author: String(post.author || ""),
    kind: String(post.kind || ""),
    title: String(post.title || ""),
    body: String(post.body || ""),
    price: String(post.price || ""),
    where: String(post.where || ""),
    whenText: String(post.when_text || ""),
    state: String(post.state || ""),
    takenBy: post.taken_by != null ? String(post.taken_by) : null,
    houseName: post.house && post.house.name != null ? String(post.house.name) : null,
    createdAt: Number(post.created_at) || 0,
  };
}
function workListView(answer) {
  return { posts: ((answer && answer.posts) || []).map(workPostView).filter(Boolean) };
}
function workMineView(answer) {
  return {
    posts: ((answer && answer.posts) || []).map(workPostView).filter(Boolean),
    records: ((answer && answer.records) || []).map((r) => ({
      id: String((r && r.id) || ""), title: String((r && r.title) || ""),
      poster: String((r && r.poster) || ""), worker: String((r && r.worker) || ""),
      price: String((r && r.price) || ""), closedAt: Number(r && r.closed_at) || 0,
    })),
  };
}
function workCreateRequest(kind, title, body, price, where, whenText) {
  return {
    kind: String(kind || ""), title: String(title || ""), body: String(body || ""),
    price: String(price || ""), where: String(where || ""), when_text: String(whenText || ""),
  };
}
function paperView(paper) {
  if (!paper) return null;
  return {
    id: String(paper.id || ""), owner: String(paper.owner || ""),
    kind: String(paper.kind || ""), title: String(paper.title || ""),
    text: String(paper.text || ""), other: paper.other != null ? String(paper.other) : null,
    signed: !!paper.signed, granted: !!paper.granted,
    createdAt: Number(paper.created_at) || 0,
  };
}
function papersListView(answer) {
  return { papers: ((answer && answer.papers) || []).map(paperView).filter(Boolean) };
}
function houseView(house) {
  if (!house) return null;
  return {
    id: String(house.id || ""), name: String(house.name || ""),
    owner: String(house.owner || ""),
    hands: Array.isArray(house.hands) ? house.hands.map(String) : [],
    createdAt: Number(house.created_at) || 0,
  };
}
function housesListView(answer) {
  return { houses: ((answer && answer.houses) || []).map(houseView).filter(Boolean) };
}

/* ---- The Fair (21) ---- */
function storageOfferView(offer) {
  if (!offer) return null;
  return {
    member: String(offer.member || ""),
    gibOffered: Number(offer.gib_offered) || 0,
    gibFree: Number(offer.gib_free) || 0,
    price: String(offer.price || ""),
    trickleGibDay: Number(offer.trickle_gib_day) || 0,
    minMonths: Number(offer.min_months) || 0,
    createdAt: Number(offer.created_at) || 0,
  };
}
function storageOffersView(answer) {
  return { offers: ((answer && answer.offers) || []).map(storageOfferView).filter(Boolean) };
}
function computeOfferView(offer) {
  if (!offer) return null;
  return {
    member: String(offer.member || ""),
    klass: String(offer.class || ""),
    cpu: String((offer.hardware && offer.hardware.cpu) || ""),
    cores: Number(offer.hardware && offer.hardware.cores) || 0,
    gpu: String((offer.hardware && offer.hardware.gpu) || ""),
    price: String(offer.price || ""),
    windowWords: String((offer.window && offer.window.words) || ""),
    state: String(offer.state || ""),
    createdAt: Number(offer.created_at) || 0,
  };
}
function computeOffersView(answer) {
  return { offers: ((answer && answer.offers) || []).map(computeOfferView).filter(Boolean) };
}
function fairMineView(contractsAnswer, jobsAnswer) {
  return {
    contracts: ((contractsAnswer && contractsAnswer.contracts) || []).map((c) => ({
      id: String((c && c.id) || ""), buyer: String((c && c.buyer) || ""),
      holder: String((c && c.holder) || ""), gib: Number(c && c.gib) || 0,
      price: String((c && c.price) || ""), months: Number(c && c.months) || 0,
      state: String((c && c.state) || ""),
    })),
    jobs: ((jobsAnswer && jobsAnswer.jobs) || []).map((j) => ({
      id: String((j && j.id) || ""), buyer: String((j && j.buyer) || ""),
      seller: String((j && j.seller) || ""), klass: String((j && j.class) || ""),
      privacy: String((j && j.privacy) || ""), state: String((j && j.state) || ""),
      price: String((j && j.price) || ""),
    })),
  };
}

/* ---- The Wall (31) ---- */
/** One kit on the shelf. `hang` is DATA: null today (nothing
 *  hangs anywhere yet on this desk), and Modules Plan Wave 1
 *  will carry {space: <n>} here when a kit is hung in a space —
 *  the shelf renders from this field, never from a hardcode. */
function kitView(kit, installedIds, hangMap) {
  if (!kit) return null;
  const id = String(kit.id || "");
  return {
    id,
    name: String(kit.name || ""),
    oneWord: String(kit.one_word || ""),
    version: String(kit.version || ""),
    maker: String(kit.maker || ""),
    tier: String(kit.tier || ""),
    tierWords: String(kit.tier_words || ""),
    open: !!kit.open,
    price: String(kit.price || ""),
    installed: Array.isArray(installedIds) ? installedIds.map(String).includes(id) : false,
    hang: hangMap && hangMap[id] != null ? hangMap[id] : null,
    bindingKind: String((kit.binding && kit.binding.kind) || ""),
    homeSpace: kit.binding && kit.binding.space != null ? Number(kit.binding.space) : null,
    // Where the kit comes from (app-gaps brief 7): the Core's Wall
    // road already returns `source` on every entry; the face just
    // never showed it.
    sourceHead: kit.source && kit.source.recipe_repo_head ? String(kit.source.recipe_repo_head) : "",
    sourceFingerprint: kit.source && kit.source.fingerprint ? String(kit.source.fingerprint) : "",
  };
}

// The Wall's source line, in plain words. Short forms on screen,
// full values in the title. An absent repo head gets its own
// sentence — never a blank that implies a source exists.
function kitSourceWords(kit) {
  const head = kit && kit.sourceHead ? String(kit.sourceHead) : "";
  const fingerprint = kit && kit.sourceFingerprint ? String(kit.sourceFingerprint) : "";
  if (head) {
    return {
      text: `Made from the Forge repo at commit ${head.slice(0, 7)} · source fingerprint ${fingerprint.slice(0, 12)}…`,
      title: `Commit ${head} · fingerprint ${fingerprint}`,
    };
  }
  return {
    text: `Not built from a Forge repo: the fingerprint of its included source is ${fingerprint.slice(0, 12)}…`,
    title: `Fingerprint ${fingerprint}`,
  };
}

const KIT_SOURCE_HONESTY = "This shows where the kit came from. It is not a signature: kit signing is not built yet.";
function wallView(answer, hangMap) {
  const installed = Array.isArray(answer && answer.installed) ? answer.installed.map(String) : [];
  return {
    kits: ((answer && answer.kits) || []).map((kit) => kitView(kit, installed, hangMap)),
    installed,
    indexHash: String((answer && answer.index_hash) || ""),
  };
}
function kitRequest(kitId) {
  return { kit: String(kitId || "") };
}

/* ---------------- the faces object ---------------- */

function createFaces(deps) {
  const authedRequest = deps.authedRequest; // (method, path, body) -> Promise<any>
  const rawRequest = deps.rawRequest; // (method, path, {bodyBase64, headers}) -> Promise<any>

  return {
    /* Bank + Phone (run 14 lane D) — the roads are named at the
     * head of the Bank/Phone section at the foot of this file. */
    async bank() {
      return bankView(await authedRequest("GET", BANK_ROAD, null));
    },
    async phone() {
      try {
        return phoneView(await authedRequest("GET", PHONE_ROAD, null), null);
      } catch (error) {
        return phoneView(null, error);
      }
    },
    async phoneAdd(number) {
      const request = phoneAddRequest(number);
      try {
        return phoneView(await authedRequest(request.method, request.path, request.body), null);
      } catch (error) {
        return phoneView(null, error);
      }
    },
    async phoneVerify(code) {
      const request = phoneVerifyRequest(code);
      try {
        return phoneView(await authedRequest(request.method, request.path, request.body), null);
      } catch (error) {
        return phoneView(null, error);
      }
    },
    async phoneRemove() {
      const request = phoneRemoveRequest();
      try {
        return phoneView(await authedRequest(request.method, request.path, request.body), null);
      } catch (error) {
        return phoneView(null, error);
      }
    },

    /* Game saves (run 15 lane B) */
    async savesGames() {
      return savesGamesView(await authedRequest("GET", SAVES_GAMES_ROAD, null));
    },
    async savesStatus() {
      return savesStatusView(await authedRequest("GET", SAVES_STATUS_ROAD, null));
    },
    async savesBackups(gameId) {
      return savesBackupsView(await authedRequest("GET", `${SAVES_BACKUPS_ROAD}?game=${encodeURIComponent(gameId)}`, null));
    },
    async savesRestore(gameId, backupId) {
      const request = savesRestoreRequest(gameId, backupId);
      return authedRequest(request.method, request.path, request.body);
    },
    async savesSyncNow() {
      return authedRequest("POST", SAVES_SYNC_ROAD, {});
    },
    async savesMultiplayer() {
      return savesMultiplayerView(await authedRequest("GET", SAVES_MULTIPLAYER_ROAD, null));
    },
    async savesSelectPretendo() {
      const request = savesSelectPretendoRequest();
      return savesMultiplayerView(await authedRequest(request.method, request.path, request.body));
    },
    async savesLocalSetup(cemuDataDir) {
      const request = savesLocalSetupRequest(cemuDataDir);
      return authedRequest(request.method, request.path, request.body);
    },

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
    async libraryMusic(folder = "") {
      const path = `/api/v1/library/music?folder=${encodeURIComponent(folder)}`;
      return libraryMusicView(await authedRequest("GET", path, null));
    },
    async libraryPlaza() {
      return plazaWallView(await authedRequest("GET", "/api/v1/library/plaza", null));
    },
    async libraryPublish(relPath) {
      return plazaEntryView(await authedRequest("POST", "/api/v1/library/publish", plazaPublishRequest(relPath)));
    },
    async libraryUnpublish(relPath) {
      const answer = await authedRequest("POST", "/api/v1/library/unpublish", plazaUnpublishRequest(relPath));
      return plazaEntryView(answer && answer.unpublished ? answer.unpublished : answer);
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


    /* Run 7 — the Planner (My Lists). Every reading and mark
     * offers the member's own day (?today=), the Android
     * convention; mutations that answer a shaped item are shaped
     * here, and the room re-reads the list after any mutation. */
    async plannerLists(today) {
      const path = plannerDayPath("/api/v1/planner/lists", today || plannerTodayStamp(Date.now()));
      return plannerListsView(await authedRequest("GET", path, null));
    },
    async plannerCreateList(name, kind) {
      return plannerListView(await authedRequest("POST", "/api/v1/planner/lists", plannerCreateListRequest(name, kind)));
    },
    async plannerList(id, today) {
      const path = plannerDayPath(`/api/v1/planner/lists/${encodeURIComponent(id)}`, today || plannerTodayStamp(Date.now()));
      return plannerDetailView(await authedRequest("GET", path, null));
    },
    async plannerAddItem(listId, fields) {
      const answer = await authedRequest("POST", `/api/v1/planner/lists/${encodeURIComponent(listId)}/items`, plannerAddItemRequest(fields));
      return plannerItemView(answer);
    },
    async plannerRenameList(id, name, today) {
      const path = plannerDayPath(`/api/v1/planner/lists/${encodeURIComponent(id)}/rename`, today || plannerTodayStamp(Date.now()));
      return plannerListView(await authedRequest("POST", path, plannerRenameRequest(name)));
    },
    async plannerRemoveList(id) {
      const answer = await authedRequest("POST", `/api/v1/planner/lists/${encodeURIComponent(id)}/remove`, {});
      return { removed: !!(answer && answer.removed) };
    },
    async plannerDone(id, today) {
      const path = plannerDayPath(`/api/v1/planner/items/${encodeURIComponent(id)}/done`, today || plannerTodayStamp(Date.now()));
      return plannerDoneView(await authedRequest("POST", path, {}));
    },
    async plannerUndone(id, today) {
      const path = plannerDayPath(`/api/v1/planner/items/${encodeURIComponent(id)}/undone`, today || plannerTodayStamp(Date.now()));
      return plannerItemView(await authedRequest("POST", path, {}));
    },
    async plannerRemoveItem(id) {
      const answer = await authedRequest("POST", `/api/v1/planner/items/${encodeURIComponent(id)}/remove`, {});
      return { removed: !!(answer && answer.removed) };
    },
    async plannerEditItem(id, patch) {
      const answer = await authedRequest("POST", `/api/v1/planner/items/${encodeURIComponent(id)}/edit`, plannerEditRequest(patch));
      return plannerItemView(answer);
    },

    /* Run 9 (Lane A wave 2) — MY CONTACTS: the member's own
     * private address book. Every road is owner-only on the
     * Core; the room re-reads the book after any mutation. */
    async contactsList() {
      return contactsView(await authedRequest("GET", "/api/v1/contacts", null));
    },
    async contactsCreate(input) {
      return contactView(await authedRequest("POST", "/api/v1/contacts", contactInputRequest(input)));
    },
    async contactsEdit(id, input) {
      const answer = await authedRequest("POST", `/api/v1/contacts/${encodeURIComponent(id)}/edit`, contactInputRequest(input));
      return contactView(answer);
    },
    async contactsRemove(id) {
      const answer = await authedRequest("POST", `/api/v1/contacts/${encodeURIComponent(id)}/remove`, {});
      return { removed: !!(answer && answer.removed) };
    },
    async contactsImport(chunk) {
      const answer = await authedRequest("POST", "/api/v1/contacts/import", contactImportRequest(chunk));
      return contactImportedView(answer);
    },

    /* Run 7 — the member Notifications inbox. */
    async notificationsInbox() {
      return notificationsView(await authedRequest("GET", "/api/v1/notifications", null));
    },
    async notificationRead(id) {
      return notificationView(await authedRequest("POST", `/api/v1/notifications/${encodeURIComponent(id)}/read`, {}));
    },
    async notificationDismiss(id) {
      await authedRequest("POST", `/api/v1/notifications/${encodeURIComponent(id)}/dismiss`, {});
      return { dismissed: true, id: String(id) };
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
    /* Batch B — Know (4) */
    async boardsList() {
      return boardsListView(await authedRequest("GET", "/api/v1/boards", null));
    },
    async boardRead(topicId) {
      return boardReadView(await authedRequest("GET", `/api/v1/boards/${encodeURIComponent(topicId)}`, null));
    },
    async boardPost(topicId, body, parentPostId) {
      const answer = await authedRequest("POST", `/api/v1/boards/${encodeURIComponent(topicId)}`, boardPostRequest(body, parentPostId));
      return boardPostView(answer);
    },
    async joiningFirstComment() {
      return firstCommentView(await authedRequest("GET", "/api/v1/joining/first-comment", null));
    },
    async joiningPostFirstComment(body) {
      const answer = await authedRequest("POST", "/api/v1/joining/first-comment", firstCommentRequest(body));
      return {
        done: !!(answer && answer.done),
        commentId: answer && answer.comment ? String(answer.comment.comment_id || "") : "",
        postId: answer && answer.comment ? String(answer.comment.post_id || "") : "",
      };
    },

    /* Gifts (5) — Benevolence boards, read-only */
    async benevolenceBoards() {
      return benevolenceBoardsView(await authedRequest("GET", "/api/v1/benevolence/boards", null));
    },
    async benevolenceBoard(place) {
      return benevolenceBoardView(await authedRequest("GET", `/api/v1/benevolence/boards/${encodeURIComponent(place)}`, null));
    },

    /* Batch B — Invite (6) */
    async inviteStanding() {
      return inviteStandingView(await authedRequest("GET", "/api/v1/accounts/me", null));
    },
    async inviteIssue(invitee) {
      return inviteIssueView(await authedRequest("POST", "/api/v1/accounts/invite", inviteRequest(invitee)));
    },

    async passShortCode(passId) {
      const answer = await authedRequest("POST", "/api/v1/accounts/passes/short", { pass_id: passId });
      return String((answer && answer.short_code) || "");
    },

    async inviteWaiting() {
      return waitingView(await authedRequest("GET", "/api/v1/joining/waiting", null));
    },

    /* Batch B — Rooms (10) */
    async roomsList() {
      return roomsListView(await authedRequest("GET", "/api/v1/rooms", null));
    },
    async roomRead(topicId) {
      return roomView(await authedRequest("GET", `/api/v1/rooms/${encodeURIComponent(topicId)}`, null));
    },
    async roomOpen(topicId, door, invited, allowTrolls, slowSeconds) {
      return roomView(await authedRequest("POST", `/api/v1/rooms/${encodeURIComponent(topicId)}/open`, roomOpenRequest(door, invited, allowTrolls, slowSeconds)));
    },
    async roomClose(topicId) {
      return roomView(await authedRequest("POST", `/api/v1/rooms/${encodeURIComponent(topicId)}/close`, {}));
    },
    async roomJoin(topicId, wornName) {
      return authedRequest("POST", `/api/v1/rooms/${encodeURIComponent(topicId)}/join`, roomJoinRequest(wornName));
    },
    async roomLeave(topicId) {
      return authedRequest("POST", `/api/v1/rooms/${encodeURIComponent(topicId)}/leave`, {});
    },
    async roomHeartbeat(topicId) {
      return authedRequest("POST", `/api/v1/rooms/${encodeURIComponent(topicId)}/heartbeat`, {});
    },
    async roomPost(topicId, body) {
      return roomMessageView(await authedRequest("POST", `/api/v1/rooms/${encodeURIComponent(topicId)}/posts`, roomPostRequest(body)));
    },
    async roomMark(topicId, messageId, mark) {
      const answer = await authedRequest("POST", `/api/v1/rooms/${encodeURIComponent(topicId)}/marks`, roomMarkRequest(messageId, mark));
      return { placed: !!(answer && answer.placed), rise: Number(answer && answer.rise) || 0 };
    },
    async roomPin(topicId, messageId) {
      const answer = await authedRequest("POST", `/api/v1/rooms/${encodeURIComponent(topicId)}/pin`, roomPinRequest(messageId));
      return { postId: String((answer && answer.post_id) || ""), author: String((answer && answer.author) || "") };
    },

    /* Batch B — Commons (14) */
    async placesTree(from) {
      const path = `/api/v1/places/tree?from=${encodeURIComponent(from || "pl:EARTH")}`;
      return placesTreeView(await authedRequest("GET", path, null));
    },
    async placeRoom(placeId) {
      return placeRoomView(await authedRequest("GET", `/api/v1/places/${encodeURIComponent(placeId)}`, null));
    },
    async directoryCoverage() {
      return directoryCoverageView(await authedRequest("GET", "/api/v1/directory/coverage", null));
    },
    async directorySearch(query, place) {
      let path = `/api/v1/directory/search?q=${encodeURIComponent(query || "")}`;
      if (place) path += `&place=${encodeURIComponent(place)}`;
      return businessListView(await authedRequest("GET", path, null));
    },
    async directoryPlace(placeId) {
      return businessListView(await authedRequest("GET", `/api/v1/directory/places/${encodeURIComponent(placeId)}`, null));
    },
    async businessPage(bizId) {
      return businessPageView(await authedRequest("GET", `/api/v1/directory/businesses/${encodeURIComponent(bizId)}`, null));
    },

    /* Run #10 Lane C2 — comments everywhere: the shared thread
     * roads Lane C built for five surfaces (Herald publications,
     * Harp created shows, Library Plaza wall pictures, Work
     * posts, Forge repos), in Ivy's shape — read, speak, the
     * owner's held list, the owner's release valve. The held
     * list answers only the owner; anyone else is answered 404,
     * and that refusal arrives here in the Core's own words. */
    async threadComments(surface, first, second) {
      return threadCommentsView(await authedRequest("GET", commentsBasePath(surface, first, second), null));
    },
    async threadPostComment(surface, first, second, body, parentCommentId) {
      const answer = await authedRequest("POST", commentsBasePath(surface, first, second), threadCommentRequest(body, parentCommentId));
      return threadCommentView(answer);
    },
    async threadHeldComments(surface, first, second) {
      return threadCommentsView(await authedRequest("GET", commentsHeldPath(surface, first, second), null));
    },
    async threadPlaceComment(surface, first, second, commentId, place) {
      const answer = await authedRequest("POST", commentsPlacePath(surface, first, second, commentId), threadPlaceRequest(place));
      return threadCommentView(answer);
    },

    /* Run #10 Lane C2 — the Commons business thread: the
     * Plaza-backed directory thread, read and spoken on the
     * same roads Android's DirectoryScreens uses. The first
     * comment founds the thread. */
    async businessComments(bizId) {
      return businessThreadView(await authedRequest("GET", `/api/v1/directory/businesses/${encodeURIComponent(bizId)}/comments`, null));
    },
    async businessPostComment(bizId, body, correction) {
      const answer = await authedRequest("POST", `/api/v1/directory/businesses/${encodeURIComponent(bizId)}/comments`, businessCommentRequest(body, correction));
      return {
        bizId: String((answer && answer.biz_id) || bizId),
        materialized: !!(answer && answer.materialized),
        comment: answer && answer.comment ? businessCommentView(answer.comment) : null,
      };
    },
    async businessMarkComment(bizId, postId, mark) {
      return authedRequest("POST", `/api/v1/directory/businesses/${encodeURIComponent(bizId)}/comments/${encodeURIComponent(postId)}/mark`, businessMarkRequest(mark));
    },

    /* Run #10 Lane C2 — the Centre's seat: the Table's state
     * and verdict road, and the Centre's own two roads (the
     * Dark Side room and the public ledger). A child's dark
     * road answers 404; that refusal arrives in the Core's own
     * words, and the face shapes it as no room at all. */
    async centreTable() {
      return centreTableView(await authedRequest("GET", "/api/v1/table", null));
    },
    async centreVote(caseId, verdict, reason, ground) {
      return authedRequest("POST", "/api/v1/table/vote", centreVoteRequest(caseId, verdict, reason, ground));
    },
    async centreSeat(sit) {
      return authedRequest("POST", "/api/v1/table/seat", centreSeatRequest(sit));
    },
    async centreDark() {
      try {
        return darkSideView(await authedRequest("GET", "/api/v1/centre/dark", null));
      } catch (error) {
        return darkSideView(null);
      }
    },
    async centreFlagDark(itemId) {
      return authedRequest("POST", "/api/v1/centre/dark/flag", centreDarkFlagRequest(itemId));
    },
    async centreLedger() {
      return centreLedgerView(await authedRequest("GET", "/api/v1/centre/ledger", null));
    },

    /* Batch B — Shops (15) */
    async shopsList() {
      return shopsListView(await authedRequest("GET", "/api/v1/shops", null));
    },
    async shopPage(member) {
      return shopView(await authedRequest("GET", `/api/v1/shops?member=${encodeURIComponent(member)}`, null));
    },
    async pulseList() {
      return pulseView(await authedRequest("GET", "/api/v1/pulse", null));
    },

    /* Batch B — Meetings (16): list, detail, schedule/create, and
     * the go-live state of lives. The join road answers a LiveKit
     * url+token; this shell carries no LiveKit client, so the face
     * never calls it and never shows a join button — see
     * MEETINGS_JOIN_WORDS. */
    async meetingsList() {
      return meetingsListView(await authedRequest("GET", "/api/v1/meetings", null));
    },
    async aerialChannels() {
      return aerialChannelsView(await authedRequest("GET", "/api/v1/aerial/channels", null));
    },
    async aerialGuide(refId) {
      return aerialGuideView(await authedRequest("GET", `/api/v1/aerial/guide/${encodeURIComponent(refId)}`, null));
    },
    async aerialPlay(refId) {
      const answer = await authedRequest("POST", "/api/v1/aerial/play", { ref_id: refId });
      return answer && answer.url ? String(answer.url) : "";
    },
    async aerialSaveSource(source) {
      return authedRequest("POST", "/api/v1/accounts/iptv", { iptv: { source, favorites: [] } });
    },
    async libraryShelf() {
      return publicShelfView(await authedRequest("GET", "/api/v1/library/shelf", null));
    },
    async meetingsMedia() {
      return meetingsMediaView(await authedRequest("GET", "/api/v1/meetings/media", null));
    },
    async wakeStatus() {
      return wakeStatusView(await authedRequest("GET", "/api/v1/wake/status", null));
    },
    async meetingDetail(id) {
      return meetingRoomView(await authedRequest("GET", `/api/v1/meetings/${encodeURIComponent(id)}`, null));
    },
    async meetingCreate(name, members, scheduledAt) {
      return meetingRoomView(await authedRequest("POST", "/api/v1/meetings", meetingCreateRequest(name, members, scheduledAt)));
    },
    async meetingPost(id, body) {
      return meetingRoomView(await authedRequest("POST", `/api/v1/meetings/${encodeURIComponent(id)}/posts`, { body: String(body || "") }));
    },
    async livesList() {
      return livesListView(await authedRequest("GET", "/api/v1/lives", null));
    },

    /* Batch B — Workbench (18) */
    async workList() {
      return workListView(await authedRequest("GET", "/api/v1/work", null));
    },
    async workMine() {
      return workMineView(await authedRequest("GET", "/api/v1/work/mine", null));
    },
    async workCreate(kind, title, body, price, where, whenText) {
      return workPostView(await authedRequest("POST", "/api/v1/work", workCreateRequest(kind, title, body, price, where, whenText)));
    },
    async workTake(id) {
      return workPostView(await authedRequest("POST", `/api/v1/work/${encodeURIComponent(id)}/take`, {}));
    },
    async workClose(id) {
      return authedRequest("POST", `/api/v1/work/${encodeURIComponent(id)}/close`, {});
    },
    async workWithdraw(id) {
      return workPostView(await authedRequest("POST", `/api/v1/work/${encodeURIComponent(id)}/withdraw`, {}));
    },
    async papersList() {
      return papersListView(await authedRequest("GET", "/api/v1/papers", null));
    },
    async housesList() {
      return housesListView(await authedRequest("GET", "/api/v1/houses", null));
    },

    /* Batch B — The Fair (21) */
    async fairStorageOffers() {
      return storageOffersView(await authedRequest("GET", "/api/v1/market/storage/offers", null));
    },
    async fairComputeOffers() {
      return computeOffersView(await authedRequest("GET", "/api/v1/market/compute/offers", null));
    },
    async fairMine() {
      const contracts = await authedRequest("GET", "/api/v1/market/storage/contracts/mine", null);
      const jobs = await authedRequest("GET", "/api/v1/market/compute/jobs/mine", null);
      return fairMineView(contracts, jobs);
    },

    /* Batch B — The Wall (31) */
    async wallShelf(hangMap) {
      return wallView(await authedRequest("GET", "/api/v1/wall", null), hangMap);
    },
    async wallInstall(kitId, hangMap) {
      const answer = await authedRequest("POST", "/api/v1/wall/install", kitRequest(kitId));
      return { installed: ((answer && answer.installed) || []).map(String) };
    },
    async wallRemove(kitId) {
      const answer = await authedRequest("POST", "/api/v1/wall/remove", kitRequest(kitId));
      return { installed: ((answer && answer.installed) || []).map(String) };
    },

    /* Modules Plan Wave 1 — the arrangement (the layout file) */
    async arrangementRead() {
      return arrangementView(await authedRequest("GET", "/api/v1/arrangement", null));
    },
    async arrangementWrite(arrangement) {
      return arrangementView(await authedRequest("POST", "/api/v1/arrangement", arrangementRequest(arrangement)));
    },
    async arrangementReset() {
      return arrangementView(await authedRequest("POST", "/api/v1/arrangement/reset", {}));
    },
    async familyArrangementWrite(child, arrangement) {
      const answer = await authedRequest("POST", "/api/v1/family/arrangement", { child: String(child || ""), arrangement: arrangementRequest(arrangement).arrangement });
      return arrangementView(answer);
    },

    /* Modules Plan Wave 3 — this desk's own copy of the
     * arrangement. The desk's key comes from the injected
     * deviceKey: the session's joined device id when this
     * desk has joined, else this computer's name from the
     * shell bridge. No key, no copy: the desk reads the
     * shared arrangement, exactly as before Wave 3. */
    async arrangementDeskRead() {
      const key = deps.deviceKey ? await deps.deviceKey() : null;
      if (!key) {
        const shared = arrangementView(await authedRequest("GET", "/api/v1/arrangement", null));
        return { key: null, shared, copy: null, effective: shared };
      }
      return deviceArrangementView(await authedRequest("GET", `/api/v1/arrangement?device=${encodeURIComponent(key)}`, null));
    },
    async arrangementDeskMake() {
      const key = deps.deviceKey ? await deps.deviceKey() : null;
      if (!key) throw new Error(ARRANGEMENT_DEVICE_NONAME_WORDS);
      const answer = await authedRequest("POST", "/api/v1/arrangement/device", { device: key, arrangement: defaultArrangement() });
      return deviceArrangementView(answer);
    },
    async arrangementDeskWrite(shared, effective) {
      const key = deps.deviceKey ? await deps.deviceKey() : null;
      if (!key) throw new Error(ARRANGEMENT_DEVICE_NONAME_WORDS);
      const answer = await authedRequest("POST", "/api/v1/arrangement/device", { device: key, arrangement: deviceCopyFromEffective(shared, effective) });
      return deviceArrangementView(answer);
    },
    async arrangementDeskDrop() {
      const key = deps.deviceKey ? await deps.deviceKey() : null;
      if (!key) throw new Error(ARRANGEMENT_DEVICE_NONAME_WORDS);
      return deviceArrangementView(await authedRequest("POST", "/api/v1/arrangement/device/drop", { device: key }));
    },

    /* Modules Plan Wave 2 — the member's own groupings */
    async groupingsRead() {
      return groupingsView(await authedRequest("GET", "/api/v1/groupings", null));
    },
    async groupingsSave(grouping) {
      return groupingsView(await authedRequest("POST", "/api/v1/groupings/save", groupingRequest(grouping)));
    },
    async groupingsRemove(id) {
      return groupingsView(await authedRequest("POST", "/api/v1/groupings/remove", { id: String(id || "") }));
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
  "A message can vanish after an hour, a day, or a week, or stay. No other fuse is lit.";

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

const TALK_VOICE_MIME_WORDS = "A voice note must be an m4a or ogg sound file.";

/** The shapes a voice note may be spoken in — the Core's own
 *  two (core/src/messages.rs voice_note_mime_supported). A
 *  parameter tail ("audio/ogg;codecs=opus") is the same shape
 *  wearing its codec, and reads as supported. */
function talkVoiceMimeSupported(mime) {
  const base = String(mime || "").split(";")[0].trim().toLowerCase();
  return base === "audio/mp4" || base === "audio/ogg";
}

const TALK_INTRO =
  "Words and voice notes, one person at a time.";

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
 *     earned there — the Bank (19) keeps records, it does not
 *     host giving) · Portrait -> 7 PHOTOS (its face also carries
 *     the member's music shelf) · Herald -> 8
 *   Ivy ward -> 11 (videos members upload and watch), and
 *     Aerial stands beside the spaces as its own app (live TV
 *     with the member's own TV login — split out of Ivy)
 *   Files browse -> 32 FILES (#/files; the sync face, how the
 *     files stay in step across machines, is one click inside)
 *   All Apps -> 30 · Kin -> NO space of its own: canon gives
 *     family and people to the Centre (33) — the member's own
 *     business — so Kin stays exactly as reachable as today
 *     (#/kin, the rail, and the Centre's detail line) and is
 *     named there, never forced onto a hexagon.
 */

const SPACES = [
  { n: 1, name: "Talk", line: "Message one person: text, voice notes and calls.", route: "#/talk", face: "Talk" },
  { n: 2, name: "Mail", line: "Your own email inbox at macksie.com.", route: "#/mail", face: "Mail" },
  { n: 3, name: "Melee", line: "Games: Macksie Kart, Macksie Clash, the Arcade and your own game shelf.", route: "#/games", face: "Melee: shelves, Kart and Clash" },
  { n: 4, name: "Lantern", line: "Browse the web and the boards, in your own private browser.", route: "#/know", face: "Lantern: the boards: read a board, speak on it" },
  { n: 5, name: "Gifts", line: "Offer and ask for time, talent and treasure. Standing is earned here.", route: "#/ward/patronage", face: "Patronage: campaigns and support, the Gifts' treasure side", also: [{ name: "Benevolence", route: "#/ward/benevolence", face: "Benevolence: the boards: offers and asks by place" }] },
  { n: 6, name: "Invite", line: "Invite your people in.", route: "#/invite", face: "Invite: your invites: make one, see its state" },
  { n: 7, name: "Photos", line: "Your photos and songs, kept on your own computer.", route: "#/photos", face: "Photos: your photos, albums and grants" },
  { n: 8, name: "Herald", line: "The news from every source you choose, and the Soapbox where people here write.", route: "#/ward/herald", face: "Herald: drafts, publishing and RSS" },
  { n: 9, name: "Library", line: "Free books, sounds and films to read and keep. The Museum is its public face.", route: "#/library", face: "Library: the public shelf of works anyone may read and keep" },
  { n: 10, name: "Tavern", line: "Hang out and talk in chat rooms.", route: "#/ward/tavern", face: "Tavern: chat rooms beside the boards, with screen names, who's here, Rise and pin" },
  { n: 11, name: "Ivy", line: "Videos people here make and share: short, middle and long. Live TV is in Aerial.", route: "#/ward/ivy", face: "Ivy: films, and the videos members share" },
  { n: 12, name: "Plaza", line: "The town square: post, share and talk in the open.", route: "#/ward/plaza", face: "Plaza: topics and sealed work" },
  { n: 13, name: "Table", line: "The Round Table: cases, panels, appeals and the public record of every decision.", route: "#/ward/court", face: "The Court: proposals, voting, appeals" },
  { n: 14, name: "Commons", line: "Read, learn and share what you know.", route: "#/ward/commons", face: "Commons: the forums, free books and the Herald's writing, with one search. Local places and the business directory open from inside it" },
  { n: 15, name: "Shops", line: "Every member's shop, and the news from the shops you follow, newest first.", route: "#/shops", face: "Shops: every open shop, and Pulse" },
  { n: 16, name: "Meetings", line: "Calls and meetings, one to one or many. Never recorded.", route: "#/meetings", face: "Meetings: the rooms, their words, and the lives" },
  { n: 17, name: "Forge", line: "The app store: free, open-source software you can get today.", route: "#/ward/forge", face: "Forge: code and repos" },
  { n: 18, name: "Workbench", line: "The things you make, kept where you can work on them.", route: "#/workbench", face: "Workbench: Work, Papers and Houses" },
  { n: 19, name: "Bank", line: "Your money and standing, shown plainly, and the public treasury.", route: "#/ward/treasury", face: "Treasury: terms and splits; the Bank is its public face" },
  { n: 20, name: "Harp", line: "Listen to music and podcasts.", route: "#/ward/harp", face: "Harp: music and podcasts" },
  { n: 21, name: "Fair", line: "Trade storage and computer time with other members, in the open.", route: "#/fair", face: "Fair: the storage and compute market, and your own part in it" },
  { n: 22, name: "Dù", line: "Your settings, themes, account, devices and invites. Dù looks after you here.", route: "#/du", face: "Dù: settings" },
  { n: 23, name: "Field", line: "A GPS game played outside, on foot.", route: null, note: "The Field is played on foot: it lives in the phone app." },
  { n: 24, name: "Office", line: "Documents, spreadsheets, slides, notes, lists and your calendar.", route: "#/office", face: "Office: documents, sheets, slides, notes, lists, calendar" },
  { n: 25, name: "Beacon", line: "This device on the Macksie network.", route: null, note: "This device's announcing stands in the Core's own evidence on the home page. Pairing and trust live under Kin, at the Centre. No separate desktop face." },
  { n: 26, name: "Wake", line: "Wakes a sleeping device when someone calls.", route: null, note: "The Wake is the phone's ear: a knock, not a room. No desktop face." },
  { n: 27, name: "Sentry", line: "Turn an old phone into a security camera. What it sees stays yours.", route: "#/sentry", face: "Sentry: your cameras, off until you turn them on" },
  { n: 28, name: "Road", line: "Maps and the way home, even with no signal.", route: null, note: "The Road lives in the phone app, where the road is." },
  { n: 29, name: "Meet", line: "Meet someone new: a blurred card becomes a name only when you both say yes.", route: null, note: "Meet stands on the website and in the phone app. No desktop face yet." },
  { n: 30, name: "All Apps", line: "Every app and kit you keep, in one place.", route: "#/apps", face: "All Apps: every app on this computer" },
  { n: 31, name: "Wall", line: "Kits to hang in your spaces: take one, use it, give it back.", route: "#/wall", face: "Wall: your kit shelf: take a kit down, give it back" },
  { n: 32, name: "Files", line: "Your files and folders, named and findable.", route: "#/files", face: "Files: your files, folder by folder, with Sync one click away" },
  { n: 33, name: "Centre", line: "You: your name, your mark, your keys and your devices. The centre is Heaven and Hell.", route: "#/", face: "Your own page: identity, devices, and Kin", centre: true },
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
function resolveSpaces(layout, kitsById, groupingsById) {
  const overrides = (layout && layout.spaces) || {};
  return SPACES.map((space) => {
    if (space.n === 22 || space.n === 33) return { ...space, quiet: false, pinned: false, stackCards: [] };
    const over = overrides[space.n] || overrides[String(space.n)];
    if (!over) return { ...space, quiet: false, pinned: false, stackCards: [{ kind: "home", name: space.name, face: space.face || null, route: space.route || null }] };
    const resolved = { ...space, quiet: !!over.quiet, pinned: !!over.pinned };
    // Wave 2: the space's stack of cards, in the member's
    // order — the hung kit in front when one hangs, the home
    // room behind it, then the member's own groupings in the
    // order they stacked them. Turned by hand only; nothing
    // here rotates, ever. A stacked id whose grouping is gone
    // (or belongs to another space) is skipped, in words on
    // the face — never a broken card.
    const cards = [];
    if (over.kit) {
      const kit = kitsById && (kitsById[over.kit] || kitsById[String(over.kit)]);
      if (kit) cards.push({ kind: "kit", id: String(over.kit), name: String(kit.name || over.kit), route: kit.route != null ? kit.route : space.route, face: kit.face || kit.name || space.face });
    }
    cards.push({ kind: "home", name: space.name, face: space.face || null, route: space.route || null });
    for (const id of Array.isArray(over.stack) ? over.stack : []) {
      const grouping = groupingsById && (groupingsById[id] || groupingsById[String(id)]);
      if (grouping && Number(grouping.space) === space.n) {
        cards.push({ kind: "group", id: String(grouping.id), name: String(grouping.name || grouping.id), items: Array.isArray(grouping.items) ? grouping.items.map(String) : [] });
      }
    }
    resolved.stackCards = cards;
    if (over.kit) {
      const kit = kitsById && (kitsById[over.kit] || kitsById[String(over.kit)]);
      if (kit) {
        // Decided default 1: the hung kit stands in front; the
        // home room stays as the first card of the stack, one
        // hand-flip behind, labelled in words. Nothing rotates
        // on its own, ever.
        resolved.hungKit = { id: String(over.kit), name: String(kit.name || over.kit) };
        resolved.homeRoom = { name: space.name, face: space.face || null, route: space.route || null };
        resolved.route = kit.route != null ? kit.route : space.route;
        resolved.face = kit.face || kit.name || space.face;
      }
      return resolved;
    }
    if (over.route != null) resolved.route = String(over.route);
    if (over.face != null) resolved.face = String(over.face);
    return resolved;
  });
}

/** The kit directory resolveSpaces reads: kit id -> the face
 *  that kit opens. Built from the Wall shelf's kits: a kit
 *  bound to a space opens that space's face; a kit bound
 *  elsewhere (the channels door, the Kart board) opens its
 *  home space's face when it has one, and otherwise keeps the
 *  hung space's own route — the kit's name still stands in
 *  the space, in words. */
function kitDirectory(kits) {
  const byId = {};
  for (const kit of kits || []) {
    if (!kit || !kit.id) continue;
    const home = kit.homeSpace != null ? spaceByNumber(kit.homeSpace) : null;
    byId[String(kit.id)] = {
      id: String(kit.id),
      name: String(kit.name || kit.id),
      route: home ? home.route : null,
      face: home ? home.face : null,
      homeSpace: kit.homeSpace != null ? Number(kit.homeSpace) : null,
    };
  }
  return byId;
}

/* ---------------- the arrangement (Modules Plan Wave 1) ----------------
 *
 * The member's layout file, as the Core's arrangement roads
 * carry it: {version, spaces: {<n>: {kit, quiet, pinned}},
 * devices: {}}. Only spaces that differ from the house set
 * stand in the map. The helpers below are the arrange door's
 * pure heart: shaping, one-space changes, the hang map the
 * Wall shelf renders from, and the pinned row.
 */

const ARRANGEMENT_VERSION = 1;
const ARRANGEMENT_INTRO =
  "Arrange your butterfly: hang a kit from your Wall shelf in a space, quiet the spaces you do not use, and pin your favorites. Your home rooms never go missing: a hung kit stands in front, and the home room stays one flip behind it.";
const ARRANGEMENT_FAMILY_WORDS =
  "A family member's butterfly is arranged by their parent. The family version keeps every kit.";

function defaultArrangement() {
  return { version: ARRANGEMENT_VERSION, spaces: {}, devices: {} };
}

/** Shape a Core answer (or a raw arrangement) into the one
 *  arrangement shape the faces read. Unknown spaces and
 *  malformed entries are dropped, never guessed at. */
function arrangementView(answer) {
  const raw = (answer && answer.arrangement) || answer || {};
  const spaces = {};
  for (const [key, entry] of Object.entries(raw.spaces || {})) {
    const n = Number(key);
    if (!Number.isInteger(n) || n < 1 || n > 33 || !entry || typeof entry !== "object") continue;
    const shaped = {};
    if (entry.kit != null && String(entry.kit) !== "") shaped.kit = String(entry.kit);
    if (entry.quiet) shaped.quiet = true;
    if (entry.pinned) shaped.pinned = true;
    if (Array.isArray(entry.stack)) {
      const stack = entry.stack.map(String).filter((id) => /^[A-Za-z0-9_-]{1,64}$/.test(id));
      if (stack.length > 0) shaped.stack = [...new Set(stack)].slice(0, 10);
    }
    if (Object.keys(shaped).length > 0) spaces[n] = shaped;
  }
  const view = {
    version: Number(raw.version) || ARRANGEMENT_VERSION,
    spaces,
    devices: raw.devices && typeof raw.devices === "object" ? raw.devices : {},
  };
  // The picker marker rides only when it stands - the same
  // skip-when-default discipline as every field above and as
  // the Core serde shape, so an un-picked member keeps the
  // exact Wave 1 file and wire shape.
  if (raw.picked === true) view.picked = true;
  return view;
}

/** The whole-file write body the arrangement road takes. */
function arrangementRequest(arrangement) {
  const view = arrangementView(arrangement);
  return { arrangement: view };
}

/** One space's entry in an arrangement, or the default. */
function arrangementEntry(arrangement, n) {
  const entry = arrangementView(arrangement).spaces[Number(n)] || {};
  const shaped = { kit: entry.kit || null, quiet: !!entry.quiet, pinned: !!entry.pinned };
  if (Array.isArray(entry.stack) && entry.stack.length > 0) shaped.stack = entry.stack.slice();
  return shaped;
}

/** A NEW arrangement with one space's entry set. An entry
 *  that is the house default for the space leaves the map —
 *  the file records only what differs. The input is never
 *  mutated, so the arrange door's undo stack can hold the
 *  earlier arrangements whole. */
function withSpaceEntry(arrangement, n, entry) {
  const next = arrangementView(arrangement);
  const num = Number(n);
  const shaped = {};
  if (entry && entry.kit) shaped.kit = String(entry.kit);
  if (entry && entry.quiet) shaped.quiet = true;
  if (entry && entry.pinned) shaped.pinned = true;
  if (entry && Array.isArray(entry.stack) && entry.stack.length > 0) shaped.stack = entry.stack.map(String);
  if (Object.keys(shaped).length > 0) next.spaces[num] = shaped;
  else delete next.spaces[num];
  return next;
}

/** Where each kit hangs: kit id -> space number. The Wall
 *  shelf renders its `hang` field from this map. */
function hangMapFromArrangement(arrangement) {
  const map = {};
  for (const [key, entry] of Object.entries(arrangementView(arrangement).spaces)) {
    if (entry.kit) map[entry.kit] = Number(key);
  }
  return map;
}

/** The pinned row: the resolved spaces that wear the accent,
 *  in butterfly order. */
function pinnedRow(resolved) {
  return (resolved || []).filter((space) => space.pinned && !space.centre);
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


/* ---------------- Wave 2: groupings, stacks, the picker, one search ----------------
 *
 * Groupings are the member's own named groups inside the
 * three stack spaces: Play collections (3), Photos albums
 * (7), All-Apps groups (30). The Core's groupings roads carry
 * them; the arrangement carries only the stacked order of
 * their ids (resolveSpaces above lays them into stackCards).
 */

const STACK_SPACES = [3, 7, 30];
const GROUPING_KIND_WORDS = { 3: "Play collection", 7: "Photos album", 30: "All-Apps group" };
const GROUPING_INTRO =
  "Your own groupings: a named collection in Play, an album in Photos, a group in All-Apps. Each grouping is one card in its space's stack, flipped by hand, nothing rotates on its own.";

/** One grouping, shaped. Malformed entries are dropped. */
function groupingView(raw) {
  if (!raw || typeof raw !== "object") return null;
  const space = Number(raw.space);
  if (!STACK_SPACES.includes(space)) return null;
  const id = String(raw.id || "");
  if (!/^[A-Za-z0-9_-]{1,64}$/.test(id)) return null;
  return {
    id,
    space,
    name: String(raw.name || id),
    items: Array.isArray(raw.items) ? raw.items.map(String).filter((item) => item.trim() !== "") : [],
  };
}

function groupingsView(answer) {
  const list = ((answer && answer.groupings) || []).map(groupingView).filter(Boolean);
  return { groupings: list };
}

/** The save body the groupings road takes. */
function groupingRequest(grouping) {
  const view = groupingView(grouping) || { id: "", space: 0, name: "", items: [] };
  return { grouping: view };
}

/** A fresh grouping id from a name: slug + a short counter so
 *  two "Favourites" never collide. */
function groupingIdFor(name, existing) {
  const slug = String(name || "grouping").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 40) || "grouping";
  const taken = new Set((existing || []).map((g) => g.id));
  let id = slug;
  let n = 2;
  while (taken.has(id)) { id = `${slug}-${n}`; n += 1; }
  return id;
}

function groupingsForSpace(groupings, n) {
  return (groupings || []).filter((g) => Number(g.space) === Number(n));
}

function groupingsById(groupings) {
  const byId = {};
  for (const g of groupings || []) byId[g.id] = g;
  return byId;
}

/* ---------------- the module picker (Wave 2) ----------------
 *
 * A new member meets the picker ONCE: begin blank and pick
 * your rooms, take the house set in one tap, or arrange later
 * (the house set stands meanwhile). The answer rides in the
 * arrangement file itself as `picked`, so it syncs with the
 * arrangement and can never disagree with a second marker.
 * The fixed frame stands in every outcome: Du (22) and the
 * Centre (33) are never spaces to pick, and the frame rooms
 * (1 Talk, 13 the Table, 31 the Wall, 32 Files) are shown as
 * always standing — begin-blank never quiets them away from
 * a new member's first screen.
 */

const PICKER_FRAME_SPACES = [1, 13, 31, 32];
const PICKER_INTRO =
  "Welcome to your butterfly. Pick the rooms you want standing, or take the house set and rearrange later, nothing here is final, and the Arrange door changes any of it whenever you like.";
const PICKER_FRAME_WORDS =
  "Always standing: Talk, the Table (the house's safety court), the Wall, and Files, and Du's post and the Centre, which are never rooms to pick. They stand on every butterfly.";

/** The picker is owed when the member has never answered it
 *  AND has no arrangement standing — a member who already
 *  arranged (any space entry at all) is never ambushed. */
function pickerNeeded(arrangement) {
  const view = arrangementView(arrangement);
  return view.picked !== true && Object.keys(view.spaces).length === 0;
}

/** "Begin blank": every pickable space quiet except the ones
 *  the member picked; frame spaces and the never-spaces stand
 *  untouched. Carries the picker's answer. */
function pickerBlankArrangement(chosen) {
  const picked = new Set((chosen || []).map(Number));
  const spaces = {};
  for (const space of SPACES) {
    if (space.n === 22 || space.n === 33) continue;
    if (PICKER_FRAME_SPACES.includes(space.n)) continue;
    if (!picked.has(space.n)) spaces[space.n] = { quiet: true };
  }
  return { version: ARRANGEMENT_VERSION, spaces, devices: {}, picked: true };
}

/** "Take the house set" / "Arrange later": the canonical
 *  default, with the picker's answer recorded. */
function pickerHouseArrangement() {
  return { version: ARRANGEMENT_VERSION, spaces: {}, devices: {}, picked: true };
}

/* ---------------- one search (Wave 2) ----------------
 *
 * One box that finds a MODULE (a space or a hung kit), an APP
 * (the launcher's enumeration), a PERSON (the Kin people
 * road), or a FILE (the Files face's roads) by name. Dumb and
 * honest by design: a plain name match, results ALPHABETICAL
 * by name inside each group (the one order, stated here), no
 * ranking brain, no guessing. A source the roads could not
 * answer arrives as that group's `error` and is said in
 * words in that group — never a fake empty. A kind the app
 * does not enumerate is simply not passed in, and not a
 * group at all.
 */

const SEARCH_GROUP_ORDER = ["Modules", "Apps", "People", "Files"];

function searchMatch(name, query) {
  return String(name || "").toLowerCase().includes(query);
}

function unifiedSearch(sources, query) {
  const q = String(query || "").trim().toLowerCase();
  const src = sources || {};
  const groups = [];
  const finish = (kind, items, error) => {
    items.sort((a, b) => a.label.toLowerCase().localeCompare(b.label.toLowerCase()));
    groups.push({ kind, items, error: error || null });
  };
  if (Array.isArray(src.modules) || (src.errors && src.errors.modules)) {
    const items = [];
    if (q) for (const space of src.modules || []) {
      if (searchMatch(space.name, q)) items.push({ label: space.name, detail: `Space ${space.n}: ${space.line || ""}`, route: space.route || null, n: space.n });
      if (space.hungKit && searchMatch(space.hungKit.name, q)) items.push({ label: space.hungKit.name, detail: `A kit hanging in space ${space.n} (${space.name})`, route: space.route || null, n: space.n });
    }
    finish("Modules", items, src.errors && src.errors.modules);
  }
  if (Array.isArray(src.apps) || (src.errors && src.errors.apps)) {
    const items = [];
    if (q) for (const app of src.apps || []) {
      if (searchMatch(app.name, q)) items.push({ label: app.name, detail: "An app on this computer: choose it to open it", path: app.path || null });
    }
    finish("Apps", items, src.errors && src.errors.apps);
  }
  if (Array.isArray(src.people) || (src.errors && src.errors.people)) {
    const items = [];
    if (q) for (const person of src.people || []) {
      if (searchMatch(person.displayName, q) || searchMatch(person.name, q)) items.push({ label: person.displayName || person.name, detail: "A person your house knows: opens Kin", route: "#/kin" });
    }
    finish("People", items, src.errors && src.errors.people);
  }
  if (Array.isArray(src.files) || (src.errors && src.errors.files)) {
    const items = [];
    if (q) for (const file of src.files || []) {
      if (searchMatch(file.name, q)) items.push({ label: file.name, detail: file.isFolder ? "A folder in your Files: opens Files" : "A file in your Files: opens Files", route: "#/files" });
    }
    finish("Files", items, src.errors && src.errors.files);
  }
  groups.sort((a, b) => SEARCH_GROUP_ORDER.indexOf(a.kind) - SEARCH_GROUP_ORDER.indexOf(b.kind));
  return { query: q, groups };
}

/* ---------------- Wave 3: per-device copies ----------------
 *
 * One arrangement on every device by default (founder-
 * approved choice 2); a device may keep its OWN copy, made
 * from the tinker drawer's "This desk" section. The copy
 * records only its differences from the shared arrangement;
 * the Core merges shared-then-device and answers the device
 * view: {arrangement: the effective truth this desk draws,
 * shared: the shared truth, device: {key, copy}}. The
 * hearts below shape that view, say in plain words which
 * truth a desk lives under and which truth the Arrange door
 * is editing, and compute the differences a copy save
 * carries. The grid and home draw the EFFECTIVE arrangement
 * through the same resolveSpaces as ever — a copy changes
 * what stands in the spaces, never how they are drawn.
 */

const ARRANGEMENT_DEVICE_FOLLOW_WORDS =
  "This desk follows your butterfly, the same on every device.";
const ARRANGEMENT_DEVICE_COPY_WORDS =
  "This desk has its own copy of your butterfly.";
const ARRANGEMENT_DEVICE_NONAME_WORDS =
  "This desk cannot be named here, so it cannot keep its own copy.";
const ARRANGEMENT_TRUTH_SHARED_WORDS =
  "You are arranging your butterfly: the same arrangement on every device.";
const ARRANGEMENT_TRUTH_COPY_WORDS =
  "You are arranging this desk's own copy. Your butterfly on your other devices does not change.";
const ARRANGEMENT_DEVICE_MAKE_WORDS = "Give this desk its own copy";
const ARRANGEMENT_DEVICE_DROP_WORDS = "Remove this desk's own copy: use my shared butterfly again";

/** Shape a device-road answer into the desk view the shell
 *  holds: {key, shared, copy, effective}. `copy` is null
 *  when no copy stands; `effective` is what this desk
 *  draws. (The shaped copy drops explicit house-default
 *  override entries, as arrangementView drops every empty
 *  entry — the Core's effective answer already honors
 *  them, and the shell never edits the copy raw.) */
function deviceArrangementView(answer) {
  const raw = answer || {};
  const device = raw.device && typeof raw.device === "object" ? raw.device : {};
  return {
    key: device.key != null ? String(device.key) : null,
    shared: arrangementView(raw.shared || raw.arrangement),
    copy: device.copy ? arrangementView(device.copy) : null,
    effective: arrangementView(raw.arrangement),
  };
}

/** The "This desk" line, in the section's exact words:
 *  which truth this desk lives under. */
function deskStandingWords(view) {
  return view && view.copy ? ARRANGEMENT_DEVICE_COPY_WORDS : ARRANGEMENT_DEVICE_FOLLOW_WORDS;
}

/** The Arrange door's standing line: which truth its acts
 *  are editing, never ambiguous. */
function arrangeTruthWords(view) {
  return view && view.copy ? ARRANGEMENT_TRUTH_COPY_WORDS : ARRANGEMENT_TRUTH_SHARED_WORDS;
}

/** The copy a desk save carries: only the spaces where the
 *  edited (effective) truth differs from the shared truth.
 *  A space the shared arrangement arranged and the edited
 *  truth stands at the house default records an explicit
 *  empty entry — the override the Core's merge honors.
 *  The result is the raw copy shape, empty entries kept on
 *  purpose: it is NOT run through arrangementView, which
 *  would drop the overrides it exists to carry. */
function deviceCopyFromEffective(shared, effective) {
  const sharedView = arrangementView(shared);
  const effectiveView = arrangementView(effective);
  const spaces = {};
  const keys = new Set([...Object.keys(sharedView.spaces), ...Object.keys(effectiveView.spaces)]);
  for (const key of keys) {
    const before = JSON.stringify(arrangementEntry(sharedView, key));
    const after = JSON.stringify(arrangementEntry(effectiveView, key));
    if (before === after) continue;
    const entry = effectiveView.spaces[key];
    spaces[key] = entry ? { ...entry } : {};
  }
  return { version: ARRANGEMENT_VERSION, spaces, devices: {} };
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
    FROZEN_WORDS, ROOMS_PUBLIC_WORDS, ROOMS_FAMILY_WORDS, WALL_FAMILY_WORDS, COMMONS_FAMILY_WORDS, ROOMS_INTRO, MEETINGS_JOIN_WORDS, FAIR_SEALED_WORDS, boardsListView, boardReadView, boardPostView, boardPostRequest, FIRST_COMMENT_WORDS, firstCommentView, firstCommentRequest, inviteStandingView, inviteRequest, inviteIssueView, WAITING_WORDS, WAITING_EMPTY_WORDS, waitingView, roomsListView, roomView, roomJoinRequest, roomPostRequest, roomMarkRequest, roomPinRequest, roomOpenRequest, placesTreeView, placeRoomView, directoryCoverageView, commonsDateWords, commonsCountWords, kitSourceWords, KIT_SOURCE_HONESTY, PAYMENT_WORDS, centreCountWords, meetingsMediaView, wakeStatusView, publicShelfView, aerialChannelsView, aerialGuideView, businessListView, businessPageView, shopsListView, shopView, pulseView, meetingsListView, meetingRoomView, livesListView, liveView, meetingCreateRequest, workListView, workMineView, workCreateRequest, papersListView, housesListView, storageOffersView, computeOffersView, fairMineView, wallView, kitView, kitRequest, kitDirectory, ARRANGEMENT_VERSION, ARRANGEMENT_INTRO, ARRANGEMENT_FAMILY_WORDS, defaultArrangement, arrangementView, arrangementRequest, arrangementEntry, withSpaceEntry, hangMapFromArrangement, pinnedRow,
    FROZEN_WORDS, ROOMS_PUBLIC_WORDS, ROOMS_FAMILY_WORDS, WALL_FAMILY_WORDS, COMMONS_FAMILY_WORDS, ROOMS_INTRO, MEETINGS_JOIN_WORDS, FAIR_SEALED_WORDS, boardsListView, boardReadView, boardPostView, boardPostRequest, FIRST_COMMENT_WORDS, firstCommentView, firstCommentRequest, inviteStandingView, inviteRequest, inviteIssueView, WAITING_WORDS, WAITING_EMPTY_WORDS, waitingView, roomsListView, roomView, roomJoinRequest, roomPostRequest, roomMarkRequest, roomPinRequest, roomOpenRequest, placesTreeView, placeRoomView, directoryCoverageView, commonsDateWords, commonsCountWords, kitSourceWords, KIT_SOURCE_HONESTY, PAYMENT_WORDS, centreCountWords, meetingsMediaView, wakeStatusView, publicShelfView, aerialChannelsView, aerialGuideView, businessListView, businessPageView, shopsListView, shopView, pulseView, meetingsListView, meetingRoomView, livesListView, liveView, meetingCreateRequest, workListView, workMineView, workCreateRequest, papersListView, housesListView, storageOffersView, computeOffersView, fairMineView, wallView, kitView, kitRequest, kitDirectory, ARRANGEMENT_VERSION, ARRANGEMENT_INTRO, ARRANGEMENT_FAMILY_WORDS, defaultArrangement, arrangementView, arrangementRequest, arrangementEntry, withSpaceEntry, hangMapFromArrangement, pinnedRow,
    FROZEN_WORDS, ROOMS_PUBLIC_WORDS, ROOMS_FAMILY_WORDS, WALL_FAMILY_WORDS, COMMONS_FAMILY_WORDS, ROOMS_INTRO, MEETINGS_JOIN_WORDS, FAIR_SEALED_WORDS, boardsListView, boardReadView, boardPostView, boardPostRequest, FIRST_COMMENT_WORDS, firstCommentView, firstCommentRequest, inviteStandingView, inviteRequest, inviteIssueView, WAITING_WORDS, WAITING_EMPTY_WORDS, waitingView, roomsListView, roomView, roomJoinRequest, roomPostRequest, roomMarkRequest, roomPinRequest, roomOpenRequest, placesTreeView, placeRoomView, directoryCoverageView, commonsDateWords, commonsCountWords, kitSourceWords, KIT_SOURCE_HONESTY, PAYMENT_WORDS, centreCountWords, meetingsMediaView, wakeStatusView, publicShelfView, aerialChannelsView, aerialGuideView, businessListView, businessPageView, shopsListView, shopView, pulseView, meetingsListView, meetingRoomView, livesListView, liveView, meetingCreateRequest, workListView, workMineView, workCreateRequest, papersListView, housesListView, storageOffersView, computeOffersView, fairMineView, wallView, kitView, kitRequest, kitDirectory, ARRANGEMENT_VERSION, ARRANGEMENT_INTRO, ARRANGEMENT_FAMILY_WORDS, defaultArrangement, arrangementView, arrangementRequest, arrangementEntry, withSpaceEntry, hangMapFromArrangement, pinnedRow,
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
    FROZEN_WORDS, ROOMS_PUBLIC_WORDS, ROOMS_FAMILY_WORDS, WALL_FAMILY_WORDS, COMMONS_FAMILY_WORDS, ROOMS_INTRO, MEETINGS_JOIN_WORDS, FAIR_SEALED_WORDS, boardsListView, boardReadView, boardPostView, boardPostRequest, FIRST_COMMENT_WORDS, firstCommentView, firstCommentRequest, inviteStandingView, inviteRequest, inviteIssueView, WAITING_WORDS, WAITING_EMPTY_WORDS, waitingView, roomsListView, roomView, roomJoinRequest, roomPostRequest, roomMarkRequest, roomPinRequest, roomOpenRequest, placesTreeView, placeRoomView, directoryCoverageView, commonsDateWords, commonsCountWords, kitSourceWords, KIT_SOURCE_HONESTY, PAYMENT_WORDS, centreCountWords, meetingsMediaView, wakeStatusView, publicShelfView, aerialChannelsView, aerialGuideView, businessListView, businessPageView, shopsListView, shopView, pulseView, meetingsListView, meetingRoomView, livesListView, liveView, meetingCreateRequest, workListView, workMineView, workCreateRequest, papersListView, housesListView, storageOffersView, computeOffersView, fairMineView, wallView, kitView, kitRequest, kitDirectory, ARRANGEMENT_VERSION, ARRANGEMENT_INTRO, ARRANGEMENT_FAMILY_WORDS, defaultArrangement, arrangementView, arrangementRequest, arrangementEntry, withSpaceEntry, hangMapFromArrangement, pinnedRow,
    FROZEN_WORDS, ROOMS_PUBLIC_WORDS, ROOMS_FAMILY_WORDS, WALL_FAMILY_WORDS, COMMONS_FAMILY_WORDS, ROOMS_INTRO, MEETINGS_JOIN_WORDS, FAIR_SEALED_WORDS, boardsListView, boardReadView, boardPostView, boardPostRequest, FIRST_COMMENT_WORDS, firstCommentView, firstCommentRequest, inviteStandingView, inviteRequest, inviteIssueView, WAITING_WORDS, WAITING_EMPTY_WORDS, waitingView, roomsListView, roomView, roomJoinRequest, roomPostRequest, roomMarkRequest, roomPinRequest, roomOpenRequest, placesTreeView, placeRoomView, directoryCoverageView, commonsDateWords, commonsCountWords, kitSourceWords, KIT_SOURCE_HONESTY, PAYMENT_WORDS, centreCountWords, meetingsMediaView, wakeStatusView, publicShelfView, aerialChannelsView, aerialGuideView, businessListView, businessPageView, shopsListView, shopView, pulseView, meetingsListView, meetingRoomView, livesListView, liveView, meetingCreateRequest, workListView, workMineView, workCreateRequest, papersListView, housesListView, storageOffersView, computeOffersView, fairMineView, wallView, kitView, kitRequest, kitDirectory, ARRANGEMENT_VERSION, ARRANGEMENT_INTRO, ARRANGEMENT_FAMILY_WORDS, defaultArrangement, arrangementView, arrangementRequest, arrangementEntry, withSpaceEntry, hangMapFromArrangement, pinnedRow,
    SPACES, spaceByNumber, resolveSpaces, spacesSearch,
    MAIL_UNSET_WORDS, MAIL_CONTACT_WORDS, MAIL_FROZEN_WORDS, MAIL_SENT_WORDS, MAIL_INTRO,
    mailSummaryView, mailInboxView, mailLetterView, mailSendRequest,
    mailReplyAddress, mailReplySubject, mailDateWords,
  };
}

/* Wave 2 exports, assigned onto the standing export surfaces
 * so the Wave 1 lists above stay untouched. */
if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    STACK_SPACES, GROUPING_KIND_WORDS, GROUPING_INTRO, groupingView, groupingsView, groupingRequest, groupingIdFor, groupingsForSpace, groupingsById,
    PICKER_FRAME_SPACES, PICKER_INTRO, PICKER_FRAME_WORDS, pickerNeeded, pickerBlankArrangement, pickerHouseArrangement,
    SEARCH_GROUP_ORDER, unifiedSearch,
    BENEVOLENCE_INTRO, benevolenceBoardsView, benevolenceBoardView, benevolenceCardView,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    STACK_SPACES, GROUPING_KIND_WORDS, GROUPING_INTRO, groupingView, groupingsView, groupingRequest, groupingIdFor, groupingsForSpace, groupingsById,
    PICKER_FRAME_SPACES, PICKER_INTRO, PICKER_FRAME_WORDS, pickerNeeded, pickerBlankArrangement, pickerHouseArrangement,
    SEARCH_GROUP_ORDER, unifiedSearch,
    BENEVOLENCE_INTRO, benevolenceBoardsView, benevolenceBoardView, benevolenceCardView,
  });
}

/* Wave 3 exports, assigned the same way. */
if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    ARRANGEMENT_DEVICE_FOLLOW_WORDS, ARRANGEMENT_DEVICE_COPY_WORDS, ARRANGEMENT_DEVICE_NONAME_WORDS,
    ARRANGEMENT_TRUTH_SHARED_WORDS, ARRANGEMENT_TRUTH_COPY_WORDS,
    ARRANGEMENT_DEVICE_MAKE_WORDS, ARRANGEMENT_DEVICE_DROP_WORDS,
    deviceArrangementView, deskStandingWords, arrangeTruthWords, deviceCopyFromEffective,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    ARRANGEMENT_DEVICE_FOLLOW_WORDS, ARRANGEMENT_DEVICE_COPY_WORDS, ARRANGEMENT_DEVICE_NONAME_WORDS,
    ARRANGEMENT_TRUTH_SHARED_WORDS, ARRANGEMENT_TRUTH_COPY_WORDS,
    ARRANGEMENT_DEVICE_MAKE_WORDS, ARRANGEMENT_DEVICE_DROP_WORDS,
    deviceArrangementView, deskStandingWords, arrangeTruthWords, deviceCopyFromEffective,
  });
}

/* ---------------- the butterfly lattice + the framed wards ----------------
 * FOUNDER FEEDBACK FIX (2026-12-01 ~21:04): "the exit and minimize
 * buttons are gone and where is the butterfly grid? i want it to
 * match the website."
 *
 * Two pure shapings live here so the shell and the tests share them:
 *
 * 1. THE LATTICE. The desktop home draws the SAME butterfly the
 *    website porch draws — the canonical geometry from the porch's
 *    own code (macksie-entrance public/index.html): 32 flat-top
 *    hexagons, 4 rows of 8 columns, wings of 16 around the centre
 *    circle (the 33rd space), numbering column-major per wing,
 *    mirror-symmetric:
 *      left  (WHAT WAS):     01-04 · 05-08 · 09-12 · 13-16
 *      right (WHAT MAY BE):  29-32 · 25-28 · 21-24 · 17-20
 *    butterflyCells() joins that geometry to resolveSpaces()'s
 *    resolved table, so a member's arrangement (quiet, pinned, a
 *    hung kit) draws on the lattice exactly as it drew on the card
 *    grid — the renderer never re-decides anything.
 *
 * 2. THE FRAMED WARDS. Twelve wards are served by the house's
 *    React rooms (dist/ui). The shell used to navigate the WHOLE
 *    window to /ui/index.html for them — leaving the frameless
 *    window with no Crown, no window controls, and no way back:
 *    the trap the founder met. Those rooms now stand in a frame
 *    INSIDE the shell page (renderWardFrame in app.js), under the
 *    Crown that never leaves. integratedWardSlug() is the one
 *    decision both the shell and the tests read. */

const BUTTERFLY_VIEWBOX = "0 0 880 560";
const BUTTERFLY_CENTRE = { n: 33, x: 440, y: 286, r: 57 };
const BUTTERFLY_COLNUMS = [
  [1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16],
  [29, 30, 31, 32], [25, 26, 27, 28], [21, 22, 23, 24], [17, 18, 19, 20],
];
const BUTTERFLY_PHASES = [0, 1, 0, 1, 1, 0, 1, 0];
const BUTTERFLY_SHAPE = [30, 4, 0, 18, 18, 0, 4, 30];

/* THE BUTTERFLY IS 16 (founder 2026-12-18: "33 is too many... lets make
 * it 16"): four wings of four apps, and the Centre as the body (Heaven and
 * Hell: moderation, the Round Table, you). Each hex opens its main space;
 * the old spaces it folds in stay on their own routes, so every link and
 * arrangement keeps working. docs/APPS-PLAN.md has the table.
 * Wings: 0 upper left (talking), 1 upper right (watching, listening),
 * 2 lower left (your stuff), 3 lower right (play, money). */
const HOME16 = [
  // The Court: people
  { wing: 0, n: 1, name: "Talk", title: "The Great Hall", line: "Messages, calls, rooms and your macksie.com email, in one place. Your phone number lives here too.", folds: [2, 10, 16] },
  { wing: 0, n: 12, name: "Plaza", title: "The Village Green", line: "The social feed. Post to everyone, your Kin or a circle, and go live.", folds: [14, 29] },
  { wing: 0, n: 15, name: "Market", title: "The Faire", line: "Shops, gifts, trades, and the Faire shop.", folds: [5, 21] },
  { wing: 0, n: 22, name: "Dù", title: "The Fairy's Glade", line: "Your settings: themes, language, account, devices, cameras, kids and teens, and invites.", folds: [6, 25, 26, 27] },
  // The Gallery: watching, listening, reading
  { wing: 1, n: 11, name: "Ivy", title: "The Pageant", line: "Videos: Glimpses, Tales and Sagas, and live.", folds: [] },
  { wing: 1, n: 20, name: "Harp", title: "The Minstrels' Gallery", line: "Your music, every podcast, and the shows you make.", folds: [] },
  { wing: 1, n: 8, name: "Herald", title: "The Town Crier", line: "The news from every source you choose, and the Soapbox.", folds: [] },
  { wing: 1, n: 9, name: "Library", title: "The Scriptorium", line: "Free books, sounds and films to read and keep.", folds: [31] },
  // The Keep: your things
  { wing: 2, n: 7, name: "Photos", title: "The Portrait Hall", line: "Your photos and albums, kept at home.", folds: [] },
  { wing: 2, n: 32, name: "Vault", title: "The Strongroom", line: "Your files and your passwords, kept at home and synced to your devices.", folds: [] },
  { wing: 2, n: 18, name: "Studio", title: "The Workshop", line: "Edit video and sound, add filters, and keep your work.", folds: [], route: "#/ward/studio" },
  { wing: 2, n: 24, name: "Office", title: "The Chancery", line: "Documents, spreadsheets, slides, notes, lists and your calendar. Opens Word, Excel and PowerPoint files.", folds: [] },
  // The Lists: play, money, tools
  { wing: 3, n: 3, name: "Melee", title: "The Tiltyard", line: "Games: your shelf, the Arcade, and games outside.", folds: [23] },
  { wing: 3, n: 19, name: "Bank", title: "The Treasury", line: "Tips, credits, Bitcoin, and your Score.", folds: [] },
  { wing: 3, n: 17, name: "Forge", title: "The Smithy", line: "Get apps and games, and build your own.", folds: [30] },
  { wing: 3, n: 4, name: "Lantern", title: "The Lantern Road", line: "Find your way: the web, search, maps and directions.", folds: [28], route: "#/lantern" },
];
/** The four wings' Round Table names. */
const HOME16_WINGS = ["The Court", "The Gallery", "The Keep", "The Lists"];

/** The 16 laid out: each wing a 2 by 2 honeycomb, the inner column
 *  dropped half a hex, upper wings flaring up and lower wings down. */
function butterfly16Layout() {
  const R = 54;
  const H = Math.sqrt(3) * R;
  const cx = 440;
  const outerX = 246;
  const innerX = outerX + 1.5 * R;
  const rowY = [120, 120 + H, 340, 340 + H];
  const cells = HOME16.map((app, i) => {
    const slot = i % 4;
    const right = app.wing === 1 || app.wing === 3;
    const lower = app.wing >= 2;
    const inner = slot % 2 === 1;
    const row = (lower ? 2 : 0) + (slot >= 2 ? 1 : 0);
    const x0 = inner ? innerX : outerX;
    const x = right ? cx * 2 - x0 : x0;
    const y = rowY[row] + (inner ? H / 2 : 0);
    return { ...app, x, y, points: butterflyHexPoints(x, y, R) };
  });
  return { viewBox: BUTTERFLY_VIEWBOX, centre: { ...BUTTERFLY_CENTRE }, cells };
}

/** The 16, dressed with each main space's route and quiet/pinned marks. */
function butterfly16Cells(spaces) {
  const layout = butterfly16Layout();
  const byNumber = new Map((spaces || []).map((space) => [space.n, space]));
  const cells = layout.cells.map((cell) => {
    const space = byNumber.get(cell.n) || spaceByNumber(cell.n) || {};
    return {
      ...cell,
      // A home app may open its own room rather than its old space's
      // (Studio is not the work board; Lantern is the browser, not the boards).
      route: cell.route || space.route || null,
      door: !!(cell.route || space.route),
      quiet: !!space.quiet,
      pinned: !!space.pinned,
      hungKitName: space.hungKit ? space.hungKit.name : null,
    };
  });
  const centreSpace = byNumber.get(33) || spaceByNumber(33) || { n: 33, name: "", line: "" };
  return { viewBox: layout.viewBox, cells, centre: { ...layout.centre, name: centreSpace.name, line: centreSpace.line || "" } };
}

/* THE LAPIS BUTTERFLY (founder 2026-12-21: "Make everything maxi revolve
 * around that butterfly you just made"; lane UI-Overhaul 2026-12-22).
 * The same sixteen, drawn as the lapis reference: two wings of eight hex
 * tiles, each wing a fore lobe of four over a hind lobe of four, meeting
 * at the dark centre disc where the lapis butterfly mark rests. Tiles sit
 * edge to edge on one honeycomb per lobe, so they read as cut stone. A
 * wide layout for windows and a portrait layout for phones; both are pure
 * so the shell, the website kit and the tests share one geometry. */
function lapisHexVertices(cx, cy, r, rot) {
  const out = [];
  for (let i = 0; i < 6; i++) {
    const a = (Math.PI / 3) * i + (rot || 0);
    out.push([cx + r * Math.cos(a), cy + r * Math.sin(a)]);
  }
  return out;
}
function lapisHexPoints(cx, cy, r, rot) {
  return lapisHexVertices(cx, cy, r, rot).map(([x, y]) => `${x.toFixed(2)},${y.toFixed(2)}`).join(" ");
}

function lapisWingPath(points, pad, round) {
  // Convex hull (monotone chain), pushed out from the lobe's middle by
  // pad, then drawn as a closed Catmull-Rom curve: a smooth wing edge.
  const pts = points.slice().sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const cross = (o, a, b) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const lower = [];
  for (const p of pts) { while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], p) <= 0) lower.pop(); lower.push(p); }
  const upper = [];
  for (let i = pts.length - 1; i >= 0; i--) { const p = pts[i]; while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], p) <= 0) upper.pop(); upper.push(p); }
  const hull = lower.slice(0, -1).concat(upper.slice(0, -1));
  const mx = hull.reduce((s, p) => s + p[0], 0) / hull.length;
  const my = hull.reduce((s, p) => s + p[1], 0) / hull.length;
  let ring = hull.map(([x, y]) => { const d = Math.hypot(x - mx, y - my) || 1; return [x + ((x - mx) / d) * pad, y + ((y - my) / d) * pad]; });
  ring = ring.filter((p, i) => { const q = ring[(i + ring.length - 1) % ring.length]; return Math.hypot(p[0] - q[0], p[1] - q[1]) > round; });
  const n = ring.length;
  const at = (i) => ring[(i + n) % n];
  const f = (v) => v.toFixed(1);
  let d = `M${f(at(0)[0])} ${f(at(0)[1])}`;
  for (let i = 0; i < n; i++) {
    const p0 = at(i - 1), p1 = at(i), p2 = at(i + 1), p3 = at(i + 2);
    d += `C${f(p1[0] + (p2[0] - p0[0]) / 6)} ${f(p1[1] + (p2[1] - p0[1]) / 6)} ${f(p2[0] - (p3[0] - p1[0]) / 6)} ${f(p2[1] - (p3[1] - p1[1]) / 6)} ${f(p2[0])} ${f(p2[1])}`;
  }
  return `${d}Z`;
}

function lapisHomeLayout(narrow) {
  // tilt: each lobe turns as one piece around its innermost tile, so the
  // fore wings lift up and out and the hind wings fall down and out.
  const g = narrow
    ? { R: 40, cx: 200, cy: 320, r: 34, inner: 136, gap: 6, Yf: 266, pad: 15, antenna: 66, fore: 9, hind: -11, round: 10 }
    : { R: 56, cx: 500, cy: 300, r: 64, inner: 368, gap: 12, Yf: 238, pad: 24, antenna: 124, fore: 20, hind: -17, round: 14 };
  const H = Math.sqrt(3) * g.R;
  const col = (k) => g.inner - 1.5 * g.R * k;
  const foreY = (k, j) => g.Yf + j * H - (k % 2) * (H / 2);
  // Each lobe's four tiles in reading order (outer tip first), before the tilt.
  const fore = narrow
    ? [[1, -1], [0, -1], [1, 0], [0, 0]].map(([k, j]) => [col(k), foreY(k, j)])
    : [[2, -1], [1, 0], [2, 0], [0, 0]].map(([k, j]) => [col(k), foreY(k, j)]);
  const mirrorY = 2 * g.cy + g.gap;
  const hind = narrow
    ? [fore[3], fore[2], fore[1], fore[0]].map(([x, y]) => [x, mirrorY - y])
    : [[2, 0], [0, 0], [1, 0], [2, -1]].map(([k, j]) => [col(k), mirrorY - foreY(k, j)]);
  const turn = (cells, pivot, deg) => {
    const a = (deg * Math.PI) / 180;
    const c = Math.cos(a), sn = Math.sin(a);
    return cells.map(([x, y]) => [pivot[0] + (x - pivot[0]) * c - (y - pivot[1]) * sn, pivot[1] + (x - pivot[0]) * sn + (y - pivot[1]) * c]);
  };
  const forePivot = narrow ? fore[3] : fore[3];
  const hindPivot = narrow ? hind[0] : hind[1];
  const left = {
    0: { cells: turn(fore, forePivot, g.fore), rot: (g.fore * Math.PI) / 180 },
    2: { cells: turn(hind, hindPivot, g.hind), rot: (g.hind * Math.PI) / 180 },
  };
  const slotOf = new Map();
  const cells = HOME16.map((app) => {
    const right = app.wing === 1 || app.wing === 3;
    const lobe = app.wing >= 2 ? 2 : 0;
    const slot = slotOf.get(app.wing) || 0;
    slotOf.set(app.wing, slot + 1);
    const [lx, y] = left[lobe].cells[slot];
    const x = right ? 2 * g.cx - lx : lx;
    const verts = lapisHexVertices(lx, y, g.R, left[lobe].rot).map(([vx, vy]) => [right ? 2 * g.cx - vx : vx, vy]);
    return {
      ...app, x, y, lobe: lobe === 0 ? "fore" : "hind", side: right ? "right" : "left",
      points: verts.map(([vx, vy]) => `${vx.toFixed(2)},${vy.toFixed(2)}`).join(" "), verts,
    };
  });
  const wings = [];
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const side of ["left", "right"]) {
    for (const lobe of ["fore", "hind"]) {
      const group = cells.filter((c) => c.side === side && c.lobe === lobe);
      const pts = [];
      for (const c of group) pts.push(...c.verts);
      const sx = side === "left" ? -1 : 1;
      const sy = lobe === "fore" ? -1 : 1;
      pts.push([g.cx + sx * g.r * 0.5, g.cy + sy * g.r * 0.5]); // the wing root, at the body
      wings.push({ side, lobe, d: lapisWingPath(pts, g.pad, g.round) });
      for (const [x, y] of pts) { minX = Math.min(minX, x); maxX = Math.max(maxX, x); minY = Math.min(minY, y); maxY = Math.max(maxY, y); }
    }
  }
  const a = g.antenna;
  const top = g.cy - g.r;
  const antennae = [-1, 1].map((s) => `M${g.cx + s * 6} ${top + 2}C${g.cx + s * 10} ${top - a * 0.45} ${g.cx + s * a * 0.32} ${top - a * 0.8} ${g.cx + s * a * 0.42} ${top - a}`);
  minY = Math.min(minY, top - a);
  const m = g.pad + 6;
  const viewBox = [minX - m, minY - m, maxX - minX + 2 * m, maxY - minY + 2 * m].map((v) => Math.round(v)).join(" ");
  for (const c of cells) delete c.verts;
  return { viewBox, hexRadius: g.R, centre: { n: 33, x: g.cx, y: g.cy, r: g.r }, cells, wings, antennae, narrow: !!narrow };
}

/** The lapis layout dressed like butterfly16Cells: routes, doors, marks. */
function lapisHomeCells(spaces, narrow) {
  const layout = lapisHomeLayout(narrow);
  const dressed = butterfly16Cells(spaces);
  const byN = new Map(dressed.cells.map((c) => [c.n, c]));
  return {
    ...layout,
    cells: layout.cells.map((cell) => ({ ...byN.get(cell.n), ...cell, route: byN.get(cell.n).route, door: byN.get(cell.n).door })),
    centre: { ...layout.centre, name: dressed.centre.name, line: dressed.centre.line },
  };
}

/** The home app a space now lives in (its hex in the 16), or null. */
function home16For(n) {
  return HOME16.find((app) => app.n === n || app.folds.includes(n)) || null;
}

/* THE GRID IS 33 (founder ruling 2026-12-14): thirty-two wing spaces and
 * the Centre. Tally (polls) and Proof (fact-checking) are apps attached to
 * the Plaza — they stay live on their own routes, listed in the rail and
 * linked from the Plaza — and are NOT grid spaces 34 and 35. */
const ATTACHED_APPS = [
  { name: "Tally", line: "Ask a question, let people vote, watch the count together.", route: "#/tally" },
  { name: "Proof", line: "People bring claims here. Together we find the proof and stamp the answer.", route: "#/proof" },
];

function butterflyHexPoints(cx, cy, radius) {
  const S = radius || 40; // hex radius, centre to vertex — the porch's own
  const points = [];
  for (let k = 0; k < 6; k++) {
    const a = (Math.PI / 3) * k;
    points.push(`${(cx + S * Math.cos(a)).toFixed(1)},${(cy + S * Math.sin(a)).toFixed(1)}`);
  }
  return points.join(" ");
}

/** The lattice's bare geometry: every hexagon's centre and points,
 *  in canonical space order 1..32, plus the centre circle. */
function butterflyLayout() {
  const HH = Math.sqrt(3) * 40;
  const colCX = (i) => 30 + i * 76 + 40 + (i >= 4 ? 208 : 0);
  const hexCY = (i, r) => 128 + BUTTERFLY_PHASES[i] * (HH / 2) + BUTTERFLY_SHAPE[i] + r * HH + HH / 2;
  const byNumber = new Map();
  for (let i = 0; i < 8; i++) {
    for (let r = 0; r < 4; r++) {
      const x = colCX(i);
      const y = hexCY(i, r);
      byNumber.set(BUTTERFLY_COLNUMS[i][r], { n: BUTTERFLY_COLNUMS[i][r], x, y, points: butterflyHexPoints(x, y) });
    }
  }
  return {
    viewBox: BUTTERFLY_VIEWBOX,
    centre: { ...BUTTERFLY_CENTRE },
    cells: [...byNumber.values()].sort((a, b) => a.n - b.n),
  };
}

/** A space's name in words, split over two lines the porch's way:
 *  the split that keeps the two lines closest in length. */
function splitSpaceName(name) {
  const words = String(name || "").toUpperCase().split(" ");
  if (words.length === 1) return [words[0], ""];
  let best = 1;
  let bestDiff = Infinity;
  for (let i = 1; i < words.length; i++) {
    const a = words.slice(0, i).join(" ").length;
    const b = words.slice(i).join(" ").length;
    if (Math.abs(a - b) < bestDiff) { bestDiff = Math.abs(a - b); best = i; }
  }
  return [words.slice(0, best).join(" "), words.slice(best).join(" ")];
}

/** The name's size on a cell, by its longest line — the porch's own
 *  steps, so the words fit the hexagon the same way on both surfaces. */
function spaceNameSize(nameLines) {
  const longest = Math.max((nameLines[0] || "").length, (nameLines[1] || "").length);
  return longest <= 7 ? 10.5 : longest <= 10 ? 9 : longest <= 13 ? 8 : 7.2;
}

/** The lattice, dressed: the resolved spaces (resolveSpaces' output)
 *  laid onto the canonical geometry. A cell is a door exactly when
 *  its space has a route; quiet, pinned and a hung kit ride along
 *  in words. The centre (33) comes back as the circle, never a cell. */
function butterflyCells(spaces) {
  const layout = butterflyLayout();
  const byNumber = new Map((spaces || []).map((space) => [space.n, space]));
  const cells = layout.cells.map((cell) => {
    const space = byNumber.get(cell.n) || spaceByNumber(cell.n) || { n: cell.n, name: "", line: "" };
    const nameLines = splitSpaceName(space.name);
    return {
      ...cell,
      name: space.name,
      nameLines,
      nameSize: spaceNameSize(nameLines),
      line: space.line || "",
      route: space.route || null,
      door: !!space.route,
      quiet: !!space.quiet,
      pinned: !!space.pinned,
      hungKitName: space.hungKit ? space.hungKit.name : null,
    };
  });
  const centreSpace = byNumber.get(33) || spaceByNumber(33) || { n: 33, name: "", line: "" };
  return {
    viewBox: layout.viewBox,
    cells,
    centre: { ...layout.centre, name: centreSpace.name, line: centreSpace.line || "" },
  };
}

const INTEGRATED_WARDS = [
  "patronage", "herald", "chronicle", "court", "forge", "treasury",
  "sanctuary", "sentinel", "plaza", "harp", "tavern", "ivy", "melee", "notes", "calls", "passwords", "texts", "teddy", "docs", "sheets", "slides", "studio", "commons",
];

/** The slug when a shell route names one of the framed (React-room)
 *  wards, else null. The shell frames these rooms; it never hands
 *  one the whole window again. */
function integratedWardSlug(route) {
  if (typeof route !== "string" || !route.startsWith("ward/")) return null;
  const slug = route.slice("ward/".length);
  return INTEGRATED_WARDS.includes(slug) ? slug : null;
}

/** Where a framed ward's room stands. */
function wardFrameSrc(slug) {
  return `/ui/index.html#/${slug}`;
}

if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    BUTTERFLY_VIEWBOX, BUTTERFLY_CENTRE, BUTTERFLY_COLNUMS, ATTACHED_APPS,
    butterflyHexPoints, butterflyLayout, splitSpaceName, spaceNameSize, butterflyCells, HOME16, HOME16_WINGS, butterfly16Layout, butterfly16Cells, home16For, lapisHexPoints, lapisHomeLayout, lapisHomeCells,
    INTEGRATED_WARDS, integratedWardSlug, wardFrameSrc,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    BUTTERFLY_VIEWBOX, BUTTERFLY_CENTRE, BUTTERFLY_COLNUMS, ATTACHED_APPS,
    butterflyHexPoints, butterflyLayout, splitSpaceName, spaceNameSize, butterflyCells, HOME16, HOME16_WINGS, butterfly16Layout, butterfly16Cells, home16For, lapisHexPoints, lapisHomeLayout, lapisHomeCells,
    INTEGRATED_WARDS, integratedWardSlug, wardFrameSrc,
  });
}

/* Music shelf exports, assigned onto the standing export
 * surfaces so the lists above stay untouched (the Wave 2
 * pattern). */
if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    MUSIC_PLAYABLE_EXTENSIONS, MUSIC_WMA_WORDS, musicExtension, musicTrackView, libraryMusicView,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    MUSIC_PLAYABLE_EXTENSIONS, MUSIC_WMA_WORDS, musicExtension, musicTrackView, libraryMusicView,
  });
}

/* Plaza wall exports, assigned onto the standing export
 * surfaces so the lists above stay untouched (the Wave 2 /
 * Music pattern). */
if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    PLAZA_INTRO, PLAZA_EMPTY_WORDS, PLAZA_UNSTRIPPABLE_WORDS, PLAZA_PUBLISHED_BADGE,
    plazaPublishRequest, plazaUnpublishRequest, plazaEntryView, plazaWallView,
    plazaBytesPath, plazaPublishedForPath, plazaPhotoStanding,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    PLAZA_INTRO, PLAZA_EMPTY_WORDS, PLAZA_UNSTRIPPABLE_WORDS, PLAZA_PUBLISHED_BADGE,
    plazaPublishRequest, plazaUnpublishRequest, plazaEntryView, plazaWallView,
    plazaBytesPath, plazaPublishedForPath, plazaPhotoStanding,
  });
}

/* The load gate (stability sweep, 2026-12-02): every data face's
 * bind tail asks this heart before firing its first load. A load
 * fires freely while nothing has failed; while a load is in
 * flight or the data already stands, it never fires; and after
 * a failure it stays shut for one quiet beat (LOAD_RETRY_MS),
 * then allows exactly one retry, which re-latches the gate if
 * it fails again. Before this heart stood here, a bind tail
 * re-fired its load the moment a failed load repainted — and a
 * load that fails without a network trip (a signed-out member,
 * a Core refusal) spun that repaint into a loop that froze the
 * whole window. The gate owns two fields on the face's own
 * state: `failed` (already standing) and `retryAt`. */
const LOAD_RETRY_MS = 5000;

function loadGate(state, hasData, nowMs) {
  if (!state || hasData || state.loading) return false;
  if (!state.failed) return true;
  const now = Number(nowMs) || 0;
  if (!state.retryAt) { state.retryAt = now + LOAD_RETRY_MS; return false; }
  if (now < state.retryAt) return false;
  state.failed = false;
  state.retryAt = 0;
  return true;
}

if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    LOAD_RETRY_MS, loadGate,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    LOAD_RETRY_MS, loadGate,
  });
}

/* ---------------- Run 7 — the Planner (My Lists) + the member
 * Notifications inbox ----------------
 *
 * The planner heart: pure shaping + wire over the Core planner
 * roads (core/src/routes/planner.rs) and the member notification
 * roads, in the Library/Mail idiom — transports injected, every
 * answer shaped here, rendering in app.js.
 *
 * Planner roads:
 *   GET  /api/v1/planner/lists?today=YYYY-MM-DD   -> {lists:[list]}
 *   POST /api/v1/planner/lists {name, kind}       -> list
 *   GET  /api/v1/planner/lists/{id}?today=        -> {list, items}
 *   POST /api/v1/planner/lists/{id}/items {words, due_at?,
 *        remind_at?, repeat?, weekdays?}          -> item
 *   POST /api/v1/planner/lists/{id}/rename {name} -> list
 *   POST /api/v1/planner/lists/{id}/remove {}     -> {removed:true}
 *   POST /api/v1/planner/items/{id}/done?today=   -> {item, next}
 *   POST /api/v1/planner/items/{id}/undone?today= -> item
 *   POST /api/v1/planner/items/{id}/remove {}     -> {removed:true}
 *   POST /api/v1/planner/items/{id}/edit {words?, due_at?,
 *        remind_at?, repeat?, weekdays?}          -> item
 * A list is {id, name, kind: "list"|"habits", open, created_at}.
 * A plain item is {id, list_id, words, done, done_at, due_at,
 * remind_at, repeat, weekdays?, created_at}; a habit item answers
 * {days:[YYYY-MM-DD...], done_today} instead of the done flag.
 * `weekdays` is additive: ints 0=Sunday..6=Saturday; absent or
 * empty means the habit stands every day.
 *
 * The day offer: readings and marks carry the member's own day as
 * ?today=YYYY-MM-DD — the Android PlannerWire convention, and the
 * Core roads' own TodayQuery. Absent, the Core falls back to its
 * UTC day; this face always offers the member's local day.
 *
 * Notification roads (member session):
 *   GET  /api/v1/notifications            -> own only, newest first
 *   POST /api/v1/notifications/{id}/read
 *   POST /api/v1/notifications/{id}/dismiss
 * A notification is {id, kind, owner, source_identity, summary,
 * payload, created_at_unix, read}.
 */

const PLANNER_INTRO = "Your lists and habits. Only you can see them.";
const PLANNER_EMPTY_WORDS = "No lists yet. Make your first list below.";
const PLANNER_NO_ITEMS_WORDS = "This list is empty. Add your first item below.";
const NOTIFICATIONS_INTRO = "Your notifications. Only you can see them.";
const NOTIFICATIONS_EMPTY_WORDS = "You have no notifications.";
const PLANNER_REPEAT_CHOICES = ["none", "daily", "weekly"];
const PLANNER_WEEKDAY_NAMES = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const PLANNER_WEEKDAY_SHORT = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const PLANNER_MONTH_NAMES = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/** The member's own day as a YYYY-MM-DD stamp, in their local
 *  time — the day the planner roads are offered. */
function plannerTodayStamp(nowMs) {
  const d = new Date(Number(nowMs) || Date.now());
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  return `${d.getFullYear()}-${mm}-${dd}`;
}

/** A path with the day offer riding it — the Android dayPath
 *  convention: ?today= when the path carries no query yet,
 *  &today= when it does. No stamp, no offer. */
function plannerDayPath(path, today) {
  if (!today) return String(path);
  const joiner = String(path).includes("?") ? "&" : "?";
  return `${path}${joiner}today=${encodeURIComponent(today)}`;
}

/** Parse a strict YYYY-MM-DD stamp to whole days since the epoch
 *  (UTC civil math, the Core planner's own reckoning). A stamp
 *  that is not a real calendar day parses to null. */
function plannerParseDay(stamp) {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(String(stamp || ""));
  if (!m) return null;
  const days = Math.floor(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3])) / 86400000);
  const back = new Date(days * 86400000);
  if (back.getUTCFullYear() !== Number(m[1]) || back.getUTCMonth() !== Number(m[2]) - 1 || back.getUTCDate() !== Number(m[3])) return null;
  return days;
}

/** Render whole days since the epoch back to a YYYY-MM-DD stamp. */
function plannerStampFromDays(days) {
  const d = new Date((Number(days) || 0) * 86400000);
  const mm = String(d.getUTCMonth() + 1).padStart(2, "0");
  const dd = String(d.getUTCDate()).padStart(2, "0");
  return `${d.getUTCFullYear()}-${mm}-${dd}`;
}

/** The stamp `count` days after `stamp` (negative walks back). */
function plannerAddDays(stamp, count) {
  const days = plannerParseDay(stamp);
  if (days === null) return null;
  return plannerStampFromDays(days + (Number(count) || 0));
}

/** The weekday of a stamp: 0=Sunday..6=Saturday. */
function plannerWeekdayOf(stamp) {
  const days = plannerParseDay(stamp);
  if (days === null) return null;
  // 1970-01-01 was a Thursday (weekday 4).
  return (((days + 4) % 7) + 7) % 7;
}

/** The local calendar day a unix time falls on, as a stamp —
 *  the day a due item stands on in the member's own calendar. */
function plannerDayOfUnix(unixSeconds) {
  const seconds = Number(unixSeconds) || 0;
  if (!seconds) return null;
  return plannerTodayStamp(seconds * 1000);
}

/** A unix time as an <input type="datetime-local"> value, in
 *  local time — the edit form's prefill. Empty when unset. */
function plannerLocalInputValue(unixSeconds) {
  const seconds = Number(unixSeconds) || 0;
  if (!seconds) return "";
  const d = new Date(seconds * 1000);
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
}

/** A datetime-local value back to unix seconds (null when the
 *  field stands empty or unreadable). */
function plannerUnixFromInput(value) {
  const text = String(value || "").trim();
  if (!text) return null;
  const ms = new Date(text).getTime();
  if (!Number.isFinite(ms)) return null;
  return Math.floor(ms / 1000);
}

/** Weekdays shaped for the wire and the toggles: whole ints in
 *  0..6, sorted, de-duplicated. Anything else is dropped. */
function plannerWeekdaysView(value) {
  if (!Array.isArray(value)) return [];
  const seen = new Set();
  for (const day of value) {
    const n = Number(day);
    if (Number.isInteger(n) && n >= 0 && n <= 6) seen.add(n);
  }
  return [...seen].sort((a, b) => a - b);
}

/** Whether a habit stands on the day `stamp`: its weekday pattern
 *  allows it (no pattern = every day). */
function plannerHabitStandsOn(item, stamp) {
  const weekdays = plannerWeekdaysView(item && item.weekdays);
  if (weekdays.length === 0) return true;
  const weekday = plannerWeekdayOf(stamp);
  return weekday !== null && weekdays.includes(weekday);
}

/** One planner list as the room renders it. */
function plannerListView(list) {
  if (!list) return null;
  return {
    id: String(list.id || ""),
    name: String(list.name || ""),
    kind: list.kind === "habits" ? "habits" : "list",
    isHabits: list.kind === "habits",
    open: Number(list.open) || 0,
    createdAt: Number(list.created_at) || 0,
  };
}

function plannerListsView(answer) {
  const lists = ((answer && answer.lists) || []).map(plannerListView).filter(Boolean);
  return { lists };
}

/** One planner item as the room renders it. A habit item's done
 *  reading is its done_today; a plain item's is its done flag —
 *  both stand in `done` here so the room draws one shape. */
function plannerItemView(item, habit) {
  if (!item) return null;
  const isHabit = habit === true || (habit === undefined && Array.isArray(item.days));
  const days = Array.isArray(item.days) ? item.days.map(String) : [];
  return {
    id: String(item.id || ""),
    listId: String(item.list_id || ""),
    words: String(item.words || ""),
    isHabit,
    done: isHabit ? !!item.done_today : !!item.done,
    doneToday: isHabit ? !!item.done_today : false,
    doneAt: isHabit ? null : (item.done_at == null ? null : Number(item.done_at) || 0),
    days,
    dueAt: item.due_at == null ? null : Number(item.due_at) || 0,
    remindAt: item.remind_at == null ? null : Number(item.remind_at) || 0,
    repeat: PLANNER_REPEAT_CHOICES.includes(item.repeat) ? item.repeat : "none",
    weekdays: plannerWeekdaysView(item.weekdays),
    createdAt: Number(item.created_at) || 0,
  };
}

/** One list read whole: its standing and its items. */
function plannerDetailView(answer) {
  const list = plannerListView(answer && answer.list);
  const habit = !!(list && list.isHabits);
  const items = ((answer && answer.items) || []).map((item) => plannerItemView(item, habit)).filter(Boolean);
  return { list, items };
}

/** The done road's answer: the item, and the next instance a
 *  repeating item bore (null when none was born). */
function plannerDoneView(answer, habit) {
  return {
    item: plannerItemView(answer && answer.item, habit),
    next: plannerItemView(answer && answer.next, habit),
  };
}

function plannerCreateListRequest(name, kind) {
  return { name: String(name || ""), kind: kind === "habits" ? "habits" : "list" };
}

function plannerRenameRequest(name) {
  return { name: String(name || "") };
}

/** The add-item body: only the fields that stand are sent, in
 *  the Core road's own names. Weekdays ride only when a pattern
 *  stands (absent = every day). */
function plannerAddItemRequest(fields) {
  const f = fields || {};
  const body = { words: String(f.words || "") };
  if (f.dueAt != null) body.due_at = Number(f.dueAt) || 0;
  if (f.remindAt != null) body.remind_at = Number(f.remindAt) || 0;
  if (f.repeat && f.repeat !== "none") body.repeat = String(f.repeat);
  const weekdays = plannerWeekdaysView(f.weekdays);
  if (weekdays.length > 0) body.weekdays = weekdays;
  return body;
}

/** The edit body: any of the item's fields, only the ones the
 *  form changed hands with. A field handed in as null clears —
 *  it rides as an explicit null; weekdays handed in ride shaped
 *  (an empty pattern rides as [], which the Core reads as every
 *  day). A field not handed in is not sent at all. */
function plannerEditRequest(patch) {
  const p = patch || {};
  const body = {};
  if ("words" in p) body.words = String(p.words || "");
  if ("dueAt" in p) body.due_at = p.dueAt == null ? null : Number(p.dueAt) || 0;
  if ("remindAt" in p) body.remind_at = p.remindAt == null ? null : Number(p.remindAt) || 0;
  if ("repeat" in p) body.repeat = p.repeat ? String(p.repeat) : "none";
  if ("weekdays" in p) body.weekdays = plannerWeekdaysView(p.weekdays);
  return body;
}

/** A habit's last fourteen days as stones: one per day, oldest
 *  first, ending today — filled when the day stands in the
 *  habit's stamps, a pattern stone when the habit does not stand
 *  that weekday, empty otherwise. */
function plannerHabitStones(item, todayStamp) {
  const today = plannerParseDay(todayStamp);
  if (today === null) return [];
  const stamped = new Set((item && item.days) || []);
  const stones = [];
  for (let back = 13; back >= 0; back -= 1) {
    const stamp = plannerStampFromDays(today - back);
    stones.push({
      stamp,
      weekday: plannerWeekdayOf(stamp),
      done: stamped.has(stamp),
      stands: plannerHabitStandsOn(item, stamp),
      isToday: back === 0,
    });
  }
  return stones;
}

/** One month of the planner calendar, shaped pure: weeks of day
 *  cells (Sunday first), each carrying the plain items due that
 *  day and whether a habit stands that day. `entries` is every
 *  item the room holds, already plannerItemView-shaped, each
 *  knowing its own list's habit-ness via isHabit. Days outside
 *  the month stand as null cells. */
function plannerMonthView(year, month, entries, todayStamp) {
  const y = Number(year) || 0;
  const m = Number(month) || 0;
  const firstStamp = `${y}-${String(m + 1).padStart(2, "0")}-01`;
  const firstDays = plannerParseDay(firstStamp);
  if (firstDays === null) return { year: y, month: m, monthName: PLANNER_MONTH_NAMES[m] || "", weeks: [] };
  const lead = plannerWeekdayOf(firstStamp) || 0;
  const nextFirst = m === 11 ? plannerParseDay(`${y + 1}-01-01`) : plannerParseDay(`${y}-${String(m + 2).padStart(2, "0")}-01`);
  const dayCount = (nextFirst === null ? firstDays + 30 : nextFirst) - firstDays;
  const items = Array.isArray(entries) ? entries : [];
  const cells = [];
  for (let i = 0; i < lead; i += 1) cells.push(null);
  for (let day = 1; day <= dayCount; day += 1) {
    const stamp = plannerStampFromDays(firstDays + day - 1);
    const due = items.filter((item) => !item.isHabit && item.dueAt && plannerDayOfUnix(item.dueAt) === stamp);
    const habits = items.filter((item) => item.isHabit && plannerHabitStandsOn(item, stamp));
    cells.push({
      stamp,
      day,
      weekday: plannerWeekdayOf(stamp),
      isToday: stamp === todayStamp,
      dueCount: due.length,
      dueIds: due.map((item) => item.id),
      habitCount: habits.length,
      habitIds: habits.map((item) => item.id),
    });
  }
  while (cells.length % 7 !== 0) cells.push(null);
  const weeks = [];
  for (let i = 0; i < cells.length; i += 7) weeks.push(cells.slice(i, i + 7));
  return { year: y, month: m, monthName: PLANNER_MONTH_NAMES[m] || "", weeks };
}

/** One day's agenda: the plain items due that day, and the
 *  habits standing that day with their done reading for it. */
function plannerAgendaForDay(entries, stamp) {
  const items = Array.isArray(entries) ? entries : [];
  return {
    stamp,
    due: items.filter((item) => !item.isHabit && item.dueAt && plannerDayOfUnix(item.dueAt) === stamp),
    habits: items
      .filter((item) => item.isHabit && plannerHabitStandsOn(item, stamp))
      .map((item) => ({ ...item, doneThatDay: (item.days || []).includes(stamp) })),
  };
}

/** The plain-words label each notification kind stands under in
 *  the inbox — words a member understands, never the wire kind.
 *  A kind this desk does not know (a future kind, a legacy dotted
 *  kind) still renders, under the neutral NOTICE label. */
const NOTIFICATION_KIND_LABELS = {
  reminder: "REMINDER",
  talk: "MESSAGE",
  room: "ROOM",
  comment: "COMMENT",
  mark: "MARK",
  like: "LIKE",
  follow: "FOLLOWER",
  friend_request: "FRIENDS",
  friend_accepted: "FRIENDS",
};
const NOTIFICATION_UNKNOWN_LABEL = "NOTICE";

/** The label for a wire kind: the part after any legacy dotted
 *  prefix ("planner.reminder" reads as "reminder") decides, and
 *  anything unrecognised falls back to the neutral label. */
function notificationKindLabel(kind) {
  const raw = String(kind || "").toLowerCase();
  const key = raw.includes(".") ? raw.slice(raw.lastIndexOf(".") + 1) : raw;
  return NOTIFICATION_KIND_LABELS[key] || NOTIFICATION_UNKNOWN_LABEL;
}

/** Round 5: the toast title for a notification kind, in plain words
 *  (never the wire kind). Dotted legacy kinds read by their last part;
 *  Kin news keeps its alert wording; anything unknown is "Notice". */
const NOTIFICATION_TOAST_TITLES = {
  reminder: "Reminder",
  talk: "New message",
  room: "Room news",
  comment: "New comment",
  mark: "New mark",
  like: "New like",
  follow: "New follower",
  friend_request: "Friend request",
  friend_accepted: "Friend accepted",
};
function notificationToastTitle(kind) {
  const raw = String(kind || "").toLowerCase();
  if (raw.includes("kin")) return "Kin alert";
  const key = raw.includes(".") ? raw.slice(raw.lastIndexOf(".") + 1) : raw;
  return NOTIFICATION_TOAST_TITLES[key] || "Notice";
}

/** Round 5: unread count that fails soft. The inbox's own count wins
 *  when it is a number; otherwise count the unread entries of the
 *  /notifications answer, and a non-array answer is 0 unread. */
function notificationUnreadCount(inbox, notifications) {
  if (inbox && typeof inbox.unread === "number" && Number.isFinite(inbox.unread)) return inbox.unread;
  if (!Array.isArray(notifications)) return 0;
  return notifications.filter((n) => n && !n.read).length;
}

/** A notification payload read defensively: the wire may carry
 *  an object, a JSON string, a plain string, or nothing at all.
 *  Only a plain object (or a string that parses to one) yields
 *  fields; everything else reads as no fields. */
function notificationPayloadView(payload) {
  if (payload == null) return {};
  if (typeof payload === "string") {
    const text = payload.trim();
    if (!text) return {};
    try {
      const parsed = JSON.parse(text);
      return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? parsed : {};
    } catch {
      return {};
    }
  }
  if (typeof payload === "object" && !Array.isArray(payload)) return payload;
  return {};
}

/** One payload field as words: a standing string or number, else "". */
function notificationPayloadField(payloadView, name) {
  const value = payloadView ? payloadView[name] : undefined;
  if (typeof value === "string") return value;
  if (typeof value === "number" && Number.isFinite(value)) return String(value);
  return "";
}

/** Where a notification honestly leads, or null when this desk
 *  has no face that can address its target — a row with no
 *  target stands as words only, never a dead door. The faces
 *  that can address a target today: Talk opens a conversation
 *  with a named member, Rooms opens a room by its topic, Ivy
 *  plays a video by id and opens a creator's page, and My Lists
 *  opens a list by id. Friend news carries only a name and no
 *  desktop face addresses a friend by name, so it stands as
 *  words only, as does any kind this desk does not know. */
function notificationTarget(kind, payloadView) {
  const raw = String(kind || "").toLowerCase();
  const key = raw.includes(".") ? raw.slice(raw.lastIndexOf(".") + 1) : raw;
  const view = payloadView || {};
  if (key === "talk") {
    const withName = notificationPayloadField(view, "with");
    return withName ? { action: "talk", href: "#/talk", value: withName, words: "Open the conversation" } : null;
  }
  if (key === "room") {
    const topicId = notificationPayloadField(view, "topic_id");
    return topicId ? { action: "room", href: "#/rooms", value: topicId, words: "Open the room" } : null;
  }
  if (key === "comment" || key === "mark" || key === "like") {
    const videoId = notificationPayloadField(view, "video_id");
    return videoId ? { action: "ivy-video", href: "#/ward/ivy", value: videoId, words: "Open the video" } : null;
  }
  if (key === "follow") {
    const creator = notificationPayloadField(view, "creator");
    return creator ? { action: "ivy-creator", href: "#/ward/ivy", value: creator, words: "Open their page" } : null;
  }
  if (key === "reminder") {
    const listId = notificationPayloadField(view, "list_id");
    return listId
      ? { action: "planner-list", href: "#/mylists", value: listId, words: "Open the list" }
      : { action: "planner-list", href: "#/mylists", value: "", words: "Open My Lists" };
  }
  return null;
}

/** The inbox door's label, with the unread count in its words
 *  when any stand unread — the count the inbox itself counts. */
function notificationsDoorLabel(unread) {
  const n = Math.max(0, Number(unread) || 0);
  return n ? `Notifications (${n} unread)` : "Notifications";
}

/** One member notification as the inbox renders it. */
function notificationView(entry) {
  if (!entry) return null;
  const payloadView = notificationPayloadView(entry.payload);
  return {
    id: String(entry.id || ""),
    kind: String(entry.kind || ""),
    owner: String(entry.owner || ""),
    sourceIdentity: String(entry.source_identity || ""),
    summary: String(entry.summary || ""),
    payload: entry.payload == null ? null : entry.payload,
    payloadView,
    label: notificationKindLabel(entry.kind),
    target: notificationTarget(entry.kind, payloadView),
    createdAtUnix: Number(entry.created_at_unix) || 0,
    read: !!entry.read,
  };
}

/** The inbox read whole: the member's own notifications, newest
 *  first, however the road wraps them (a bare list, or under
 *  `notifications` / `items`). */
function notificationsView(answer) {
  const raw = Array.isArray(answer) ? answer : ((answer && (answer.notifications || answer.items)) || []);
  const items = raw.map(notificationView).filter(Boolean)
    .sort((a, b) => (b.createdAtUnix - a.createdAtUnix) || String(b.id).localeCompare(String(a.id)));
  return { items, unread: items.filter((item) => !item.read).length };
}

if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    PLANNER_INTRO, PLANNER_EMPTY_WORDS, PLANNER_NO_ITEMS_WORDS,
    NOTIFICATIONS_INTRO, NOTIFICATIONS_EMPTY_WORDS,
    PLANNER_REPEAT_CHOICES, PLANNER_WEEKDAY_NAMES, PLANNER_WEEKDAY_SHORT, PLANNER_MONTH_NAMES,
    plannerTodayStamp, plannerDayPath, plannerParseDay, plannerStampFromDays,
    plannerAddDays, plannerWeekdayOf, plannerDayOfUnix, plannerLocalInputValue,
    plannerUnixFromInput, plannerWeekdaysView, plannerHabitStandsOn,
    plannerListView, plannerListsView, plannerItemView, plannerDetailView, plannerDoneView,
    plannerCreateListRequest, plannerRenameRequest, plannerAddItemRequest, plannerEditRequest,
    plannerHabitStones, plannerMonthView, plannerAgendaForDay,
    notificationView, notificationsView,
    NOTIFICATION_KIND_LABELS, NOTIFICATION_UNKNOWN_LABEL,
    notificationKindLabel, notificationToastTitle, notificationUnreadCount, notificationPayloadView, notificationTarget, notificationsDoorLabel,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    PLANNER_INTRO, PLANNER_EMPTY_WORDS, PLANNER_NO_ITEMS_WORDS,
    NOTIFICATIONS_INTRO, NOTIFICATIONS_EMPTY_WORDS,
    PLANNER_REPEAT_CHOICES, PLANNER_WEEKDAY_NAMES, PLANNER_WEEKDAY_SHORT, PLANNER_MONTH_NAMES,
    plannerTodayStamp, plannerDayPath, plannerParseDay, plannerStampFromDays,
    plannerAddDays, plannerWeekdayOf, plannerDayOfUnix, plannerLocalInputValue,
    plannerUnixFromInput, plannerWeekdaysView, plannerHabitStandsOn,
    plannerListView, plannerListsView, plannerItemView, plannerDetailView, plannerDoneView,
    plannerCreateListRequest, plannerRenameRequest, plannerAddItemRequest, plannerEditRequest,
    plannerHabitStones, plannerMonthView, plannerAgendaForDay,
    notificationView, notificationsView,
    NOTIFICATION_KIND_LABELS, NOTIFICATION_UNKNOWN_LABEL,
    notificationKindLabel, notificationToastTitle, notificationUnreadCount, notificationPayloadView, notificationTarget, notificationsDoorLabel,
  });
}

/* ---------------- Run 9 (Lane A wave 2) — MY CONTACTS ----------------
 *
 * The contacts heart: pure shaping + wire over the Core contacts
 * roads (core/src/routes/contacts.rs), in the planner idiom —
 * transports injected above, every answer shaped here, rendering
 * in app.js.
 *
 * Contacts roads:
 *   GET  /api/v1/contacts                    -> {contacts:[contact]}
 *   POST /api/v1/contacts {name, phones, emails, address, note}
 *                                            -> contact
 *   GET  /api/v1/contacts/{id}               -> contact
 *   POST /api/v1/contacts/{id}/edit {any field; an explicit null
 *        address/note clears it}             -> contact
 *   POST /api/v1/contacts/{id}/remove {}     -> {removed:true}
 *   POST /api/v1/contacts/import {contacts:[input]}
 *                                            -> {imported, contacts}
 * A contact is {id, name, phones:[..], emails:[..], address|null,
 * note|null, created_at, updated_at}. The book is the member's own
 * private business: every road is owner-only, another member's id
 * answers the same 404 sentence as an id that does not stand, and
 * nothing here feeds any search.
 *
 * The import cap stands with the Core: one call carries at most
 * CONTACT_IMPORT_CHUNK (500) contacts, validated all-or-nothing —
 * a bigger book is split into chunks by contactsImportChunks.
 */

const CONTACTS_INTRO = "Your address book. Only you can see it.";
const CONTACTS_EMPTY_WORDS = "You have no contacts yet. Add your first one below.";
const CONTACTS_NO_MATCH_WORDS = "No contact matches that name.";
const CONTACT_IMPORT_CHUNK = 500;

/** One contact as the room renders it. */
function contactView(contact) {
  if (!contact) return null;
  const strings = (value) => (Array.isArray(value) ? value.map(String).filter((s) => s.trim() !== "") : []);
  const text = (value) => {
    const s = value == null ? "" : String(value).trim();
    return s === "" ? null : s;
  };
  return {
    id: String(contact.id || ""),
    name: String(contact.name || ""),
    phones: strings(contact.phones),
    emails: strings(contact.emails),
    address: text(contact.address),
    note: text(contact.note),
    createdAt: Number(contact.created_at) || 0,
    updatedAt: Number(contact.updated_at) || 0,
  };
}

/** The book read whole: the member's own contacts, in the
 *  Core's own order. */
function contactsView(answer) {
  const contacts = ((answer && answer.contacts) || []).map(contactView).filter(Boolean);
  return { contacts };
}

/** One contact input on the wire: name always; phones and
 *  emails as trimmed, non-empty string lists; address and note
 *  as words or an explicit null (the create road reads null as
 *  none; the edit road reads it as "clear it"). The face edits
 *  the whole contact, so every field rides every time. */
function contactInputRequest(input) {
  const f = input || {};
  const strings = (value) => (Array.isArray(value) ? value : [])
    .map((s) => String(s || "").trim()).filter((s) => s !== "");
  const text = (value) => {
    const s = value == null ? "" : String(value).trim();
    return s === "" ? null : s;
  };
  return {
    name: String(f.name || "").trim(),
    phones: strings(f.phones),
    emails: strings(f.emails),
    address: text(f.address),
    note: text(f.note),
  };
}

/** The import body: {contacts: [input, ...]} — one chunk, shaped
 *  by the same hand as a single create. */
function contactImportRequest(chunk) {
  return { contacts: (Array.isArray(chunk) ? chunk : []).map(contactInputRequest) };
}

/** The import answer: how many the Core took in — its own
 *  `imported`, or the contacts it hands back. */
function contactImportedView(answer) {
  if (answer && answer.imported != null) return { imported: Number(answer.imported) || 0 };
  const contacts = (answer && answer.contacts) || [];
  return { imported: Array.isArray(contacts) ? contacts.length : 0 };
}

/** Split an import into calls the Core accepts: chunks of at
 *  most CONTACT_IMPORT_CHUNK inputs, in order. An empty book
 *  makes no chunks and no calls. */
function contactsImportChunks(inputs) {
  const list = Array.isArray(inputs) ? inputs : [];
  const chunks = [];
  for (let i = 0; i < list.length; i += CONTACT_IMPORT_CHUNK) {
    chunks.push(list.slice(i, i + CONTACT_IMPORT_CHUNK));
  }
  return chunks;
}

/** The room's search: my contacts whose NAME carries the words,
 *  in the book's own order. A blank search stands the whole
 *  book. The search reads names only, on this desk only. */
function contactsFilterByName(contacts, query) {
  const list = Array.isArray(contacts) ? contacts : [];
  const needle = String(query || "").trim().toLowerCase();
  if (needle === "") return list.slice();
  return list.filter((contact) => String((contact && contact.name) || "").toLowerCase().includes(needle));
}

/** The count, in plain words. */
function contactsCountWords(count) {
  const n = Math.max(0, Number(count) || 0);
  if (n === 0) return "No contacts.";
  if (n === 1) return "1 contact.";
  return `${n} contacts.`;
}

if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    CONTACTS_INTRO, CONTACTS_EMPTY_WORDS, CONTACTS_NO_MATCH_WORDS, CONTACT_IMPORT_CHUNK,
    contactView, contactsView, contactInputRequest, contactImportRequest,
    contactImportedView, contactsImportChunks, contactsFilterByName, contactsCountWords,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    CONTACTS_INTRO, CONTACTS_EMPTY_WORDS, CONTACTS_NO_MATCH_WORDS, CONTACT_IMPORT_CHUNK,
    contactView, contactsView, contactInputRequest, contactImportRequest,
    contactImportedView, contactsImportChunks, contactsFilterByName, contactsCountWords,
  });
}

/* The Centre — Heaven and Hell (space 33), run #10 lane B:
 * where the Table's verdicts land. The Core roads are
 * /api/v1/centre/dark (the Dark Side room, behind the shipped
 * gates), /api/v1/centre/dark/flag (harassment is moderated
 * even there), and /api/v1/centre/ledger (the public ledger).
 * These are the shaping functions the desktop face reads:
 * plain words first, one sentence at the top, every control
 * labelled — the house rule for every public page. */

const CENTRE_INTRO = "The Centre: Heaven and Hell: where the Table's verdicts land. Weighed-and-cleared words stand in the open again; lawful but flagged words are cast to the Dark Side, behind the gate, marked red; what the law forbids is removed, never relocated.";
const CENTRE_DARK_WORDS = "The Dark Side stands behind the gate. It is dark until you lift the veil on adult content in your Sanctuary preferences, and it is never open to a child.";
const CENTRE_NO_ROOM_WORDS = "No room by that name.";

/** One cast thing as the room shows it: its words, who spoke
 *  them, the case that cast them, and the red mark it wears. */
function darkItemView(item) {
  const source = item || {};
  return {
    id: Number(source.id) || 0,
    kind: String(source.kind || ""),
    author: String(source.author || ""),
    body: String(source.body || ""),
    markedRed: source.marked_red === true,
    markWords: source.marked_red === true ? "Marked red" : "",
    caseId: Number(source.case_id) || 0,
  };
}

/** The Dark Side room as the Core answered it. A lit answer
 *  names what stands inside; a dark answer names nothing;
 *  an answer that is not a room at all (a child's 404 rides
 *  home as an error in the shell) shapes as standing "none"
 *  with the missing room's own words. */
function darkSideView(answer) {
  if (!answer || typeof answer !== "object" || typeof answer.standing !== "string") {
    return { standing: "none", line: CENTRE_NO_ROOM_WORDS, items: [] };
  }
  if (answer.standing === "lit") {
    return {
      standing: "lit",
      line: String(answer.line || ""),
      items: (Array.isArray(answer.items) ? answer.items : []).map(darkItemView),
    };
  }
  return { standing: "dark", line: String(answer.line || CENTRE_DARK_WORDS), items: [] };
}

/** A case's standing in the Centre's three words, plus the
 *  good side's stamp. */
function caseVerdictWords(tableCase) {
  const source = tableCase || {};
  if (source.status === "cast") return "Cast to the Dark Side: lawful, but behind the gate, marked red.";
  if (source.status === "kept" || source.weighed_and_cleared === true) return "Weighed and cleared: the words stand.";
  if (source.status === "restored") return "Restored on appeal: weighed and cleared.";
  if (source.status === "removed") return "Removed by the Table's verdict.";
  return "Before the Table, not yet weighed.";
}

/** One line of the public ledger in plain words: who, what,
 *  when is the reader's clock — the line carries the seq,
 *  the case, the verdict and the hand that spoke it. */
function centreLedgerLine(entry) {
  const source = entry || {};
  const casePart = source.case_id ? `Case ${source.case_id}` : "the words";
  if (source.kind === "verdict") {
    if (source.verdict === "cast") return `${source.seq} · ${casePart}: CAST to the Dark Side · spoken by ${source.actor}`;
    if (source.verdict === "keep") return `${source.seq} · ${casePart}: KEPT · weighed and cleared · spoken by ${source.actor}`;
    if (source.verdict === "remove") return `${source.seq} · ${casePart}: REMOVED${source.ground ? ` · ground: ${source.ground}` : ""} · spoken by ${source.actor}`;
    return `${source.seq} · ${casePart}: decided · spoken by ${source.actor}`;
  }
  if (source.kind === "case_opened") return `${source.seq} · ${casePart} opened · brought by ${source.actor}`;
  return `${source.seq} · ${casePart}: ${source.kind || "written"} · by ${source.actor}`;
}

/** The ledger as a member reads it: every line, in order. */
function centreLedgerView(answer) {
  const lines = answer && Array.isArray(answer.ledger) ? answer.ledger : [];
  return { lines: lines.map(centreLedgerLine), count: lines.length };
}

/** The cast verdict, spoken on the Table's own vote road:
 *  no ground rides with it — casting is for what is lawful. */
function centreCastRequest(caseId, reason) {
  return { case_id: Number(caseId) || 0, verdict: "cast", reason: String(reason || "") };
}

/** The flag on a thing standing in the Dark Side: even
 *  there, harassment is moderated, and the flag opens a
 *  case at the Table. */
function centreDarkFlagRequest(itemId) {
  return { item_id: Number(itemId) || 0 };
}

if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    CENTRE_INTRO, CENTRE_DARK_WORDS, CENTRE_NO_ROOM_WORDS,
    darkItemView, darkSideView, caseVerdictWords, centreLedgerLine,
    centreLedgerView, centreCastRequest, centreDarkFlagRequest,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    CENTRE_INTRO, CENTRE_DARK_WORDS, CENTRE_NO_ROOM_WORDS,
    darkItemView, darkSideView, caseVerdictWords, centreLedgerLine,
    centreLedgerView, centreCastRequest, centreDarkFlagRequest,
  });
}

/* Comments everywhere (Run #10, Lane C2) — the faces for the
 * shared comment substrate Lane C built roads for in
 * core/src/routes/comments.rs: one shape on five surfaces —
 * Herald publications, Harp created shows, Library Plaza wall
 * pictures, Work posts, and Forge repos. Reading a thread,
 * speaking on it, the owner's held list, and the owner's
 * release valve (place publishes, refuse removes — Run #9's
 * valve), exactly Ivy's shape. The held list answers only the
 * target's owner; every other member is answered 404, exactly
 * like a target that does not stand — so a face asks for the
 * held list and shows the valve only when the Core answers. */

const COMMENTS_INTRO = "Comments: what members have said about this, in the order they said it.";
const COMMENT_BOX_LABEL = "Add a comment";
const COMMENT_BOX_PLACEHOLDER = "Write your comment…";
const COMMENT_EMPTY_WORDS = "Write a comment first: the comment box is empty.";
const COMMENTS_EMPTY_WORDS = "No words yet. Speak the first one.";
const COMMENT_HELD_WORDS = "Held comments: waiting for you";
const COMMENT_HELD_LINE = "Moderation held these words back. Release one to publish it for every reader, or refuse it to remove it.";
const COMMENT_RELEASED_WORDS = "Released: the comment now stands for every reader.";
const COMMENT_REFUSED_WORDS = "Refused: the comment is gone.";
const COMMENT_POSTED_WORDS = "Your comment stands.";

/** The base road of one surface's thread. Forge names its
 *  target with two words (owner and repo name); every other
 *  surface names it with one. An unknown surface has no road. */
function commentsBasePath(surface, first, second) {
  const a = encodeURIComponent(String(first || ""));
  if (surface === "herald") return `/api/v1/herald/publications/${a}/comments`;
  if (surface === "harp") return `/api/v1/harp/shows/${a}/comments`;
  if (surface === "library") return `/api/v1/library/plaza/${a}/comments`;
  if (surface === "work") return `/api/v1/work/${a}/comments`;
  if (surface === "forge") return `/api/v1/forge/repos/${a}/${encodeURIComponent(String(second || ""))}/comments`;
  return "";
}

/** The owner's held list on the same thread. */
function commentsHeldPath(surface, first, second) {
  const base = commentsBasePath(surface, first, second);
  return base ? `${base}/held` : "";
}

/** The owner's release valve on one held comment. */
function commentsPlacePath(surface, first, second, commentId) {
  const base = commentsBasePath(surface, first, second);
  return base ? `${base}/${encodeURIComponent(String(commentId || ""))}/place` : "";
}

/** One comment on a shared thread, as the Core speaks it
 *  (crate::comments::ThreadComment, Ivy's shape). */
function threadCommentView(raw) {
  if (!raw) return null;
  return {
    id: String(raw.comment_id || ""),
    surface: String(raw.surface || ""),
    targetId: String(raw.target_id || ""),
    owner: String(raw.target_owner || ""),
    parentId: raw.parent_comment_id != null ? String(raw.parent_comment_id) : null,
    body: String(raw.body || ""),
    author: String(raw.author_identity || ""),
    at: Number(raw.created_at_unix) || 0,
    held: !!raw.held,
  };
}

/** A whole thread, in the order the words were spoken. */
function threadCommentsView(answer) {
  return (Array.isArray(answer) ? answer : []).map(threadCommentView).filter(Boolean);
}

/** Speaking on a thread: the words, and the parent when the
 *  comment answers another comment. */
function threadCommentRequest(body, parentCommentId) {
  const request = { body: String(body || "").trim() };
  if (parentCommentId) request.parent_comment_id = String(parentCommentId);
  return request;
}

/** The valve's word: place publishes, refuse removes. */
function threadPlaceRequest(place) {
  return { place: !!place };
}

/* The Commons business thread (Run #10, Lane C2, part 2) —
 * the Plaza-backed directory thread Android's DirectoryScreens
 * already speaks: reading it (honest-empty until the first
 * comment founds it), speaking on it (the first comment founds
 * the thread), a correction flag on your own words, and the
 * Ten Marks' flag on a comment that targets a member. */

const BUSINESS_COMMENTS_INTRO = "Comments about this business, in the order they were spoken. The first comment founds this business's thread.";
const BUSINESS_COMMENT_BOX_LABEL = "Add a comment about this business";
const BUSINESS_COMMENT_EMPTY_WORDS = "Write a comment first: the comment box is empty.";

/** One comment on a business's thread, as the directory road
 *  speaks it: a removed or quarantined comment carries no body
 *  (null) and speaks its state in plain words instead. */
function businessCommentView(raw) {
  if (!raw) return null;
  return {
    postId: String(raw.post_id || ""),
    commentNo: Number(raw.comment_no) || 0,
    author: String(raw.author || ""),
    body: raw.body != null ? String(raw.body) : null,
    at: Number(raw.created_at_unix) || 0,
    held: !!raw.held,
    state: String(raw.state || "standing"),
    stateWords: String(raw.state_words || ""),
    collapsed: !!raw.collapsed,
    correction: !!raw.correction,
    correctionLabel: raw.correction_label != null ? String(raw.correction_label) : null,
    marks: raw.marks && typeof raw.marks === "object" ? raw.marks : {},
  };
}

/** A business's thread: unmaterialized (no topic yet, no
 *  comments) until the first comment founds it. */
function businessThreadView(answer) {
  if (!answer) return { bizId: "", materialized: false, topicId: null, count: 0, comments: [] };
  return {
    bizId: String(answer.biz_id || ""),
    materialized: !!answer.materialized,
    topicId: answer.topic_id != null ? String(answer.topic_id) : null,
    count: Number(answer.count) || 0,
    comments: (Array.isArray(answer.comments) ? answer.comments : []).map(businessCommentView).filter(Boolean),
  };
}

/** Speaking on a business's thread; a correction says the
 *  words correct the listing, in the directory's own flag. */
function businessCommentRequest(body, correction) {
  return { body: String(body || "").trim(), correction: !!correction };
}

/** One of the Ten Marks, by its plain name. */
function businessMarkRequest(mark) {
  return { mark: String(mark || "") };
}

/* The Centre's seat (Run #10, Lane C2, part 3) — the Table's
 * state as the desktop room reads it: who sits, the cases with
 * their verdict words and the weighed-and-cleared stamp, who
 * may judge each case (the Round Table's rule, spoken in plain
 * words for a member who may not), and the public ledger. The
 * Dark Side room and its flag stand above with Lane B's
 * shaping; these are the Table-side pieces the room was
 * missing. */

const CENTRE_SEATED_WORDS = "You sit at the Table. Your verdict counts.";
const CENTRE_UNSEATED_WORDS = "You do not sit at the Table. The cases and the ledger are still yours to read: take your seat to judge.";
const CENTRE_NO_CASES_WORDS = "No case stands open. The Table is quiet.";
const CENTRE_LEDGER_EMPTY_WORDS = "Nothing is written yet.";
const CENTRE_REASON_LABEL = "Your reason, written";
const CENTRE_GROUND_LABEL = "The removal's ground";
const CENTRE_GROUND_WORDS = "A removal names its ground first.";
const CENTRE_GROUNDS = ["Illegality", "Targeted harassment", "Spam or fraud", "A kids'-space breach", "Behind the wrong gate"];

/** A removal ground's plain words for its road word, and back. */
function centreGroundPlain(ground) {
  switch (ground) {
    case "illegality": return "Illegality";
    case "targeted_harassment": return "Targeted harassment";
    case "spam_fraud": return "Spam or fraud";
    case "kids_space": return "A kids'-space breach";
    case "gate_violation": return "Behind the wrong gate";
    default: return ground ? String(ground) : "";
  }
}
function centreGroundKey(plain) {
  switch (plain) {
    case "Illegality": return "illegality";
    case "Targeted harassment": return "targeted_harassment";
    case "Spam or fraud": return "spam_fraud";
    case "A kids'-space breach": return "kids_space";
    default: return "gate_violation";
  }
}

/** Whether a panel may speak the Centre's third verdict on
 *  this case: CAST — lawful but flagged, sent to the Dark
 *  Side. Never the Hunt's, never a conduct case, never a
 *  photo, never a directory comment — the Core refuses those,
 *  and the face does not offer them (the Android rule). */
function centreCaseCanCast(raw) {
  if (!raw || raw.status !== "open") return false;
  const kind = String(raw.kind || "");
  if (kind === "hunt" || kind === "warning" || kind === "demotion" || kind === "restoration") return false;
  if (kind === "photo" || kind === "business_comment") return false;
  if (raw.photo != null || raw.photo_path != null) return false;
  return true;
}

/** Why this member may not judge this case, in plain words —
 *  or "" when their verdict may be spoken. A member who may
 *  not judge sees these words, never dead buttons. */
function centreJudgeBlock(raw, member, seated) {
  if (!raw || raw.status !== "open") return "";
  if (member && raw.from && String(raw.from) === member) return "Your own words. You do not judge them.";
  const votes = Array.isArray(raw.votes) ? raw.votes : [];
  if (member && votes.some((vote) => vote && String(vote.member || "") === member)) return "Your verdict is already spoken.";
  const courtKind = raw.court && raw.court.kind ? String(raw.court.kind) : "";
  if (!seated && courtKind !== "chapter") return "You are not seated. Take your seat at the Table to judge.";
  return "";
}

/** One case at the Table, with its verdict words, its votes,
 *  and the words that stand in place of buttons for a member
 *  who may not judge it. */
function centreCaseView(raw, member, seated) {
  if (!raw) return null;
  const votes = (Array.isArray(raw.votes) ? raw.votes : []).map((vote) => ({
    member: String((vote && vote.member) || ""),
    verdict: String((vote && vote.verdict) || ""),
    reason: String((vote && vote.reason) || ""),
    ground: vote && vote.ground != null ? String(vote.ground) : null,
    groundWords: vote && vote.ground != null ? centreGroundPlain(String(vote.ground)) : "",
  }));
  return {
    id: Number(raw.id) || 0,
    from: String(raw.from || ""),
    body: String(raw.body || ""),
    flaggedBy: String(raw.flagged_by || ""),
    status: String(raw.status || ""),
    kind: String(raw.kind || ""),
    courtKind: raw.court && raw.court.kind ? String(raw.court.kind) : null,
    weighedAndCleared: !!raw.weighed_and_cleared,
    verdictWords: caseVerdictWords(raw),
    votes,
    canCast: centreCaseCanCast(raw),
    judgeBlock: centreJudgeBlock(raw, member, seated),
    countWords: centreCountWords(raw, votes.length),
  };
}

// The seated counts in plain words (app-gaps brief 2). The Core
// computes them with the vote's own arithmetic; a case from an
// older Core carries no fields and shows nothing rather than a
// guess. Counts only — never who leans which way.
function centreCountWords(raw, spoken) {
  if (!raw || raw.status !== "open") return "";
  if (raw.seated_count == null || raw.panel_size == null || raw.votes_needed == null) return "";
  const seated = Number(raw.seated_count) || 0;
  const panelSize = Number(raw.panel_size) || 0;
  const needed = Number(raw.votes_needed) || 0;
  const appealOpen = raw.appeal && raw.appeal.status === "open";
  const drawn = appealOpen ? !!(raw.appeal && raw.appeal.panel) : !!raw.panel;
  const spokenCount = appealOpen
    ? (raw.appeal && Array.isArray(raw.appeal.votes) ? raw.appeal.votes.length : 0)
    : spoken;
  const seatedWords = `${seated} member${seated === 1 ? " is" : "s are"} seated.`;
  if (!drawn) {
    return `${seatedWords} The panel is drawn at the first vote. A verdict will need ${needed} of the ${panelSize} on the panel.`;
  }
  return `${seatedWords} A verdict needs ${needed} of the ${panelSize} on the panel. ${spokenCount} ha${spokenCount === 1 ? "s" : "ve"} spoken so far.`;
}

/** The Table's whole state: the member, their seat, the cases
 *  (open first in the room, decided ones carrying their
 *  stamp), and the public ledger in the Centre's own lines. */
function centreTableView(answer) {
  if (!answer) return null;
  const member = String(answer.member || "");
  const seated = !!answer.seated;
  const cases = (Array.isArray(answer.cases) ? answer.cases : [])
    .map((raw) => centreCaseView(raw, member, seated)).filter(Boolean);
  return {
    member,
    seated,
    seats: (Array.isArray(answer.seats) ? answer.seats : []).map(String),
    duty: (Array.isArray(answer.duty) ? answer.duty : []).map(String),
    cases,
    openCases: cases.filter((entry) => entry.status === "open"),
    decidedCases: cases.filter((entry) => entry.status !== "open"),
    ledger: centreLedgerView(answer),
  };
}

/** A verdict spoken on the Table's vote road: keep and cast
 *  carry no ground; a removal names its ground when the case
 *  is an ordinary one. */
function centreVoteRequest(caseId, verdict, reason, ground) {
  const request = {
    case_id: Number(caseId) || 0,
    verdict: String(verdict || ""),
    reason: String(reason || ""),
  };
  if (ground) request.ground = String(ground);
  return request;
}

/** Taking a seat at the Table, or leaving it. */
function centreSeatRequest(sit) {
  return { sit: !!sit };
}

if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    COMMENTS_INTRO, COMMENT_BOX_LABEL, COMMENT_BOX_PLACEHOLDER, COMMENT_EMPTY_WORDS,
    COMMENTS_EMPTY_WORDS, COMMENT_HELD_WORDS, COMMENT_HELD_LINE,
    COMMENT_RELEASED_WORDS, COMMENT_REFUSED_WORDS, COMMENT_POSTED_WORDS,
    commentsBasePath, commentsHeldPath, commentsPlacePath,
    threadCommentView, threadCommentsView, threadCommentRequest, threadPlaceRequest,
    BUSINESS_COMMENTS_INTRO, BUSINESS_COMMENT_BOX_LABEL, BUSINESS_COMMENT_EMPTY_WORDS,
    businessCommentView, businessThreadView, businessCommentRequest, businessMarkRequest,
    CENTRE_SEATED_WORDS, CENTRE_UNSEATED_WORDS, CENTRE_NO_CASES_WORDS, CENTRE_LEDGER_EMPTY_WORDS,
    CENTRE_REASON_LABEL, CENTRE_GROUND_LABEL, CENTRE_GROUND_WORDS, CENTRE_GROUNDS,
    centreGroundPlain, centreGroundKey, centreCaseCanCast, centreJudgeBlock,
    centreCaseView, centreTableView, centreVoteRequest, centreSeatRequest,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    COMMENTS_INTRO, COMMENT_BOX_LABEL, COMMENT_BOX_PLACEHOLDER, COMMENT_EMPTY_WORDS,
    COMMENTS_EMPTY_WORDS, COMMENT_HELD_WORDS, COMMENT_HELD_LINE,
    COMMENT_RELEASED_WORDS, COMMENT_REFUSED_WORDS, COMMENT_POSTED_WORDS,
    commentsBasePath, commentsHeldPath, commentsPlacePath,
    threadCommentView, threadCommentsView, threadCommentRequest, threadPlaceRequest,
    BUSINESS_COMMENTS_INTRO, BUSINESS_COMMENT_BOX_LABEL, BUSINESS_COMMENT_EMPTY_WORDS,
    businessCommentView, businessThreadView, businessCommentRequest, businessMarkRequest,
    CENTRE_SEATED_WORDS, CENTRE_UNSEATED_WORDS, CENTRE_NO_CASES_WORDS, CENTRE_LEDGER_EMPTY_WORDS,
    CENTRE_REASON_LABEL, CENTRE_GROUND_LABEL, CENTRE_GROUND_WORDS, CENTRE_GROUNDS,
    centreGroundPlain, centreGroundKey, centreCaseCanCast, centreJudgeBlock,
    centreCaseView, centreTableView, centreVoteRequest, centreSeatRequest,
  });
}

/* ------------------------------------------------------------------ *
 *  Run 14 lane D — the Bank face and the Phone section.
 *
 *  The Bank (space 19, The Ledger — its public face) reads Core's
 *  bank road:
 *    GET /api/v1/bank/bitcoin -> { address: string|null, uri: string|null }
 *  `uri` is the BIP-21 form ("bitcoin:<address>"); when the road
 *  leaves it null the face builds it from the address. While the
 *  address is null the Bank says so in plain words — the founder's
 *  address appears here once he sets up his wallet; nobody invents
 *  one. Tip lines on the free-content faces read the same value
 *  (content payloads may carry it as `tip_btc_address`); while it
 *  is null a tip line points at the Bank instead of printing an
 *  address that does not exist.
 *
 *  The Phone section (the member's own settings) reads Core's
 *  phone roads:
 *    GET    /api/v1/phone         -> { state: "none"|"pending"|"verified",
 *                                      last4: string|null }
 *    POST   /api/v1/phone         { number } -> the new state
 *    POST   /api/v1/phone/verify  { code }   -> the new state
 *    DELETE /api/v1/phone         -> the new state
 *  When no live messaging provider is configured the road refuses;
 *  the face shows that as an honest "not switched on yet" state and
 *  never pretends a code was sent. A refusal's own words (for
 *  example the troll refusal) are shown as the road wrote them.
 * ------------------------------------------------------------------ */

const BANK_ROAD = "/api/v1/bank/info";
const PHONE_ROAD = "/api/v1/accounts/phone";

const BANK_INTRO =
  "The Bank is Macksie's public Bitcoin address. Tips for the free books, music and films here go to this one address, and anyone can check it is the same address everywhere it stands.";
const BANK_EMPTY_WORDS =
  "No Bitcoin address stands here yet. It appears once the founder sets up his wallet and puts his address in, until then, tips cannot be taken, and nothing here pretends they can.";
const BANK_SET_WORDS =
  "Send Bitcoin tips to this address. The code picture below is the same address, for a phone camera.";
const BANK_COPY_WORDS = "Copy the address";
const BANK_COPIED_WORDS = "Copied. The address is on your clipboard.";

const TIP_BANK_HREF = "#/ward/treasury";
const TIP_EMPTY_WORDS =
  "Tips go through the Bank: its Bitcoin address stands there once the wallet is set up.";

/** The Bank road's answer, shaped for the face. */
function bankView(answer) {
  const address =
    answer && typeof answer.address === "string" && answer.address.trim() !== ""
      ? answer.address.trim()
      : null;
  if (!address) {
    return {
      state: "empty",
      address: null,
      uri: null,
      intro: BANK_INTRO,
      words: BANK_EMPTY_WORDS,
    };
  }
  const uri =
    typeof answer.uri === "string" && answer.uri.trim() !== ""
      ? answer.uri.trim()
      : `bitcoin:${address}`;
  return {
    state: "set",
    address,
    uri,
    intro: BANK_INTRO,
    words: BANK_SET_WORDS,
  };
}

/** A tip line for a free-content face. `tipBtcAddress` is the value
 *  a content payload carried as `tip_btc_address`, or the Bank
 *  road's address — the same value either way. */
function tipLineView(tipBtcAddress) {
  const address =
    typeof tipBtcAddress === "string" && tipBtcAddress.trim() !== ""
      ? tipBtcAddress.trim()
      : null;
  if (address) {
    return {
      state: "set",
      address,
      text: `If this was worth something to you, tips in Bitcoin go to ${address}: the Bank's address.`,
      href: null,
    };
  }
  return {
    state: "empty",
    address: null,
    text: TIP_EMPTY_WORDS,
    href: TIP_BANK_HREF,
  };
}

const PHONE_OFF_WORDS =
  "Phone numbers are not switched on yet. Macksie cannot send text messages until a messaging service is connected, so no code can be sent and no number can be proved yet. Nothing is saved when you try.";
const PHONE_NONE_WORDS =
  "No phone number is on your account. Add one below and Macksie will text a code to it; typing the code back proves the number is yours.";
const PHONE_HEADING = "Your phone number";

/** The phone road's answer (or its refusal), shaped for the face.
 *  `answer` is the road's JSON; `error` is a refusal's message.
 *  A refusal that says the road is not configured reads as the
 *  honest off state; any other refusal keeps the road's own words
 *  (the troll refusal among them). */
function phoneView(answer, error) {
  if (error) {
    const text = String(error && error.message ? error.message : error);
    if (/not (switched on|configured|set up)|no provider|provider.*not/i.test(text)) {
      return { state: "off", last4: null, words: PHONE_OFF_WORDS, refusal: null };
    }
    return { state: "refused", last4: null, words: text, refusal: text };
  }
  const state = answer && typeof answer.state === "string" ? answer.state : "none";
  const last4 =
    answer && typeof answer.last4 === "string" && answer.last4 !== "" ? answer.last4 : null;
  if (state === "pending") {
    return {
      state,
      last4,
      words: `A text with a code went to the number ending ${last4 || "····"}. Type the code below to prove the number is yours.`,
      refusal: null,
    };
  }
  if (state === "verified") {
    return {
      state,
      last4,
      words: `Your number ending ${last4 || "····"} is on your account, and proved yours.`,
      refusal: null,
    };
  }
  return { state: "none", last4: null, words: PHONE_NONE_WORDS, refusal: null };
}

function phoneAddRequest(number) {
  return { method: "POST", path: PHONE_ROAD, body: { number: String(number || "").trim() } };
}

function phoneVerifyRequest(code) {
  return { method: "POST", path: `${PHONE_ROAD}/confirm`, body: { code: String(code || "").trim() } };
}

function phoneRemoveRequest() {
  return { method: "POST", path: `${PHONE_ROAD}/remove`, body: {} };
}

if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    BANK_ROAD, PHONE_ROAD,
    BANK_INTRO, BANK_EMPTY_WORDS, BANK_SET_WORDS, BANK_COPY_WORDS, BANK_COPIED_WORDS,
    TIP_BANK_HREF, TIP_EMPTY_WORDS,
    PHONE_OFF_WORDS, PHONE_NONE_WORDS, PHONE_HEADING,
    bankView, tipLineView, phoneView,
    phoneAddRequest, phoneVerifyRequest, phoneRemoveRequest,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    BANK_ROAD, PHONE_ROAD,
    BANK_INTRO, BANK_EMPTY_WORDS, BANK_SET_WORDS, BANK_COPY_WORDS, BANK_COPIED_WORDS,
    TIP_BANK_HREF, TIP_EMPTY_WORDS,
    PHONE_OFF_WORDS, PHONE_NONE_WORDS, PHONE_HEADING,
    bankView, tipLineView, phoneView,
    phoneAddRequest, phoneVerifyRequest, phoneRemoveRequest,
  });
}

/* ------------------------------------------------------------------ *
 *  Game saves (run 15 lane B) — the member's wired games and
 *  their synced progress, on Core's saves roads:
 *    GET  /api/v1/saves/games                       -> {games:[...]}
 *    GET  /api/v1/saves/status                      -> {games:[...]}
 *    GET  /api/v1/saves/backups?game=<id>           -> {backups:[...]}
 *    POST /api/v1/saves/restore {game_id, backup_id}
 *    POST /api/v1/saves/sync-now                    -> status + note
 *    GET  /api/v1/saves/multiplayer                 -> {..., setup_state}
 *    POST /api/v1/saves/multiplayer/select-pretendo
 *    POST /api/v1/saves/local-setup {cemu_data_dir}   (this desktop only)
 *  (The contract names these roads as /saves/...; every member
 *  road here rides under /api/v1, as the Bank road does.)
 *  Nothing here claims online play works.
 * ------------------------------------------------------------------ */

const SAVES_GAMES_ROAD = "/api/v1/saves/games";
const SAVES_STATUS_ROAD = "/api/v1/saves/status";
const SAVES_BACKUPS_ROAD = "/api/v1/saves/backups";
const SAVES_RESTORE_ROAD = "/api/v1/saves/restore";
const SAVES_SYNC_ROAD = "/api/v1/saves/sync-now";
const SAVES_MULTIPLAYER_ROAD = "/api/v1/saves/multiplayer";
const SAVES_PRETENDO_ROAD = "/api/v1/saves/multiplayer/select-pretendo";
const SAVES_LOCAL_SETUP_ROAD = "/api/v1/saves/local-setup";

const SAVES_TITLE = "Game saves";
const SAVES_INTRO =
  "Games wired for save sync keep your progress the same on all your own computers and your phone. Play on any of them; the newest progress wins, and the progress it replaces is kept for you below. Save sync runs under your personal account, maxwell: your saves start syncing after you activate maxwell on this device. Knight is a public account and does not carry your saves.";
const SAVES_BACKUPS_HEADING = "Older saves kept for you";
const SAVES_RESTORE_CONFIRM =
  "This replaces your current progress. Your current progress is kept as a backup first.";
const SAVES_RESTORED = "That save is now your current progress.";
const SAVES_CEMU_NOT_FOUND = "Cemu was not found on this computer";
const SAVES_MULTIPLAYER_HEADING = "Playing Mario Kart 8 with other people";
const SAVES_SPLIT_SCREEN =
  "On one screen: split-screen racing already works: up to four players on one machine, no setup needed.";
const SAVES_PRETENDO_EXPLAINER =
  "Online races run on Pretendo, a free fan-run service that replaced Nintendo's closed one. Cemu needs two things only you can give it: your own Pretendo account (called a PNID), made on a real Wii U you own, and a small set of files copied from that same Wii U with the free Dumpling tool. Those files are your console's identity: Macksie cannot make them for you, and you should never share them or use anyone else's.";
const SAVES_PRETENDO_SELECTED =
  "Done: restart Cemu, then open Mario Kart 8 and sign in with your PNID. Macksie cannot promise a race works until you have actually played one.";

function savesFormatStamp(stampSeconds) {
  const stamp = Number(stampSeconds) || 0;
  if (stamp <= 0) return "an unknown time";
  return new Date(stamp * 1000).toLocaleString(undefined, {
    day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit",
  });
}

function savesFormatBytes(bytes) {
  const n = Number(bytes) || 0;
  if (n < 1024) return `${n} bytes`;
  if (n < 1024 * 1024) return `${Math.floor(n / 1024)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function savesOriginWords(origin) {
  return typeof origin === "string" && origin.trim() !== "" ? origin.trim() : "one of your computers";
}

function savesGamesView(answer) {
  return {
    games: ((answer && answer.games) || []).filter((g) => g && g.id).map((g) => ({
      id: String(g.id), name: String(g.name || g.id),
      platform: String(g.platform || ""), emulator: String(g.emulator || ""),
    })),
  };
}

function savesStatusView(answer) {
  const byGame = {};
  for (const s of (answer && answer.games) || []) {
    if (!s || !s.game_id) continue;
    const entry = {
      gameId: String(s.game_id), hasSave: !!s.has_save,
      stamp: Number(s.stamp) || 0,
      originDevice: typeof s.origin_device === "string" && s.origin_device !== "" ? s.origin_device : null,
      fileCount: Number(s.file_count) || 0, totalBytes: Number(s.total_bytes) || 0,
      backups: Number(s.backups) || 0, cemuFound: !!s.cemu_found, words: null,
    };
    entry.words = entry.hasSave
      ? `Progress saved ${savesFormatStamp(entry.stamp)}. From: ${savesOriginWords(entry.originDevice)}. ${entry.fileCount} files, kept in sync automatically.`
      : null;
    byGame[entry.gameId] = entry;
  }
  return { byGame };
}

function savesNoSaveWords(gameName) {
  return `No save found yet. Play ${gameName} in Cemu on one of your computers and your progress will appear here.`;
}

function savesBackupsView(answer) {
  return {
    backups: ((answer && answer.backups) || []).filter((b) => b && b.id).map((b) => {
      const entry = {
        id: String(b.id), stamp: Number(b.stamp) || 0,
        originDevice: typeof b.origin_device === "string" && b.origin_device !== "" ? b.origin_device : null,
        fileCount: Number(b.file_count) || 0, totalBytes: Number(b.total_bytes) || 0,
      };
      entry.words = `${savesFormatStamp(entry.stamp)} · From: ${savesOriginWords(entry.originDevice)} · ${savesFormatBytes(entry.totalBytes)}`;
      return entry;
    }),
  };
}

function savesMultiplayerView(answer) {
  const a = answer || {};
  const setupState = typeof a.setup_state === "string" && a.setup_state !== "" ? a.setup_state : "no_cemu";
  const wordsByState = {
    no_cemu: "Cemu was not found on this computer, so online setup cannot be checked here.",
    missing_console_files: "This computer's Cemu does not have the console files yet (otp.bin and seeprom.bin from your Wii U).",
    missing_account: "Console files are in place. The Pretendo account file from your Wii U is still missing.",
    needs_pretendo_selected: "Console files and account are in place. One step left: point Cemu at Pretendo.",
    ready_unproven: "Everything Macksie can check is in place and Cemu is pointed at Pretendo. It still only counts as working once you have really signed in and raced: Macksie has not seen that yet.",
  };
  return {
    cemuFound: !!a.cemu_found, settingsFound: !!a.settings_found, onlineEnabled: !!a.online_enabled,
    activeServiceRaw: a.active_service_raw ?? null, activeServiceLabel: a.active_service_label ?? null,
    otpPresent: !!a.otp_present, seepromPresent: !!a.seeprom_present, accountPresent: !!a.account_present,
    setupState, words: wordsByState[setupState] || wordsByState.no_cemu,
    canSelectPretendo: setupState === "needs_pretendo_selected",
  };
}

function savesRestoreRequest(gameId, backupId) {
  return { method: "POST", path: SAVES_RESTORE_ROAD, body: { game_id: String(gameId), backup_id: String(backupId) } };
}
function savesSelectPretendoRequest() {
  return { method: "POST", path: SAVES_PRETENDO_ROAD, body: {} };
}
function savesLocalSetupRequest(cemuDataDir) {
  return { method: "POST", path: SAVES_LOCAL_SETUP_ROAD, body: { cemu_data_dir: String(cemuDataDir || "").trim() } };
}

if (typeof window !== "undefined" && window.MacksieFaces) {
  Object.assign(window.MacksieFaces, {
    SAVES_GAMES_ROAD, SAVES_STATUS_ROAD, SAVES_BACKUPS_ROAD, SAVES_RESTORE_ROAD, SAVES_SYNC_ROAD,
    SAVES_MULTIPLAYER_ROAD, SAVES_PRETENDO_ROAD, SAVES_LOCAL_SETUP_ROAD,
    SAVES_TITLE, SAVES_INTRO, SAVES_BACKUPS_HEADING, SAVES_RESTORE_CONFIRM, SAVES_RESTORED,
    SAVES_CEMU_NOT_FOUND, SAVES_MULTIPLAYER_HEADING, SAVES_SPLIT_SCREEN, SAVES_PRETENDO_EXPLAINER, SAVES_PRETENDO_SELECTED,
    savesGamesView, savesStatusView, savesBackupsView, savesMultiplayerView, savesNoSaveWords,
    savesRestoreRequest, savesSelectPretendoRequest, savesLocalSetupRequest,
  });
}
if (typeof module !== "undefined" && module.exports) {
  Object.assign(module.exports, {
    SAVES_GAMES_ROAD, SAVES_STATUS_ROAD, SAVES_BACKUPS_ROAD, SAVES_RESTORE_ROAD, SAVES_SYNC_ROAD,
    SAVES_MULTIPLAYER_ROAD, SAVES_PRETENDO_ROAD, SAVES_LOCAL_SETUP_ROAD,
    SAVES_TITLE, SAVES_INTRO, SAVES_BACKUPS_HEADING, SAVES_RESTORE_CONFIRM, SAVES_RESTORED,
    SAVES_CEMU_NOT_FOUND, SAVES_MULTIPLAYER_HEADING, SAVES_SPLIT_SCREEN, SAVES_PRETENDO_EXPLAINER, SAVES_PRETENDO_SELECTED,
    savesGamesView, savesStatusView, savesBackupsView, savesMultiplayerView, savesNoSaveWords,
    savesRestoreRequest, savesSelectPretendoRequest, savesLocalSetupRequest,
  });
}
