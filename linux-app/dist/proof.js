"use strict";

/**
 * Proof — the fact-checking app's pure heart (app #35).
 *
 * "People bring claims here. Together we find the proof and stamp the answer."
 *
 * Plain data in, plain data out: the request bodies the Core's
 * /api/v1/proof roads take, and the words a claim page prints. The
 * face in app.js (route #/proof) only paints what this file decides.
 *
 * HOUSE RULES (canon): no source, no stamp. No algorithm — every
 * list is time order and a "solid" mark never moves a piece of
 * evidence. The vote is a Tally poll, so the count is Tally's count.
 */

/* Wrapped in a function: the desktop loads its scripts as plain browser
 * scripts that share one global scope, and tally.js already owns MONTHS and
 * newestFirst. Nothing here leaks but window.ProofLib. */
(function () {
const PROOF_SENTENCE = "People bring claims here. Together we find the proof and stamp the answer.";
const PROOF_ORDER_WORDS = "Newest first. Never ranked by heat, votes, or talk.";
const PROOF_CENTRE_WORDS = "Proof checks claims about the world. Claims about members, and anything that is really a moderation case, belong to the Centre.";

const PROOF_KINDS = [
  { id: "original_source", name: "Original source", hint: "Where it first came from." },
  { id: "news_report", name: "News report", hint: "A newspaper or broadcast report." },
  { id: "document", name: "Document", hint: "A record, a study, a filing." },
  { id: "photo", name: "Photo", hint: "A picture, or where one first appeared." },
  { id: "someones_post", name: "Someone's post", hint: "What a person said online." },
];

const PROOF_VERDICTS = ["TRUE", "FALSE", "MIXED", "UNPROVEN", "OUTDATED"];

/** The four things a person can vote — the words of the claim's Tally poll. */
const PROOF_VOTES = [
  { id: "true", name: "True" },
  { id: "false", name: "False" },
  { id: "mixed", name: "Mixed" },
  { id: "unproven", name: "Unproven" },
];

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** A date, printed the same everywhere: "14 Dec 2026". */
function printedDate(unix) {
  const d = new Date(Number(unix) * 1000);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}

function kindLabel(kind) {
  const found = PROOF_KINDS.find((k) => k.id === kind);
  return found ? found.name : "Someone's post";
}

/** The Core's ask body. With a Plaza post this is "Check this". */
function claimBody(form) {
  const text = String((form && form.text) || "").trim();
  const post = String((form && form.plaza_post_id) || "").trim();
  if (!text && !post) return { error: "Write the claim first: \"Is it true that…?\"" };
  if (text.length > 500) return { error: "Keep the claim to a sentence or two (500 letters at most)." };
  const body = { text };
  const context = String((form && form.context) || "").trim();
  if (context) body.context = context;
  if (post) body.plaza_post_id = post;
  return { body };
}

/** The Core's evidence body — a label is required, and a link or a few words. */
function evidenceBody(form) {
  const kind = String((form && form.kind) || "");
  if (!PROOF_KINDS.some((k) => k.id === kind)) return { error: "Say what kind of evidence this is." };
  const url = String((form && form.url) || "").trim();
  const note = String((form && form.note) || "").trim();
  if (!url && !note) return { error: "Add a link, or a few words about where it is from." };
  if (url && !/^https?:\/\/\S+$/.test(url)) return { error: "A link starts with http:// or https:// and has no spaces." };
  const body = { kind, note };
  if (url) body.url = url;
  return { body };
}

/** The stamp body. No source, no stamp: key evidence is required. */
function stampBody(form) {
  const verdict = String((form && form.verdict) || "").toUpperCase();
  if (!PROOF_VERDICTS.includes(verdict)) return { error: "Choose the verdict: TRUE, FALSE, MIXED, UNPROVEN, or OUTDATED." };
  const keys = ((form && form.key_evidence) || []).filter(Boolean);
  if (keys.length === 0) return { error: "No source, no stamp. Tick the key evidence the stamp stands on." };
  return { body: { verdict, key_evidence: keys, note: String((form && form.note) || "").trim() } };
}

/** The reopen body: new evidence is part of the same act. */
function reopenBody(form) {
  const made = evidenceBody(form);
  return made.error ? made : { body: { evidence: made.body } };
}

function plural(n, one, many) {
  return n === 1 ? `1 ${one}` : `${n} ${many}`;
}

/** The people's count in plain words: "7 voted · True 2 · False 4 · …" */
function peopleWords(people) {
  if (!people) return "No votes yet.";
  const voters = people.voters || 0;
  if (voters === 0) return "No votes yet.";
  const parts = PROOF_VOTES.map((v) => `${v.name} ${people[v.id] || 0}`);
  return `${plural(voters, "person has voted", "people have voted")} · ${parts.join(" · ")}`;
}

/** Rows for the count bars, in the poll's own fixed order — never sorted by votes. */
function peopleRows(people) {
  const voters = (people && people.voters) || 0;
  return PROOF_VOTES.map((v) => {
    const votes = (people && people[v.id]) || 0;
    const percent = voters > 0 ? Math.round((votes / voters) * 100) : 0;
    return { id: v.id, label: v.name, votes, percent, width: percent };
  });
}

/** The stamp line: verdict, who, when, with the people's count at that moment. */
function stampWords(stamp) {
  if (!stamp) return "";
  return `${stamp.verdict} · stamped by ${stamp.stamped_by} on ${printedDate(stamp.stamped_at_unix)}`;
}

/** Whether stamp and count disagree — both stay visible either way. */
function disagrees(stamp, people) {
  if (!stamp || !people || !people.voters) return false;
  const word = stamp.verdict.toLowerCase();
  if (!PROOF_VOTES.some((v) => v.id === word)) return false;
  const mine = people[word] || 0;
  return PROOF_VOTES.some((v) => v.id !== word && (people[v.id] || 0) > mine);
}

function historyWords(stamp) {
  const base = `${stamp.verdict} — ${stamp.stamped_by}, ${printedDate(stamp.stamped_at_unix)}`;
  return stamp.reopened_at_unix ? `${base} · reopened ${printedDate(stamp.reopened_at_unix)} by ${stamp.reopened_by}` : `${base} · standing`;
}

/** The claim's status line. */
function statusWords(claim) {
  if (claim.status === "settled") return "Settled";
  return claim.ever_stamped ? "Reopened — gathering again" : "Gathering evidence";
}

/** The tag a verdict wears, in one word, for a list card. */
function verdictTag(claim) {
  return claim.stamp ? claim.stamp.verdict : "GATHERING";
}

/** Time order, newest first — the only order any Proof list has. */
const newestFirst = (claims) => [...claims].sort((a, b) => b.created_at_unix - a.created_at_unix);

const ProofLib = {
  PROOF_SENTENCE, PROOF_ORDER_WORDS, PROOF_CENTRE_WORDS, PROOF_KINDS, PROOF_VERDICTS, PROOF_VOTES,
  printedDate, kindLabel, claimBody, evidenceBody, stampBody, reopenBody,
  peopleWords, peopleRows, stampWords, disagrees, historyWords, statusWords, verdictTag, newestFirst,
};

  if (typeof window !== "undefined") window.ProofLib = ProofLib;
  if (typeof module !== "undefined" && module.exports) module.exports = ProofLib;
})();
