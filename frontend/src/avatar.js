/* Initials for the topbar avatar. Returns "" when there is no real
 * name, so the caller can show the Xu mark instead of a blank box. */
export function avatarInitials(name) {
  const words = String(name || "").trim().split(/[\s.@_-]+/).filter(Boolean);
  if (words.length === 0) return "";
  const first = Array.from(words[0])[0];
  const second = words.length > 1 ? Array.from(words[words.length - 1])[0] : "";
  return (first + second).toUpperCase();
}
