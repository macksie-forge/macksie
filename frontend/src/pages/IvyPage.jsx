import { useCallback, useEffect, useRef, useState } from "react";
import { FiAlertTriangle, FiCheck, FiEdit3, FiFilm, FiGlobe, FiLock, FiPlay, FiPlus, FiRadio, FiTrash2, FiUpload, FiUser } from "react-icons/fi";
import { coreBlobRequest, coreRequest } from "../api/coreClient";
import { uploadIvyClip } from "../api/ivyUpload";
import MacksieShell from "../components/MacksieShell";
import IvyFeed, { CaptionTrack } from "./IvyFeed";
import LivePicker from "../components/LivePicker";
import IvyEditor from "../components/IvyEditor";
import { useManorState } from "../hooks/useManorState";
import "../styles/IvyPage.css";
import XuEmpty from "../components/XuEmpty";

const MAX_VIDEO_BYTES = 64 * 1024 * 1024;
/* A clip's size limit follows its format; Tales and Sagas go up in chunks. */
const MAX_BYTES = { short: 64 * 1024 * 1024, medium: 256 * 1024 * 1024, long: 512 * 1024 * 1024 };
const MAX_CAPTION_BYTES = 256 * 1024;
const CAPTION_REFUSAL = "Captions must be a WebVTT file, up to 256 KB.";

/** The held comments on one of your own videos (Run #9, Lane C):
 * the owner's release valve. The Core's held road answers only
 * the video's owner — this section stands in the Your Videos
 * library, which lists no one else's clips — and each held word
 * can be released (published) or refused (removed) from here. */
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
        {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ place: placeIt }),
        },
      );
      setHeld((current) => (current || []).filter((c) => c.comment_id !== comment.comment_id));
      setNote(placeIt ? "Done. Your comment is on your video." : "That did not work. The comment was not added.");
    } catch (error) {
      setNote(error.message);
    } finally {
      setBusyId("");
    }
  }

  if (!held || held.length === 0) return null;
  return (
    <div className="ivy-held">
      <strong>Held comments waiting for you</strong>
      <p>Moderation held these words back. Release one to show it on your video, or refuse it to remove it.</p>
      {held.map((comment) => (
        <div className="ivy-held-row" key={comment.comment_id}>
          <span>
            <b>{comment.author_identity}</b>
            {comment.body}
          </span>
          <span className="ivy-held-actions">
            <button type="button" disabled={busyId === comment.comment_id} onClick={() => place(comment, true)}>
              Release
            </button>
            <button type="button" disabled={busyId === comment.comment_id} onClick={() => place(comment, false)}>
              Refuse
            </button>
          </span>
        </div>
      ))}
      {note && <p className="ivy-held-note">{note}</p>}
    </div>
  );
}
const MAX_SECONDS = { short: 30, medium: 300, long: 1800 };
const FORMAT_NAME = { short: "Glimpse", medium: "Tale", long: "Saga" };
/** The length decides the kind of clip, so no one has to pick it. */
function formatFor(seconds) {
  return seconds <= 30 ? "short" : seconds <= 300 ? "medium" : "long";
}
function clock(seconds) {
  const s = Math.max(0, Math.round(seconds || 0));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
const SCREENS = [
  { key: "watch", label: "Watch", icon: FiPlay },
  { key: "live", label: "Live", icon: FiRadio },
  { key: "make", label: "Make", icon: FiPlus },
  { key: "mine", label: "Mine", icon: FiUser },
];

function fileToBase64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",", 2)[1] || "");
    reader.onerror = () => reject(new Error("The selected file could not be read."));
    reader.readAsDataURL(file);
  });
}

function formatSize(bytes) {
  return bytes < 1024 * 1024 ? `${Math.ceil(bytes / 1024)} KB` : `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function IvyPage() {
  const [screen, setScreen] = useState(() => (window.location.hash.includes("live") ? "live" : "watch"));
  const [editing, setEditing] = useState(null);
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
    if (selectedFile.size > MAX_BYTES[format]) { setNotice({ kind: "error", text: `A ${format === "short" ? "Glimpse" : format === "medium" ? "Tale" : "Saga"} can be up to ${MAX_BYTES[format] / (1024 * 1024)} MB.` }); return; }
    if (duration > MAX_SECONDS.long) { setNotice({ kind: "error", text: "A clip can be up to 30 minutes long. Trim it in Edit first." }); return; }
    setBusy(true); setNotice(null);
    try {
      const meta = { title, description, format, duration_seconds: Math.max(1, Number(duration) || 1), audience, rights_attested: rightsAttested, adult_content: adultContent };
      // Big clips go up in chunks, so a slow line or a dropped one can carry on.
      await uploadIvyClip(selectedFile, selectedFile.name, meta, (pct) => setNotice({ kind: "ok", text: `Sending: ${pct}%` }));
      setSelectedFile(null); setTitle(""); setDescription(""); setRightsAttested(false); setAdultContent(false); setAudience("private"); setDuration(0);
      event.target.reset();
      setNotice({ kind: "ok", text: audience === "private" ? "Saved. Only you can see it, under Mine." : "Your clip is up for everyone." });
      await refresh();
      setScreen("mine");
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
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

  // The creator's own captions: add, replace or remove the file beside a video.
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

  async function remove(video) {
    if (!window.confirm(`Delete “${video.title}” and its local video file?`)) return;
    setBusy(true);
    try {
      await coreRequest(`/api/v1/ivy/mine/${encodeURIComponent(video.video_id)}`, { method: "DELETE" });
      if (playing?.video_id === video.video_id) { setPlaying(null); setStreamUrl(""); if (streamUrlRef.current) URL.revokeObjectURL(streamUrlRef.current); streamUrlRef.current = ""; }
      await refresh(); setNotice({ kind: "ok", text: "Video and its local file were deleted." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  const online = manor.data.health?.status === "ok";
  const visibleVideos = videos ? [...videos]
    .filter(video => showAdult || video.adult_content === false)
    .sort((a, b) => b.created_at_unix - a.created_at_unix) : [];
  return <MacksieShell activeWard="ivy" className={`ivy-page ivy-on-${screen}`} identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Ivy">
    <nav className="ivy-nav" aria-label="Ivy">
      <span className="ivy-brand">Ivy</span>
      {SCREENS.map(({ key, label, icon: Icon }) => (
        <button key={key} type="button" className={screen === key ? "active" : ""} aria-current={screen === key ? "page" : undefined} onClick={() => { setScreen(key); setNotice(null); }}>
          <Icon /><span>{label}</span>
        </button>
      ))}
    </nav>
    {notice && <div className={`ivy-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck/> : <FiAlertTriangle/>}{notice.text}</div>}

    {screen === "watch" && <IvyFeed/>}

    {screen === "live" && <section className="ivy-panel"><h2>Live</h2><p className="ivy-sub">Go live on your own or with friends, or watch who is live now.</p><LivePicker app="ivy" /></section>}

    {screen === "make" && <section className="ivy-panel ivy-make-panel">
      {editing && <IvyEditor file={editing.file} maxSeconds={MAX_SECONDS.long} onCancel={() => setEditing(null)} onDone={(made, seconds) => { selectFile(made); if (seconds) setDuration(Math.max(1, Math.round(seconds))); setEditing(null); setNotice({ kind: "ok", text: "Your clip is ready. Give it a title and post it." }); }} />}
      {!editing && <form onSubmit={upload}>
        <h2>Make a clip</h2>
        <div className="ivy-start">
          <label className="ivy-drop">
            <FiUpload/><strong>{selectedFile ? selectedFile.name : "Choose a video"}</strong>
            <small>{selectedFile ? `${formatSize(selectedFile.size)} · ${clock(duration)} · a ${FORMAT_NAME[format]}` : "MP4, WebM or Ogg. Up to 30 minutes."}</small>
            <input type="file" accept="video/mp4,video/webm,video/ogg,.mp4,.webm,.ogv,.ogg" onChange={event => selectFile(event.target.files?.[0] || null)}/>
          </label>
          <button type="button" className="ivy-drop" onClick={() => setEditing({ file: selectedFile })}>
            <FiEdit3/><strong>{selectedFile ? "Edit this clip" : "Record or edit"}</strong><small>Trim, filters, words on screen</small>
          </button>
        </div>
        <p className="ivy-kinds"><b>Glimpse</b> up to 30 sec · <b>Tale</b> up to 5 min · <b>Saga</b> up to 30 min. Ivy picks it from the length.</p>
        {selectedFile && <>
          <label>Title<input value={title} onChange={event => setTitle(event.target.value)} maxLength={256} required placeholder="What is it?"/></label>
          <label>Description<textarea value={description} onChange={event => setDescription(event.target.value)} rows={3} maxLength={4096} placeholder="Say more, add #tags"/></label>
          <div className="ivy-who" role="radiogroup" aria-label="Who can see it">
            <button type="button" role="radio" aria-checked={audience === "private"} className={audience === "private" ? "active" : ""} onClick={() => setAudience("private")}><FiLock/><strong>Only me</strong><small>Keep it for now</small></button>
            <button type="button" role="radio" aria-checked={audience === "public"} className={audience === "public" ? "active" : ""} onClick={() => setAudience("public")}><FiGlobe/><strong>Everyone</strong><small>Post it to Ivy</small></button>
          </div>
          {audience === "public" && <label className="ivy-check"><input type="checkbox" checked={rightsAttested} onChange={event => setRightsAttested(event.target.checked)} required/><span>I made this, or I have permission to share it.</span></label>}
          <label className="ivy-check"><input type="checkbox" checked={adultContent} onChange={event => setAdultContent(event.target.checked)}/><span>This is for adults only.</span></label>
          <button className="ivy-pill primary ivy-post" disabled={busy}><FiPlus/>{busy ? "Sending…" : audience === "public" ? "Post" : "Save"}</button>
        </>}
      </form>}
    </section>}

    {screen === "mine" && <section className="ivy-panel">
      <header className="ivy-mine-head"><div><h2>Mine</h2><p className="ivy-sub">{videos?.length ?? "Unknown"} items · kept on your home server</p></div><button type="button" className="ivy-pill primary" onClick={() => setScreen("make")}><FiPlus/> Make</button></header>
      {playing && streamUrl && <section className="ivy-player"><header><h3>{playing.title}</h3><button type="button" className="ivy-pill" onClick={() => { setPlaying(null); setStreamUrl(""); if (streamUrlRef.current) URL.revokeObjectURL(streamUrlRef.current); streamUrlRef.current = ""; }}>Close</button></header><video controls autoPlay playsInline src={streamUrl} onError={() => setNotice({ kind: "error", text: "This video could not be played. Try an MP4 or WebM file." })}>{playing.captions_file_name && <CaptionTrack key={`${playing.video_id}-${captionsVersion}`} videoId={playing.video_id} on={captionsOn} onFail={(text) => setNotice({ kind: "error", text })}/>}</video>{playing.captions_file_name && <button type="button" className="ivy-captions-toggle" aria-pressed={captionsOn} onClick={() => setCaptionsOn((held) => !held)}>{captionsOn ? "Captions on" : "Captions off"}</button>}{playing.description && <p>{playing.description}</p>}</section>}
      {videos?.some(video => video.adult_content !== false) && <label className="ivy-adult-filter"><input type="checkbox" checked={showAdult} onChange={event => setShowAdult(event.target.checked)}/><span>Show clips marked for adults</span></label>}
      {visibleVideos.length ? <div className="ivy-grid">{visibleVideos.map(video => <article key={video.video_id}>
        <button className="ivy-card-play" onClick={() => play(video)} disabled={busy}><span><FiFilm/><em>{clock(video.duration_seconds)}</em></span><strong>{video.title}</strong><small>{FORMAT_NAME[video.format] || video.format} · {formatSize(video.file_size_bytes)}</small></button>
        <div className="ivy-card-footer"><span className={video.audience === "public" ? "pub" : ""}>{video.audience === "public" ? <><FiGlobe/> Everyone</> : <><FiLock/> Only me</>}</span><button onClick={() => remove(video)} disabled={busy} aria-label={`Delete ${video.title}`} title="Delete"><FiTrash2/></button></div>
        <details className="ivy-more"><summary>Captions</summary><div className="ivy-captions-row"><label>{video.captions_file_name ? "Replace captions (WebVTT)" : "Add captions (WebVTT)"}<input type="file" accept=".vtt,text/vtt" disabled={busy} onChange={event => { const file = event.target.files?.[0]; event.target.value = ""; if (file) changeCaptions(video, file); }}/></label>{video.captions_file_name && <button type="button" disabled={busy} onClick={() => changeCaptions(video, null)}>Remove captions</button>}</div></details>
        <HeldComments video={video} /></article>)}</div>
        : <XuEmpty className="ivy-empty" title={videos ? "Nothing here yet" : "Ivy could not reach your home server"} text={videos ? "Clips you make show up here. Tap Make to start." : "Check that Macksie is running, then try again."} />}
    </section>}
  </MacksieShell>;
}
