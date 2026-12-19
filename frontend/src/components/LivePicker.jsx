import { useCallback, useEffect, useState } from "react";
import { coreRequest } from "../api/coreClient";
import LiveStage from "./LiveStage";
import "../styles/LiveStage.css";

/* Lives in one app (Ivy, Harp or the Plaza): who is on air now, and a form to go live
 * yourself, alone or with up to 8 others on the stage. Harp defaults to audio
 * (a podcast); Ivy to video. Either can be either. */

const WORDS = {
  ivy: {
    title: "Live on Ivy",
    lead: "Go live alone or with friends. Up to nine share the stage; everyone else watches and talks along.",
    placeholder: "What are you showing?",
    none: "No one is live on Ivy right now. Be the first.",
    kind: "video",
  },
  harp: {
    title: "Live on Harp",
    lead: "Record a podcast or a show live, together. Audio only, or with video. Up to nine at the microphones.",
    placeholder: "Name your show",
    none: "No one is live on Harp right now. Start a show.",
    kind: "audio",
  },
  plaza: {
    title: "Live on the Plaza",
    lead: "Go live to everyone on the Plaza: a town meeting, a show-and-tell, a hangout. Up to nine on stage.",
    placeholder: "What is happening?",
    none: "No one is live on the Plaza right now. Start something.",
    kind: "video",
  },
};

export default function LivePicker({ app = "ivy", openId = null }) {
  const words = WORDS[app] || WORDS.ivy;
  const [lives, setLives] = useState(null);
  const [me, setMe] = useState(null);
  const [open, setOpen] = useState(openId);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [form, setForm] = useState({ title: "", door: "public", kind: words.kind, cohosts: "" });

  const load = useCallback(async () => {
    try {
      const json = await coreRequest("/api/v1/lives");
      setLives((json.lives || []).filter((live) => (live.app || "ivy") === app && live.on_air));
      setNote("");
    } catch (failure) {
      const text = String(failure.message || failure);
      setLives([]);
      setNote(/40[13]/.test(text) ? "Sign in again to go on." : /not set|relay|503/i.test(text) ? "Lives are not open on this house yet." : text);
    }
  }, [app]);

  useEffect(() => {
    load();
    coreRequest("/api/v1/accounts/me").then((json) => setMe(json.account_name)).catch(() => setMe(null));
    const timer = setInterval(load, 8000);
    return () => clearInterval(timer);
  }, [load]);

  async function goLive(event) {
    event.preventDefault();
    const title = form.title.trim();
    if (!title) { setNote("Give your live a name."); return; }
    setBusy(true);
    try {
      const live = await coreRequest("/api/v1/lives", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          title,
          door: form.door,
          kind: form.kind,
          app,
          cohosts: form.cohosts.split(/[\s,]+/).map((s) => s.trim()).filter(Boolean),
        }),
      });
      setOpen(live.id);
    } catch (failure) {
      setNote(String(failure.message || failure));
    } finally {
      setBusy(false);
    }
  }

  if (open) {
    return <LiveStage liveId={open} me={me} onLeave={() => { setOpen(null); load(); }} />;
  }

  return (
    <section className="live-pick" aria-label={words.title}>
      <header>
        <h2>{words.title}</h2>
        <p>{words.lead}</p>
      </header>
      {me ? (
        <form onSubmit={goLive}>
          <label className="wide">Name
            <input value={form.title} maxLength={120} placeholder={words.placeholder}
              onChange={(e) => setForm({ ...form, title: e.target.value })} />
          </label>
          <label>Who can watch
            <select value={form.door} onChange={(e) => setForm({ ...form, door: e.target.value })}>
              <option value="public">Everyone</option>
              <option value="members">Members only</option>
            </select>
          </label>
          <label>Kind
            <select value={form.kind} onChange={(e) => setForm({ ...form, kind: e.target.value })}>
              <option value="video">Video</option>
              <option value="audio">Audio only</option>
            </select>
          </label>
          <label className="wide">With (names, up to 8)
            <input value={form.cohosts} placeholder="alyssa, sage"
              onChange={(e) => setForm({ ...form, cohosts: e.target.value })} />
          </label>
          <div className="wide">
            <button type="submit" disabled={busy}>{busy ? "Starting..." : "Go live"}</button>
          </div>
        </form>
      ) : null}
      {lives && lives.length ? (
        <div className="live-list">
          {lives.map((live) => (
            <button key={live.id} type="button" className="live-card" onClick={() => setOpen(live.id)}>
              <span className="live-badge on">Live</span>
              <h3>{live.title}</h3>
              <p>{live.host}{(live.stage || []).length > 1 ? ` and ${(live.stage || []).length - 1} more` : ""} · {live.kind === "audio" ? "audio" : "video"}</p>
              <p>{live.watchers == null ? "" : `${live.watchers} here`}</p>
            </button>
          ))}
        </div>
      ) : (
        <p className="live-note">{lives ? words.none : "Looking for lives..."}</p>
      )}
      {note ? <p className="live-note" role="status">{note}</p> : null}
    </section>
  );
}
