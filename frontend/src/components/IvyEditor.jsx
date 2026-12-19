import { useEffect, useRef, useState } from "react";
import "../styles/IvyEditor.css";

/* Ivy's editor (founder 2026-12-18: "video editor, filters, and absolutely
 * everything"). Everything happens on this device: record from the camera,
 * trim, pick a look, set the speed, put words on it, mute it. Export draws
 * each frame through a canvas and records the result, so what you see is
 * what you post. Nothing leaves the device until you post it. */

export const LOOKS = [
  { key: "none", name: "As shot", css: "" },
  { key: "violet", name: "Violet hour", css: "saturate(1.15) hue-rotate(-12deg) contrast(1.05)", tint: "rgba(94,43,151,0.18)" },
  { key: "court", name: "Court", css: "sepia(0.35) saturate(1.2) contrast(1.08)" },
  { key: "candle", name: "Candlelight", css: "sepia(0.25) saturate(1.3) brightness(1.05)", tint: "rgba(255,150,60,0.12)" },
  { key: "frost", name: "Frost", css: "saturate(0.8) hue-rotate(10deg) brightness(1.08)", tint: "rgba(120,180,255,0.12)" },
  { key: "ink", name: "Ink", css: "grayscale(1) contrast(1.25)" },
  { key: "faded", name: "Old scroll", css: "sepia(0.6) contrast(0.9) brightness(1.05) saturate(0.8)" },
  { key: "vivid", name: "Pageant", css: "saturate(1.6) contrast(1.12)" },
];

const SPEEDS = [0.5, 1, 1.5, 2];
const POSITIONS = [["top", "Top"], ["middle", "Middle"], ["bottom", "Bottom"]];

export function lookCss(look, brightness, contrast) {
  const base = (LOOKS.find((l) => l.key === look) || LOOKS[0]).css;
  const extra = `brightness(${brightness}) contrast(${contrast})`;
  return `${base} ${extra}`.trim();
}

function pickMime() {
  const options = ["video/webm;codecs=vp9,opus", "video/webm;codecs=vp8,opus", "video/webm", "video/mp4"];
  if (typeof MediaRecorder === "undefined") return "";
  return options.find((m) => MediaRecorder.isTypeSupported(m)) || "";
}

function drawWords(ctx, words, position, width, height) {
  if (!words) return;
  const size = Math.round(height / 14);
  ctx.save();
  ctx.font = `700 ${size}px Inter, system-ui, sans-serif`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  const y = position === "top" ? size * 1.4 : position === "middle" ? height / 2 : height - size * 1.4;
  ctx.lineWidth = Math.max(3, size / 8);
  ctx.strokeStyle = "rgba(20,8,36,0.85)";
  ctx.fillStyle = "#fff";
  const lines = words.split("\n").slice(0, 3);
  lines.forEach((line, i) => {
    const ly = y + (i - (lines.length - 1) / 2) * size * 1.15;
    ctx.strokeText(line, width / 2, ly, width * 0.92);
    ctx.fillText(line, width / 2, ly, width * 0.92);
  });
  ctx.restore();
}

export default function IvyEditor({ file, maxSeconds, onDone, onCancel }) {
  const videoRef = useRef(null);
  const camRef = useRef(null);
  const recorderRef = useRef(null);
  const [src, setSrc] = useState("");
  const [length, setLength] = useState(0);
  const [start, setStart] = useState(0);
  const [end, setEnd] = useState(0);
  const [look, setLook] = useState("none");
  const [brightness, setBrightness] = useState(1);
  const [contrast, setContrast] = useState(1);
  const [speed, setSpeed] = useState(1);
  const [words, setWords] = useState("");
  const [position, setPosition] = useState("bottom");
  const [muted, setMuted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState(0);
  const [note, setNote] = useState("");
  const [camera, setCamera] = useState(null);
  const [recording, setRecording] = useState(false);
  const [source, setSource] = useState(file || null);

  useEffect(() => {
    if (!source) { setSrc(""); return undefined; }
    const url = URL.createObjectURL(source);
    setSrc(url);
    return () => URL.revokeObjectURL(url);
  }, [source]);

  useEffect(() => () => { if (camera) camera.getTracks().forEach((t) => t.stop()); }, [camera]);

  function loaded() {
    const v = videoRef.current;
    if (!v || !Number.isFinite(v.duration)) return;
    setLength(v.duration);
    setStart(0);
    setEnd(Math.min(v.duration, maxSeconds || v.duration));
  }

  // Loop the preview inside the trim.
  function tick() {
    const v = videoRef.current;
    if (v && v.currentTime >= end - 0.05) v.currentTime = start;
  }

  useEffect(() => {
    const v = videoRef.current;
    if (v) { v.playbackRate = speed; v.muted = muted; }
  }, [speed, muted, src]);

  async function openCamera() {
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ video: { width: 1080, height: 1920 }, audio: true });
      setCamera(stream);
      setTimeout(() => { if (camRef.current) camRef.current.srcObject = stream; }, 0);
    } catch (failure) {
      setNote(`The camera could not open: ${failure.message || failure}`);
    }
  }

  function startRecording() {
    if (!camera) return;
    const chunks = [];
    const mime = pickMime();
    const recorder = new MediaRecorder(camera, mime ? { mimeType: mime } : undefined);
    recorder.ondataavailable = (e) => { if (e.data.size) chunks.push(e.data); };
    recorder.onstop = () => {
      const blob = new Blob(chunks, { type: recorder.mimeType || "video/webm" });
      camera.getTracks().forEach((t) => t.stop());
      setCamera(null);
      setSource(new File([blob], `ivy-${Date.now()}.webm`, { type: blob.type }));
    };
    recorder.start(250);
    recorderRef.current = recorder;
    setRecording(true);
    if (maxSeconds) setTimeout(() => { if (recorder.state === "recording") stopRecording(); }, maxSeconds * 1000);
  }

  function stopRecording() {
    const recorder = recorderRef.current;
    if (recorder && recorder.state === "recording") recorder.stop();
    setRecording(false);
  }

  async function exportClip() {
    const v = videoRef.current;
    if (!v) return;
    const mime = pickMime();
    if (!mime || !HTMLCanvasElement.prototype.captureStream) {
      setNote("This device cannot export edits. Post the clip as it is, or use the desktop app.");
      return;
    }
    const untouched = look === "none" && brightness === 1 && contrast === 1 && speed === 1 && !words && !muted && start === 0 && Math.abs(end - length) < 0.05;
    if (untouched) { onDone(source); return; }
    setBusy(true); setNote(""); setProgress(0);
    try {
      const width = v.videoWidth || 720;
      const height = v.videoHeight || 1280;
      const canvas = document.createElement("canvas");
      canvas.width = width; canvas.height = height;
      const ctx = canvas.getContext("2d");
      const tint = (LOOKS.find((l) => l.key === look) || {}).tint;
      const stream = canvas.captureStream(30);
      if (!muted && v.captureStream) {
        const audio = v.captureStream().getAudioTracks()[0];
        if (audio) stream.addTrack(audio);
      }
      const chunks = [];
      const recorder = new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 6_000_000 });
      recorder.ondataavailable = (e) => { if (e.data.size) chunks.push(e.data); };
      const finished = new Promise((resolve) => { recorder.onstop = resolve; });
      v.pause();
      v.muted = muted;
      v.playbackRate = speed;
      v.currentTime = start;
      await new Promise((resolve) => { v.onseeked = () => { v.onseeked = null; resolve(); }; });
      recorder.start(250);
      await v.play();
      await new Promise((resolve) => {
        const frame = () => {
          ctx.filter = lookCss(look, brightness, contrast);
          ctx.drawImage(v, 0, 0, width, height);
          ctx.filter = "none";
          if (tint) { ctx.fillStyle = tint; ctx.fillRect(0, 0, width, height); }
          drawWords(ctx, words, position, width, height);
          setProgress(Math.min(1, (v.currentTime - start) / Math.max(0.1, end - start)));
          if (v.currentTime >= end || v.ended) { resolve(); return; }
          requestAnimationFrame(frame);
        };
        requestAnimationFrame(frame);
      });
      v.pause();
      recorder.stop();
      await finished;
      const blob = new Blob(chunks, { type: mime.split(";")[0] });
      const base = (source.name || "ivy").replace(/\.[^.]+$/, "");
      onDone(new File([blob], `${base}-edited.webm`, { type: blob.type }), (end - start) / speed);
    } catch (failure) {
      setNote(`The edit could not be saved: ${failure.message || failure}`);
    } finally {
      setBusy(false);
    }
  }

  const finalSeconds = (end - start) / speed;
  const tooLong = maxSeconds && finalSeconds > maxSeconds + 0.5;
  const overlayStyle = { filter: lookCss(look, brightness, contrast) };
  const tint = (LOOKS.find((l) => l.key === look) || {}).tint;

  if (!source) {
    return (
      <section className="ivy-editor" aria-label="Make a clip">
        <header><h2>Make a clip</h2><button type="button" onClick={onCancel}>Close</button></header>
        {camera ? (
          <div className="ivy-editor-cam">
            <video ref={camRef} autoPlay playsInline muted />
            <button type="button" className={`ivy-rec${recording ? " on" : ""}`} onClick={recording ? stopRecording : startRecording}>
              {recording ? "Stop" : "Record"}
            </button>
            {maxSeconds ? <small>Up to {maxSeconds} seconds</small> : null}
          </div>
        ) : (
          <div className="ivy-editor-start">
            <button type="button" onClick={openCamera}>Record with the camera</button>
            <label className="ivy-editor-pick">Choose a video<input type="file" accept="video/*" onChange={(e) => setSource(e.target.files?.[0] || null)} /></label>
          </div>
        )}
        {note ? <p className="ivy-editor-note" role="status">{note}</p> : null}
      </section>
    );
  }

  return (
    <section className="ivy-editor" aria-label="Edit your clip">
      <header>
        <h2>Edit your clip</h2>
        <button type="button" onClick={onCancel} disabled={busy}>Close</button>
      </header>
      <div className="ivy-editor-body">
        <div className="ivy-editor-preview">
          <video ref={videoRef} src={src} style={overlayStyle} autoPlay loop playsInline onLoadedMetadata={loaded} onTimeUpdate={tick} />
          {tint ? <div className="ivy-editor-tint" style={{ background: tint }} /> : null}
          {words ? <div className={`ivy-editor-words ${position}`}>{words}</div> : null}
          {busy ? <div className="ivy-editor-progress"><span style={{ width: `${Math.round(progress * 100)}%` }} /></div> : null}
        </div>
        <div className="ivy-editor-tools">
          <fieldset>
            <legend>Trim</legend>
            <label>Start {start.toFixed(1)}s
              <input type="range" min={0} max={length || 0} step={0.1} value={start} onChange={(e) => setStart(Math.min(Number(e.target.value), end - 0.5))} />
            </label>
            <label>End {end.toFixed(1)}s
              <input type="range" min={0} max={length || 0} step={0.1} value={end} onChange={(e) => setEnd(Math.max(Number(e.target.value), start + 0.5))} />
            </label>
            <small className={tooLong ? "warn" : ""}>Final length {finalSeconds.toFixed(1)}s{maxSeconds ? ` of ${maxSeconds}s` : ""}</small>
          </fieldset>
          <fieldset>
            <legend>Look</legend>
            <div className="ivy-looks">
              {LOOKS.map((l) => (
                <button key={l.key} type="button" className={look === l.key ? "on" : ""} onClick={() => setLook(l.key)}>
                  <span className="swatch" style={{ filter: l.css || "none", background: l.tint ? `linear-gradient(135deg, #8a6bb8, #e9d8ff), ${l.tint}` : undefined }} />
                  {l.name}
                </button>
              ))}
            </div>
            <label>Brightness<input type="range" min={0.6} max={1.4} step={0.02} value={brightness} onChange={(e) => setBrightness(Number(e.target.value))} /></label>
            <label>Contrast<input type="range" min={0.6} max={1.4} step={0.02} value={contrast} onChange={(e) => setContrast(Number(e.target.value))} /></label>
          </fieldset>
          <fieldset>
            <legend>Speed</legend>
            <div className="ivy-chips">
              {SPEEDS.map((s) => <button key={s} type="button" className={speed === s ? "on" : ""} onClick={() => setSpeed(s)}>{s}×</button>)}
            </div>
            <label className="ivy-check"><input type="checkbox" checked={muted} onChange={(e) => setMuted(e.target.checked)} /> No sound</label>
          </fieldset>
          <fieldset>
            <legend>Words</legend>
            <textarea rows={2} maxLength={120} value={words} placeholder="Say something on the video" onChange={(e) => setWords(e.target.value)} />
            <div className="ivy-chips">
              {POSITIONS.map(([key, label]) => <button key={key} type="button" className={position === key ? "on" : ""} onClick={() => setPosition(key)}>{label}</button>)}
            </div>
          </fieldset>
          <div className="ivy-editor-actions">
            <button type="button" onClick={() => setSource(null)} disabled={busy}>Start over</button>
            <button type="button" className="primary" onClick={exportClip} disabled={busy || tooLong}>{busy ? `Saving ${Math.round(progress * 100)}%` : "Use this clip"}</button>
          </div>
          {note ? <p className="ivy-editor-note" role="status">{note}</p> : null}
        </div>
      </div>
    </section>
  );
}
