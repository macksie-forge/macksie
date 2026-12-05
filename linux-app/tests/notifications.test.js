"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const Faces = require("../dist/faces.js");

/* Run 8 lane D — the Notifications inbox, complete for the new
 * kinds (talk / room / comment / mark / like / follow /
 * friend_request / friend_accepted beside the standing reminder):
 * a plain-words label per kind, an honest tap-through only where
 * a desktop face can address the target, defensive payload
 * reading, and the unread count the doors carry. Lab data only —
 * every name below is invented for these tests. */

function entry(kind, summary, payload, extra) {
  return {
    id: `id-${kind}`,
    kind,
    owner: "knight",
    source_identity: "marisol",
    summary,
    payload,
    created_at_unix: 1000,
    read: false,
    ...(extra || {}),
  };
}

const KIND_CASES = [
  ["reminder", "Reminder: water the plants", { list_id: "l1", item_id: "i1" }, "REMINDER"],
  ["talk", "New message from Marisol", { with: "marisol", message_id: "m1" }, "MESSAGE"],
  ["room", "New post in The Porch from Marisol", { topic_id: "t1", line_id: "ln1" }, "ROOM"],
  ["comment", "Marisol commented on your video", { video_id: "v1", comment_id: "c1" }, "YOUR VIDEO"],
  ["mark", "Marisol marked your video", { video_id: "v1", mark: "rise" }, "YOUR VIDEO"],
  ["like", "Marisol liked your video", { video_id: "v1" }, "YOUR VIDEO"],
  ["follow", "Marisol follows you now", { creator: "knight", follower: "marisol" }, "FOLLOWER"],
  ["friend_request", "Marisol asks to be your friend", { from: "marisol" }, "FRIENDS"],
  ["friend_accepted", "Marisol is your friend now", { from: "marisol" }, "FRIENDS"],
];

test("every run-8 kind renders its plain-words label beside its summary", () => {
  const view = Faces.notificationsView(KIND_CASES.map(([kind, summary, payload]) => entry(kind, summary, payload)));
  assert.equal(view.items.length, KIND_CASES.length);
  for (const [kind, summary, , label] of KIND_CASES) {
    const item = view.items.find((candidate) => candidate.kind === kind);
    assert.ok(item, `${kind} stands in the inbox`);
    assert.equal(item.label, label, `${kind} carries its label`);
    assert.equal(item.summary, summary, `${kind} keeps its summary`);
    assert.equal(item.sourceIdentity, "marisol");
    assert.equal(item.read, false);
  }
});

test("an unknown future kind still renders, under the neutral label, as words only", () => {
  const view = Faces.notificationsView([
    entry("portal", "Something new happened", { whatever: "x" }),
    entry("", "A kindless note", null),
  ]);
  assert.equal(view.items.length, 2);
  for (const item of view.items) {
    assert.equal(item.label, "NOTICE");
    assert.equal(item.target, null);
    assert.ok(item.summary.length > 0);
  }
});

test("a legacy dotted kind reads by its last word", () => {
  assert.equal(Faces.notificationKindLabel("planner.reminder"), "REMINDER");
  assert.equal(Faces.notificationKindLabel("reminder"), "REMINDER");
  assert.equal(Faces.notificationKindLabel("kin.request"), "NOTICE");
  assert.equal(Faces.notificationKindLabel(null), "NOTICE");
  assert.equal(Faces.notificationKindLabel(undefined), "NOTICE");
});

test("payload as a JSON string reads its fields; a plain string and an absent payload break nothing", () => {
  const fromString = Faces.notificationView(entry("talk", "New message from Marisol", "{\"with\":\"marisol\",\"message_id\":\"m9\"}"));
  assert.deepEqual(fromString.payloadView, { with: "marisol", message_id: "m9" });
  assert.equal(fromString.target.action, "talk");
  assert.equal(fromString.target.value, "marisol");

  const plainString = Faces.notificationView(entry("reminder", "Reminder: stretch", "reminder:due"));
  assert.deepEqual(plainString.payloadView, {});
  assert.equal(plainString.label, "REMINDER");

  const absent = Faces.notificationView({ id: "x", kind: "follow", summary: "Marisol follows you now", created_at_unix: 5, read: true });
  assert.deepEqual(absent.payloadView, {});
  assert.equal(absent.target, null);

  const nullPayload = Faces.notificationView(entry("like", "Marisol liked your video", null));
  assert.deepEqual(nullPayload.payloadView, {});
  assert.equal(nullPayload.target, null);

  const arrayPayload = Faces.notificationView(entry("like", "Marisol liked your video", ["v1"]));
  assert.deepEqual(arrayPayload.payloadView, {});
  assert.equal(arrayPayload.target, null);
});

test("tap-through targets: only where a desktop face can address the target", () => {
  const targetOf = (kind, summary, payload) => Faces.notificationView(entry(kind, summary, payload)).target;

  assert.deepEqual(
    targetOf("talk", "New message from Marisol", { with: "marisol", message_id: "m1" }),
    { action: "talk", href: "#/talk", value: "marisol", words: "Open the conversation" },
  );
  assert.deepEqual(
    targetOf("room", "New post in The Porch from Marisol", { topic_id: "t1", line_id: "ln1" }),
    { action: "room", href: "#/rooms", value: "t1", words: "Open the room" },
  );
  for (const kind of ["comment", "mark", "like"]) {
    assert.deepEqual(
      targetOf(kind, "On your video", { video_id: "v1" }),
      { action: "ivy-video", href: "#/ward/ivy", value: "v1", words: "Open the video" },
      `${kind} opens the video`,
    );
  }
  assert.deepEqual(
    targetOf("follow", "Marisol follows you now", { creator: "knight", follower: "marisol" }),
    { action: "ivy-creator", href: "#/ward/ivy", value: "knight", words: "Open their page" },
  );
  assert.deepEqual(
    targetOf("reminder", "Reminder: water the plants", { list_id: "l1", item_id: "i1" }),
    { action: "planner-list", href: "#/mylists", value: "l1", words: "Open the list" },
  );
  // A reminder with no list named still leads to My Lists itself.
  assert.deepEqual(
    targetOf("reminder", "Reminder: stretch", {}),
    { action: "planner-list", href: "#/mylists", value: "", words: "Open My Lists" },
  );
});

test("tap-through withheld where the target cannot be addressed", () => {
  const targetOf = (kind, summary, payload) => Faces.notificationView(entry(kind, summary, payload)).target;
  // Friend news carries only a name; no desktop face addresses a friend by name.
  assert.equal(targetOf("friend_request", "Marisol asks to be your friend", { from: "marisol" }), null);
  assert.equal(targetOf("friend_accepted", "Marisol is your friend now", { from: "marisol" }), null);
  // A target whose id never arrived is no target at all.
  assert.equal(targetOf("talk", "New message from Marisol", { message_id: "m1" }), null);
  assert.equal(targetOf("room", "New post in The Porch", { line_id: "ln1" }), null);
  assert.equal(targetOf("comment", "Marisol commented on your video", { comment_id: "c1" }), null);
  assert.equal(targetOf("follow", "Marisol follows you now", { follower: "marisol" }), null);
});

test("unread count math: only the unread stand counted, across every kind", () => {
  const view = Faces.notificationsView([
    entry("talk", "New message from Marisol", { with: "marisol" }, { id: "a", created_at_unix: 40 }),
    entry("follow", "Marisol follows you now", { creator: "knight" }, { id: "b", created_at_unix: 30, read: true }),
    entry("room", "New post in The Porch", { topic_id: "t1" }, { id: "c", created_at_unix: 20 }),
    entry("reminder", "Reminder: stretch", {}, { id: "d", created_at_unix: 10, read: true }),
  ]);
  assert.equal(view.items.length, 4);
  assert.equal(view.unread, 2);
  assert.equal(Faces.notificationsView([]).unread, 0);
  assert.equal(Faces.notificationsView(null).unread, 0);
});

test("the door label carries the same unread count in its words", () => {
  assert.equal(Faces.notificationsDoorLabel(0), "Notifications");
  assert.equal(Faces.notificationsDoorLabel(1), "Notifications (1 unread)");
  assert.equal(Faces.notificationsDoorLabel(3), "Notifications (3 unread)");
  assert.equal(Faces.notificationsDoorLabel(-2), "Notifications");
  assert.equal(Faces.notificationsDoorLabel("not a number"), "Notifications");
});

/* A fake Core holding one talk and one follow entry, so mark-read
 * and dismiss are proven to ride the same generic roads for the
 * new kinds as for any other. */
function fakeInboxWorld() {
  const calls = [];
  let standing = [
    entry("talk", "New message from Marisol", { with: "marisol", message_id: "m1" }, { id: "n-talk", created_at_unix: 200 }),
    entry("follow", "Marisol follows you now", { creator: "knight", follower: "marisol" }, { id: "n-follow", created_at_unix: 100 }),
  ];
  const authedRequest = async (method, requestPath, body) => {
    calls.push({ method, path: requestPath, body });
    if (method === "GET" && requestPath === "/api/v1/notifications") {
      return { notifications: standing };
    }
    const read = requestPath.match(/^\/api\/v1\/notifications\/([^/]+)\/read$/);
    if (method === "POST" && read) {
      const found = standing.find((candidate) => candidate.id === read[1]);
      found.read = true;
      return { ...found };
    }
    const dismiss = requestPath.match(/^\/api\/v1\/notifications\/([^/]+)\/dismiss$/);
    if (method === "POST" && dismiss) {
      standing = standing.filter((candidate) => candidate.id !== dismiss[1]);
      return { dismissed: true };
    }
    throw new Error(`unexpected ${method} ${requestPath}`);
  };
  return { calls, faces: Faces.createFaces({ authedRequest, rawRequest: null }) };
}

test("mark-read and dismiss behave identically for a talk and a follow entry", async () => {
  const { calls, faces } = fakeInboxWorld();

  let inbox = await faces.notificationsInbox();
  assert.equal(inbox.unread, 2);
  assert.deepEqual(inbox.items.map((item) => item.label), ["MESSAGE", "FOLLOWER"]);

  const read = await faces.notificationRead("n-talk");
  assert.equal(calls[1].path, "/api/v1/notifications/n-talk/read");
  assert.equal(read.read, true);
  assert.equal(read.label, "MESSAGE");

  inbox = await faces.notificationsInbox();
  assert.equal(inbox.unread, 1, "the count follows the read state with no other change");

  const dismissed = await faces.notificationDismiss("n-follow");
  assert.equal(calls[3].path, "/api/v1/notifications/n-follow/dismiss");
  assert.equal(dismissed.dismissed, true);

  inbox = await faces.notificationsInbox();
  assert.deepEqual(inbox.items.map((item) => item.id), ["n-talk"]);
  assert.equal(inbox.unread, 0);
});

test("the shell wiring: rows carry the label and the tap-through, the doors carry the count", () => {
  const appJs = fs.readFileSync(path.join(__dirname, "../dist/app.js"), "utf8");
  assert.ok(appJs.includes("entry.label"), "the inbox row renders the plain-words label");
  assert.ok(appJs.includes("data-inbox-open"), "a row with a target renders its tap-through");
  assert.ok(appJs.includes("inboxOpenTarget"), "the tap-through hand stands in the shell");
  assert.ok(appJs.includes("notificationsDoorLabel(inboxUnreadCount())"), "the drawer door's label carries the unread count");
  assert.ok(appJs.includes("Your Inbox · ${inboxUnreadCount()} unread"), "the rail door's words carry the unread count");
  assert.ok(appJs.includes("|${inboxUnreadCount()}`"), "the rail repaint signature carries the count, so it cannot stand stale");
  assert.ok(appJs.includes("renderWardRail(currentPage())"), "an inbox repaint refreshes the doors from the same standing");
});
