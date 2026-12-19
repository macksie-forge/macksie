import { useCallback, useEffect, useRef, useState } from "react";
import { Room, RoomEvent, Track } from "livekit-client";
import { coreRequest } from "../api/coreClient";
import "../styles/LiveStage.css";

/* One stage for every live in Macksie: an Ivy video live, a Harp podcast
 * (audio, or video), and a call taken live. Up to 9 share the stage; the
 * crowd watches. The Core hands out the relay token; this screen only
 * speaks to the relay the Core names. */

const post = (path, body) =>
  coreRequest(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body || {}),
  });

function initials(name) {
  return String(name || "?").slice(0, 2).toUpperCase();
}

export function Tile({ participant, audioOnly, tick }) {
  const videoRef = useRef(null);
  const audioRef = useRef(null);
  const camera = participant.getTrackPublication(Track.Source.Camera);
  const screen = participant.getTrackPublication(Track.Source.ScreenShare);
  const mic = participant.getTrackPublication(Track.Source.Microphone);
  const shown = (screen && screen.track) || (camera && camera.track && !camera.isMuted ? camera.track : null);

  useEffect(() => {
    const el = videoRef.current;
    if (!el || !shown || audioOnly) return undefined;
    shown.attach(el);
    return () => shown.detach(el);
  }, [shown, audioOnly, tick]);

  useEffect(() => {
    const el = audioRef.current;
    const track = mic && mic.track;
    if (!el || !track || participant.isLocal) return undefined;
    track.attach(el);
    return () => track.detach(el);
  }, [mic, participant, tick]);

  return (
    <div className={`live-tile ${participant.isSpeaking ? "speaking" : ""}`}>
      {shown && !audioOnly ? (
        <video ref={videoRef} autoPlay playsInline muted={participant.isLocal} />
      ) : (
        <div className="live-tile-face" aria-hidden="true"><span>{initials(participant.identity)}</span></div>
      )}
      <audio ref={audioRef} autoPlay />
      <div className="live-tile-name">
        {participant.identity}
        {mic && mic.isMuted ? <em> · muted</em> : null}
      </div>
    </div>
  );
}

export default function LiveStage({ liveId, onLeave, me }) {
  const [live, setLive] = useState(null);
  const [room, setRoom] = useState(null);
  const [tick, setTick] = useState(0);
  const [note, setNote] = useState("");
  const [draft, setDraft] = useState("");
  const [micOn, setMicOn] = useState(true);
  const [camOn, setCamOn] = useState(true);
  const [seated, setSeated] = useState(false);
  const roomRef = useRef(null);

  const refresh = useCallback(async () => {
    try {
      setLive(await coreRequest(`/api/v1/lives/${encodeURIComponent(liveId)}`));
    } catch (failure) {
      setNote(String(failure.message || failure));
    }
  }, [liveId]);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, 3000);
    return () => clearInterval(timer);
  }, [refresh]);

  useEffect(() => {
    coreRequest("/api/v1/lives/table/queue").then(() => setSeated(true)).catch(() => setSeated(false));
  }, []);

  const onStage = Boolean(live && me && (live.stage || []).includes(me));
  const audioOnly = live ? live.kind === "audio" : false;
  const isHost = Boolean(live && me && live.host === me);

  // Join the relay once the live is known; re-join when the stage changes
  // under us (pulled up, or dropped), so the grant matches.
  useEffect(() => {
    if (!live || !live.on_air) return undefined;
    let cancelled = false;
    const role = onStage ? "stage" : "watch";
    (async () => {
      try {
        const { url, token } = await post(`/api/v1/lives/${encodeURIComponent(live.id)}/join`, { role });
        if (cancelled) return;
        const next = new Room({ adaptiveStream: true, dynacast: true });
        const bump = () => setTick((t) => t + 1);
        [
          RoomEvent.ParticipantConnected,
          RoomEvent.ParticipantDisconnected,
          RoomEvent.TrackSubscribed,
          RoomEvent.TrackUnsubscribed,
          RoomEvent.TrackMuted,
          RoomEvent.TrackUnmuted,
          RoomEvent.LocalTrackPublished,
          RoomEvent.ActiveSpeakersChanged,
        ].forEach((event) => next.on(event, bump));
        await next.connect(url, token);
        if (cancelled) { next.disconnect(); return; }
        if (role === "stage") {
          await next.localParticipant.setMicrophoneEnabled(true);
          if (!audioOnly) await next.localParticipant.setCameraEnabled(true);
        }
        roomRef.current = next;
        setRoom(next);
        bump();
      } catch (failure) {
        setNote(String(failure.message || failure));
      }
    })();
    return () => {
      cancelled = true;
      if (roomRef.current) roomRef.current.disconnect();
      roomRef.current = null;
      setRoom(null);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [live && live.id, live && live.on_air, onStage, audioOnly]);

  async function say(event) {
    event.preventDefault();
    const body = draft.trim();
    if (!body) return;
    setDraft("");
    try {
      setLive(await post(`/api/v1/lives/${encodeURIComponent(liveId)}/posts`, { body }));
    } catch (failure) {
      setNote(String(failure.message || failure));
    }
  }

  async function mark(word) {
    try {
      await post(`/api/v1/lives/${encodeURIComponent(liveId)}/marks`, { mark: word });
      refresh();
    } catch (failure) {
      setNote(String(failure.message || failure));
    }
  }

  async function host(action, member) {
    try {
      setLive(await post(`/api/v1/lives/${encodeURIComponent(liveId)}/host`, { action, member }));
    } catch (failure) {
      setNote(String(failure.message || failure));
    }
  }

  async function tableEnd() {
    const reason = window.prompt("Why is the Round Table ending this live? Everyone will read this.");
    if (!reason || !reason.trim()) return;
    try {
      setLive(await post(`/api/v1/lives/${encodeURIComponent(liveId)}/table`, { action: "end", reason }));
    } catch (failure) {
      setNote(String(failure.message || failure));
    }
  }

  async function toggleMic() {
    if (!room) return;
    await room.localParticipant.setMicrophoneEnabled(!micOn);
    setMicOn(!micOn);
  }

  async function toggleCam() {
    if (!room) return;
    await room.localParticipant.setCameraEnabled(!camOn);
    setCamOn(!camOn);
  }

  async function shareScreen() {
    if (!room) return;
    const sharing = room.localParticipant.isScreenShareEnabled;
    try {
      await room.localParticipant.setScreenShareEnabled(!sharing);
    } catch (failure) {
      setNote(String(failure.message || failure));
    }
  }

  if (!live) {
    return <section className="live-stage"><p className="live-note">{note || "Opening the live..."}</p></section>;
  }

  const people = room ? [room.localParticipant, ...room.remoteParticipants.values()] : [];
  const stagePeople = people.filter((p) => (live.stage || []).includes(p.identity));
  const crowd = people.filter((p) => !(live.stage || []).includes(p.identity));
  const marks = live.marks || {};

  return (
    <section className={`live-stage ${audioOnly ? "audio" : "video"}`} aria-label={`Live: ${live.title}`}>
      <header className="live-head">
        <button type="button" className="live-back" onClick={onLeave}>Back</button>
        <div>
          <span className={`live-badge ${live.on_air ? "on" : ""}`}>{live.on_air ? "Live" : "Ended"}</span>
          <h2>{live.title}</h2>
          <p>
            {live.host} · {audioOnly ? "audio" : "video"} · {live.watchers == null ? "" : `${live.watchers} here · `}
            {(live.stage || []).length} on the stage
          </p>
        </div>
        {seated && live.on_air ? (
          <button type="button" className="live-table-end" onClick={tableEnd}>End for the Table</button>
        ) : null}
      </header>

      <div className="live-body">
        <div className="live-grid" data-count={Math.max(1, stagePeople.length)}>
          {stagePeople.length ? (
            stagePeople.map((p) => <Tile key={p.identity} participant={p} audioOnly={audioOnly} tick={tick} />)
          ) : (
            <div className="live-empty">{live.on_air ? "Waiting for the stage..." : "This live has ended."}</div>
          )}
        </div>

        <aside className="live-side">
          <div className="live-thread" aria-live="polite">
            {(live.posts || []).slice(-80).map((line, index) => (
              <p key={`${line.at}-${index}`} className={line.system ? "system" : ""}>
                {line.system ? null : <b>{line.author}</b>} {line.body}
              </p>
            ))}
          </div>
          {live.on_air && !me ? <p className="live-note"><a href="#/" target="_top">Sign in or start an account</a> to talk, cheer, or join the stage.</p> : null}
          {live.on_air && me ? (
            <form className="live-say" onSubmit={say}>
              <input value={draft} onChange={(e) => setDraft(e.target.value)} placeholder="Say something" maxLength={500} />
              <button type="submit">Send</button>
            </form>
          ) : null}
        </aside>
      </div>

      <footer className="live-bar">
        {onStage && live.on_air ? (
          <>
            <button type="button" className={micOn ? "on" : ""} onClick={toggleMic}>{micOn ? "Mute" : "Unmute"}</button>
            {!audioOnly ? <button type="button" className={camOn ? "on" : ""} onClick={toggleCam}>{camOn ? "Camera off" : "Camera on"}</button> : null}
            {!audioOnly ? <button type="button" onClick={shareScreen}>Share screen</button> : null}
          </>
        ) : null}
        <button type="button" disabled={!me} onClick={() => mark("rise")}>Rise {marks.rise ? marks.rise : ""}</button>
        <button type="button" disabled={!me} onClick={() => mark("witness")}>Witness {marks.witness ? marks.witness : ""}</button>
        {me ? <button
          type="button"
          className="live-summon"
          onClick={() => { if (window.confirm("Summon the Round Table to this live? They will look now.")) mark("flag"); }}
        >
          Summon the Table
        </button> : null}
        {isHost && live.on_air ? (
          <>
            {crowd.slice(0, 6).map((p) => (
              <button key={`up-${p.identity}`} type="button" onClick={() => host("pull_up", p.identity)}>Bring up {p.identity}</button>
            ))}
            {(live.stage || []).filter((name) => name !== me).map((name) => (
              <button key={`drop-${name}`} type="button" onClick={() => host("drop", name)}>Step down {name}</button>
            ))}
            <button type="button" className="live-end" onClick={() => { if (window.confirm("End this live for everyone?")) host("end"); }}>End live</button>
          </>
        ) : null}
      </footer>
      {note ? <p className="live-note" role="status">{note}</p> : null}
    </section>
  );
}
