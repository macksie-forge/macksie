import { useCallback, useEffect, useRef, useState } from "react";
import { coreBaseUrl, coreBlobRequest, coreRequest } from "../api/coreClient";
import XuEmpty from "../components/XuEmpty";

/*
 * The Ivy feed (Run #3, Lane 1b, React face): the same vertical
 * river the desktop dist face and the Android app carry — Following
 * first, then Latest, newest first, cursor paginated, no ranking
 * and no recommendations. A like is a 👍 Rise through the Ten
 * Marks; the counts settle from the Core's answer. Pure paging /
 * toggle logic stands in linux-app/dist/ivy.js for the dist face
 * and in IvyModels.kt on Android; this face keeps the same rules
 * in the small helpers below.
 *
 * Autoplay follows the browser's rule: clips start muted, and the
 * first interaction unmutes the living clip. The next clip is
 * preloaded two ways: preload="auto" on its <video>, and one Range
 * ask for its head (bytes=0-262143, answered 206) in the plain
 * browser face — through the Tauri bridge the element preload
 * carries it, as on the dist face.
 */

const FEEDS = [
  { key: "following", label: "Following", path: "/api/v1/ivy/feed/following" },
  { key: "latest", label: "Latest", path: "/api/v1/ivy/feed/latest" },
];
const RANGE_HEADER = "bytes=0-262143";

/* The feed plays through the public stream road: a <video> element
 * cannot send the Core's auth header, and the owner's road asks for
 * it, so every clip used to fail to play. Feed clips are all public. */
function streamUrl(videoId) {
  return `${coreBaseUrl()}/api/v1/ivy/public/videos/${encodeURIComponent(videoId)}/stream`;
}
function coverUrl(videoId) {
  return `${coreBaseUrl()}/api/v1/ivy/videos/${encodeURIComponent(videoId)}/cover`;
}

/* The creator's own captions, off until the viewer turns them on.
 * A <track> cannot send the Core's auth header, so the file is
 * fetched with the shared helper and attached as a blob address —
 * and only once asked for, so no clip waits on it to start. */
export function CaptionTrack({ videoId, on, onFail }) {
  const trackRef = useRef(null);
  const [wanted, setWanted] = useState(on);
  const [src, setSrc] = useState("");

  useEffect(() => { if (on) setWanted(true); }, [on]);

  useEffect(() => {
    if (!wanted) return undefined;
    let live = true;
    let url = "";
    coreBlobRequest(`/api/v1/ivy/videos/${encodeURIComponent(videoId)}/captions`)
      .then((blob) => {
        if (!live) return;
        url = URL.createObjectURL(new Blob([blob], { type: "text/vtt" }));
        setSrc(url);
      })
      .catch(() => { if (live) onFail?.("The captions for this video could not be loaded."); });
    return () => { live = false; if (url) URL.revokeObjectURL(url); };
  }, [wanted, videoId]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    const track = trackRef.current?.track;
    if (track) track.mode = on ? "showing" : "disabled";
  }, [on, src]);

  return <track ref={trackRef} kind="captions" src={src || undefined} srcLang="und" label="Captions" />;
}

async function prefetchHead(videoId) {
  if (window.__TAURI_INTERNALS__?.invoke) return;
  try {
    const headers = { Range: RANGE_HEADER };
    if (window.MACKSIE_AUTH_TOKEN) headers.Authorization = `Bearer ${window.MACKSIE_AUTH_TOKEN}`;
    const response = await fetch(streamUrl(videoId), { headers });
    if (response.body) await response.body.cancel();
  } catch { /* a cold next clip is a slower swipe, never an error */ }
}

export default function IvyFeed() {
  const [kind, setKind] = useState("following");
  const [items, setItems] = useState([]);
  const [cursor, setCursor] = useState(null);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState(null);
  const [risen, setRisen] = useState(() => new Set());
  const [captionsOn, setCaptionsOn] = useState(false);
  const [active, setActive] = useState(0);
  const [commentsFor, setCommentsFor] = useState(null);
  const [comments, setComments] = useState(null);
  const [draft, setDraft] = useState("");
  const [creator, setCreator] = useState(null);
  const [follows, setFollows] = useState([]);
  const feedRef = useRef(null);
  const interactedRef = useRef(false);
  const loadingRef = useRef(false);

  const load = useCallback(async (feedKind, usedCursor, replace) => {
    if (loadingRef.current) return;
    loadingRef.current = true;
    try {
      const feed = FEEDS.find((f) => f.key === feedKind) || FEEDS[0];
      const query = `?limit=20${usedCursor ? `&cursor=${encodeURIComponent(usedCursor)}` : ""}`;
      const page = await coreRequest(`${feed.path}${query}`);
      const fresh = (page.items || []).filter(
        (clip) => !items.some((held) => held.video_id === clip.video_id),
      );
      setItems((held) => {
        const seen = new Set(held.map((clip) => clip.video_id));
        const merged = replace ? [] : [...held];
        for (const clip of page.items || []) {
          if (seen.has(clip.video_id)) continue;
          seen.add(clip.video_id);
          merged.push(clip);
        }
        return merged;
      });
      setCursor(page.next_cursor && page.next_cursor !== usedCursor ? page.next_cursor : null);
      setLoaded(true);
      setError(null);
      void fresh;
    } catch (err) {
      setError(err.message);
    } finally {
      loadingRef.current = false;
    }
  }, [items]);

  useEffect(() => {
    setItems([]);
    setCursor(null);
    setLoaded(false);
    setActive(0);
    load(kind, null, true);
    coreRequest("/api/v1/ivy/follows")
      .then((json) => setFollows(json.follows || []))
      .catch(() => {});
  }, [kind]); // eslint-disable-line react-hooks/exhaustive-deps

  // The slide standing mostly in view is the one that plays.
  useEffect(() => {
    const root = feedRef.current;
    if (!root) return undefined;
    const observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting && entry.intersectionRatio >= 0.6) {
          setActive(Number(entry.target.dataset.index || 0));
        }
      }
    }, { root, threshold: [0.6] });
    root.querySelectorAll(".ivy-feed-slide").forEach((slide) => observer.observe(slide));
    return () => observer.disconnect();
  }, [items]);

  useEffect(() => {
    const root = feedRef.current;
    if (!root) return;
    root.querySelectorAll("video").forEach((video, index) => {
      if (index === active) {
        video.muted = !interactedRef.current;
        video.play().catch(() => {});
      } else {
        video.pause();
      }
    });
    const next = items[active + 1];
    if (next) prefetchHead(next.video_id);
    if (cursor && active >= items.length - 3) load(kind, cursor, false);
  }, [active, items, cursor, kind, load]);

  function goTo(index) {
    const root = feedRef.current;
    const slide = root?.querySelector(`.ivy-feed-slide[data-index="${index}"]`);
    if (slide) slide.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  function onWheel(event) {
    event.preventDefault();
    interactedRef.current = true;
    const now = Date.now();
    if (now - (onWheel.at || 0) < 450) return;
    onWheel.at = now;
    if (event.deltaY > 0) goTo(Math.min(active + 1, items.length - 1));
    else if (event.deltaY < 0) goTo(Math.max(active - 1, 0));
  }

  function onKey(event) {
    if (event.key === "ArrowDown" || event.key === "j") { interactedRef.current = true; goTo(Math.min(active + 1, items.length - 1)); }
    if (event.key === "ArrowUp" || event.key === "k") { interactedRef.current = true; goTo(Math.max(active - 1, 0)); }
  }

  async function toggleRise(clip) {
    const id = clip.video_id;
    setRisen((held) => {
      const next = new Set(held);
      if (next.has(id)) next.delete(id); else next.add(id);
      return next;
    });
    setItems((held) => held.map((item) => item.video_id === id
      ? { ...item, mark_counts: { ...item.mark_counts, rise: Math.max(0, (item.mark_counts?.rise || 0) + (risen.has(id) ? -1 : 1)) } }
      : item));
    try {
      const result = await coreRequest(`/api/v1/ivy/videos/${encodeURIComponent(id)}/like`, { method: "POST", body: "{}" });
      setItems((held) => held.map((item) => item.video_id === id
        ? { ...item, mark_counts: result.counts } : item));
      setRisen((held) => {
        const next = new Set(held);
        if ((result.viewer_marks || []).includes("rise")) next.add(id); else next.delete(id);
        return next;
      });
    } catch (err) {
      setError(err.message);
    }
  }

  async function openComments(clip) {
    setCommentsFor(clip);
    setComments(null);
    try {
      setComments(await coreRequest(`/api/v1/ivy/videos/${encodeURIComponent(clip.video_id)}/comments`));
    } catch (err) {
      setError(err.message);
      setComments([]);
    }
  }

  async function postComment() {
    if (!commentsFor) return;
    if (!draft.trim()) { setError("Write a comment first — the comment box is empty."); return; }
    try {
      const comment = await coreRequest(
        `/api/v1/ivy/videos/${encodeURIComponent(commentsFor.video_id)}/comments`,
        { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ body: draft.trim() }) },
      );
      setComments((held) => [...(held || []), comment]);
      setItems((held) => held.map((item) => item.video_id === commentsFor.video_id
        ? { ...item, comment_count: (item.comment_count || 0) + 1 } : item));
      setDraft("");
    } catch (err) {
      setError(err.message);
    }
  }

  async function openCreator(name) {
    try {
      const page = await coreRequest(`/api/v1/ivy/creators/${encodeURIComponent(name)}?limit=20`);
      setCreator(page);
      const json = await coreRequest("/api/v1/ivy/follows").catch(() => null);
      if (json) setFollows(json.follows || []);
    } catch (err) {
      setError(err.message);
    }
  }

  async function toggleFollow() {
    if (!creator) return;
    const name = creator.creator;
    const following = follows.includes(name);
    try {
      const json = following
        ? await coreRequest(`/api/v1/ivy/follows/${encodeURIComponent(name)}`, { method: "DELETE" })
        : await coreRequest("/api/v1/ivy/follows", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ creator: name }) });
      setFollows(json.follows || []);
      setCreator((held) => ({ ...held, follower_count: held.follower_count + (following ? -1 : 1) }));
    } catch (err) {
      setError(err.message);
    }
  }

  if (creator) {
    const following = follows.includes(creator.creator);
    return (
      <section className="ivy-feed-box">
        <button type="button" onClick={() => setCreator(null)}>‹ Back to the feed</button>
        <h2>{creator.creator}</h2>
        <p>{creator.follower_count} following · {creator.items.length} clips in hand</p>
        <button type="button" onClick={toggleFollow}>{following ? "Unfollow" : "Follow"}</button>
        <div className="ivy-feed-creator-clips">
          {creator.items.map((clip) => (
            <p key={clip.video_id}>{clip.title} · 👍 {clip.mark_counts?.rise || 0} · 💬 {clip.comment_count || 0}</p>
          ))}
        </div>
      </section>
    );
  }

  return (
    <section className="ivy-feed-box">
      <div className="ivy-feed-switch" role="tablist" aria-label="Ivy feeds">
        {FEEDS.map((feed) => (
          <button
            key={feed.key}
            type="button"
            className={kind === feed.key ? "active" : ""}
            onClick={() => { interactedRef.current = true; setKind(feed.key); }}
          >{feed.label}</button>
        ))}
        <span>Newest first. No ranking, no recommendations.</span>
      </div>
      {error && <div className="ivy-notice error">{error}</div>}
      {!loaded ? <p>Loading…</p>
        : items.length === 0 ? (
          <XuEmpty className="ivy-empty" text={kind === "following"
            ? "Nothing here yet. Follow a creator, and their new clips will stand here, newest first."
            : "Nothing climbs the Ivy yet. Add the first clip below."} />
        ) : (
          <div
            className="ivy-feed-river"
            ref={feedRef}
            onWheel={onWheel}
            onKeyDown={onKey}
            tabIndex={0}
          >
            {items.map((clip, index) => (
              <article className="ivy-feed-slide" data-index={index} key={clip.video_id}>
                <video
                  src={streamUrl(clip.video_id)}
                  poster={clip.cover_file_name ? coverUrl(clip.video_id) : undefined}
                  loop
                  playsInline
                  preload={index <= active + 1 ? "auto" : "metadata"}
                  onClick={(event) => {
                    interactedRef.current = true;
                    const video = event.currentTarget;
                    if (video.paused) { video.muted = false; video.play().catch(() => {}); }
                    else video.pause();
                  }}
                >
                  {clip.captions_file_name && (
                    <CaptionTrack videoId={clip.video_id} on={captionsOn && index === active} onFail={setError} />
                  )}
                </video>
                <div className="ivy-feed-overlay">
                  <button type="button" onClick={() => openCreator(clip.author_identity)}>
                    {clip.author_identity}
                  </button>
                  <p>{clip.description ? `${clip.title} — ${clip.description}` : clip.title}</p>
                </div>
                <div className="ivy-feed-hands">
                  {clip.captions_file_name && (
                    <button type="button" aria-pressed={captionsOn} onClick={() => setCaptionsOn((held) => !held)}>
                      {captionsOn ? "Captions on" : "Captions off"}
                    </button>
                  )}
                  <button type="button" onClick={() => toggleRise(clip)}>
                    {risen.has(clip.video_id) ? "👍 Risen" : "👍 Rise"} · {clip.mark_counts?.rise || 0}
                  </button>
                  <button type="button" onClick={() => openComments(clip)}>
                    💬 {clip.comment_count || 0}
                  </button>
                </div>
              </article>
            ))}
          </div>
        )}
      {commentsFor && (
        <div className="ivy-feed-comments">
          <div>
            <strong>Comments — {commentsFor.title}</strong>
            <button type="button" onClick={() => setCommentsFor(null)}>Close</button>
          </div>
          {comments === null ? <p>Loading…</p>
            : comments.length === 0 ? <XuEmpty className="xu-empty--compact" text="No words yet. Speak the first one." />
              : comments.map((comment) => (
                <p key={comment.comment_id}>
                  <strong>{comment.author_identity}</strong>{" "}
                  {comment.held ? `${comment.body} (held for the Table)` : comment.body}
                </p>
              ))}
          <label htmlFor="ivy-feed-comment">Add a comment</label>
          <textarea
            id="ivy-feed-comment"
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            rows={2}
            placeholder="Your words on this clip"
          />
          <button type="button" onClick={postComment}>Post comment</button>
        </div>
      )}
    </section>
  );
}
