"use strict";

/**
 * Tally — the polling app's pure heart (app #34).
 *
 * "Ask a question, let people vote, watch the count together."
 *
 * Everything here is plain data in, plain data out: the request
 * bodies the Core's /api/v1/tally roads take, and the words and
 * numbers a poll card shows. The face in app.js (route #/tally)
 * only paints what this file decides, so the same decisions can be
 * tested without a window.
 *
 * FAIRNESS LAW (canon): counts are counts. Nothing in this file
 * weights, boosts, or ranks. The two orderings Tally has are
 * `newestFirst` and `closingSoonFirst`, both by time alone.
 */

const TALLY_SENTENCE = "Ask a question, let people vote, watch the count together.";
const TALLY_ORDER_WORDS = "Newest first, and soonest-closing first. Never ranked by votes or comments.";

const TALLY_KINDS = [
  { id: "pick_one", name: "Pick one", hint: "Everyone chooses a single answer." },
  { id: "pick_many", name: "Pick many", hint: "Everyone ticks every answer they like." },
  { id: "ranked", name: "Rank them", hint: "Everyone puts the choices in order." },
  { id: "rate", name: "Rate it", hint: "One to five stars." },
  { id: "scale", name: "Slide the scale", hint: "A slider from 0 to 100." },
  { id: "yes_no", name: "Yes or No", hint: "One tap." },
];

const TALLY_CLOSES = [
  { id: "hour", name: "In an hour" },
  { id: "day", name: "In a day" },
  { id: "week", name: "In a week" },
  { id: "never", name: "Never" },
];

const TALLY_RESULT_MODES = [
  { id: "bars", name: "Bars" },
  { id: "percent", name: "Percentages" },
  { id: "numbers", name: "Numbers" },
];

const TALLY_ATTACH = [
  { id: "", name: "Just Tally" },
  { id: "plaza", name: "A Plaza post" },
  { id: "commons", name: "A Commons topic" },
  { id: "room", name: "A Room (members only)" },
];

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/** A time, printed the same everywhere: "Mon 14 Dec 2026, 18:20 UTC". */
function printedTime(unix) {
  const d = new Date(Number(unix) * 1000);
  const two = (n) => String(n).padStart(2, "0");
  return `${DAYS[d.getUTCDay()]} ${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}, ${two(d.getUTCHours())}:${two(d.getUTCMinutes())} UTC`;
}

function leftWords(seconds) {
  const s = Math.max(0, Math.floor(seconds));
  if (s < 90) return "under a minute";
  if (s < 3600) return `${Math.round(s / 60)} minutes`;
  if (s < 86400) { const h = Math.round(s / 3600); return h === 1 ? "1 hour" : `${h} hours`; }
  const d = Math.round(s / 86400);
  return d === 1 ? "1 day" : `${d} days`;
}

/** The deadline line every poll prints. FINAL once closed. */
function deadlineWords(poll, nowUnix) {
  if (poll.final || poll.closed_at_unix) return `FINAL — closed ${printedTime(poll.closed_at_unix)}`;
  if (!poll.closes_at_unix) return "Never closes — the asker will close it";
  return `Closes ${printedTime(poll.closes_at_unix)} (${leftWords(poll.closes_at_unix - nowUnix)} left)`;
}

const KIND_WORDS = { pick_one: "Pick one", pick_many: "Pick many", ranked: "Rank them", rate: "Rate it", scale: "Slide the scale" };

function kindWords(poll) {
  return poll.yes_no ? "Yes or No" : KIND_WORDS[poll.kind] || "Poll";
}

function votingWords(poll) {
  const parts = [poll.named ? "Named votes: your vote shows on your Wall" : "Quiet votes: counts only, never who"];
  if (poll.hide_until_voted) parts.push("results appear after you vote");
  if (!poll.allow_change) parts.push("votes are locked once cast");
  return parts.join(" · ");
}

/** Build the Core's create body from the ask form. Returns {body} or {error}. */
function pollCreateBody(form) {
  const question = String((form && form.question) || "").trim();
  if (!question) return { error: "Write your question first." };
  const kindId = (form && form.kind) || "pick_one";
  const yesNo = kindId === "yes_no";
  const body = {
    question,
    kind: yesNo ? "pick_one" : kindId,
    yes_no: yesNo,
    closes_in: (form && form.closes_in) || "day",
    allow_change: !(form && form.lock_votes),
    named: !!(form && form.named),
    hide_until_voted: !!(form && form.hide_until_voted),
  };
  if (!yesNo && kindId !== "rate" && kindId !== "scale") {
    const labels = (form && form.choices ? form.choices : []).map((c) => (typeof c === "string" ? { label: c } : c))
      .map((c) => ({ label: String(c.label || "").trim(), ...(c.photo ? { photo: String(c.photo).trim() } : {}) }))
      .filter((c) => c.label);
    if (labels.length < 2) return { error: "Give at least two choices." };
    if (labels.length > 6) return { error: "Six choices at most." };
    body.choices = labels;
  } else {
    body.choices = [];
  }
  const surface = form && form.attach_surface;
  if (surface) {
    const target = String((form && form.attach_target) || "").trim();
    if (!target) return { error: "Say which post, topic or room this poll belongs to." };
    body.attach = { surface, target_id: target };
  }
  return { body };
}

/** The Core's answer body for what the voter picked. */
function answerBody(poll, picked) {
  if (poll.kind === "rate") return { answer: { type: "rating", value: Number(picked) } };
  if (poll.kind === "scale") return { answer: { type: "scale", value: Number(picked) } };
  if (poll.kind === "ranked") return { answer: { type: "ranking", value: [...picked] } };
  return { answer: { type: "choices", value: Array.isArray(picked) ? [...picked] : [picked] } };
}

function percent(part, whole) {
  return whole > 0 ? Math.round((part / whole) * 100) : 0;
}

/**
 * The rows a poll's count draws, in the poll's own choice order — never
 * sorted by votes. `mode` is bars | percent | numbers; each row carries
 * all three so the face can switch without asking the Core again.
 */
function resultRows(poll) {
  const counts = poll.counts;
  if (!counts) return [];
  const voters = counts.voters || 0;
  if (poll.kind === "rate") {
    return counts.stars.map((n, i) => ({ label: `${i + 1} ★`, votes: n, percent: percent(n, voters), width: percent(n, voters) }));
  }
  if (poll.kind === "scale") {
    return counts.bands.map((n, i) => ({ label: `${i * 10}–${i === 9 ? 100 : i * 10 + 9}`, votes: n, percent: percent(n, voters), width: percent(n, voters) }));
  }
  if (poll.kind === "ranked") {
    const top = Math.max(1, ...counts.choices.map((c) => c.points));
    return counts.choices.map((c) => ({ label: c.label, votes: c.first_places, points: c.points, percent: percent(c.first_places, voters), width: Math.round((c.points / top) * 100), note: `${c.first_places} first place · ${c.points} points` }));
  }
  return counts.choices.map((c) => ({ label: c.label, votes: c.votes, percent: percent(c.votes, voters), width: percent(c.votes, voters) }));
}

function summaryWords(poll) {
  const counts = poll.counts;
  if (!counts) return "Vote to see the count.";
  const v = counts.voters;
  const people = v === 1 ? "1 person has voted" : `${v} people have voted`;
  if ((poll.kind === "rate" || poll.kind === "scale") && v > 0) return `${people} · average ${counts.average}`;
  return people;
}

const newestFirst = (polls) => [...polls].sort((a, b) => b.created_at_unix - a.created_at_unix);
const closingSoonFirst = (polls) => [...polls].filter((p) => !p.final && p.closes_at_unix).sort((a, b) => a.closes_at_unix - b.closes_at_unix);

const TallyLib = {
  TALLY_SENTENCE, TALLY_ORDER_WORDS, TALLY_KINDS, TALLY_CLOSES, TALLY_RESULT_MODES, TALLY_ATTACH,
  printedTime, leftWords, deadlineWords, kindWords, votingWords,
  pollCreateBody, answerBody, resultRows, summaryWords, newestFirst, closingSoonFirst,
};

if (typeof window !== "undefined") window.TallyLib = TallyLib;
if (typeof module !== "undefined" && module.exports) module.exports = TallyLib;
