"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const Faces = require("../dist/faces.js");

/* Run 9 lane A wave 2 — MY CONTACTS in the desktop app: a fake
 * Core speaking the contacts roads exactly as
 * core/src/routes/contacts.rs shapes them, in the planner
 * suite's style. Calls are recorded so the wire — paths and
 * bodies — is proven, not just the shaping. All people here
 * are plainly fake fixtures. */

function fakeContactsWorld() {
  const calls = [];
  let nextId = 3;
  const book = [
    { id: "c1", name: "Ada Fixture", phones: ["555-0100", "555-0101"], emails: ["ada@example.com"], address: "1 Fixture Lane", note: "A made-up person", created_at: 100, updated_at: 150 },
    { id: "c2", name: "Bob Fixture", phones: [], emails: [], address: null, note: null, created_at: 90, updated_at: 90 },
  ];
  const authedRequest = async (method, path, body) => {
    calls.push({ method, path, body });
    if (method === "GET" && path === "/api/v1/contacts") {
      return { contacts: book };
    }
    if (method === "POST" && path === "/api/v1/contacts") {
      const made = { id: `c${nextId++}`, ...body, created_at: 200, updated_at: 200 };
      book.push(made);
      return made;
    }
    const edit = path.match(/^\/api\/v1\/contacts\/([^/]+)\/edit$/);
    if (method === "POST" && edit) {
      const found = book.find((entry) => entry.id === edit[1]);
      if (!found) throw new Error("No such contact.");
      Object.assign(found, body, { updated_at: 300 });
      return found;
    }
    const remove = path.match(/^\/api\/v1\/contacts\/([^/]+)\/remove$/);
    if (method === "POST" && remove) {
      const index = book.findIndex((entry) => entry.id === remove[1]);
      if (index < 0) throw new Error("No such contact.");
      book.splice(index, 1);
      return { removed: true };
    }
    if (method === "POST" && path === "/api/v1/contacts/import") {
      if (body.contacts.length > 500) throw new Error("A batch import carries at most 500 contacts.");
      const created = body.contacts.map((input) => {
        const made = { id: `c${nextId++}`, ...input, created_at: 400, updated_at: 400 };
        book.push(made);
        return made;
      });
      return { imported: created.length, contacts: created };
    }
    throw new Error(`unmapped road ${method} ${path}`);
  };
  const faces = Faces.createFaces({ authedRequest, rawRequest: null });
  return { calls, book, authedRequest, faces };
}

test("a contact shapes for the room, nulls standing as nothing", () => {
  const view = Faces.contactView({
    id: "c1", name: "Ada Fixture", phones: ["555-0100"], emails: ["ada@example.com"],
    address: "1 Fixture Lane", note: "A made-up person", created_at: 100, updated_at: 150,
  });
  assert.deepEqual(view, {
    id: "c1", name: "Ada Fixture", phones: ["555-0100"], emails: ["ada@example.com"],
    address: "1 Fixture Lane", note: "A made-up person", createdAt: 100, updatedAt: 150,
  });
  const bare = Faces.contactView({ id: "c2", name: "Bob Fixture", phones: [], emails: [], address: null, note: null });
  assert.equal(bare.address, null);
  assert.equal(bare.note, null);
  assert.deepEqual(bare.phones, []);
  assert.equal(Faces.contactView(null), null);
});

test("the book reads whole from the list road's shape", () => {
  const view = Faces.contactsView({
    contacts: [
      { id: "c1", name: "Ada Fixture" },
      { id: "c2", name: "Bob Fixture" },
    ],
  });
  assert.deepEqual(view.contacts.map((c) => c.name), ["Ada Fixture", "Bob Fixture"]);
  assert.deepEqual(Faces.contactsView({}).contacts, []);
  assert.deepEqual(Faces.contactsView(null).contacts, []);
});

test("an input body trims, drops empties, and nulls the blanks", () => {
  const body = Faces.contactInputRequest({
    name: "  Ada Fixture ",
    phones: [" 555-0100 ", "", "555-0101"],
    emails: ["ada@example.com"],
    address: " 1 Fixture Lane ",
    note: "   ",
  });
  assert.deepEqual(body, {
    name: "Ada Fixture",
    phones: ["555-0100", "555-0101"],
    emails: ["ada@example.com"],
    address: "1 Fixture Lane",
    note: null,
  });
});

test("the search reads names only, on this desk", () => {
  const book = Faces.contactsView({
    contacts: [
      { id: "c1", name: "Ada Fixture", phones: ["555-0100"] },
      { id: "c2", name: "Bob Fixture", phones: ["555-0199"] },
    ],
  }).contacts;
  assert.equal(Faces.contactsFilterByName(book, "").length, 2);
  assert.equal(Faces.contactsFilterByName(book, "  ").length, 2);
  assert.deepEqual(Faces.contactsFilterByName(book, "ada").map((c) => c.id), ["c1"]);
  assert.deepEqual(Faces.contactsFilterByName(book, "FIXTURE").map((c) => c.id), ["c1", "c2"]);
  assert.deepEqual(Faces.contactsFilterByName(book, "555-0100"), [], "numbers are not names");
  assert.deepEqual(Faces.contactsFilterByName(book, "Nobody"), []);
});

test("the count speaks plainly", () => {
  assert.equal(Faces.contactsCountWords(0), "No contacts.");
  assert.equal(Faces.contactsCountWords(1), "1 contact.");
  assert.equal(Faces.contactsCountWords(7), "7 contacts.");
});

test("import chunks never exceed the Core's cap", () => {
  assert.deepEqual(Faces.contactsImportChunks([]), []);
  const inputs = Array.from({ length: 1200 }, (_, i) => ({ name: `Fixture ${i}` }));
  const chunks = Faces.contactsImportChunks(inputs);
  assert.deepEqual(chunks.map((chunk) => chunk.length), [500, 500, 200]);
  assert.equal(Faces.CONTACT_IMPORT_CHUNK, 500);
  const body = Faces.contactImportRequest([Faces.contactInputRequest({ name: "Ada Fixture" })]);
  assert.deepEqual(body, { contacts: [{ name: "Ada Fixture", phones: [], emails: [], address: null, note: null }] });
  assert.deepEqual(Faces.contactImportedView({ imported: 3, contacts: [] }), { imported: 3 });
  assert.deepEqual(Faces.contactImportedView({ contacts: [{}, {}] }), { imported: 2 });
});

/* ---------------- the wire, through the faces object ---------------- */

test("the faces object walks every contacts road", async () => {
  const { calls, faces } = fakeContactsWorld();
  assert.ok(faces, "the faces factory stands in faces.js");

  const book = await faces.contactsList();
  assert.deepEqual(book.contacts.map((c) => c.name), ["Ada Fixture", "Bob Fixture"]);
  assert.deepEqual(calls[0], { method: "GET", path: "/api/v1/contacts", body: null });

  const made = await faces.contactsCreate({
    name: "Cyd Fixture", phones: ["555-0102"], emails: [], address: "", note: "Made up too",
  });
  assert.equal(made.name, "Cyd Fixture");
  assert.deepEqual(calls[1], {
    method: "POST",
    path: "/api/v1/contacts",
    body: { name: "Cyd Fixture", phones: ["555-0102"], emails: [], address: null, note: "Made up too" },
  });

  const edited = await faces.contactsEdit("c1", {
    name: "Ada Fixture-Lovelace", phones: ["555-0100"], emails: ["ada@example.com"], address: null, note: null,
  });
  assert.equal(edited.name, "Ada Fixture-Lovelace");
  assert.equal(edited.address, null, "an explicit null clears the address on the edit road");
  assert.deepEqual(calls[2].path, "/api/v1/contacts/c1/edit");

  const removed = await faces.contactsRemove("c2");
  assert.deepEqual(removed, { removed: true });
  assert.deepEqual(calls[3], { method: "POST", path: "/api/v1/contacts/c2/remove", body: {} });

  const imported = await faces.contactsImport([{ name: "Dee Fixture" }, { name: "Eli Fixture" }]);
  assert.deepEqual(imported, { imported: 2 });
  assert.equal(calls[4].path, "/api/v1/contacts/import");
  assert.equal(calls[4].body.contacts.length, 2);
});

/* ---------------- the shell wiring ---------------- */

test("the shell routes Contacts, and the rails lead to it", () => {
  const appJs = fs.readFileSync(path.join(__dirname, "../dist/app.js"), "utf8");
  assert.ok(appJs.includes('route === "contacts"'), "the router knows Contacts");
  assert.ok(appJs.includes('href="#/contacts"'), "a labelled door leads to Contacts");
  assert.ok(appJs.includes("renderContactsFace"), "the face renders");
  assert.ok(appJs.includes("bindContactsFace"), "the face binds");
  assert.equal(Faces.CONTACTS_INTRO, "Your address book. Only you can see it.");
});
