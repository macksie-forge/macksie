import { useCallback, useEffect, useRef, useState } from "react";
import { FiAlertTriangle, FiCheck, FiFilm, FiLock, FiPlus, FiTrash2, FiUpload } from "react-icons/fi";
import { coreBlobRequest, coreRawPost, coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import IvyFeed, { CaptionTrack } from "./IvyFeed";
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
  const [editing, setEditing] = useState(null);
  const manor = useManorState();
  const [videos, setVideos] = useState(null);
  const [selectedFile, setSelectedFile] = useState(null);
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [format, setFormat] = useState("short");
  const [duration, setDuration] = useState(20);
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
    if (duration < 1 || duration > MAX_SECONDS[format]) { setNotice({ kind: "error", text: `${format} videos must be ${MAX_SECONDS[format]} seconds or shorter.` }); return; }
    setBusy(true); setNotice(null);
    try {
      const meta = { title, description, format, duration_seconds: Number(duration), audience, rights_attested: rightsAttested, adult_content: adultContent };
      if (selectedFile.size <= 16 * 1024 * 1024 || format === "short") {
        const file_base64 = await fileToBase64(selectedFile);
        await coreRequest("/api/v1/ivy/mine", {
          method: "POST", headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ ...meta, file_name: selectedFile.name, file_base64 }),
        });
      } else {
        // Big clips go up in chunks, so a slow line or a dropped one can carry on.
        const json = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
        let up = await coreRequest("/api/v1/ivy/mine/uploads", json({ file_name: selectedFile.name, format, size_bytes: selectedFile.size }));
        const id = encodeURIComponent(up.upload_id);
        let tries = 0;
        while (up.received < up.size_bytes) {
          const end = Math.min(up.received + up.chunk_bytes, up.size_bytes);
          try {
            up = await coreRawPost(`/api/v1/ivy/mine/uploads/${id}?offset=${up.received}`, selectedFile.slice(up.received, end));
            tries = 0;
            setNotice({ kind: "ok", text: `Sending: ${Math.round((up.received * 100) / up.size_bytes)}%` });
          } catch (error) {
            if (++tries > 4) throw error;
            await new Promise((r) => setTimeout(r, 1500 * tries));
            up = await coreRequest(`/api/v1/ivy/mine/uploads/${id}`);
          }
        }
        await coreRequest(`/api/v1/ivy/mine/uploads/${id}/finish`, json(meta));
      }
      setSelectedFile(null); setTitle(""); setDescription(""); setRightsAttested(false); setAdultContent(false); setAudience("private");
      event.target.reset();
      setNotice({ kind: "ok", text: audience === "private" ? "Video saved privately on this computer." : "Your video is up." });
      await refresh();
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
  return <MacksieShell activeWard="ivy" className="ivy-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Ivy">
    <header className="ivy-heading"><div><span>THE PAGEANT · GLIMPSES · TALES · SAGAS · LIVE</span><h1>Ivy</h1><p>Watch, make and go live. Your videos live on your own home server. Newest first; no secret algorithm.</p></div><button type="button" className="ivy-make" onClick={() => setEditing({ file: null })}><FiPlus/> Make a clip</button></header>
    {editing && <IvyEditor file={editing.file} maxSeconds={MAX_SECONDS[format]} onCancel={() => setEditing(null)} onDone={(made, seconds) => { selectFile(made); if (seconds) setDuration(Math.max(1, Math.round(seconds))); setEditing(null); setNotice({ kind: "ok", text: "Your clip is ready below. Give it a title and post it." }); }} />}
    <IvyFeed/>
    {notice && <div className={`ivy-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck/> : <FiAlertTriangle/>}{notice.text}</div>}
    <section className="ivy-upload-card"><header><div><FiUpload/><span><strong>Post a video</strong><small>MP4, WebM, or Ogg · up to 64 MB each · 1 GB of Ivy per person</small></span></div><FiLock title="Private by default"/></header>
      <form onSubmit={upload}>
        <label className="ivy-file-picker">Choose video<input type="file" accept="video/mp4,video/webm,video/ogg,.mp4,.webm,.ogv,.ogg" onChange={event => selectFile(event.target.files?.[0] || null)} required/><small>{selectedFile ? `${selectedFile.name} · ${formatSize(selectedFile.size)}` : "Nothing selected"}</small></label>{selectedFile && <button type="button" className="ivy-edit-btn" onClick={() => setEditing({ file: selectedFile })}>Edit: trim, looks, words</button>}
        <div className="ivy-form-row"><label>Title<input value={title} onChange={event => setTitle(event.target.value)} maxLength={256} required/></label><label>Format<select value={format} onChange={event => setFormat(event.target.value)}><option value="short">Glimpse · up to 30 sec</option><option value="medium">Tale · up to 5 min</option><option value="long">Saga · up to 30 min</option></select></label><label>Duration (seconds)<input type="number" min="1" max={MAX_SECONDS[format]} value={duration} onChange={event => setDuration(Number(event.target.value))} required/></label></div>
        <label>Description<textarea value={description} onChange={event => setDescription(event.target.value)} rows={3} maxLength={4096}/></label>
        <label>Who can see this?<select value={audience} onChange={event => setAudience(event.target.value)}><option value="private">Only me · private on this computer</option><option value="public">Public to people on my LAN</option></select></label>
        {audience === "public" && <label className="ivy-check"><input type="checkbox" checked={rightsAttested} onChange={event => setRightsAttested(event.target.checked)} required/><span>I have the rights or permission to share this video publicly.</span></label>}
        <label className="ivy-check"><input type="checkbox" checked={adultContent} onChange={event => setAdultContent(event.target.checked)}/><span>Label this video as adult content. Labels are self-selected and do not verify age, consent, or rights.</span></label>
        <footer><span>{audience === "private" ? "Private videos stay off public lists and LAN routes." : "Public videos appear on this computer's LAN feed."}</span><button disabled={busy || !selectedFile}><FiPlus/>{busy ? "Saving…" : "Save video"}</button></footer>
      </form>
    </section>
    {playing && streamUrl && <section className="ivy-player"><header><div><small>NOW PLAYING</small><h2>{playing.title}</h2></div><button onClick={() => { setPlaying(null); setStreamUrl(""); if (streamUrlRef.current) URL.revokeObjectURL(streamUrlRef.current); streamUrlRef.current = ""; }}>Close</button></header><video controls autoPlay playsInline src={streamUrl} onError={() => setNotice({ kind: "error", text: "This browser could not decode the video. Try an MP4 or WebM export." })}>{playing.captions_file_name && <CaptionTrack key={`${playing.video_id}-${captionsVersion}`} videoId={playing.video_id} on={captionsOn} onFail={(text) => setNotice({ kind: "error", text })}/>}</video>{playing.captions_file_name && <button type="button" className="ivy-captions-toggle" aria-pressed={captionsOn} onClick={() => setCaptionsOn((held) => !held)}>{captionsOn ? "Captions on" : "Captions off"}</button>}<p>{playing.description}</p></section>}
    <section className="ivy-library"><header><div><span>YOUR CORE</span><h2>Your videos</h2></div><small>{videos?.length ?? "Unknown"} items · newest first</small></header>
      <label className="ivy-adult-filter"><input type="checkbox" checked={showAdult} onChange={event => setShowAdult(event.target.checked)}/><span>Show adult-labeled and unlabeled videos</span></label>
      {visibleVideos.length ? <div className="ivy-grid">{visibleVideos.map(video => <article key={video.video_id}><button className="ivy-card-play" onClick={() => play(video)} disabled={busy}><span><FiFilm/></span><strong>{video.title}</strong><small>{video.format} · {video.duration_seconds}s · {formatSize(video.file_size_bytes)}{video.adult_content ? " · ADULT" : video.adult_content === false ? "" : " · UNLABELED"}</small></button><div className="ivy-card-footer"><span>{video.audience === "public" && video.rights_attested ? "PUBLIC · LAN" : video.audience === "public" ? "LEGACY · LOCAL ONLY" : "PRIVATE"}</span><button onClick={() => remove(video)} disabled={busy} aria-label={`Delete ${video.title}`}><FiTrash2/></button></div><div className="ivy-captions-row"><label>{video.captions_file_name ? "Replace captions (WebVTT file)" : "Add captions (WebVTT file)"}<input type="file" accept=".vtt,text/vtt" disabled={busy} onChange={event => { const file = event.target.files?.[0]; event.target.value = ""; if (file) changeCaptions(video, file); }}/></label>{video.captions_file_name && <button type="button" disabled={busy} onClick={() => changeCaptions(video, null)}>Remove captions</button>}</div>{video.description && <p>{video.description}</p>}<HeldComments video={video} /></article>)}</div> : <XuEmpty className="ivy-empty" title={videos ? videos.length && !showAdult ? "Adult-labeled and unclassified videos are hidden." : "Your video library is ready." : "Ivy could not reach this Core."} text={videos ? videos.length && !showAdult ? "Use the filter above to reveal them on this device." : "Add a video above. New uploads start private unless you choose LAN sharing." : "Reconnect to load your videos."} />}
    </section>
    <footer className="ivy-boundary">Your videos are kept on Macksie's own home servers: up to 64 MB for a Glimpse, 256 MB for a Tale and 512 MB for a Saga, and 1 GB in all for each person. Captions are your own WebVTT file. Public clips can be found by everyone; the Round Table looks at anything reported.</footer>
  </MacksieShell>;
}
