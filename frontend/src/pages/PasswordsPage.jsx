import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { coreRequest } from "../api/coreClient";
import {
  buildSetup, fromMaster, fromRecovery, generatePassword, generatePhrase, newRecoveryKey,
  openItem, randomBytes, rawOf, sealItem, strength, totp, unwrapKey,
} from "../api/vaultCrypto";
import "../styles/PasswordsPage.css";

/* Passwords (Vault · The Strongroom). Zero knowledge: everything is sealed
 * on this device before it reaches your home server. Lock is automatic
 * after five quiet minutes. */

const IDLE_MS = 5 * 60 * 1000;
const post = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
const newId = () => [...randomBytes(12)].map((b) => b.toString(16).padStart(2, "0")).join("");
const KINDS = [["login", "Login"], ["note", "Secure note"], ["card", "Card"]];

function copy(text, setNote) {
  if (!text) return;
  navigator.clipboard?.writeText(text).then(() => {
    setNote("Copied. It clears from the clipboard in 30 seconds.");
    setTimeout(() => { navigator.clipboard?.readText?.().then((now) => { if (now === text) navigator.clipboard.writeText(""); }).catch(() => navigator.clipboard.writeText("")); }, 30000);
  }).catch(() => setNote("Copying is not allowed here."));
}

function Meter({ value }) {
  const s = strength(value);
  const pct = Math.min(100, Math.round((s.bits / 100) * 100));
  return <div className={`pw-meter pw-${s.word.toLowerCase().replace(/\s/g, "-")}`}><span style={{ width: `${pct}%` }} /><small>{value ? `${s.word} · about ${s.bits} bits` : " "}</small></div>;
}

function Code({ secret }) {
  const [now, setNow] = useState(null);
  useEffect(() => {
    let live = true;
    const run = () => totp(secret).then((r) => { if (live) setNow(r); }).catch(() => { if (live) setNow({ code: "------", left: 0, bad: true }); });
    run();
    const t = setInterval(run, 1000);
    return () => { live = false; clearInterval(t); };
  }, [secret]);
  if (!now) return null;
  return <span className="pw-code">{now.bad ? "Not a valid secret" : `${now.code.slice(0, 3)} ${now.code.slice(3)}`}{now.bad ? null : <small>{now.left}s</small>}</span>;
}

function Generator({ onUse }) {
  const [mode, setMode] = useState("chars");
  const [length, setLength] = useState(20);
  const [symbols, setSymbols] = useState(true);
  const [value, setValue] = useState(() => generatePassword({ length: 20 }));
  const again = useCallback(() => setValue(mode === "chars" ? generatePassword({ length, symbols }) : generatePhrase(Math.max(3, Math.round(length / 5)))), [mode, length, symbols]);
  useEffect(() => { again(); }, [again]);
  return (
    <div className="pw-gen">
      <div className="pw-gen-out"><code>{value}</code><button type="button" onClick={again}>New</button>{onUse ? <button type="button" className="primary" onClick={() => onUse(value)}>Use it</button> : null}</div>
      <Meter value={value} />
      <div className="pw-gen-opts">
        <label><input type="radio" checked={mode === "chars"} onChange={() => setMode("chars")} /> Letters and symbols</label>
        <label><input type="radio" checked={mode === "phrase"} onChange={() => setMode("phrase")} /> Words you can say</label>
        <label>Length {length}<input type="range" min={10} max={48} value={length} onChange={(e) => setLength(Number(e.target.value))} /></label>
        {mode === "chars" ? <label><input type="checkbox" checked={symbols} onChange={(e) => setSymbols(e.target.checked)} /> Symbols</label> : null}
      </div>
    </div>
  );
}

function Setup({ onMade }) {
  const [pw, setPw] = useState("");
  const [pw2, setPw2] = useState("");
  const [step, setStep] = useState(1);
  const [recovery] = useState(() => newRecoveryKey());
  const [check, setCheck] = useState("");
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  const s = strength(pw);
  const ok = pw.length >= 12 && s.bits >= 50 && pw === pw2;

  async function make() {
    setBusy(true); setNote("Making your vault. This takes a few seconds on purpose.");
    try {
      const raw = randomBytes(32);
      const setup = await buildSetup(pw, recovery, raw);
      await coreRequest("/api/v1/passwords", post(setup));
      onMade(pw);
    } catch (e) { setNote(String(e.message || e)); setBusy(false); }
  }

  if (step === 1) {
    return (
      <section className="pw-card pw-setup">
        <h2>Make your vault</h2>
        <p>Choose one master password. It is the only one you will need to remember. Nobody can reset it for you, not even the people who run Macksie: that is what keeps it safe.</p>
        <label>Master password<input type="password" value={pw} autoComplete="new-password" onChange={(e) => setPw(e.target.value)} autoFocus /></label>
        <Meter value={pw} />
        <label>Type it again<input type="password" value={pw2} autoComplete="new-password" onChange={(e) => setPw2(e.target.value)} /></label>
        {pw2 && pw !== pw2 ? <p className="pw-warn">The two do not match.</p> : null}
        {pw && pw.length < 12 ? <p className="pw-warn">Use at least 12 characters. A few words together works well.</p> : null}
        <details><summary>Need an idea?</summary><Generator onUse={(v) => { setPw(v); setPw2(""); }} /></details>
        <div className="pw-actions"><button type="button" className="primary" disabled={!ok} onClick={() => setStep(2)}>Next</button></div>
      </section>
    );
  }
  const last = recovery.split("-").pop();
  return (
    <section className="pw-card pw-setup">
      <h2>Your recovery key</h2>
      <p>If you ever forget your master password, this key opens your vault. Write it down or print it, and keep it somewhere safe and offline. It is shown once.</p>
      <div className="pw-recovery" aria-label="Recovery key"><code>{recovery}</code></div>
      <div className="pw-actions">
        <button type="button" onClick={() => copy(recovery, setNote)}>Copy</button>
        <button type="button" onClick={() => {
          const w = window.open("", "_blank", "width=600,height=500");
          if (!w) return;
          w.document.write(`<title>Macksie emergency kit</title><body style="font-family:sans-serif;padding:40px"><h1>Macksie Passwords emergency kit</h1><p>Your recovery key opens your vault if you forget your master password.</p><p style="font:24px monospace;letter-spacing:2px;border:2px solid #5E2B97;padding:16px">${recovery}</p><p>Keep this paper safe and offline. Anyone with it, and your Macksie sign-in, can open your vault.</p><p>Master password: ______________________________</p></body>`);
          w.document.close(); w.print();
        }}>Print emergency kit</button>
      </div>
      <label>To be sure you saved it, type its last four characters<input value={check} maxLength={4} onChange={(e) => setCheck(e.target.value.toUpperCase())} /></label>
      <div className="pw-actions">
        <button type="button" onClick={() => setStep(1)} disabled={busy}>Back</button>
        <button type="button" className="primary" disabled={busy || check !== last} onClick={make}>{busy ? "Making..." : "Make my vault"}</button>
      </div>
      {note ? <p className="pw-note">{note}</p> : null}
    </section>
  );
}

function Unlock({ kdf, onOpen }) {
  const [pw, setPw] = useState("");
  const [useRecovery, setUseRecovery] = useState(false);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");

  async function open(e) {
    e.preventDefault();
    setBusy(true); setNote("");
    try {
      const parts = useRecovery ? await fromRecovery(pw) : await fromMaster(pw, kdf);
      const r = await coreRequest("/api/v1/passwords/unlock", post({ proof: parts.proof, recovery: useRecovery }));
      const key = await unwrapKey(parts.wrap, r.wrapped_key);
      setPw("");
      onOpen({ key, unlock: r.unlock, recovered: useRecovery, kdf });
    } catch (err) {
      setNote(String(err.message || err).replace(/^Error: /, ""));
    } finally { setBusy(false); }
  }

  return (
    <form className="pw-card pw-unlock" onSubmit={open}>
      <div className="pw-lock-mark" aria-hidden="true">🦋</div>
      <h2>{useRecovery ? "Open with your recovery key" : "Unlock your vault"}</h2>
      <label>{useRecovery ? "Recovery key" : "Master password"}
        <input type={useRecovery ? "text" : "password"} value={pw} autoComplete={useRecovery ? "off" : "current-password"} onChange={(e) => setPw(e.target.value)} autoFocus placeholder={useRecovery ? "XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX" : ""} />
      </label>
      <div className="pw-actions">
        <button type="button" className="pw-link" onClick={() => { setUseRecovery(!useRecovery); setPw(""); setNote(""); }}>{useRecovery ? "Use my master password" : "I forgot my master password"}</button>
        <button type="submit" className="primary" disabled={busy || !pw}>{busy ? "Opening..." : "Unlock"}</button>
      </div>
      {note ? <p className="pw-warn" role="status">{note}</p> : null}
      <p className="pw-quiet">Five wrong tries lock the vault for 15 minutes.</p>
    </form>
  );
}

function Editor({ item, onSave, onRemove, onClose }) {
  const [d, setD] = useState(item.data);
  const [show, setShow] = useState(false);
  const [gen, setGen] = useState(false);
  const set = (k, v) => setD({ ...d, [k]: v });
  return (
    <div className="pw-modal" role="dialog" aria-label="Edit item" onClick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <form className="pw-card pw-editor" onSubmit={(e) => { e.preventDefault(); onSave({ ...item, data: { ...d, updated: Date.now() } }); }}>
        <header><h2>{item.isNew ? "New item" : "Edit item"}</h2>
          <select value={d.kind} onChange={(e) => set("kind", e.target.value)}>{KINDS.map(([k, n]) => <option key={k} value={k}>{n}</option>)}</select>
        </header>
        <label>Name<input value={d.name || ""} onChange={(e) => set("name", e.target.value)} required maxLength={120} autoFocus /></label>
        {d.kind === "login" ? <>
          <label>Website<input value={d.url || ""} placeholder="https://" onChange={(e) => set("url", e.target.value)} /></label>
          <label>Username or email<input value={d.username || ""} autoComplete="off" onChange={(e) => set("username", e.target.value)} /></label>
          <label>Password
            <span className="pw-row"><input type={show ? "text" : "password"} value={d.password || ""} autoComplete="new-password" onChange={(e) => set("password", e.target.value)} />
              <button type="button" onClick={() => setShow(!show)}>{show ? "Hide" : "Show"}</button>
              <button type="button" onClick={() => setGen(!gen)}>Generate</button></span>
          </label>
          <Meter value={d.password || ""} />
          {gen ? <Generator onUse={(v) => { set("password", v); setGen(false); setShow(true); }} /> : null}
          <label>Authenticator secret (optional)<input value={d.totp || ""} placeholder="The setup key, or an otpauth:// link" onChange={(e) => set("totp", e.target.value)} /></label>
        </> : null}
        {d.kind === "card" ? <>
          <label>Name on card<input value={d.holder || ""} onChange={(e) => set("holder", e.target.value)} /></label>
          <label>Number<input value={d.number || ""} inputMode="numeric" autoComplete="off" onChange={(e) => set("number", e.target.value)} /></label>
          <span className="pw-row"><label>Expires<input value={d.expiry || ""} placeholder="MM/YY" onChange={(e) => set("expiry", e.target.value)} /></label>
            <label>Security code<input type={show ? "text" : "password"} value={d.cvv || ""} autoComplete="off" onChange={(e) => set("cvv", e.target.value)} /></label></span>
        </> : null}
        <label>Notes<textarea rows={d.kind === "note" ? 8 : 3} value={d.notes || ""} onChange={(e) => set("notes", e.target.value)} /></label>
        <div className="pw-actions">
          {!item.isNew ? <button type="button" onClick={() => { if (window.confirm("Remove this item for good?")) onRemove(item); }}>Remove</button> : null}
          <span className="pw-grow" />
          <button type="button" onClick={onClose}>Cancel</button>
          <button type="submit" className="primary">Save</button>
        </div>
      </form>
    </div>
  );
}

function parseCsv(text) {
  const rows = [];
  let row = [], cell = "", quoted = false;
  for (let i = 0; i < text.length; i += 1) {
    const c = text[i];
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') { cell += '"'; i += 1; } else if (c === '"') quoted = false; else cell += c;
    } else if (c === '"') quoted = true;
    else if (c === ",") { row.push(cell); cell = ""; }
    else if (c === "\n" || c === "\r") { if (c === "\r" && text[i + 1] === "\n") i += 1; row.push(cell); rows.push(row); row = []; cell = ""; }
    else cell += c;
  }
  if (cell || row.length) { row.push(cell); rows.push(row); }
  const head = (rows.shift() || []).map((h) => h.trim().toLowerCase());
  const col = (...names) => head.findIndex((h) => names.includes(h));
  const at = { name: col("name", "title"), url: col("url", "login_uri", "website"), user: col("username", "login_username", "email"), pass: col("password", "login_password"), totp: col("totp", "login_totp", "otpauth"), notes: col("notes", "note", "extra") };
  return rows.filter((r) => r.some((x) => x.trim())).map((r) => ({
    kind: "login", name: r[at.name] || r[at.url] || "Imported", url: r[at.url] || "", username: r[at.user] || "",
    password: r[at.pass] || "", totp: at.totp >= 0 ? r[at.totp] || "" : "", notes: at.notes >= 0 ? r[at.notes] || "" : "",
  }));
}

function Open({ vault, onLock }) {
  const [items, setItems] = useState(null);
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState("");
  const [editing, setEditing] = useState(null);
  const [revealed, setRevealed] = useState({});
  const [note, setNote] = useState("");
  const [view, setView] = useState("items");

  const call = useCallback(async (path, body) => {
    try { return await coreRequest(path, post({ unlock: vault.unlock, ...body })); }
    catch (e) { if (/locked/i.test(String(e.message))) onLock(); throw e; }
  }, [vault.unlock, onLock]);

  const load = useCallback(async () => {
    const r = await call("/api/v1/passwords/items/list", {});
    const opened = [];
    for (const it of r.items || []) {
      try { opened.push({ id: it.id, data: await openItem(vault.key, it.id, it.blob) }); }
      catch { opened.push({ id: it.id, data: { kind: "note", name: "(could not be opened)", notes: "" }, broken: true }); }
    }
    setItems(opened);
  }, [call, vault.key]);

  useEffect(() => { load().catch((e) => setNote(String(e.message || e))); }, [load]);

  async function save(item) {
    try {
      const id = item.id || newId();
      const blob = await sealItem(vault.key, id, item.data);
      await call(`/api/v1/passwords/items/${id}`, { blob });
      setEditing(null);
      setItems((all) => { const rest = (all || []).filter((x) => x.id !== id); return [{ id, data: item.data }, ...rest]; });
    } catch (e) { setNote(String(e.message || e)); }
  }

  async function remove(item) {
    try { await call(`/api/v1/passwords/items/${item.id}/remove`, {}); setEditing(null); setItems((all) => all.filter((x) => x.id !== item.id)); }
    catch (e) { setNote(String(e.message || e)); }
  }

  async function importFile(file) {
    const rows = parseCsv(await file.text());
    if (!rows.length) { setNote("No logins found in that file."); return; }
    if (!window.confirm(`Bring in ${rows.length} logins? Afterwards, delete the file you exported: it holds your passwords in plain text.`)) return;
    for (const data of rows) { await save({ id: null, data: { ...data, updated: Date.now() } }); }
    setNote(`Brought in ${rows.length} logins. Now delete the exported file.`);
  }

  const shown = useMemo(() => (items || [])
    .filter((x) => !kind || x.data.kind === kind)
    .filter((x) => !query || [x.data.name, x.data.url, x.data.username, x.data.notes].some((v) => (v || "").toLowerCase().includes(query.toLowerCase())))
    .sort((a, b) => (a.data.name || "").localeCompare(b.data.name || "")), [items, kind, query]);

  const health = useMemo(() => {
    const logins = (items || []).filter((x) => x.data.kind === "login" && x.data.password);
    const counts = {};
    logins.forEach((x) => { counts[x.data.password] = (counts[x.data.password] || 0) + 1; });
    return {
      weak: logins.filter((x) => strength(x.data.password).bits < 50),
      reused: logins.filter((x) => counts[x.data.password] > 1),
      no2fa: logins.filter((x) => !x.data.totp),
      total: logins.length,
    };
  }, [items]);

  return (
    <section className="pw-open">
      <header className="pw-toolbar">
        <input type="search" placeholder="Search your vault" value={query} onChange={(e) => setQuery(e.target.value)} />
        <nav>
          <button type="button" className={view === "items" && !kind ? "on" : ""} onClick={() => { setView("items"); setKind(""); }}>Everything</button>
          {KINDS.map(([k, n]) => <button key={k} type="button" className={view === "items" && kind === k ? "on" : ""} onClick={() => { setView("items"); setKind(k); }}>{n}s</button>)}
          <button type="button" className={view === "health" ? "on" : ""} onClick={() => setView("health")}>Health {health.weak.length + health.reused.length ? <b>{health.weak.length + health.reused.length}</b> : null}</button>
          <button type="button" className={view === "gen" ? "on" : ""} onClick={() => setView("gen")}>Generator</button>
        </nav>
        <span className="pw-grow" />
        <button type="button" className="primary" onClick={() => setEditing({ isNew: true, id: null, data: { kind: kind || "login", name: "" } })}>+ Add</button>
        <button type="button" onClick={onLock}>Lock</button>
      </header>
      {vault.recovered ? <p className="pw-warn">You opened the vault with your recovery key. Set a new master password in Settings below.</p> : null}
      {note ? <p className="pw-note" role="status" onClick={() => setNote("")}>{note}</p> : null}

      {view === "gen" ? <div className="pw-card"><h2>Make a strong password</h2><Generator onUse={(v) => copy(v, setNote)} /></div> : null}

      {view === "health" ? (
        <div className="pw-card pw-health">
          <h2>Vault health</h2>
          <p>{health.total} logins. {health.weak.length} weak, {health.reused.length} used more than once, {health.no2fa.length} without an authenticator code.</p>
          {[["Weak passwords", health.weak], ["Used on more than one site", health.reused]].map(([title, list]) => list.length ? (
            <div key={title}><h3>{title}</h3>{list.map((x) => <button key={x.id} type="button" className="pw-health-row" onClick={() => setEditing(x)}>{x.data.name}<small>{x.data.username}</small><span>Change it</span></button>)}</div>
          ) : null)}
          {!health.weak.length && !health.reused.length ? <p className="pw-good">Every password is strong and used once. Well kept.</p> : null}
        </div>
      ) : null}

      {view === "items" ? (
        <div className="pw-list">
          {items === null ? <p className="pw-quiet">Opening your items...</p> : null}
          {items && shown.length === 0 ? <p className="pw-quiet">{items.length ? "Nothing matches." : "Your vault is empty. Add your first login, or bring them in from another password app below."}</p> : null}
          {shown.map((x) => (
            <article key={x.id} className={`pw-item kind-${x.data.kind}`}>
              <button type="button" className="pw-item-main" onClick={() => setEditing(x)}>
                <span className="pw-ico" aria-hidden="true">{(x.data.name || "?").slice(0, 1).toUpperCase()}</span>
                <span><strong>{x.data.name}</strong><small>{x.data.kind === "login" ? x.data.username || x.data.url : x.data.kind === "card" ? `•••• ${(x.data.number || "").slice(-4)}` : (x.data.notes || "").slice(0, 60)}</small></span>
              </button>
              <div className="pw-item-acts">
                {x.data.kind === "login" && x.data.username ? <button type="button" onClick={() => copy(x.data.username, setNote)}>Copy name</button> : null}
                {x.data.kind === "login" && x.data.password ? <>
                  <button type="button" onClick={() => setRevealed({ ...revealed, [x.id]: !revealed[x.id] })}>{revealed[x.id] ? x.data.password : "••••••••"}</button>
                  <button type="button" onClick={() => copy(x.data.password, setNote)}>Copy password</button>
                </> : null}
                {x.data.totp ? <button type="button" className="pw-code-btn" onClick={() => totp(x.data.totp).then((r) => copy(r.code, setNote)).catch(() => {})}><Code secret={x.data.totp} /></button> : null}
                {x.data.kind === "login" && /^https?:\/\//.test(x.data.url || "") ? <a href={x.data.url} target="_blank" rel="noopener noreferrer">Open</a> : null}
              </div>
            </article>
          ))}
        </div>
      ) : null}

      <details className="pw-card pw-more">
        <summary>Bring in, settings</summary>
        <label className="pw-file">Bring in logins from another password app (CSV from Bitwarden, Chrome, Firefox, 1Password)
          <input type="file" accept=".csv,text/csv" onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) importFile(f).catch((err) => setNote(String(err.message || err))); }} />
        </label>
        <Rekey vault={vault} setNote={setNote} onDone={onLock} />
      </details>
      {editing ? <Editor item={editing} onSave={save} onRemove={remove} onClose={() => setEditing(null)} /> : null}
    </section>
  );
}

function Rekey({ vault, setNote, onDone }) {
  const [pw, setPw] = useState("");
  const [pw2, setPw2] = useState("");
  const [recovery, setRecovery] = useState(null);
  const ok = pw.length >= 12 && strength(pw).bits >= 50 && pw === pw2;
  async function go() {
    const fresh = newRecoveryKey();
    try {
      const setup = await buildSetup(pw, fresh, await rawOf(vault.key), vault.kdf);
      await coreRequest("/api/v1/passwords/rekey", post({ unlock: vault.unlock, ...setup }));
      setRecovery(fresh);
      setNote("Master password changed. Your items are unchanged. Save your new recovery key below; the old one no longer works.");
    } catch (e) { setNote(String(e.message || e)); }
  }
  if (recovery) {
    return <div className="pw-rekey"><h3>Your new recovery key</h3><div className="pw-recovery"><code>{recovery}</code></div><p>Write it down. The old key no longer opens your vault.</p><button type="button" className="primary" onClick={onDone}>Done, lock the vault</button></div>;
  }
  return (
    <div className="pw-rekey">
      <h3>Change your master password</h3>
      <label>New master password<input type="password" value={pw} autoComplete="new-password" onChange={(e) => setPw(e.target.value)} /></label>
      <Meter value={pw} />
      <label>Type it again<input type="password" value={pw2} autoComplete="new-password" onChange={(e) => setPw2(e.target.value)} /></label>
      <button type="button" disabled={!ok} onClick={go}>Change it (you will get a new recovery key)</button>
    </div>
  );
}

export default function PasswordsPage() {
  const [status, setStatus] = useState(null);
  const [vault, setVault] = useState(null);
  const [note, setNote] = useState("");
  const idle = useRef(null);

  const lock = useCallback(() => {
    setVault((v) => { if (v) coreRequest("/api/v1/passwords/lock", post({ unlock: v.unlock })).catch(() => {}); return null; });
  }, []);

  const refresh = useCallback(() => {
    coreRequest("/api/v1/passwords").then(setStatus).catch((e) => setNote(/40[13]/.test(String(e.message)) ? "Sign in to use Passwords." : String(e.message || e)));
  }, []);

  useEffect(() => { document.title = "Passwords · Macksie"; refresh(); }, [refresh]);

  useEffect(() => {
    if (!vault) return undefined;
    const poke = () => { clearTimeout(idle.current); idle.current = setTimeout(lock, IDLE_MS); };
    const events = ["pointerdown", "keydown", "scroll"];
    events.forEach((e) => window.addEventListener(e, poke, { passive: true }));
    poke();
    const serverEnd = setTimeout(lock, 14 * 60 * 1000);
    return () => { events.forEach((e) => window.removeEventListener(e, poke)); clearTimeout(idle.current); clearTimeout(serverEnd); };
  }, [vault, lock]);

  return (
    <main className="pw-page">
      <header className="pw-head">
        <span>VAULT · THE STRONGROOM</span>
        <h1>Passwords</h1>
        <p>Every password sealed on your own device before it reaches your home server. Nobody else can read them, not even Macksie.</p>
      </header>
      {note ? <p className="pw-note">{note}</p> : null}
      {!status ? null
        : vault ? <Open vault={vault} onLock={lock} />
        : status.exists ? <Unlock kdf={status.kdf} onOpen={setVault} />
        : <Setup onMade={() => refresh()} />}
    </main>
  );
}
