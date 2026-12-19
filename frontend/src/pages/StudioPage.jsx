import { useEffect, useRef, useState } from "react";
import { coreRequest } from "../api/coreClient";
import IvyEditor, { LOOKS, lookCss } from "../components/IvyEditor";
import "../styles/StudioPage.css";

/* Studio, the Workshop (the Keep): make and mend video, sound and pictures,
 * then keep the work in your Vault, post it to Ivy, or take it with you.
 * Everything runs on this device; nothing is sent anywhere until you choose. */

const toBase64 = (blob) => new Promise((resolve, reject) => {
  const r = new FileReader();
  r.onload = () => resolve(String(r.result).split(",")[1] || "");
  r.onerror = () => reject(new Error("That file could not be read."));
  r.readAsDataURL(blob);
});
const stamp = () => new Date().toISOString().slice(0, 16).replace(/[:T]/g, "-");
function download(name, blob) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url; a.download = name; a.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1500);
}

function Keep({ blob, name, kind, seconds, onDone }) {
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [title, setTitle] = useState("");
  const [preview, setPreview] = useState("");
  useEffect(() => { const u = URL.createObjectURL(blob); setPreview(u); return () => URL.revokeObjectURL(u); }, [blob]);

  async function toVault() {
    setBusy(true); setNote("");
    try {
      await coreRequest("/api/v1/files", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ file_name: name, content_type: blob.type || "application/octet-stream", content_base64: await toBase64(blob), visibility: "private" }) });
      setNote("Kept in your Vault.");
    } catch (e) { setNote(/40[13]|owner/.test(String(e.message)) ? "The Vault on this house belongs to its owner. Save it to this device instead." : String(e.message || e)); }
    finally { setBusy(false); }
  }
  async function toIvy() {
    if (!title.trim()) { setNote("Give it a title first."); return; }
    setBusy(true); setNote("");
    try {
      const format = seconds <= 60 ? "short" : seconds <= 600 ? "medium" : "long";
      const made = await coreRequest("/api/v1/ivy/mine", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ title: title.trim(), description: "", format, duration_seconds: Math.max(1, Math.round(seconds || 1)), audience: "private", rights_attested: true, file_name: name, file_base64: await toBase64(blob) }) });
      setNote(`On your Ivy shelf as “${made.title}”, private until you publish it from Ivy.`);
    } catch (e) { setNote(String(e.message || e)); }
    finally { setBusy(false); }
  }
  return (
    <section className="studio-keep">
      <h2>Your {kind === "picture" ? "picture" : kind === "sound" ? "sound" : "video"} is ready</h2>
      {kind === "video" ? <video src={preview} controls playsInline /> : kind === "sound" ? <audio src={preview} controls /> : <img src={preview} alt="" />}
      <div className="studio-actions">
        <button type="button" disabled={busy} onClick={() => download(name, blob)}>Save to this device</button>
        <button type="button" disabled={busy} onClick={toVault}>Keep in my Vault</button>
        {kind === "video" ? <>
          <input value={title} maxLength={120} placeholder="Title for Ivy" onChange={(e) => setTitle(e.target.value)} />
          <button type="button" className="primary" disabled={busy} onClick={toIvy}>Put on Ivy</button>
        </> : null}
        {kind === "sound" ? <a className="studio-link" href="#/ward/harp" target="_top">Make a show in Harp</a> : null}
        <button type="button" onClick={onDone}>Make another</button>
      </div>
      {note ? <p className="studio-note" role="status">{note}</p> : null}
    </section>
  );
}

/* Sound: record from the microphone or open a file, trim the ends, set the
 * loudness, fade in and out, and export a clean WAV. */
function SoundBench({ onDone }) {
  const [buffer, setBuffer] = useState(null);
  const [recording, setRecording] = useState(false);
  const [start, setStart] = useState(0);
  const [end, setEnd] = useState(0);
  const [gain, setGain] = useState(1);
  const [fade, setFade] = useState(0.5);
  const [note, setNote] = useState("");
  const rec = useRef(null);
  const canvas = useRef(null);
  const ctx = useRef(null);
  const audio = () => (ctx.current ||= new (window.AudioContext || window.webkitAudioContext)());

  async function load(blob) {
    try {
      const b = await audio().decodeAudioData(await blob.arrayBuffer());
      setBuffer(b); setStart(0); setEnd(b.duration); setNote("");
    } catch { setNote("That sound could not be opened. Try an MP3, WAV, OGG or M4A file."); }
  }
  async function record() {
    if (recording) { rec.current?.stop(); return; }
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const chunks = [];
      const r = new MediaRecorder(stream);
      r.ondataavailable = (e) => e.data.size && chunks.push(e.data);
      r.onstop = () => { stream.getTracks().forEach((t) => t.stop()); setRecording(false); load(new Blob(chunks, { type: r.mimeType })); };
      rec.current = r; r.start(); setRecording(true);
    } catch { setNote("The microphone is not available. Allow it, or open a sound file."); }
  }
  useEffect(() => {
    const c = canvas.current;
    if (!c || !buffer) return;
    const g = c.getContext("2d");
    const w = c.width = c.clientWidth * 2, h = c.height = 160;
    const data = buffer.getChannelData(0);
    const step = Math.max(1, Math.floor(data.length / w));
    g.clearRect(0, 0, w, h);
    for (let x = 0; x < w; x++) {
      let lo = 1, hi = -1;
      for (let i = 0; i < step; i++) { const v = data[x * step + i] || 0; if (v < lo) lo = v; if (v > hi) hi = v; }
      const t = (x / w) * buffer.duration;
      g.fillStyle = t >= start && t <= end ? "#B391F0" : "rgba(179,145,240,.25)";
      g.fillRect(x, (1 - hi) * h / 2, 1, Math.max(1, (hi - lo) * h / 2));
    }
  }, [buffer, start, end]);

  function exportWav() {
    const rate = buffer.sampleRate, ch = buffer.numberOfChannels;
    const a = Math.floor(start * rate), b = Math.floor(end * rate), n = Math.max(0, b - a);
    const fadeN = Math.min(Math.floor(fade * rate), Math.floor(n / 2));
    const out = new DataView(new ArrayBuffer(44 + n * ch * 2));
    const str = (o, s) => [...s].forEach((c, i) => out.setUint8(o + i, c.charCodeAt(0)));
    str(0, "RIFF"); out.setUint32(4, 36 + n * ch * 2, true); str(8, "WAVE"); str(12, "fmt ");
    out.setUint32(16, 16, true); out.setUint16(20, 1, true); out.setUint16(22, ch, true); out.setUint32(24, rate, true);
    out.setUint32(28, rate * ch * 2, true); out.setUint16(32, ch * 2, true); out.setUint16(34, 16, true); str(36, "data"); out.setUint32(40, n * ch * 2, true);
    const chans = Array.from({ length: ch }, (_, i) => buffer.getChannelData(i));
    let o = 44;
    for (let i = 0; i < n; i++) {
      const env = fadeN ? Math.min(1, i / fadeN, (n - i) / fadeN) : 1;
      for (let c = 0; c < ch; c++) {
        const v = Math.max(-1, Math.min(1, chans[c][a + i] * gain * env));
        out.setInt16(o, v < 0 ? v * 0x8000 : v * 0x7fff, true); o += 2;
      }
    }
    onDone(new Blob([out], { type: "audio/wav" }), `sound-${stamp()}.wav`, end - start);
  }

  if (!buffer) return (
    <div className="studio-start">
      <button type="button" className={`primary${recording ? " live" : ""}`} onClick={record}>{recording ? "■ Stop recording" : "● Record with the microphone"}</button>
      <label className="studio-file">Open a sound file<input type="file" accept="audio/*" onChange={(e) => e.target.files[0] && load(e.target.files[0])} /></label>
      {note ? <p className="studio-note">{note}</p> : null}
    </div>
  );
  const d = buffer.duration;
  return (
    <div className="studio-sound">
      <canvas ref={canvas} className="studio-wave" aria-label="The sound's shape" />
      <label>Starts at {start.toFixed(1)} s<input type="range" min={0} max={d} step={0.05} value={start} onChange={(e) => setStart(Math.min(Number(e.target.value), end - 0.1))} /></label>
      <label>Ends at {end.toFixed(1)} s<input type="range" min={0} max={d} step={0.05} value={end} onChange={(e) => setEnd(Math.max(Number(e.target.value), start + 0.1))} /></label>
      <label>Loudness {Math.round(gain * 100)}%<input type="range" min={0.2} max={2.5} step={0.05} value={gain} onChange={(e) => setGain(Number(e.target.value))} /></label>
      <label>Fade in and out {fade.toFixed(1)} s<input type="range" min={0} max={5} step={0.1} value={fade} onChange={(e) => setFade(Number(e.target.value))} /></label>
      <div className="studio-actions">
        <button type="button" onClick={() => { const src = audio().createBufferSource(); const g = audio().createGain(); g.gain.value = gain; src.buffer = buffer; src.connect(g).connect(audio().destination); src.start(0, start, end - start); }}>▶ Listen</button>
        <button type="button" onClick={() => setBuffer(null)}>Start over</button>
        <button type="button" className="primary" onClick={exportWav}>Done ({(end - start).toFixed(1)} s)</button>
      </div>
    </div>
  );
}

/* Pictures: open a photo, crop it square or wide, turn it, give it a look,
 * set brightness and contrast, add words, export a JPEG. */
function PictureBench({ onDone }) {
  const [img, setImg] = useState(null);
  const [look, setLook] = useState(LOOKS[0].key);
  const [bright, setBright] = useState(100);
  const [contrast, setContrast] = useState(100);
  const [turn, setTurn] = useState(0);
  const [shape, setShape] = useState("free");
  const [words, setWords] = useState("");
  const canvas = useRef(null);

  function open(file) {
    const i = new Image();
    i.onload = () => setImg(i);
    i.src = URL.createObjectURL(file);
  }
  useEffect(() => {
    const c = canvas.current;
    if (!c || !img) return;
    const side = turn % 180 === 0;
    let sw = img.naturalWidth, sh = img.naturalHeight, sx = 0, sy = 0;
    const ratio = shape === "square" ? 1 : shape === "wide" ? 16 / 9 : shape === "tall" ? 9 / 16 : null;
    if (ratio) {
      const r = side ? ratio : 1 / ratio;
      if (sw / sh > r) { const nw = sh * r; sx = (sw - nw) / 2; sw = nw; } else { const nh = sw / r; sy = (sh - nh) / 2; sh = nh; }
    }
    const scale = Math.min(1, 2400 / Math.max(sw, sh));
    const w = Math.round(sw * scale), h = Math.round(sh * scale);
    c.width = side ? w : h; c.height = side ? h : w;
    const g = c.getContext("2d");
    g.save();
    g.filter = lookCss(look, bright / 100, contrast / 100) || "none";
    g.translate(c.width / 2, c.height / 2);
    g.rotate((turn * Math.PI) / 180);
    g.drawImage(img, sx, sy, sw, sh, -w / 2, -h / 2, w, h);
    g.restore();
    if (words.trim()) {
      const size = Math.round(c.width / 14);
      g.font = `700 ${size}px Inter, Arial, sans-serif`;
      g.textAlign = "center";
      g.lineWidth = size / 8; g.strokeStyle = "rgba(0,0,0,.65)"; g.fillStyle = "#fff";
      g.strokeText(words, c.width / 2, c.height - size); g.fillText(words, c.width / 2, c.height - size);
    }
  }, [img, look, bright, contrast, turn, shape, words]);

  if (!img) return (
    <div className="studio-start">
      <label className="studio-file primary">Open a picture<input type="file" accept="image/*" onChange={(e) => e.target.files[0] && open(e.target.files[0])} /></label>
      <p className="studio-quiet">Your photos in Photos can be saved to this device and opened here.</p>
    </div>
  );
  return (
    <div className="studio-picture">
      <canvas ref={canvas} className="studio-canvas" />
      <div className="studio-controls">
        <div className="studio-looks">{LOOKS.map((l) => <button key={l.key} type="button" className={look === l.key ? "on" : ""} onClick={() => setLook(l.key)}>{l.name}</button>)}</div>
        <label>Brightness {bright}%<input type="range" min={40} max={180} value={bright} onChange={(e) => setBright(Number(e.target.value))} /></label>
        <label>Contrast {contrast}%<input type="range" min={40} max={180} value={contrast} onChange={(e) => setContrast(Number(e.target.value))} /></label>
        <div className="studio-row"><span>Shape</span>{[["free", "As taken"], ["square", "Square"], ["wide", "Wide"], ["tall", "Tall"]].map(([k, w]) => <button key={k} type="button" className={shape === k ? "on" : ""} onClick={() => setShape(k)}>{w}</button>)}</div>
        <div className="studio-row"><span>Turn</span><button type="button" onClick={() => setTurn((turn + 270) % 360)}>↺</button><button type="button" onClick={() => setTurn((turn + 90) % 360)}>↻</button></div>
        <input value={words} maxLength={80} placeholder="Words on the picture" onChange={(e) => setWords(e.target.value)} />
        <div className="studio-actions">
          <button type="button" onClick={() => setImg(null)}>Start over</button>
          <button type="button" className="primary" onClick={() => canvas.current.toBlob((b) => b && onDone(b, `picture-${stamp()}.jpg`, 0), "image/jpeg", 0.92)}>Done</button>
        </div>
      </div>
    </div>
  );
}

export default function StudioPage() {
  const [bench, setBench] = useState("video");
  const [made, setMade] = useState(null);
  const [videoFile, setVideoFile] = useState(null);
  const [videoOpen, setVideoOpen] = useState(false);
  useEffect(() => { document.title = "Studio · Macksie"; }, []);
  const done = (kind) => (blob, name, seconds) => setMade({ blob, name, seconds, kind });
  const reset = () => { setMade(null); setVideoFile(null); setVideoOpen(false); };

  return (
    <main className="studio-page">
      <header className="studio-head">
        <span>STUDIO · THE WORKSHOP</span>
        <h1>Make something</h1>
        <p>Edit video, sound and pictures right here. Nothing leaves this device until you keep it in your Vault or put it on Ivy.</p>
        <nav className="studio-benches" aria-label="Benches">
          {[["video", "Video"], ["sound", "Sound"], ["picture", "Pictures"]].map(([k, w]) => <button key={k} type="button" className={bench === k ? "on" : ""} onClick={() => { setBench(k); reset(); }}>{w}</button>)}
        </nav>
      </header>
      {made ? <Keep {...made} onDone={reset} /> : bench === "video" ? (
        videoOpen ? <IvyEditor file={videoFile} maxSeconds={3600} onDone={(file, seconds) => setMade({ blob: file, name: file.name || `video-${stamp()}.webm`, seconds, kind: "video" })} onCancel={reset} /> : (
          <div className="studio-start">
            <button type="button" className="primary" onClick={() => { setVideoFile(null); setVideoOpen(true); }}>● Record with the camera</button>
            <label className="studio-file">Open a video<input type="file" accept="video/*" onChange={(e) => { if (e.target.files[0]) { setVideoFile(e.target.files[0]); setVideoOpen(true); } }} /></label>
            <p className="studio-quiet">Trim it, give it a look, change its speed, put words on it.</p>
          </div>
        )
      ) : bench === "sound" ? <SoundBench onDone={done("sound")} /> : <PictureBench onDone={done("picture")} />}
    </main>
  );
}
