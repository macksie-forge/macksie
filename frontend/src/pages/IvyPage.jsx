import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { FiAlertTriangle, FiCheck, FiGlobe, FiLock, FiMessageCircle, FiPlay, FiPlus, FiRadio, FiTrash2, FiUpload, FiUser, FiVideo, FiX } from "react-icons/fi";
import { coreBlobRequest, coreRequest } from "../api/coreClient";
import { uploadIvyClip } from "../api/ivyUpload";
import MacksieShell from "../components/MacksieShell";
import IvyFeed, { CaptionTrack } from "./IvyFeed";
import LivePicker from "../components/LivePicker";
import LiveStage from "../components/LiveStage";
import { Butterfly, IvyLoading, WaxSeal } from "../components/IvyMarks";
import { isEmbedded } from "../embedded";
import { useManorState } from "../hooks/useManorState";
import "../styles/LiveStage.css";
import "../styles/IvyPage.css";
import XuEmpty from "../components/XuEmpty";

/* Ivy, the Macksie video app (2026-12-20 look): Watch, Live, Make, Mine.
 * One plain look shared with the rest of Macksie: Night mode for watching,
 * Day mode everywhere else. Every new clip starts "Only me"; nothing is
 * shown to anyone until its owner chooses "Everyone". Clips stay on the
 * owner's own home server (their Keep). */

/* A clip's size limit follows its format; Tales and Sagas go up in 8 MB pieces. */
const MAX_BYTES = { short: 64 * 1024 * 1024, medium: 256 * 1024 * 1024, long: 2 * 1024 * 1024 * 1024 };
const MAX_CAPTION_BYTES = 256 * 1024;
const CAPTION_REFUSAL = "Captions must be a WebVTT file, up to 256 KB.";
const MAX_SECONDS = { short: 30, medium: 300, long: 4 * 60 * 60 };
/** A size cap in words: "2 GB", "256 MB". */
function capWords(bytes) {
  const gib = 1024 * 1024 * 1024;
  return bytes >= gib && bytes % gib === 0 ? `${bytes / gib} GB` : `${Math.round(bytes / (1024 * 1024))} MB`;
}
const FORMAT_NAME = { short: "Glimpse", medium: "Tale", long: "Saga" };
/** The length decides the kind of clip, so no one has to pick it. */
function formatFor(seconds) {
  return seconds <= 30 ? "short" : seconds <= 300 ? "medium" : "long";
}
function clock(seconds) {
  const s = Math.max(0, Math.round(seconds || 0));
  // A film reads as hours: 1:36:36, not 96:36.
  if (s >= 3600) return `${Math.floor(s / 3600)}:${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
function formatSize(bytes) {
  return bytes < 1024 * 1024 ? `${Math.ceil(bytes / 1024)} KB` : `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
const SCREENS = [
  { key: "watch", label: "Watch", icon: FiPlay },
  { key: "live", label: "Live", icon: FiRadio },
  { key: "make", label: "Make", icon: FiPlus },
  { key: "mine", label: "Mine", icon: FiUser },
];
/** Studio, the Keep's workshop: inside the desktop the shell opens it. */
const STUDIO_HREF = isEmbedded() ? "#/ward/studio" : "/studio";

function fileToBase64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",", 2)[1] || "");
    reader.onerror = () => reject(new Error("The selected file could not be read."));
    reader.readAsDataURL(file);
  });
}

/** The held comments on one of your own clips: moderation held these
 * back; the clip's owner releases or refuses each one. The Core's held
 * road answers only the clip's owner. */
function HeldComments({ video }) {
  const [held, setHeld] = useState(null);
  const [note, setNote] = useState("");
  const [busyId, setBusyId] = useState("");

  const load = useCallback(async () => {
    try {
      setHeld(await coreRequest(`/api/v1/ivy/videos/${encodeURIComponent(video.video_id)}/comments/held`));
    } catch {
      setHeld(null);
    }
  }, [video.video_id]);

  useEffect(() => { load(); }, [load]);

  async function place(comment, placeIt) {
    setBusyId(comment.comment_id);
    setNote("");
    try {
      await coreRequest(
        `/api/v1/ivy/videos/${encodeURIComponent(video.video_id)}/comments/${encodeURIComponent(comment.comment_id)}/place`,
        { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ place: placeIt }) },
      );
      setHeld((current) => (current || []).filter((c) => c.comment_id !== comment.comment_id));
      setNote(placeIt ? "Released. It shows on your clip." : "Refused. It was removed.");
    } catch (error) {
      setNote(error.message);
    } finally {
      setBusyId("");
    }
  }

  if (!held || held.length === 0) return null;
  return (
    <div className="ivy-held">
      <strong>Comments waiting for you</strong>
      <p>Moderation held these back. Release one to show it, or refuse it to remove it.</p>
      {held.map((comment) => (
        <div className="ivy-held-row" key={comment.comment_id}>
          <span><b>{comment.author_identity}</b>{comment.body}</span>
          <span className="ivy-held-actions">
            <button type="button" className="ivy-btn small primary" disabled={busyId === comment.comment_id} onClick={() => place(comment, true)}>Release</button>
            <button type="button" className="ivy-btn small" disabled={busyId === comment.comment_id} onClick={() => place(comment, false)}>Refuse</button>
          </span>
        </div>
      ))}
      {note && <p className="ivy-sub" role="status">{note}</p>}
    </div>
  );
}

/** One large Live tile. It takes a plain name and "what's on", so a
 * station (Live TV) or a member's stream can stand in it later. */
function LiveTile({ name, now, badge = "Live", onOpen }) {
  return (
    <button type="button" className="ivy-live-tile" onClick={onOpen}>
      <span className="ivy-live-badge">{badge}</span>
      <strong>{name}</strong>
      <small>{now}</small>
    </button>
  );
}

/** Ivy's Live screen: sections of tiles. Today only "Live now" has a
 * source (members going live on Ivy); "Stations" slots in as another
 * section once Live TV is folded in. */
function LiveScreen({ onGoLive }) {
  const [lives, setLives] = useState(null);
  const [me, setMe] = useState(null);
  const [open, setOpen] = useState(null);
  const [note, setNote] = useState("");

  const load = useCallback(async () => {
    try {
      const json = await coreRequest("/api/v1/lives");
      setLives((json.lives || []).filter((live) => (live.app || "ivy") === "ivy" && live.on_air));
      setNote("");
    } catch (failure) {
      const text = String(failure.message || failure);
      setLives([]);
      setNote(/40[13]/.test(text) ? "Sign in to see who is live." : /not set|relay|503/i.test(text) ? "Live is not open on this house yet." : text);
    }
  }, []);

  useEffect(() => {
    load();
    coreRequest("/api/v1/accounts/me").then((json) => setMe(json.account_name)).catch(() => setMe(null));
    const timer = setInterval(load, 8000);
    return () => clearInterval(timer);
  }, [load]);

  if (open) return <div className="ivy-night ivy-stage-wrap"><LiveStage liveId={open} me={me} onLeave={() => { setOpen(null); load(); }} /></div>;

  const sections = [
    {
      key: "now",
      title: "Live now",
      empty: "No one is live right now.",
      tiles: (lives || []).map((live) => ({
        key: live.id,
        name: live.title,
        now: `${live.host}${(live.stage || []).length > 1 ? ` and ${(live.stage || []).length - 1} more` : ""} · ${live.kind === "audio" ? "audio" : "video"}${live.watchers == null ? "" : ` · ${live.watchers} watching`}`,
        onOpen: () => setOpen(live.id),
      })),
    },
  ];

  return (
    <section className="ivy-panel" aria-labelledby="ivy-live-title">
      <header className="ivy-head">
        <div><h2 id="ivy-live-title">Live</h2><p className="ivy-sub">Watch who is on now, or go live yourself.</p></div>
        <button type="button" className="ivy-btn primary" onClick={onGoLive}><FiRadio aria-hidden="true" /> Go live</button>
      </header>
      {lives === null ? <IvyLoading /> : sections.map((section) => (
        <section key={section.key} className="ivy-live-section" aria-label={section.title}>
          <h3>{section.title}</h3>
          {section.tiles.length
            ? <div className="ivy-live-grid">{section.tiles.map((tile) => <LiveTile key={tile.key} {...tile} />)}</div>
            : <XuEmpty className="ivy-empty" text={section.empty} />}
        </section>
      ))}
      {note && <p className="ivy-sub" role="status">{note}</p>}
    </section>
  );
}

/** The upload bar: plain purple, with a small butterfly at its leading edge. */
function UploadBar({ pct }) {
  const value = Math.max(0, Math.min(100, pct));
  return (
    <div className="ivy-progress" role="progressbar" aria-label="Sending your clip" aria-valuemin={0} aria-valuemax={100} aria-valuenow={value}>
      <span className="ivy-progress-fill" style={{ width: `${value}%` }} />
      <span className="ivy-progress-edge" style={{ left: `${value}%` }}><Butterfly size={18} /></span>
    </div>
  );
}

export default function IvyPage() {
  const [screen, setScreen] = useState(() => (window.location.hash.includes("live") ? "live" : "watch"));
  const [makeView, setMakeView] = useState("choose");
  const manor = useManorState();
  const [videos, setVideos] = useState(null);
  const [selectedFile, setSelectedFile] = useState(null);
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [duration, setDuration] = useState(0);
  const format = formatFor(duration);
  const [audience, setAudience] = useState("private");
  const [rightsAttested, setRightsAttested] = useState(false);
  const [adultContent, setAdultContent] = useState(false);
  const [showAdult, setShowAdult] = useState(false);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState(null);
  const [notice, setNotice] = useState(null);
  const [playing, setPlaying] = useState(null);
  const [streamUrl, setStreamUrl] = useState("");
  const [captionsOn, setCaptionsOn] = useState(false);
  const [captionsVersion, setCaptionsVersion] = useState(0);
  const streamUrlRef = useRef("");

  const refresh = useCallback(async () => {
    try { setVideos(await coreRequest("/api/v1/ivy/mine")); }
    catch (error) { setVideos(null); setNotice({ kind: "error", text: error.message }); }
  }, []);

  useEffect(() => {
    document.title = "Ivy · Macksie";
    refresh();
    return () => { if (streamUrlRef.current) URL.revokeObjectURL(streamUrlRef.current); };
  }, [refresh]);

  const mineIds = useMemo(() => new Set((videos || []).map((video) => video.video_id)), [videos]);

  function go(key) { setScreen(key); setNotice(null); if (key === "make") setMakeView("choose"); }

  function selectFile(file) {
    setSelectedFile(file);
    if (!title && file) setTitle(file.name.replace(/\.[^.]+$/, ""));
    if (file) {
      const video = document.createElement("video");
      video.preload = "metadata";
      video.onloadedmetadata = () => {
        if (Number.isFinite(video.duration)) setDuration(Math.max(1, Math.round(video.duration)));
        URL.revokeObjectURL(video.src);
      };
      video.src = URL.createObjectURL(file);
    }
  }

  async function upload(event) {
    event.preventDefault();
    if (!selectedFile || busy) return;
    if (selectedFile.size > MAX_BYTES[format]) { setNotice({ kind: "error", text: `A ${FORMAT_NAME[format]} can be up to ${capWords(MAX_BYTES[format])}.` }); return; }
    if (duration > MAX_SECONDS.long) { setNotice({ kind: "error", text: "A clip can be up to 4 hours long. Trim it in Studio first." }); return; }
    setBusy(true); setNotice(null); setProgress(2);
    try {
      const meta = { title, description, format, duration_seconds: Math.max(1, Number(duration) || 1), audience, rights_attested: rightsAttested, adult_content: adultContent };
      // Big clips go up in 8 MB pieces, so a slow or dropped line can carry on.
      await uploadIvyClip(selectedFile, selectedFile.name, meta, (pct) => setProgress(pct));
      setProgress(100);
      setSelectedFile(null); setTitle(""); setDescription(""); setRightsAttested(false); setAdultContent(false); setAudience("private"); setDuration(0);
      event.target.reset();
      setNotice({ kind: "ok", text: audience === "private" ? "Saved. Only you can see it." : "Your clip is up for everyone." });
      await refresh();
      setScreen("mine");
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); setProgress(null); }
  }

  function closePlayer() {
    setPlaying(null); setStreamUrl("");
    if (streamUrlRef.current) URL.revokeObjectURL(streamUrlRef.current);
    streamUrlRef.current = "";
  }

  async function play(video) {
    setBusy(true); setNotice(null);
    try {
      const blob = await coreBlobRequest(`/api/v1/ivy/mine/${encodeURIComponent(video.video_id)}/stream`);
      if (streamUrlRef.current) URL.revokeObjectURL(streamUrlRef.current);
      streamUrlRef.current = URL.createObjectURL(blob);
      setStreamUrl(streamUrlRef.current); setPlaying(video); setCaptionsOn(false);
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  // The maker's own captions: add, replace or remove the file beside a clip.
  async function changeCaptions(video, file) {
    if (file && file.size > MAX_CAPTION_BYTES) { setNotice({ kind: "error", text: CAPTION_REFUSAL }); return; }
    setBusy(true); setNotice(null);
    try {
      const path = `/api/v1/ivy/videos/${encodeURIComponent(video.video_id)}/captions`;
      const changed = file
        ? await coreRequest(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ file_base64: await fileToBase64(file) }) })
        : await coreRequest(path, { method: "DELETE" });
      if (playing?.video_id === video.video_id) { setPlaying(changed); setCaptionsVersion((held) => held + 1); }
      await refresh(); setNotice({ kind: "ok", text: file ? "Captions saved." : "Captions removed." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  // Comments are on for public clips; the maker can turn them off per clip.
  async function setComments(video, on) {
    setBusy(true); setNotice(null);
    try {
      await coreRequest(`/api/v1/ivy/mine/${encodeURIComponent(video.video_id)}/comments`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ on }) });
      await refresh(); setNotice({ kind: "ok", text: on ? "Comments are on." : "Comments are off." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  // The owner, and only the owner, moves a clip from "Only me" to "Everyone".
  async function shareWithEveryone(video) {
    if (!window.confirm(`Show "${video.title}" to everyone? Only do this if you made it, or have permission to share it.`)) return;
    setBusy(true); setNotice(null);
    try {
      await coreRequest(`/api/v1/ivy/videos/${encodeURIComponent(video.video_id)}/publish`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ rights_attested: true }) });
      await refresh(); setNotice({ kind: "ok", text: "It is up for everyone now." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  async function remove(video) {
    if (!window.confirm(`Delete "${video.title}" and its file?`)) return;
    setBusy(true);
    try {
      await coreRequest(`/api/v1/ivy/mine/${encodeURIComponent(video.video_id)}`, { method: "DELETE" });
      if (playing?.video_id === video.video_id) closePlayer();
      await refresh(); setNotice({ kind: "ok", text: "Deleted, file and all." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  const online = manor.data.health?.status === "ok";
  const visibleVideos = videos ? [...videos]
    .filter((video) => showAdult || video.adult_content === false)
    .sort((a, b) => b.created_at_unix - a.created_at_unix) : [];
  const night = screen === "watch";

  return <MacksieShell activeWard="ivy" className={`ivy-page ivy-on-${screen}`} identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Ivy">
    <div className={`ivy-app ${night ? "ivy-night" : "ivy-day"}`}>
      <nav className="ivy-nav" aria-label="Ivy">
        {SCREENS.map(({ key, label, icon: Icon }) => (
          <button key={key} type="button" className={screen === key ? "ivy-nav-item on" : "ivy-nav-item"} aria-current={screen === key ? "page" : undefined} onClick={() => go(key)}>
            <Icon aria-hidden="true" /><span>{label}</span>
          </button>
        ))}
      </nav>

      <div className="ivy-stage">
        {notice && <div className={`ivy-notice ${notice.kind}`} role={notice.kind === "error" ? "alert" : "status"}>{notice.kind === "ok" ? <FiCheck aria-hidden="true" /> : <FiAlertTriangle aria-hidden="true" />}{notice.text}</div>}

        {screen === "watch" && <IvyFeed mineIds={mineIds} />}

        {screen === "live" && <LiveScreen onGoLive={() => { setScreen("make"); setMakeView("live"); }} />}

        {screen === "make" && makeView === "live" && <section className="ivy-panel ivy-golive" aria-label="Go live">
          <button type="button" className="ivy-back" onClick={() => setMakeView("choose")}><FiX aria-hidden="true" /> Back to Make</button>
          <LivePicker app="ivy" />
        </section>}

        {screen === "make" && makeView === "choose" && <section className="ivy-panel ivy-make" aria-labelledby="ivy-make-title">
          <form onSubmit={upload}>
            <h2 id="ivy-make-title">Make</h2>
            <label className="ivy-choose">
              <FiUpload aria-hidden="true" />
              <strong>{selectedFile ? selectedFile.name : "Choose a video"}</strong>
              <small>{selectedFile ? `${formatSize(selectedFile.size)} · ${clock(duration)}` : "MP4, WebM or Ogg, up to 4 hours"}</small>
              <input type="file" accept="video/mp4,video/webm,video/ogg,.mp4,.webm,.ogv,.ogg" onChange={(event) => selectFile(event.target.files?.[0] || null)} />
            </label>
            {selectedFile && duration > 0 && <p className="ivy-kind-label"><span className="ivy-label">{FORMAT_NAME[format]}</span> Ivy picks this from the length.</p>}
            <div className="ivy-make-more">
              <a className="ivy-btn" href={STUDIO_HREF} target="_top"><FiVideo aria-hidden="true" /> Record in Studio</a>
              <button type="button" className="ivy-btn" onClick={() => setMakeView("live")}><FiRadio aria-hidden="true" /> Go live</button>
            </div>
            {selectedFile && <>
              <label className="ivy-field">Title<input value={title} onChange={(event) => setTitle(event.target.value)} maxLength={256} required placeholder="What is it?" /></label>
              <label className="ivy-field">Description<textarea value={description} onChange={(event) => setDescription(event.target.value)} rows={3} maxLength={4096} placeholder="Say more, add #tags" /></label>
              <div className="ivy-who" role="radiogroup" aria-label="Who can see it">
                <button type="button" role="radio" aria-checked={audience === "private"} className={audience === "private" ? "ivy-who-item on" : "ivy-who-item"} onClick={() => setAudience("private")}><FiLock aria-hidden="true" /><strong>Only me</strong><small>Kept on your home server for you alone</small></button>
                <button type="button" role="radio" aria-checked={audience === "public"} className={audience === "public" ? "ivy-who-item on" : "ivy-who-item"} onClick={() => setAudience("public")}><FiGlobe aria-hidden="true" /><strong>Everyone</strong><small>Anyone on Ivy can watch it</small></button>
              </div>
              {audience === "public" && <label className="ivy-check"><input type="checkbox" checked={rightsAttested} onChange={(event) => setRightsAttested(event.target.checked)} required /><span>I made this, or I have permission to share it.</span></label>}
              <label className="ivy-check"><input type="checkbox" checked={adultContent} onChange={(event) => setAdultContent(event.target.checked)} /><span>This is for adults only.</span></label>
              {progress !== null && <UploadBar pct={progress} />}
              <button type="submit" className="ivy-btn primary ivy-post" disabled={busy}>{busy ? "Sending" : audience === "public" ? "Post" : "Save"}</button>
            </>}
          </form>
        </section>}

        {screen === "mine" && <section className="ivy-panel" aria-labelledby="ivy-mine-title">
          <header className="ivy-head">
            <div><h2 id="ivy-mine-title">Mine</h2><p className="ivy-sub">{videos?.length ?? "Unknown"} items · kept on your home server</p></div>
            <button type="button" className="ivy-btn primary" onClick={() => go("make")}><FiPlus aria-hidden="true" /> Make</button>
          </header>
          {playing && streamUrl && <div className="ivy-night ivy-player" role="dialog" aria-modal="true" aria-label={playing.title} onKeyDown={(event) => { if (event.key === "Escape") closePlayer(); }}>
            <header><strong>{playing.title}</strong><button type="button" className="ivy-icon-btn" aria-label="Close" autoFocus onClick={closePlayer}><FiX /></button></header>
            <video controls autoPlay playsInline src={streamUrl} onError={() => setNotice({ kind: "error", text: "This video could not be played. Try an MP4 or WebM file." })}>{playing.captions_file_name && <CaptionTrack key={`${playing.video_id}-${captionsVersion}`} videoId={playing.video_id} on={captionsOn} onFail={(text) => setNotice({ kind: "error", text })} />}</video>
            {playing.captions_file_name && <button type="button" className="ivy-chip" aria-pressed={captionsOn} onClick={() => setCaptionsOn((held) => !held)}>{captionsOn ? "Captions on" : "Captions off"}</button>}
          </div>}
          {videos?.some((video) => video.adult_content !== false) && <label className="ivy-check"><input type="checkbox" checked={showAdult} onChange={(event) => setShowAdult(event.target.checked)} /><span>Show clips marked for adults</span></label>}
          {videos === null && !notice ? <IvyLoading />
            : visibleVideos.length ? <div className="ivy-grid">{visibleVideos.map((video) => {
              const isPublic = video.audience === "public";
              return <article key={video.video_id} className="ivy-card">
                <button type="button" className="ivy-card-play" onClick={() => play(video)} disabled={busy} aria-label={`Play ${video.title}`}>
                  <span className="ivy-thumb"><FiPlay aria-hidden="true" /><em>{clock(video.duration_seconds)}</em>{!isPublic && <span className="ivy-thumb-seal"><WaxSeal /></span>}</span>
                </button>
                <strong className="ivy-card-title">{video.title}</strong>
                <p className="ivy-card-meta"><span className="ivy-label">{FORMAT_NAME[video.format] || video.format}</span><span>{formatSize(video.file_size_bytes)}</span><span>{isPublic ? <><FiGlobe aria-hidden="true" /> Everyone</> : <><FiLock aria-hidden="true" /> Only me</>}</span></p>
                <details className="ivy-more">
                  <summary>Options</summary>
                  <div className="ivy-more-body">
                    {!isPublic && <button type="button" className="ivy-btn small" disabled={busy} onClick={() => shareWithEveryone(video)}><FiGlobe aria-hidden="true" /> Show to everyone</button>}
                    {isPublic && <button type="button" className="ivy-btn small" disabled={busy} aria-pressed={!video.comments_off} onClick={() => setComments(video, Boolean(video.comments_off))}><FiMessageCircle aria-hidden="true" /> {video.comments_off ? "Turn comments on" : "Turn comments off"}</button>}
                    <label className="ivy-field small">{video.captions_file_name ? "Replace captions (WebVTT)" : "Add captions (WebVTT)"}<input type="file" accept=".vtt,text/vtt" disabled={busy} onChange={(event) => { const file = event.target.files?.[0]; event.target.value = ""; if (file) changeCaptions(video, file); }} /></label>
                    {video.captions_file_name && <button type="button" className="ivy-btn small" disabled={busy} onClick={() => changeCaptions(video, null)}>Remove captions</button>}
                    <button type="button" className="ivy-btn small danger" onClick={() => remove(video)} disabled={busy}><FiTrash2 aria-hidden="true" /> Delete</button>
                  </div>
                </details>
                <HeldComments video={video} />
              </article>;
            })}</div>
              : <XuEmpty className="ivy-empty" title={videos ? "Your hall is empty. Make your first Tale." : "Ivy could not reach your home server"} text={videos ? "" : "Check that Macksie is running, then try again."}>
                {videos && <button type="button" className="ivy-btn primary" onClick={() => go("make")}><FiPlus aria-hidden="true" /> Make</button>}
              </XuEmpty>}
        </section>}
      </div>
    </div>
  </MacksieShell>;
}
