import { useCallback, useEffect, useRef, useState } from "react";
import { ExternalE2EEKeyProvider, Room, RoomEvent, isE2EESupported } from "livekit-client";
import E2EEWorker from "livekit-client/e2ee-worker?worker";
import { coreRequest } from "../api/coreClient";
import { Tile } from "../components/LiveStage";
import "../styles/LiveStage.css";

/* Calls (Talk · The Great Hall): video and voice calls with your Kin, on
 * your own relay. The host can take a call live: on Ivy as video, or on
 * Harp as an audio show (founder 2026-12-19: "make a video call you are
 * having go live to ivy or just audio on harp").
 *
 * Calls are sealed end to end where this device can do it: the house mints
 * a room key and speaks it only in a member's join answer, every sound and
 * picture is encrypted with it before it leaves the device, and the relay in
 * the middle carries only what it cannot read. */

const canSeal = () => { try { return isE2EESupported(); } catch { return false; } };

const send = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body || {}) });

function InCall({ room, me, onLeave }) {
  const [live, setLive] = useState(null);
  const [tick, setTick] = useState(0);
  const [note, setNote] = useState("");
  const [micOn, setMicOn] = useState(true);
  const [camOn, setCamOn] = useState(true);
  const [voiceOnly, setVoiceOnly] = useState(false);
  const roomRef = useRef(null);
  const [connected, setConnected] = useState(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const answer = await coreRequest(`/api/v1/meetings/${encodeURIComponent(room.id)}/join`, send({}));
        const { url, token } = answer;
        if (cancelled) return;
        let e2ee;
        if (answer.e2ee_key) {
          if (!canSeal()) { setNote("This call is sealed end to end, and this device cannot seal a call. Join from the Macksie phone app or a current browser."); return; }
          const keyProvider = new ExternalE2EEKeyProvider();
          await keyProvider.setKey(answer.e2ee_key);
          e2ee = { keyProvider, worker: new E2EEWorker() };
        }
        const next = new Room({ adaptiveStream: true, dynacast: true, ...(e2ee ? { e2ee } : {}) });
        if (e2ee) await next.setE2EEEnabled(true);
        const bump = () => setTick((t) => t + 1);
        Object.values(RoomEvent).forEach((ev) => { if (typeof ev === "string" && /Participant|Track|Speaker/.test(ev)) next.on(ev, bump); });
        await next.connect(url, token);
        if (cancelled) { next.disconnect(); return; }
        await next.localParticipant.setMicrophoneEnabled(true);
        await next.localParticipant.setCameraEnabled(true).catch(() => setCamOn(false));
        roomRef.current = next;
        setConnected(next);
        bump();
      } catch (e) {
        setNote(String(e.message || e));
      }
    })();
    return () => { cancelled = true; if (roomRef.current) roomRef.current.disconnect(); roomRef.current = null; };
  }, [room.id]);

  async function goLive(app) {
    const title = window.prompt(app === "harp" ? "Name the show (Harp, audio)" : app === "plaza" ? "Name the live (the Plaza, video)" : "Name the live (Ivy, video)", room.name);
    if (title === null) return;
    try {
      const made = await coreRequest(`/api/v1/meetings/${encodeURIComponent(room.id)}/golive`, send({ app, title, door: "public" }));
      setLive(made);
      setNote(`You are live on ${app === "harp" ? "Harp" : "Ivy"}. Everyone in the call is on the stage; open ${app === "harp" ? "Harp" : "Ivy"} › Live to join it.`);
    } catch (e) { setNote(String(e.message || e)); }
  }

  const people = connected ? [connected.localParticipant, ...connected.remoteParticipants.values()] : [];
  const isHost = room.host === me;
  return (
    <section className={`live-stage ${voiceOnly ? "audio" : "video"}`} aria-label={`Call: ${room.name}`}>
      <header className="live-head">
        <button type="button" className="live-back" onClick={onLeave}>Leave</button>
        <div><span className="live-badge on">Call</span><h2>{room.name}</h2><p>{people.length} here · host {room.host}</p></div>
      </header>
      <div className="live-grid" data-count={Math.max(1, people.length)}>
        {people.length ? people.map((p) => <Tile key={p.identity} participant={p} audioOnly={voiceOnly} tick={tick} />) : <div className="live-empty">{note || "Joining the call..."}</div>}
      </div>
      <footer className="live-bar">
        <button type="button" className={micOn ? "on" : ""} onClick={async () => { if (!connected) return; await connected.localParticipant.setMicrophoneEnabled(!micOn); setMicOn(!micOn); }}>{micOn ? "Mute" : "Unmute"}</button>
        <button type="button" className={camOn ? "on" : ""} onClick={async () => { if (!connected) return; await connected.localParticipant.setCameraEnabled(!camOn).catch(() => {}); setCamOn(!camOn); }}>{camOn ? "Camera off" : "Camera on"}</button>
        <button type="button" onClick={() => setVoiceOnly(!voiceOnly)}>{voiceOnly ? "Show video" : "Voice only"}</button>
        <button type="button" onClick={async () => { if (!connected) return; await connected.localParticipant.setScreenShareEnabled(!connected.localParticipant.isScreenShareEnabled).catch((e) => setNote(String(e.message || e))); }}>Share screen</button>
        {isHost && !live ? <>
          <button type="button" onClick={() => goLive("ivy")}>Go live on Ivy</button>
          <button type="button" onClick={() => goLive("harp")}>Go live on Harp</button>
          <button type="button" onClick={() => goLive("plaza")}>Go live on the Plaza</button>
        </> : null}
      </footer>
      {note ? <p className="live-note" role="status">{note}</p> : null}
    </section>
  );
}

export default function CallsPage() {
  const [rooms, setRooms] = useState(null);
  const [me, setMe] = useState(null);
  const [open, setOpen] = useState(null);
  const [note, setNote] = useState("");
  const [form, setForm] = useState({ name: "", members: "" });

  const load = useCallback(async () => {
    try {
      const r = await coreRequest("/api/v1/meetings");
      setRooms(r.rooms || []);
      setNote("");
    } catch (e) {
      setRooms([]);
      setNote(/40[13]/.test(String(e.message)) ? "Sign in to call your Kin." : String(e.message || e));
    }
  }, []);

  useEffect(() => {
    document.title = "Calls · Macksie";
    load();
    coreRequest("/api/v1/accounts/me").then((j) => setMe(j.account_name)).catch(() => setMe(null));
  }, [load]);

  async function create(event) {
    event.preventDefault();
    const name = form.name.trim();
    const members = form.members.split(/[\s,]+/).map((m) => m.trim()).filter(Boolean);
    if (!name) { setNote("Give the call a name."); return; }
    try {
      const made = await coreRequest("/api/v1/meetings", send({ name, members, placement: "relay", sealed: canSeal() }));
      setForm({ name: "", members: "" });
      setOpen(made);
      load();
    } catch (e) { setNote(String(e.message || e)); }
  }

  if (open) return <main className="calls-page"><InCall room={open} me={me} onLeave={() => { setOpen(null); load(); }} /></main>;

  return (
    <main className="calls-page live-pick">
      <header>
        <span className="calls-kicker">TALK · THE GREAT HALL</span>
        <h1>Calls</h1>
        <p>Video and voice calls with your Kin, on your own relay. The host can take a call live on Ivy, or as a show on Harp.</p>
      </header>
      {me ? (
        <form onSubmit={create}>
          <label>Call name<input value={form.name} maxLength={80} placeholder="Sunday catch-up" onChange={(e) => setForm({ ...form, name: e.target.value })} /></label>
          <label>Who (names)<input value={form.members} placeholder="alyssa, sage" onChange={(e) => setForm({ ...form, members: e.target.value })} /></label>
          <div className="wide"><button type="submit">Start the call</button></div>
        </form>
      ) : null}
      {rooms && rooms.length ? (
        <div className="live-list">
          {rooms.map((r) => (
            <button key={r.id} type="button" className="live-card" onClick={() => setOpen(r)}>
              <span className={`live-badge${r.present ? " on" : ""}`}>{r.present ? `${r.present} in it` : "Quiet"}</span>
              <h3>{r.name}</h3>
              <p>{r.host} · {(r.members || []).length} in the call{r.sealed ? " · sealed end to end" : ""}</p>
            </button>
          ))}
        </div>
      ) : <p className="live-note">{rooms ? "No calls yet. Start one above." : "Looking for your calls..."}</p>}
      {note ? <p className="live-note" role="status">{note}</p> : null}
    </main>
  );
}
