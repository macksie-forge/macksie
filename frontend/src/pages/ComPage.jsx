import { useEffect, useState, useCallback } from "react";
import "../styles/ComPage.css";

const API = "/api/v1";

async function apiFetch(path, options = {}) {
  const response = await fetch(path, options);
  const text = await response.text();
  let data = null;
  try { data = text ? JSON.parse(text) : null; } catch { throw new Error("Invalid response"); }
  if (!response.ok) throw new Error(data?.error || `Request failed: ${response.status}`);
  return data;
}

function toLocal(epochSeconds) {
  return new Date(epochSeconds * 1000).toLocaleString();
}

export default function ComPage() {
  const [activeFeature, setActiveFeature] = useState(null);
  const [comKeys, setComKeys] = useState(null);
  const [messages, setMessages] = useState(null);
  const [decrypted, setDecrypted] = useState({});
  const [decrypting, setDecrypting] = useState({});

  const [recipient, setRecipient] = useState("");
  const [composeText, setComposeText] = useState("");
  const [sending, setSending] = useState(false);
  const [sendStatus, setSendStatus] = useState(null);
  const [keyError, setKeyError] = useState(null);

  const fetchCom = useCallback(async () => {
    try { const k = await apiFetch(`${API}/com/key`); setComKeys(k); } catch (e) { setKeyError(e.message); }
    try { const m = await apiFetch(`${API}/messages`); setMessages(m); } catch (e) { /* ignore */ }
  }, []);

  useEffect(() => {
    document.title = "Macksie Com — Private Messaging";
    fetchCom();
    const interval = setInterval(fetchCom, 10000);
    return () => clearInterval(interval);
  }, [fetchCom]);

  async function publishKey() {
    try {
      setKeyError(null);
      await apiFetch(`${API}/com/key`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ identity: "", exchange_public_key_base64: "", device_id: "", device_name: "" }),
      });
      fetchCom();
    } catch (e) { setKeyError(e.message); }
  }

  async function sendEncrypted() {
    if (!recipient.trim() || !composeText.trim()) return;
    setSending(true);
    setSendStatus(null);
    try {
      const result = await apiFetch(`${API}/com/send`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ recipient_identity: recipient.trim(), plaintext: composeText }),
      });
      setSendStatus(`Sent! Message ID: ${result.message_id.substring(0, 8)}…`);
      setComposeText("");
      setTimeout(() => fetchCom(), 500);
    } catch (e) { setSendStatus(`Failed: ${e.message}`); }
    setSending(false);
  }

  async function decryptMessage(message) {
    if (decrypted[message.message_id]) return;
    setDecrypting((prev) => ({ ...prev, [message.message_id]: true }));
    try {
      const payload = JSON.parse(message.body);
      const result = await apiFetch(`${API}/com/decrypt`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ encrypted_payload: payload }),
      });
      setDecrypted((prev) => ({ ...prev, [message.message_id]: result.plaintext }));
    } catch (e) {
      setDecrypted((prev) => ({ ...prev, [message.message_id]: `[decrypt failed: ${e.message}]` }));
    }
    setDecrypting((prev) => ({ ...prev, [message.message_id]: false }));
  }

  const e2eeMessages = messages
    ? [...messages].reverse().filter((m) => m.content_type === "application/vnd.macksie.e2ee")
    : [];

  return (
    <main className="com-page">
      <nav className="com-nav">
        <a className="com-brand" href="/">
          <span>M</span>
          <strong>MACKSIE</strong>
        </a>
        <div className="com-nav-links">
          <a href="/">Home</a>
          <a href="/dashboard">Dashboard</a>
          <a href="/charter">Charter</a>
          <a href="/git">Git</a>
        </div>
      </nav>

      <section className="com-hero">
        <p className="com-kicker">MACKSIE COM // E2EE MESSAGING</p>
        <h1>
          Encrypted messages
          <span>only you can read.</span>
        </h1>
        <p className="com-intro">
          Messages are encrypted on your device before they reach the Core.
          Even your own node cannot read the plaintext — only the recipient,
          using their X25519 key, can decrypt.
        </p>
      </section>

      <section className="com-section">
        <p className="com-kicker">KEY EXCHANGE</p>
        <h2>Published E2EE keys.</h2>
        {keyError && <div style={{ color: "#ff6b6b", margin: "10px 0" }}>{keyError}</div>}
        <div className="com-inline-actions">
          <button className="com-btn" onClick={publishKey}>Publish My Key</button>
        </div>
        {!comKeys ? (
          <p className="com-muted">Loading keys…</p>
        ) : comKeys.length === 0 ? (
          <p className="com-muted">No keys published yet. Publish yours above.</p>
        ) : (
          <div className="com-key-grid">
            {comKeys.map((k) => (
              <div className="com-key-card" key={k.publication_id}>
                <strong>{k.identity}</strong>
                <div className="com-item-meta">
                  {k.device_name} · {k.device_id?.substring(0, 8)}
                </div>
                <code className="com-pubkey">{k.exchange_public_key_base64?.substring(0, 24)}…</code>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="com-section">
        <p className="com-kicker">COMPOSE</p>
        <h2>Send an encrypted message.</h2>
        <div className="com-compose">
          <input
            className="com-input"
            placeholder="Recipient identity (e.g. scarlett.macksie.com)"
            value={recipient}
            onChange={(e) => setRecipient(e.target.value)}
          />
          <textarea
            className="com-textarea"
            placeholder="Your message…"
            rows={4}
            value={composeText}
            onChange={(e) => setComposeText(e.target.value)}
          />
          <button className="com-btn" onClick={sendEncrypted} disabled={sending || !recipient.trim() || !composeText.trim()}>
            {sending ? "Encrypting & Sending…" : "Send Encrypted"}
          </button>
          {sendStatus && <div className="com-status">{sendStatus}</div>}
        </div>
      </section>

      <section className="com-section">
        <p className="com-kicker">INBOX</p>
        <h2>Encrypted messages ({e2eeMessages.length}).</h2>
        {!messages ? (
          <p className="com-muted">Loading messages…</p>
        ) : e2eeMessages.length === 0 ? (
          <p className="com-muted">No encrypted messages yet.</p>
        ) : (
          <div className="com-msg-list">
            {e2eeMessages.map((msg) => (
              <div className="com-msg-card" key={msg.message_id}>
                <div className="com-msg-header">
                  <strong>{msg.identity}</strong>
                  <span className="com-item-meta">{toLocal(msg.accepted_at_unix)}</span>
                </div>
                {decrypted[msg.message_id] ? (
                  <div className="com-decrypted">{decrypted[msg.message_id]}</div>
                ) : decrypting[msg.message_id] ? (
                  <div className="com-muted">Decrypting…</div>
                ) : (
                  <div>
                    <code className="com-cipher-preview">{msg.body.substring(0, 80)}…</code>
                    <button className="com-btn com-btn-sm" onClick={() => decryptMessage(msg)}>
                      Decrypt
                    </button>
                  </div>
                )}
              </div>
            ))}
          </div>
        )}
      </section>

      <footer className="com-footer">
        <a className="com-brand" href="/">
          <span>M</span>
          <strong>MACKSIE</strong>
        </a>
        <p>End-to-end encrypted messaging for the personal internet.</p>
      </footer>
    </main>
  );
}
