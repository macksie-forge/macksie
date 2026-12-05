"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const Faces = require("../dist/faces.js");

/* Run 7 lane B — the Planner (My Lists) + member Notifications
 * inbox, in the faces.test.js fake-Core style: a fake Core speaking
 * the planner roads exactly as core/src/routes/planner.rs shapes
 * them today, plus the edit road and the member notification roads
 * in the coordinator's fixed shapes. Calls are recorded so the
 * wire — paths, the ?today= day offer, bodies — is proven, not
 * just the shaping. */

const DUE_UNIX = Math.floor(Date.UTC(2026, 11, 5, 12, 0, 0) / 1000); // 2026-12-05 noon UTC

function fakePlannerWorld() {
  const calls = [];
  const lists = [
    { id: "l1", name: "Bills", kind: "list", open: 1, created_at: 100 },
    { id: "h1", name: "Habits", kind: "habits", open: 1, created_at: 90 },
  ];
  const itemsByList = {
    l1: [
      { id: "i1", list_id: "l1", words: "Pay the water bill", done: false, done_at: null, due_at: DUE_UNIX, remind_at: null, repeat: "none", created_at: 110 },
      { id: "i3", list_id: "l1", words: "Old chore", done: true, done_at: 200, due_at: null, remind_at: null, repeat: "weekly", created_at: 105 },
    ],
    h1: [
      { id: "i2", list_id: "h1", words: "Push-ups", days: ["2026-12-03", "2026-12-04"], due_at: null, remind_at: null, repeat: "none", weekdays: [1, 3, 5], created_at: 95 },
    ],
  };
  const notifications = [
    { id: "n2", kind: "planner.reminder", owner: "knight", source_identity: "knight", summary: "Pay the water bill is due", payload: { item: "i1" }, created_at_unix: 500, read: false },
    { id: "n1", kind: "kin.request", owner: "knight", source_identity: "scarlett", summary: "A kin request stands", payload: null, created_at_unix: 400, read: true },
  ];
  const authedRequest = async (method, path, body) => {
    calls.push({ method, path, body });
    const todayOf = () => {
      const m = /[?&]today=([0-9-]+)/.exec(path);
      return m ? m[1] : "2026-12-05";
    };
    const shapeItem = (item, habit) => habit
      ? { ...item, done_today: item.days.includes(todayOf()) }
      : item;
    if (method === "GET" && path.startsWith("/api/v1/planner/lists?")) {
      return { lists };
    }
    if (method === "POST" && path === "/api/v1/planner/lists") {
      return { id: "l9", name: body.name, kind: body.kind, open: 0, created_at: 300 };
    }
    const detail = path.match(/^\/api\/v1\/planner\/lists\/([^/?]+)(\?|$)/);
    if (method === "GET" && detail) {
      const list = lists.find((entry) => entry.id === detail[1]);
      const habit = list.kind === "habits";
      return { list, items: (itemsByList[list.id] || []).map((item) => shapeItem(item, habit)) };
    }
    const add = path.match(/^\/api\/v1\/planner\/lists\/([^/]+)\/items$/);
    if (method === "POST" && add) {
      const habit = add[1] === "h1";
      const item = {
        id: "i9", list_id: add[1], words: body.words,
        due_at: body.due_at ?? null, remind_at: body.remind_at ?? null,
        repeat: body.repeat ?? "none", created_at: 310,
        ...(habit ? { days: [], weekdays: body.weekdays ?? [] } : { done: false, done_at: null }),
      };
      return shapeItem(item, habit);
    }
    const rename = path.match(/^\/api\/v1\/planner\/lists\/([^/]+)\/rename/);
    if (method === "POST" && rename) {
      return { ...lists.find((entry) => entry.id === rename[1]), name: body.name };
    }
    if (method === "POST" && /\/api\/v1\/planner\/lists\/[^/]+\/remove$/.test(path)) {
      return { removed: true };
    }
    const done = path.match(/^\/api\/v1\/planner\/items\/([^/]+)\/done/);
    if (method === "POST" && done) {
      if (done[1] === "i2") {
        const item = { ...itemsByList.h1[0], days: [...itemsByList.h1[0].days, todayOf()] };
        return { item: shapeItem(item, true), next: null };
      }
      return { item: { ...itemsByList.l1[0], done: true, done_at: 600 }, next: { ...itemsByList.l1[0], id: "i10", done: false, done_at: null } };
    }
    const undone = path.match(/^\/api\/v1\/planner\/items\/([^/]+)\/undone/);
    if (method === "POST" && undone) {
      return { ...itemsByList.l1[1], done: false, done_at: null };
    }
    if (method === "POST" && /\/api\/v1\/planner\/items\/[^/]+\/remove$/.test(path)) {
      return { removed: true };
    }
    const edit = path.match(/^\/api\/v1\/planner\/items\/([^/]+)\/edit$/);
    if (method === "POST" && edit) {
      return { ...itemsByList.l1[0], words: body.words ?? itemsByList.l1[0].words, due_at: "due_at" in body ? body.due_at : itemsByList.l1[0].due_at };
    }
    if (method === "GET" && path === "/api/v1/notifications") {
      return { notifications };
    }
    const read = path.match(/^\/api\/v1\/notifications\/([^/]+)\/read$/);
    if (method === "POST" && read) {
      return { ...notifications.find((entry) => entry.id === read[1]), read: true };
    }
    if (method === "POST" && /^\/api\/v1\/notifications\/[^/]+\/dismiss$/.test(path)) {
      return { dismissed: true };
    }
    throw new Error(`unexpected ${method} ${path}`);
  };
  return { calls, faces: Faces.createFaces({ authedRequest, rawRequest: null }) };
}

/* ---------------- the client wire ---------------- */

test("planner lists: the reading offers the member's day and shapes the lists", async () => {
  const { calls, faces } = fakePlannerWorld();
  const view = await faces.plannerLists("2026-12-05");
  assert.equal(calls[0].method, "GET");
  assert.equal(calls[0].path, "/api/v1/planner/lists?today=2026-12-05");
  assert.equal(view.lists.length, 2);
  assert.deepEqual(view.lists[0], { id: "l1", name: "Bills", kind: "list", isHabits: false, open: 1, createdAt: 100 });
  assert.equal(view.lists[1].isHabits, true);
});

test("planner list detail: plain items shape by their flag, habits by their day", async () => {
  const { calls, faces } = fakePlannerWorld();
  const plain = await faces.plannerList("l1", "2026-12-05");
  assert.equal(calls[0].path, "/api/v1/planner/lists/l1?today=2026-12-05");
  assert.equal(plain.list.isHabits, false);
  assert.equal(plain.items[0].done, false);
  assert.equal(plain.items[0].dueAt, DUE_UNIX);
  assert.equal(plain.items[1].done, true);
  assert.equal(plain.items[1].repeat, "weekly");

  const habits = await faces.plannerList("h1", "2026-12-05");
  assert.equal(habits.list.isHabits, true);
  assert.equal(habits.items[0].isHabit, true);
  assert.deepEqual(habits.items[0].days, ["2026-12-03", "2026-12-04"]);
  assert.equal(habits.items[0].doneToday, false); // 2026-12-05 is not stamped
  assert.deepEqual(habits.items[0].weekdays, [1, 3, 5]);
});

test("planner create / rename / remove lists ride their roads", async () => {
  const { calls, faces } = fakePlannerWorld();
  const made = await faces.plannerCreateList("Trips", "habits");
  assert.deepEqual(calls[0].body, { name: "Trips", kind: "habits" });
  assert.equal(made.id, "l9");
  assert.equal(made.isHabits, true);

  const renamed = await faces.plannerRenameList("l1", "House bills", "2026-12-05");
  assert.equal(calls[1].path, "/api/v1/planner/lists/l1/rename?today=2026-12-05");
  assert.deepEqual(calls[1].body, { name: "House bills" });
  assert.equal(renamed.name, "House bills");

  const removed = await faces.plannerRemoveList("l1");
  assert.equal(calls[2].path, "/api/v1/planner/lists/l1/remove");
  assert.equal(removed.removed, true);
});

test("planner add item: only the fields that stand are sent", async () => {
  const { calls, faces } = fakePlannerWorld();
  await faces.plannerAddItem("l1", { words: "Bare" });
  assert.deepEqual(calls[0].body, { words: "Bare" });
  const item = await faces.plannerAddItem("h1", { words: "Squats", weekdays: [5, 1, 1, 9, -1] });
  assert.deepEqual(calls[1].body, { words: "Squats", weekdays: [1, 5] });
  assert.deepEqual(item.weekdays, [1, 5]);
  await faces.plannerAddItem("l1", { words: "Dated", dueAt: DUE_UNIX, remindAt: DUE_UNIX - 3600, repeat: "daily" });
  assert.deepEqual(calls[2].body, { words: "Dated", due_at: DUE_UNIX, remind_at: DUE_UNIX - 3600, repeat: "daily" });
});

test("planner edit: handed-in fields ride, null clears, the rest stay home", async () => {
  const { calls, faces } = fakePlannerWorld();
  const item = await faces.plannerEditItem("i1", { words: "Pay the water bill late", dueAt: null });
  assert.equal(calls[0].path, "/api/v1/planner/items/i1/edit");
  assert.deepEqual(calls[0].body, { words: "Pay the water bill late", due_at: null });
  assert.equal(item.dueAt, null);
  assert.deepEqual(Faces.plannerEditRequest({ weekdays: [] }), { weekdays: [] });
  assert.deepEqual(Faces.plannerEditRequest({}), {});
  assert.deepEqual(Faces.plannerEditRequest({ repeat: null }), { repeat: "none" });
});

test("planner done / undone / remove items ride their roads with the day offer", async () => {
  const { calls, faces } = fakePlannerWorld();
  const done = await faces.plannerDone("i1", "2026-12-05");
  assert.equal(calls[0].path, "/api/v1/planner/items/i1/done?today=2026-12-05");
  assert.equal(done.item.done, true);
  assert.equal(done.next.id, "i10"); // the repeating item's next instance

  const habitDone = await faces.plannerDone("i2", "2026-12-05");
  assert.equal(habitDone.item.doneToday, true);
  assert.equal(habitDone.next, null);

  const undone = await faces.plannerUndone("i3", "2026-12-05");
  assert.equal(calls[2].path, "/api/v1/planner/items/i3/undone?today=2026-12-05");
  assert.equal(undone.done, false);

  const removed = await faces.plannerRemoveItem("i1");
  assert.equal(calls[3].path, "/api/v1/planner/items/i1/remove");
  assert.equal(removed.removed, true);
});

/* ---------------- the notifications client ---------------- */

test("notifications inbox: newest first, unread counted, read and dismiss ride their roads", async () => {
  const { calls, faces } = fakePlannerWorld();
  const inbox = await faces.notificationsInbox();
  assert.equal(calls[0].path, "/api/v1/notifications");
  assert.deepEqual(inbox.items.map((entry) => entry.id), ["n2", "n1"]);
  assert.equal(inbox.unread, 1);
  assert.equal(inbox.items[0].sourceIdentity, "knight");
  assert.deepEqual(inbox.items[0].payload, { item: "i1" });

  const read = await faces.notificationRead("n2");
  assert.equal(calls[1].path, "/api/v1/notifications/n2/read");
  assert.equal(read.read, true);

  const dismissed = await faces.notificationDismiss("n1");
  assert.equal(calls[2].path, "/api/v1/notifications/n1/dismiss");
  assert.equal(dismissed.dismissed, true);
});

test("notifications view tolerates a bare list and sorts it newest first", () => {
  const view = Faces.notificationsView([
    { id: "a", kind: "k", created_at_unix: 10, read: true },
    { id: "b", kind: "k", created_at_unix: 30, read: false },
    { id: "c", kind: "k", created_at_unix: 20, read: false },
  ]);
  assert.deepEqual(view.items.map((entry) => entry.id), ["b", "c", "a"]);
  assert.equal(view.unread, 2);
  assert.deepEqual(Faces.notificationsView(null), { items: [], unread: 0 });
});

/* ---------------- the pure day math ---------------- */

test("the day offer joins a path the Android way", () => {
  assert.equal(Faces.plannerDayPath("/api/v1/planner/lists", "2026-12-05"), "/api/v1/planner/lists?today=2026-12-05");
  assert.equal(Faces.plannerDayPath("/x?y=1", "2026-12-05"), "/x?y=1&today=2026-12-05");
  assert.equal(Faces.plannerDayPath("/x", ""), "/x");
});

test("day stamps parse strictly and walk across months", () => {
  assert.equal(Faces.plannerParseDay("2026-02-30"), null);
  assert.equal(Faces.plannerParseDay("05-12-2026"), null);
  assert.equal(Faces.plannerAddDays("2026-01-31", 1), "2026-02-01");
  assert.equal(Faces.plannerAddDays("2026-12-05", -13), "2026-11-22");
  assert.equal(Faces.plannerWeekdayOf("1970-01-01"), 4); // a Thursday
  assert.equal(Faces.plannerWeekdayOf("2026-12-05"), 6); // a Saturday
  assert.equal(Faces.plannerDayOfUnix(DUE_UNIX), "2026-12-05");
});

test("datetime-local values round-trip through unix seconds", () => {
  const value = Faces.plannerLocalInputValue(DUE_UNIX);
  assert.match(value, /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/);
  assert.equal(Faces.plannerUnixFromInput(value), DUE_UNIX - (DUE_UNIX % 60));
  assert.equal(Faces.plannerLocalInputValue(0), "");
  assert.equal(Faces.plannerUnixFromInput(""), null);
});

/* ---------------- habits: stones and patterns ---------------- */

test("habit stones: fourteen days ending today, stamped days filled", () => {
  const item = Faces.plannerItemView(
    { id: "i2", list_id: "h1", words: "Push-ups", days: ["2026-12-03", "2026-12-05"], done_today: true, repeat: "none", created_at: 1 },
    true,
  );
  const stones = Faces.plannerHabitStones(item, "2026-12-05");
  assert.equal(stones.length, 14);
  assert.equal(stones[0].stamp, "2026-11-22");
  assert.equal(stones[13].stamp, "2026-12-05");
  assert.equal(stones[13].isToday, true);
  assert.equal(stones[13].done, true);
  assert.equal(stones[11].done, true); // 2026-12-03
  assert.equal(stones[12].done, false);
  assert.ok(stones.every((stone) => stone.stands)); // no pattern = every day
});

test("habit weekday patterns: a habit stands only on its days", () => {
  const item = { weekdays: [1] }; // Mondays only
  assert.equal(Faces.plannerHabitStandsOn(item, "2026-12-07"), true); // a Monday
  assert.equal(Faces.plannerHabitStandsOn(item, "2026-12-05"), false); // a Saturday
  assert.equal(Faces.plannerHabitStandsOn({ weekdays: [] }, "2026-12-05"), true);
  const stones = Faces.plannerHabitStones({ days: [], weekdays: [1] }, "2026-12-07");
  assert.equal(stones.filter((stone) => stone.stands).length, 2); // two Mondays in fourteen days
});

/* ---------------- the calendar ---------------- */

function calendarEntries() {
  return [
    Faces.plannerItemView({ id: "i1", list_id: "l1", words: "Pay the water bill", done: false, done_at: null, due_at: DUE_UNIX, remind_at: null, repeat: "none", created_at: 1 }, false),
    Faces.plannerItemView({ id: "i2", list_id: "h1", words: "Push-ups", days: ["2026-12-05"], done_today: true, repeat: "none", weekdays: [6], created_at: 1 }, true),
    Faces.plannerItemView({ id: "i4", list_id: "h1", words: "Walk", days: [], done_today: false, repeat: "none", created_at: 1 }, true),
  ];
}

test("the month view marks due days and habit pattern days", () => {
  const view = Faces.plannerMonthView(2026, 11, calendarEntries(), "2026-12-05");
  assert.equal(view.monthName, "December");
  const cells = view.weeks.flat().filter(Boolean);
  assert.equal(cells.length, 31);
  const fifth = cells.find((cell) => cell.stamp === "2026-12-05");
  assert.equal(fifth.isToday, true);
  assert.deepEqual(fifth.dueIds, ["i1"]);
  assert.deepEqual(fifth.habitIds.sort(), ["i2", "i4"]); // Saturday pattern + every-day habit
  const seventh = cells.find((cell) => cell.stamp === "2026-12-07");
  assert.deepEqual(seventh.habitIds, ["i4"]); // the Saturday habit does not stand on Monday
  assert.equal(seventh.dueCount, 0);
});

test("the agenda names a day's due items and its habits with their reading", () => {
  const agenda = Faces.plannerAgendaForDay(calendarEntries(), "2026-12-05");
  assert.deepEqual(agenda.due.map((item) => item.id), ["i1"]);
  const habits = Object.fromEntries(agenda.habits.map((item) => [item.id, item.doneThatDay]));
  assert.deepEqual(habits, { i2: true, i4: false });
  const empty = Faces.plannerAgendaForDay(calendarEntries(), "2026-12-25");
  assert.deepEqual(empty.due, []);
  assert.deepEqual(empty.habits.map((item) => item.id), ["i4"]);
});

/* ---------------- the shell wiring ---------------- */

test("the shell routes My Lists and the inbox, and the home and rail lead to them", () => {
  const appJs = fs.readFileSync(path.join(__dirname, "../dist/app.js"), "utf8");
  assert.ok(appJs.includes('route === "mylists"'), "the router knows My Lists");
  assert.ok(appJs.includes('route === "inbox"'), "the router knows the inbox");
  assert.ok(appJs.includes('href="#/mylists"'), "a labelled door leads to My Lists");
  assert.ok(appJs.includes('href="#/inbox"'), "a labelled door leads to the inbox");
  assert.ok(appJs.includes("Your lists and habits. Only you can see them.") || Faces.PLANNER_INTRO === "Your lists and habits. Only you can see them.");
  assert.equal(Faces.NOTIFICATIONS_INTRO, "Your notifications. Only you can see them.");
});
