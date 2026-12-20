import { useCallback, useEffect, useRef, useState } from "react";
import { coreBaseUrl, coreBlobRequest, coreRequest, tauriInvoke } from "../api/coreClient";
import XuEmpty from "../components/XuEmpty";
import { FiChevronLeft, FiFilm, FiFlag, FiHeart, FiMessageCircle, FiShare2, FiType, FiX } from "react-icons/fi";
import { TipButton } from "../components/TipJar";
import { shareToPlaza } from "../share";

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
  { key: "foryou", label: "For You", hint: "What people are loving, cooled by age, two per maker", path: "/api/v1/ivy/feed/foryou" },
  { key: "following", label: "Following", hint: "The makers you follow", path: "/api/v1/ivy/feed/following" },
  { key: "latest", label: "Newest", hint: "Everyone, newest first", path: "/api/v1/ivy/feed/latest" },
];
/* Ivy's three modes (founder 2026-12-18: "three modes short medium long
 * and medieval themed language"). */
const MODES = [
  { key: "", label: "All", hint: "Every length" },
  { key: "short", label: "Glimpses", hint: "Up to 30 seconds" },
  { key: "medium", label: "Tales", hint: "Up to 5 minutes" },
  { key: "long", label: "Sagas", hint: "Up to 30 minutes" },
];
const RANGE_HEADER = "bytes=0-262143";

/** A maker's short name: "knight.macksie.local" reads as "knight". */
export function shortName(identity) {
  return String(identity || "").split(".")[0] || "someone";
}
function count(n) {
  const v = Number(n) || 0;
  return v >= 1e6 ? `${(v / 1e6).toFixed(1)}M` : v >= 1e3 ? `${(v / 1e3).toFixed(1)}K` : String(v);
}

function streamUrl(videoId) {
  return `${coreBaseUrl()}/api/v1/ivy/videos/${encodeURIComponent(videoId)}/stream`;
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
  if (tauriInvoke()) return;
  try {
    const headers = { Range: RANGE_HEADER };
    if (window.MACKSIE_AUTH_TOKEN) headers.Authorization = `Bearer ${window.MACKSIE_AUTH_TOKEN}`;
    const response = await fetch(streamUrl(videoId), { headers });
    if (response.body) await response.body.cancel();
  } catch { /* a cold next clip is a slower swipe, never an error */ }
}

export default function IvyFeed() {
  const [kind, setKind] = useState("foryou");
  const [mode, setMode] = useState("");
  const [summoned, setSummoned] = useState(() => new Set());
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
      const query = `?limit=20${mode ? `&format=${mode}` : ""}${usedCursor ? `&cursor=${encodeURIComponent(usedCursor)}` : ""}`;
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
  }, [items, mode]);

  useEffect(() => {
    setItems([]);
    setCursor(null);
    setLoaded(false);
    setActive(0);
    load(kind, null, true);
    coreRequest("/api/v1/ivy/follows")
      .then((json) => setFollows(json.follows || []))
      .catch(() => {});
  }, [kind, mode]); // eslint-disable-line react-hooks/exhaustive-deps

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

  // Ivy's signature (docs/APPS-PLAN.md): a Rise lifts three small purple
  // butterflies off the spot, once. Quiet when the person asks for less motion.
  function butterflyBurst(host, x, y) {
    if (!host || window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;
    [-1, 0, 1].forEach((side, i) => {
      const fly = document.createElement("span");
      fly.className = "ivy-fly";
      fly.setAttribute("aria-hidden", "true");
      fly.style.left = `${x}px`;
      fly.style.top = `${y}px`;
      fly.style.setProperty("--dx", `${side * 46}px`);
      fly.style.setProperty("--delay", `${i * 70}ms`);
      fly.innerHTML = '<svg viewBox="0 0 40 32"><path d="M20 15 L16 5 Q14 1 9 2 L4 3 Q1 4 2 7 L5 13 Q7 16 12 16 Z M20 15 L24 5 Q26 1 31 2 L36 3 Q39 4 38 7 L35 13 Q33 16 28 16 Z M20 18 L12 19 Q8 21 9 25 L10 28 Q12 30 15 28 L19 23 Z M20 18 L28 19 Q32 21 31 25 L30 28 Q28 30 25 28 L21 23 Z"/></svg>';
      host.appendChild(fly);
      setTimeout(() => fly.remove(), 1300);
    });
  }

  const tapRef = useRef(null);
  function onVideoTap(event, clip) {
    interactedRef.current = true;
    const video = event.currentTarget;
    const slide = video.closest(".ivy-feed-slide");
    const box = slide?.getBoundingClientRect();
    const x = box ? event.clientX - box.left : 0;
    const y = box ? event.clientY - box.top : 0;
    if (tapRef.current) {
      // Second tap: Rise (never un-Rise on a double tap), and the butterflies.
      clearTimeout(tapRef.current);
      tapRef.current = null;
      butterflyBurst(slide, x, y);
      if (!risen.has(clip.video_id)) toggleRise(clip);
      return;
    }
    tapRef.current = setTimeout(() => {
      tapRef.current = null;
      if (video.paused) { video.muted = false; video.play().catch(() => {}); }
      else video.pause();
    }, 240);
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

  // Report: a Flag mark lands the clip in the Round Table's queue.
  async function summonTable(clip) {
    if (!window.confirm(`Summon the Round Table to look at "${clip.title}"? They'll see your report, not your name, unless they need to ask.`)) return;
    try {
      await coreRequest(`/api/v1/ivy/videos/${encodeURIComponent(clip.video_id)}/mark`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ mark: "flag" }),
      });
      setSummoned((held) => new Set(held).add(clip.video_id));
    } catch (failure) {
      setError(`The Table could not be summoned: ${failure.message || failure}`);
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
    if (!draft.trim()) { setError("Write a comment first."); return; }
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
      <section className="ivy-feed-box ivy-creator">
        <button type="button" className="ivy-back" onClick={() => setCreator(null)}><FiChevronLeft /> Back</button>
        <header>
          <span className="ivy-avatar big">{shortName(creator.creator).slice(0, 1).toUpperCase()}</span>
          <div>
            <h2>{shortName(creator.creator)}</h2>
            <p>{count(creator.follower_count)} followers · {creator.items.length} clips</p>
          </div>
          <button type="button" className={following ? "ivy-pill" : "ivy-pill primary"} onClick={toggleFollow}>{following ? "Following" : "Follow"}</button>
          <TipButton name={creator.creator} label="Tip" />
        </header>
        <div className="ivy-tiles">
          {creator.items.map((clip) => (
            <figure key={clip.video_id}>
              {clip.cover_file_name ? <img src={coverUrl(clip.video_id)} alt="" /> : <span><FiFilm /></span>}
              <figcaption><strong>{clip.title}</strong><small><FiHeart /> {count(clip.mark_counts?.rise)} · <FiMessageCircle /> {count(clip.comment_count)}</small></figcaption>
            </figure>
          ))}
        </div>
      </section>
    );
  }

  return (
    <section className="ivy-feed-box">
      <div className="ivy-topbar">
        <div className="ivy-feeds" role="tablist" aria-label="Ivy feeds">
          {FEEDS.map((feed) => (
            <button
              key={feed.key}
              type="button"
              role="tab"
              aria-selected={kind === feed.key}
              title={feed.hint}
              className={kind === feed.key ? "active" : ""}
              onClick={() => { interactedRef.current = true; setKind(feed.key); }}
            >{feed.label}</button>
          ))}
        </div>
        <div className="ivy-modes" role="tablist" aria-label="Lengths">
          {MODES.map((m) => (
            <button
              key={m.key || "all"}
              type="button"
              role="tab"
              aria-selected={mode === m.key}
              title={m.hint}
              className={mode === m.key ? "active" : ""}
              onClick={() => { interactedRef.current = true; setMode(m.key); }}
            >{m.label}</button>
          ))}
        </div>
      </div>
      {error && <div className="ivy-notice error">{error}</div>}
      {!loaded ? <p>Loading…</p>
        : items.length === 0 ? (
          <XuEmpty className="ivy-empty" text={kind === "following"
            ? "Nothing here yet. Follow a creator, and their new clips will stand here, newest first."
            : "No clips yet. Tap Make to post the first one."} />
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
                  onClick={(event) => onVideoTap(event, clip)}
                >
                  {clip.captions_file_name && (
                    <CaptionTrack videoId={clip.video_id} on={captionsOn && index === active} onFail={setError} />
                  )}
                </video>
                <div className="ivy-feed-overlay">
                  <button type="button" className="ivy-maker" onClick={() => openCreator(clip.author_identity)}>
                    <span className="ivy-avatar">{shortName(clip.author_identity).slice(0, 1).toUpperCase()}</span>
                    {shortName(clip.author_identity)}
                  </button>
                  <strong>{clip.title}</strong>
                  {clip.description && <p>{clip.description}</p>}
                </div>
                <div className="ivy-feed-hands">
                  <button type="button" className={risen.has(clip.video_id) ? "on" : ""} aria-label="Rise" onClick={(event) => {
                    if (!risen.has(clip.video_id)) {
                      const slide = event.currentTarget.closest(".ivy-feed-slide");
                      const b = event.currentTarget.getBoundingClientRect();
                      const s0 = slide?.getBoundingClientRect();
                      if (s0) butterflyBurst(slide, b.left - s0.left + b.width / 2, b.top - s0.top);
                    }
                    toggleRise(clip);
                  }}>
                    <i><FiHeart /></i><span>{count(clip.mark_counts?.rise)}</span>
                  </button>
                  <button type="button" aria-label="Comments" onClick={() => openComments(clip)}>
                    <i><FiMessageCircle /></i><span>{count(clip.comment_count)}</span>
                  </button>
                  {index === active && <TipButton name={clip.author_identity} className="ivy-tip" label="Tip" />}
                  <button type="button" aria-label="Share to Plaza" onClick={() => shareToPlaza({ kind: "video", url: "#/ward/ivy", title: clip.title, note: clip.author_identity })}>
                    <i><FiShare2 /></i><span>Share</span>
                  </button>
                  {clip.captions_file_name && (
                    <button type="button" aria-pressed={captionsOn} className={captionsOn ? "on" : ""} aria-label={captionsOn ? "Captions on" : "Captions off"} onClick={() => setCaptionsOn((held) => !held)}>
                      <i><FiType /></i><span>CC</span>
                    </button>
                  )}
                  <button
                    type="button"
                    className={summoned.has(clip.video_id) ? "on" : ""}
                    disabled={summoned.has(clip.video_id)}
                    aria-label="Report to the Round Table"
                    title="Report this to the Round Table"
                    onClick={() => summonTable(clip)}
                  ><i><FiFlag /></i><span>{summoned.has(clip.video_id) ? "Sent" : "Report"}</span></button>
                </div>
              </article>
            ))}
          </div>
        )}
      {commentsFor && (
        <div className="ivy-feed-comments">
          <div>
            <strong>Comments</strong>
            <button type="button" aria-label="Close" onClick={() => setCommentsFor(null)}><FiX /></button>
          </div>
          {comments === null ? <p>Loading…</p>
            : comments.length === 0 ? <XuEmpty className="xu-empty--compact" text="No words yet. Speak the first one." />
              : comments.map((comment) => (
                <p key={comment.comment_id}>
                  <strong>{comment.author_identity}</strong>{" "}
                  {comment.held ? `${comment.body} (held for the Table)` : comment.body}
                </p>
              ))}
          <textarea
            id="ivy-feed-comment"
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            rows={2}
            placeholder="Add a comment"
          />
          <button type="button" className="ivy-pill primary" onClick={postComment} disabled={!draft.trim()}>Send</button>
        </div>
      )}
    </section>
  );
}
