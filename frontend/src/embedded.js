/* Embedded mode. The desktop shell stands each React room in an iframe and
   already draws the rail, topbar and dock around it, so a framed room draws
   none of its own. Standalone (browser) rendering is unchanged.
   Plain JS (no JSX) so node --test can import it. */

export function isEmbedded(win = typeof window !== "undefined" ? window : undefined) {
  if (!win) return false;
  try {
    return win.top !== win;
  } catch {
    // A cross-origin parent throws on access; that is still a frame.
    return true;
  }
}

// Wards that have a real room of their own in this build (everything but the
// placeholder WardPage wards). Inside the desktop shell these are open and
// usable, so the ward list there must not call them "In development".
export const OPEN_ROOMS = [
  "manor", "plaza", "herald", "portrait", "court", "vault", "sanctuary", "harp",
  "ivy", "treasury", "patronage", "guild", "melee", "sentinel", "chronicle", "forge",
];

export function wardStateLabel(ward, embedded) {
  if (embedded && OPEN_ROOMS.includes(ward.slug)) return "Open";
  if (ward.status === "live") return "Live";
  if (ward.status === "progress") return "In development";
  return "Planned";
}
