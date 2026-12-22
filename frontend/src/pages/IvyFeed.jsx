import { useCallback, useEffect, useRef, useState } from "react";
import { coreBaseUrl, coreBlobRequest, coreRequest, tauriInvoke } from "../api/coreClient";
import XuEmpty from "../components/XuEmpty";
import { FiChevronLeft, FiFilm, FiFlag, FiHeart, FiMessageCircle, FiMoreHorizontal, FiShare2, FiType, FiX } from "react-icons/fi";
import { TipButton } from "../components/TipJar";
import { Coin, IvyLoading } from "../components/IvyMarks";
import { shareToPlaza } from "../share";

/*
 * Ivy's Watch screen (2026-12-20): the video fills the window in Night
 * mode, with only the maker's name and the title at the bottom and three
 * round buttons on the right (heart, comments, more). The controls fade
 * after two idle seconds and come back on any input.
 *
 * The feed is plain and the same for everyone: clips from the makers you
 * follow first, newest first, then the newest public clips. No ranking,
 * no recommendations, nothing learned from what you watch. Glimpse, Tale
 * and Saga are filter chips on this one feed, not separate feeds.
 *
 * A heart's count is shown only to the clip's maker. Autoplay follows the
 * browser's rule: clips start muted and the first input unmutes the one
 * playing. The next clip is preloaded (preload="auto" plus one Range ask
 * for its head in the plain browser face).
 */

const SOURCES = [
  { key: "following", path: "/api/v1/ivy/feed/following" },
  { key: "latest", path: "/api/v1/ivy/feed/latest" },
];
/* Ivy's three lengths, as filter chips (founder 2026-12-18: short,
 * medium, long, with medieval names). */
const MODES = [
  { key: "", label: "All", hint: "Every length" },
  { key: "short", label: "Glimpses", hint: "Up to 30 seconds" },
  { key: "medium", label: "Tales", hint: "Up to 5 minutes" },
  { key: "long", label: "Sagas", hint: "Up to 4 hours" },
];
const RANGE_HEADER = "bytes=0-262143";
const IDLE_MS = 2000;

/** A maker's short name: "knight.macksie.local" reads as "knight". */
export function shortName(identity) {
  return String(identity || "").split(".")[0] || "someone";
}
function count(n) {
  const v = Number(n) || 0;
  return v >= 1e6 ? `${(v / 1e6).toFixed(1)}M` : v >= 1e3 ? `${(v / 1e3).toFixed(1)}K` : String(v);
}

/* The feed plays through the public stream road: a <video> element
 * cannot send the Core's auth header, and the owner's road asks for
 * it, so no feed clip could play. Every feed clip is public. */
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
  if (tauriInvoke()) return;
  try {
    const headers = { Range: RANGE_HEADER };
    if (window.MACKSIE_AUTH_TOKEN) headers.Authorization = `Bearer ${window.MACKSIE_AUTH_TOKEN}`;
    const response = await fetch(streamUrl(videoId), { headers });
    if (response.body) await response.body.cancel();
  } catch { /* a cold next clip is a slower swipe, never an error */ }
}

/** The "More" sheet: Tip, Share, Captions, and the Round Table. */
function MoreSheet({ clip, captionsOn, onCaptions, onReport, reported, onClose, returnFocus }) {
  const sheetRef = useRef(null);
  useEffect(() => {
    sheetRef.current?.querySelector("button:not([disabled])")?.focus();
    const back = returnFocus;
    return () => back?.focus?.();
  }, [returnFocus]);
  return (
    <div className="ivy-sheet-veil" onClick={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <section
        className="ivy-sheet"
        ref={sheetRef}
        role="dialog"
        aria-modal="true"
        aria-label={`More for ${clip.title}`}
        onKeyDown={(event) => { if (event.key === "Escape") { event.stopPropagation(); onClose(); } }}
      >
        <header><strong>{clip.title}</strong><button type="button" className="ivy-icon-btn" aria-label="Close" onClick={onClose}><FiX /></button></header>
        <TipButton name={clip.author_identity} className="ivy-sheet-item" label="Tip" icon={<Coin />} />
        <button type="button" className="ivy-sheet-item" onClick={() => { shareToPlaza({ kind: "video", url: "#/ward/ivy", title: clip.title, note: clip.author_identity }); onClose(); }}>
          <FiShare2 aria-hidden="true" /> Share
        </button>
        <button
          type="button"
          className="ivy-sheet-item"
          aria-pressed={captionsOn}
          disabled={!clip.captions_file_name}
          onClick={onCaptions}
        >
          <FiType aria-hidden="true" /> {clip.captions_file_name ? (captionsOn ? "Captions on" : "Captions off") : "No captions on this clip"}
        </button>
        <button type="button" className="ivy-sheet-item" disabled={reported} onClick={onReport}>
          <FiFlag aria-hidden="true" /> {reported ? "Sent to the Round Table" : "Send to the Round Table"}
        </button>
      </section>
    </div>
  );
}

export default function IvyFeed({ mineIds = null }) {
  const [mode, setMode] = useState("");
  const [items, setItems] = useState([]);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState(null);
  const [risen, setRisen] = useState(() => new Set());
  const [reported, setReported] = useState(() => new Set());
  const [captionsOn, setCaptionsOn] = useState(false);
  const [active, setActive] = useState(0);
  const [moreFor, setMoreFor] = useState(null);
  const [commentsFor, setCommentsFor] = useState(null);
  const [comments, setComments] = useState(null);
  const [draft, setDraft] = useState("");
  const [creator, setCreator] = useState(null);
  const [follows, setFollows] = useState([]);
  const [idle, setIdle] = useState(false);
  const [paused, setPaused] = useState(false);
  const feedRef = useRef(null);
  const watchRef = useRef(null);
  const moreButtonRef = useRef(null);
  const interactedRef = useRef(false);
  const loadingRef = useRef(false);
  // Where the feed stands: which source (following, then latest), its
  // cursor, and a generation so an answer for an old filter is dropped.
  const sourceRef = useRef({ at: 0, cursor: null, done: false, gen: 0 });
  const wheelAtRef = useRef(0);
  const idleTimer = useRef(null);
  const tapRef = useRef(null);

  const isMine = (clip) => Boolean(mineIds && mineIds.has(clip.video_id));

  const loadMore = useCallback(async () => {
    if (loadingRef.current || sourceRef.current.done) return;
    loadingRef.current = true;
    const gen = sourceRef.current.gen;
    try {
      let added = 0;
      // Fill at least a few slides: an empty or short Following list
      // flows straight on into the newest public clips.
      while (!sourceRef.current.done && added < 3 && gen === sourceRef.current.gen) {
        const { at, cursor } = sourceRef.current;
        const source = SOURCES[at];
        const query = `?limit=20${mode ? `&format=${mode}` : ""}${cursor ? `&cursor=${encodeURIComponent(cursor)}` : ""}`;
        let page;
        try {
          page = await coreRequest(`${source.path}${query}`);
        } catch (failure) {
          // Following needs a signed-in member; a visitor simply starts at Newest.
          if (source.key !== "following") throw failure;
          page = { items: [], next_cursor: null };
        }
        if (gen !== sourceRef.current.gen) return;
        const next = page.next_cursor && page.next_cursor !== cursor ? page.next_cursor : null;
        sourceRef.current = next
          ? { ...sourceRef.current, cursor: next }
          : at + 1 < SOURCES.length
            ? { ...sourceRef.current, at: at + 1, cursor: null }
            : { ...sourceRef.current, done: true };
        const fresh = page.items || [];
        added += fresh.length;
        setItems((held) => {
          const seen = new Set(held.map((clip) => clip.video_id));
          const merged = [...held];
          for (const clip of fresh) {
            if (seen.has(clip.video_id)) continue;
            seen.add(clip.video_id);
            merged.push(clip);
          }
          return merged;
        });
      }
      setError(null);
    } catch (err) {
      setError(err.message);
    } finally {
      if (gen === sourceRef.current.gen) {
        setLoaded(true);
        loadingRef.current = false;
      }
    }
  }, [mode]);

  useEffect(() => {
    sourceRef.current = { at: 0, cursor: null, done: false, gen: sourceRef.current.gen + 1 };
    loadingRef.current = false;
    setItems([]);
    setLoaded(false);
    setActive(0);
    loadMore();
    coreRequest("/api/v1/ivy/follows")
      .then((json) => setFollows(json.follows || []))
      .catch(() => {});
  }, [mode]); // eslint-disable-line react-hooks/exhaustive-deps

  // The controls fade after two idle seconds and return on any input.
  const wake = useCallback(() => {
    setIdle(false);
    clearTimeout(idleTimer.current);
    idleTimer.current = setTimeout(() => setIdle(true), IDLE_MS);
  }, []);
  useEffect(() => {
    const root = watchRef.current;
    if (!root) return undefined;
    const events = ["pointermove", "pointerdown", "keydown", "wheel", "touchstart", "focusin"];
    events.forEach((name) => root.addEventListener(name, wake, { passive: true }));
    wake();
    return () => {
      events.forEach((name) => root.removeEventListener(name, wake));
      clearTimeout(idleTimer.current);
    };
  }, [wake, creator]);
  const controlsHidden = idle && !paused && !moreFor && !commentsFor;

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
    root.querySelectorAll(".ivy-slide").forEach((slide) => observer.observe(slide));
    return () => observer.disconnect();
  }, [items]);

  useEffect(() => {
    const root = feedRef.current;
    if (!root) return;
    root.querySelectorAll("video").forEach((video, index) => {
      if (index === active) {
        video.muted = !interactedRef.current;
        video.play().then(() => setPaused(false)).catch(() => setPaused(true));
      } else {
        video.pause();
      }
    });
    const next = items[active + 1];
    if (next) prefetchHead(next.video_id);
    if (!sourceRef.current.done && active >= items.length - 3) loadMore();
  }, [active, items, loadMore]);

  function goTo(index) {
    const slide = feedRef.current?.querySelector(`.ivy-slide[data-index="${index}"]`);
    if (slide) slide.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  function activeVideo() {
    return feedRef.current?.querySelector(`.ivy-slide[data-index="${active}"] video`);
  }

  function togglePlay() {
    const video = activeVideo();
    if (!video) return;
    interactedRef.current = true;
    if (video.paused) { video.muted = false; video.play().then(() => setPaused(false)).catch(() => {}); }
    else { video.pause(); setPaused(true); }
  }

  function onWheel(event) {
    interactedRef.current = true;
    const now = Date.now();
    if (now - wheelAtRef.current < 450) return;
    wheelAtRef.current = now;
    if (event.deltaY > 0) goTo(Math.min(active + 1, items.length - 1));
    else if (event.deltaY < 0) goTo(Math.max(active - 1, 0));
  }

  function onKey(event) {
    if (event.target !== event.currentTarget) return; // a focused button keeps its own keys
    if (event.key === "ArrowDown" || event.key === "j") { event.preventDefault(); interactedRef.current = true; goTo(Math.min(active + 1, items.length - 1)); }
    if (event.key === "ArrowUp" || event.key === "k") { event.preventDefault(); interactedRef.current = true; goTo(Math.max(active - 1, 0)); }
    if (event.key === " " || event.key === "Enter") { event.preventDefault(); togglePlay(); }
  }

  function onVideoTap(clip) {
    interactedRef.current = true;
    if (tapRef.current) {
      // A second tap hearts the clip (never un-hearts on a double tap).
      clearTimeout(tapRef.current);
      tapRef.current = null;
      if (!risen.has(clip.video_id)) toggleRise(clip);
      return;
    }
    tapRef.current = setTimeout(() => { tapRef.current = null; togglePlay(); }, 240);
  }

  async function toggleRise(clip) {
    const id = clip.video_id;
    const was = risen.has(id);
    setRisen((held) => {
      const next = new Set(held);
      if (was) next.delete(id); else next.add(id);
      return next;
    });
    try {
      const result = await coreRequest(`/api/v1/ivy/videos/${encodeURIComponent(id)}/like`, { method: "POST", body: "{}" });
      setItems((held) => held.map((item) => item.video_id === id ? { ...item, mark_counts: result.counts } : item));
      setRisen((held) => {
        const next = new Set(held);
        if ((result.viewer_marks || []).includes("rise")) next.add(id); else next.delete(id);
        return next;
      });
    } catch (err) {
      setRisen((held) => {
        const next = new Set(held);
        if (was) next.add(id); else next.delete(id);
        return next;
      });
      setError(err.message);
    }
  }

  // Report: a Flag mark lands the clip in the Round Table's queue (the same road as before).
  async function sendToTable(clip) {
    if (!window.confirm(`Send "${clip.title}" to the Round Table? They see your report, not your name, unless they need to ask.`)) return;
    try {
      await coreRequest(`/api/v1/ivy/videos/${encodeURIComponent(clip.video_id)}/mark`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ mark: "flag" }),
      });
      setReported((held) => new Set(held).add(clip.video_id));
    } catch (failure) {
      setError(`That did not reach the Round Table: ${failure.message || failure}`);
    }
  }

  async function openComments(clip) {
    setCommentsFor(clip);
    setComments(null);
    if (clip.comments_off) { setComments([]); return; }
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
      <section className="ivy-day ivy-panel ivy-creator" aria-label={`${shortName(creator.creator)}'s clips`}>
        <button type="button" className="ivy-back" onClick={() => setCreator(null)}><FiChevronLeft aria-hidden="true" /> Back to Watch</button>
        <header>
          <span className="ivy-avatar big" aria-hidden="true">{shortName(creator.creator).slice(0, 1).toUpperCase()}</span>
          <div>
            <h2>{shortName(creator.creator)}</h2>
            <p className="ivy-sub">{count(creator.follower_count)} followers · {creator.items.length} clips</p>
          </div>
          <button type="button" className={following ? "ivy-btn" : "ivy-btn primary"} onClick={toggleFollow}>{following ? "Following" : "Follow"}</button>
          <TipButton name={creator.creator} className="ivy-btn" label="Tip" icon={<Coin size={18} />} />
        </header>
        {creator.items.length === 0
          ? <XuEmpty className="ivy-empty" text="No public clips yet." />
          : <div className="ivy-tiles">
            {creator.items.map((clip) => (
              <figure key={clip.video_id}>
                {clip.cover_file_name ? <img src={coverUrl(clip.video_id)} alt="" /> : <span aria-hidden="true"><FiFilm /></span>}
                <figcaption><strong>{clip.title}</strong>{isMine(clip) && <small><FiHeart aria-hidden="true" /> {count(clip.mark_counts?.rise)} hearts</small>}</figcaption>
              </figure>
            ))}
          </div>}
      </section>
    );
  }

  return (
    <section ref={watchRef} className={`ivy-night ivy-watch${controlsHidden ? " is-idle" : ""}`} aria-label="Watch">
      <div className="ivy-chips ivy-fades" role="group" aria-label="Lengths">
        {MODES.map((m) => (
          <button
            key={m.key || "all"}
            type="button"
            aria-pressed={mode === m.key}
            title={m.hint}
            className={mode === m.key ? "ivy-chip on" : "ivy-chip"}
            onClick={() => { interactedRef.current = true; setMode(m.key); }}
          >{m.label}</button>
        ))}
      </div>
      {error && <div className="ivy-notice error" role="alert">{error}</div>}
      {!loaded ? <div className="ivy-watch-empty"><IvyLoading /></div>
        : items.length === 0 ? (
          <div className="ivy-watch-empty">
            <XuEmpty className="ivy-empty" text="Nothing to watch yet. Clips people share with everyone will show here." />
          </div>
        ) : (
          <div
            className="ivy-river"
            ref={feedRef}
            onWheel={onWheel}
            onKeyDown={onKey}
            tabIndex={0}
            aria-label="Clips. Up and down arrows move between clips; Space plays or pauses."
          >
            {items.map((clip, index) => {
              const mine = isMine(clip);
              const hearted = risen.has(clip.video_id);
              return (
                <article className="ivy-slide" data-index={index} key={clip.video_id} aria-label={`${clip.title}, by ${shortName(clip.author_identity)}`}>
                  <video
                    src={streamUrl(clip.video_id)}
                    poster={clip.cover_file_name ? coverUrl(clip.video_id) : undefined}
                    loop
                    playsInline
                    preload={index <= active + 1 ? "auto" : "metadata"}
                    onClick={() => onVideoTap(clip)}
                    onPause={() => { if (index === active) setPaused(true); }}
                    onPlay={() => { if (index === active) setPaused(false); }}
                  >
                    {clip.captions_file_name && (
                      <CaptionTrack videoId={clip.video_id} on={captionsOn && index === active} onFail={setError} />
                    )}
                  </video>
                  <div className="ivy-caption ivy-fades">
                    <button type="button" className="ivy-maker" onClick={() => openCreator(clip.author_identity)}>
                      {shortName(clip.author_identity)}
                    </button>
                    <strong>{clip.title}</strong>
                  </div>
                  <div className="ivy-hands ivy-fades">
                    <button
                      type="button"
                      className={hearted ? "ivy-round on" : "ivy-round"}
                      aria-pressed={hearted}
                      aria-label={mine ? `Heart. ${count(clip.mark_counts?.rise)} hearts, shown only to you` : "Heart"}
                      onClick={() => toggleRise(clip)}
                    >
                      <FiHeart aria-hidden="true" />
                      {mine && <span className="ivy-round-count">{count(clip.mark_counts?.rise)}</span>}
                    </button>
                    <button
                      type="button"
                      className="ivy-round"
                      aria-label={clip.comments_off ? "Comments are off" : `Comments, ${count(clip.comment_count)}`}
                      onClick={() => openComments(clip)}
                    >
                      <FiMessageCircle aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      className="ivy-round"
                      aria-label="More"
                      aria-haspopup="dialog"
                      onClick={(event) => { moreButtonRef.current = event.currentTarget; setMoreFor(clip); }}
                    >
                      <FiMoreHorizontal aria-hidden="true" />
                    </button>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      {moreFor && (
        <MoreSheet
          clip={moreFor}
          captionsOn={captionsOn}
          onCaptions={() => setCaptionsOn((held) => !held)}
          reported={reported.has(moreFor.video_id)}
          onReport={() => sendToTable(moreFor)}
          onClose={() => setMoreFor(null)}
          returnFocus={moreButtonRef.current}
        />
      )}
      <aside
        className={commentsFor ? "ivy-drawer open" : "ivy-drawer"}
        aria-label="Comments"
        aria-hidden={!commentsFor}
        inert={commentsFor ? undefined : true}
        onKeyDown={(event) => { if (event.key === "Escape") setCommentsFor(null); }}
      >
        <header>
          <strong>Comments</strong>
          <button type="button" className="ivy-icon-btn" aria-label="Close comments" onClick={() => setCommentsFor(null)}><FiX /></button>
        </header>
        {commentsFor?.comments_off ? <p className="ivy-sub">The maker turned comments off for this clip.</p>
          : comments === null ? <IvyLoading />
            : comments.length === 0 ? <p className="ivy-sub">No comments yet.</p>
              : <ul className="ivy-comments">{comments.map((comment) => (
                <li key={comment.comment_id}>
                  <strong>{shortName(comment.author_identity)}</strong>{" "}
                  {comment.held ? `${comment.body} (waiting for the Round Table)` : comment.body}
                </li>
              ))}</ul>}
        {commentsFor && !commentsFor.comments_off && <form className="ivy-comment-form" onSubmit={(event) => { event.preventDefault(); postComment(); }}>
          <label htmlFor="ivy-feed-comment" className="ivy-visually-hidden">Add a comment</label>
          <textarea
            id="ivy-feed-comment"
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            rows={2}
            placeholder="Add a comment"
          />
          <button type="submit" className="ivy-btn primary" disabled={!draft.trim()}>Send</button>
        </form>}
      </aside>
    </section>
  );
}
