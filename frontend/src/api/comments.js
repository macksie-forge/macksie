import { coreRequest, optionalCoreRequest } from "./coreClient.js";

/* Comments everywhere (Run #10, Lane C2): the shared comment
 * substrate's roads on this Core — one shape on five surfaces
 * (core/src/routes/comments.rs): Herald publications, Harp
 * created shows, Library Plaza wall pictures, Work posts, and
 * Forge repos. Reading a thread, speaking on it, the owner's
 * held list, and the owner's release valve (place publishes,
 * refuse removes — Run #9's valve), exactly Ivy's shape.
 * Everything here stays on the member's own Core. */

/** The base road of one surface's thread. Forge names its
 *  target with two words (owner and repo name); every other
 *  surface names it with one. */
export function commentsBasePath(surface, first, second = "") {
  const a = encodeURIComponent(String(first || ""));
  if (surface === "herald") return `/api/v1/herald/publications/${a}/comments`;
  if (surface === "harp") return `/api/v1/harp/shows/${a}/comments`;
  if (surface === "library") return `/api/v1/library/plaza/${a}/comments`;
  if (surface === "work") return `/api/v1/work/${a}/comments`;
  if (surface === "forge") return `/api/v1/forge/repos/${a}/${encodeURIComponent(String(second || ""))}/comments`;
  return "";
}

export function listThreadComments(surface, first, second = "") {
  return coreRequest(commentsBasePath(surface, first, second));
}

export function postThreadComment(surface, first, second, body, parentCommentId = null) {
  const payload = { body: String(body || "").trim() };
  if (parentCommentId) payload.parent_comment_id = String(parentCommentId);
  return coreRequest(commentsBasePath(surface, first, second), {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
}

/** The owner's held list. The Core answers it only to the
 *  target's owner — anyone else is answered 404, exactly like
 *  a target that does not stand — so this road reads quietly:
 *  null means "no valve for you here", never an error to show. */
export function listHeldThreadComments(surface, first, second = "") {
  const base = commentsBasePath(surface, first, second);
  return base ? optionalCoreRequest(`${base}/held`) : Promise.resolve(null);
}

/** The valve's word on one held comment: place publishes it
 *  for every reader; refusing removes it. Owner only — the
 *  Core refuses anyone else in its own words. */
export function placeThreadComment(surface, first, second, commentId, place) {
  const base = commentsBasePath(surface, first, second);
  return coreRequest(`${base}/${encodeURIComponent(String(commentId || ""))}/place`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ place: !!place }),
  });
}
