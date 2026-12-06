import { coreRequest } from "./coreClient.js";

/* The member's own backup standing, from their own Core: the
 * /api/v1/accounts/me/backup road answers only the signed-in
 * member, about themselves — last run, next run, bytes copied
 * today, and whether the holder's copy is current. */
export async function getMyBackupStatus() {
  return coreRequest("/api/v1/accounts/me/backup");
}

function whenWords(unixSeconds) {
  if (unixSeconds == null || Number.isNaN(Number(unixSeconds))) return null;
  const date = new Date(Number(unixSeconds) * 1000);
  if (Number.isNaN(date.getTime())) return null;
  return date.toLocaleString();
}

/* The backup face's plain words. One shape in, two labelled
 * lines out — the exact lines the Portrait panel shows:
 * "Last backup: …" and "Next backup: …". A standing that has
 * never run says so plainly instead of inventing a time. */
export function backupWords(status) {
  const last = whenWords(status?.last_run_at);
  const next = whenWords(status?.next_run_at);
  const outcome = status?.last_outcome;
  let lastLine;
  if (!last) {
    lastLine = "Last backup: never yet";
  } else if (outcome === "progressing") {
    lastLine = `Last backup: ${last} (still copying — the daily limit paused it; it resumes on its own)`;
  } else if (outcome === "failed") {
    lastLine = `Last backup: ${last} (did not finish — it will try again on its own)`;
  } else {
    lastLine = `Last backup: ${last}`;
  }
  const nextLine = next ? `Next backup: ${next}` : "Next backup: soon — it runs on its own, once a day";
  return { last: lastLine, next: nextLine };
}
