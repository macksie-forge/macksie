/* Share to the Plaza from any room. The thing shared waits in this
   tab's sessionStorage (same origin as the shell and every framed room)
   and the Plaza picks it up when it opens. Plain JS so node --test can
   import it. */
import { isEmbedded } from "./embedded.js";

export const SHARE_KEY = "macksie.share.pending";
const KINDS = ["link", "photo", "story", "book", "track", "video", "live", "place", "app"];

export function shareItem({ kind = "link", url, title = "", image = "", note = "" }) {
  if (!url) return null;
  return { kind: KINDS.includes(kind) ? kind : "link", url: String(url), title: String(title).slice(0, 300), image: String(image || ""), note: String(note).slice(0, 300) };
}

export function shareToPlaza(thing, win = window) {
  const item = shareItem(thing);
  if (!item) return false;
  try { win.sessionStorage.setItem(SHARE_KEY, JSON.stringify(item)); } catch { /* private mode: the URL carries it */ }
  if (isEmbedded(win)) {
    try { win.top.location.hash = "#/ward/plaza"; return true; } catch { /* fall through */ }
  }
  const q = new URLSearchParams({ share_url: item.url, share_title: item.title, share_kind: item.kind, share_image: item.image });
  win.location.href = `/plaza?${q}`;
  return true;
}

/** The waiting share, taken once (from storage, or the page's own address). */
export function takePendingShare(win = window) {
  try {
    const raw = win.sessionStorage.getItem(SHARE_KEY);
    if (raw) { win.sessionStorage.removeItem(SHARE_KEY); return shareItem(JSON.parse(raw)); }
  } catch { /* nothing waiting */ }
  try {
    const q = new URLSearchParams(win.location.search);
    if (q.get("share_url")) return shareItem({ kind: q.get("share_kind") || "link", url: q.get("share_url"), title: q.get("share_title") || "", image: q.get("share_image") || "" });
  } catch { /* none */ }
  return null;
}
