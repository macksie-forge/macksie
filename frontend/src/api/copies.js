import { coreRequest } from "./coreClient.js";

/* How many times each library is backed up, from the member's own
 * Core. Owner only. GET reads the ledger as last verified;
 * the verify road re-checks every copy now. */
export const getCopies = () => coreRequest("/api/v1/copies");
export const verifyCopies = () => coreRequest("/api/v1/copies/verify", { method: "POST" });
export const addCopyPlace = (library, name, kind, path) =>
  coreRequest("/api/v1/copies/places", {
    method: "POST",
    body: JSON.stringify({ library, name, kind, path: path || null }),
  });
export const removeCopyPlace = (id) =>
  coreRequest("/api/v1/copies/places/remove", { method: "POST", body: JSON.stringify({ id }) });

const DAY = 86400;

/* "today", "yesterday", "3 days ago" — plain, never a timestamp. */
export function agoWords(unixSeconds, nowSeconds) {
  if (unixSeconds == null || Number.isNaN(Number(unixSeconds))) return "never";
  const days = Math.floor((Number(nowSeconds) - Number(unixSeconds)) / DAY);
  if (days <= 0) return "today";
  if (days === 1) return "yesterday";
  return `${days} days ago`;
}

function listWords(names) {
  if (names.length <= 1) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

/* The headline for one library. The count is of copies the Core has
 * CONFIRMED; any copy that is behind, stale, unreachable or unchecked
 * is named afterwards in its own words, never folded into the count. */
export function libraryWords(library, nowSeconds) {
  const copies = library.copies || [];
  const counted = copies.filter((c) => c.counted);
  const doubtful = copies.filter((c) => !c.counted);
  const n = counted.length;
  const noun = n === 1 ? "copy" : "copies";
  const where = listWords(counted.map((c) => c.where.toLowerCase()));
  const headline = n === 0
    ? `${library.label} — no confirmed copies`
    : `${library.label} — ${n} ${noun}: ${where}`;
  const checked = counted
    .map((c) => c.verified_at)
    .filter((t) => t != null);
  const oldest = checked.length ? Math.min(...checked) : null;
  const last = oldest == null ? "Not checked yet." : `Last checked ${agoWords(oldest, nowSeconds)}.`;
  const caveats = doubtful.map((c) => `${c.where}: ${c.words}`);
  if (n === 1 && doubtful.length === 0) {
    caveats.push("Only one copy — if this computer is lost, so is this.");
  }
  return { headline, last, caveats, confirmed: n, total: copies.length };
}
