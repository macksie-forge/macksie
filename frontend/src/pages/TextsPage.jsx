import { useCallback, useEffect, useState } from "react";
import { coreRequest } from "../api/coreClient";
import "../styles/TextsPage.css";

/* Texts (Talk · The Great Hall): ordinary text messages to any phone, from
 * your Macksie number. Numbers come with a seat at the Round Table. */

const post = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
const pretty = (n) => { const m = /^\+1(\d{3})(\d{3})(\d{4})$/.exec(n || ""); return m ? `(${m[1]}) ${m[2]}-${m[3]}` : n; };
const when = (u) => new Date(u * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });

export default function TextsPage() {
  const [desk, setDesk] = useState(null);
  const [open, setOpen] = useState(null);
  const [to, setTo] = useState("");
  const [body, setBody] = useState("");
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try { setDesk(await coreRequest("/api/v1/sms")); }
    catch (e) { setNote(/40[13]/.test(String(e.message)) ? "Sign in to send texts." : String(e.message || e)); }
  }, []);
  useEffect(() => { document.title = "Texts · Macksie"; load(); const t = setInterval(load, 10000); return () => clearInterval(t); }, [load]);

  const thread = desk && open ? desk.threads.find((t) => t.peer === open) : null;

  async function send(e) {
    e.preventDefault();
    const target = open || to;
    if (!target || !body.trim()) return;
    setBusy(true); setNote("");
    try {
      await coreRequest("/api/v1/sms/send", post({ to: target, body }));
      setBody(""); setOpen(target.startsWith("+") ? target : open); await load();
    } catch (err) { setNote(String(err.message || err)); }
    finally { setBusy(false); }
  }

  if (desk && !desk.numbers.length) {
    return (
      <main className="tx-page">
        <header className="tx-head"><span>TALK · THE GREAT HALL</span><h1>Texts</h1></header>
        <section className="tx-empty">
          <h2>A Macksie number comes with a seat at the Round Table.</h2>
          <p>With one, you can text any phone from Macksie, on any of your devices. Until then, message your Kin in Messages, for free.</p>
          <a href="#/talk" target="_top">Open Messages</a>
        </section>
      </main>
    );
  }

  return (
    <main className="tx-page">
      <header className="tx-head">
        <span>TALK · THE GREAT HALL</span>
        <h1>Texts</h1>
        <p>{desk ? `From ${desk.numbers.map(pretty).join(", ")}` : "..."}{desk && !desk.sending ? " · sending is not switched on yet" : ""}</p>
      </header>
      <div className="tx-body">
        <aside className="tx-list">
          <button type="button" className={`tx-new${!open ? " on" : ""}`} onClick={() => setOpen(null)}>+ New text</button>
          {(desk ? desk.threads : []).map((t) => (
            <button key={t.peer} type="button" className={`tx-row${open === t.peer ? " on" : ""}`} onClick={() => setOpen(t.peer)}>
              <strong>{pretty(t.peer)}</strong>
              <span>{t.texts[t.texts.length - 1]?.body}</span>
              <small>{when(t.last_at_unix)}</small>
            </button>
          ))}
        </aside>
        <section className="tx-convo">
          {thread ? <h2>{pretty(thread.peer)}</h2> : <label className="tx-to">To<input value={to} placeholder="(850) 555-0100" inputMode="tel" onChange={(e) => setTo(e.target.value)} /></label>}
          <div className="tx-bubbles">
            {(thread ? thread.texts : []).map((t) => <p key={t.id} className={`tx-bubble ${t.dir}`}>{t.body}<small>{when(t.at_unix)}</small></p>)}
          </div>
          <form className="tx-compose" onSubmit={send}>
            <input value={body} maxLength={1600} placeholder="Text message" onChange={(e) => setBody(e.target.value)} />
            <button type="submit" disabled={busy || !body.trim()}>{busy ? "..." : "Send"}</button>
          </form>
          {note ? <p className="tx-note" role="status">{note}</p> : null}
        </section>
      </div>
    </main>
  );
}
