import { useCallback, useEffect, useMemo, useState } from "react";
import {
  FiCheck, FiKey, FiLock, FiPaperclip, FiPlus, FiRefreshCw, FiSearch, FiSend,
  FiShield, FiUsers, FiVideo,
} from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import MacksieShell, { SmileyMark } from "../components/MacksieShell";
import "../styles/ComPage.css";

function relativeTime(epochSeconds) {
  if (!epochSeconds) return "unknown";
  const elapsed = Math.max(0, Math.floor(Date.now() / 1000) - epochSeconds);
  if (elapsed < 60) return "now";
  if (elapsed < 3600) return `${Math.floor(elapsed / 60)}m`;
  if (elapsed < 86400) return `${Math.floor(elapsed / 3600)}h`;
  return `${Math.floor(elapsed / 86400)}d`;
}

function ContactMark({ identity }) {
  return <span className="com-contact-mark" aria-hidden="true">{(identity || "?").slice(0, 1).toUpperCase()}</span>;
}

export default function ComPage() {
  const [state, setState] = useState({ identity: null, device: null, health: null, mesh: null, keys: null, messages: null });
  const [errors, setErrors] = useState({});
  const [selected, setSelected] = useState("");
  const [recipient, setRecipient] = useState("");
  const [composeText, setComposeText] = useState("");
  const [decrypted, setDecrypted] = useState({});
  const [decrypting, setDecrypting] = useState({});
  const [sending, setSending] = useState(false);
  const [sendState, setSendState] = useState(null);

  const refresh = useCallback(async () => {
    const endpoints = {
      identity: "/api/v1/identity", device: "/api/v1/device", health: "/api/v1/health",
      mesh: "/api/v1/mesh/peers", keys: "/api/v1/com/key", messages: "/api/v1/messages",
    };
    const next = {};
    const nextErrors = {};
    await Promise.all(Object.entries(endpoints).map(async ([name, path]) => {
      try { next[name] = await coreRequest(path); } catch (error) { next[name] = null; nextErrors[name] = error.message; }
    }));
    setState(next);
    setErrors(nextErrors);
  }, []);

  useEffect(() => {
    document.title = "Com — Macksie";
    refresh();
    const interval = window.setInterval(refresh, 10000);
    return () => window.clearInterval(interval);
  }, [refresh]);

  const contacts = useMemo(() => {
    if (!Array.isArray(state.keys)) return [];
    return state.keys.filter((key) => key.identity && key.identity !== state.identity?.identity);
  }, [state.identity, state.keys]);

  useEffect(() => {
    if (!selected && contacts.length > 0) setSelected(contacts[0].identity);
  }, [contacts, selected]);

  const conversation = useMemo(() => {
    if (!Array.isArray(state.messages) || !selected) return [];
    return state.messages
      .filter((message) => message.content_type === "application/vnd.macksie.e2ee" && message.identity === selected)
      .sort((a, b) => a.accepted_at_unix - b.accepted_at_unix);
  }, [selected, state.messages]);

  async function publishKey() {
    setSendState({ kind: "pending", text: "Publishing this device’s exchange key…" });
    try {
      await coreRequest("/api/v1/com/key", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ identity: "", exchange_public_key_base64: "", device_id: "", device_name: "" }),
      });
      setSendState({ kind: "delivered", text: "Exchange key published by this Core." });
      refresh();
    } catch (error) {
      setSendState({ kind: "failed", text: error.message });
    }
  }

  async function decryptMessage(message) {
    setDecrypting((current) => ({ ...current, [message.message_id]: true }));
    try {
      const result = await coreRequest("/api/v1/com/decrypt", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ encrypted_payload: JSON.parse(message.body) }),
      });
      setDecrypted((current) => ({ ...current, [message.message_id]: result.plaintext }));
    } catch (error) {
      setDecrypted((current) => ({ ...current, [message.message_id]: `Could not decrypt: ${error.message}` }));
    } finally {
      setDecrypting((current) => ({ ...current, [message.message_id]: false }));
    }
  }

  async function sendMessage(event) {
    event.preventDefault();
    const to = (selected || recipient).trim();
    if (!to || !composeText.trim() || sending) return;
    setSending(true);
    setSendState({ kind: "pending", text: "Encrypting locally and contacting the recipient Core…" });
    try {
      const result = await coreRequest("/api/v1/com/send", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ recipient_identity: to, plaintext: composeText }),
      });
      setSendState({ kind: "delivered", text: `Delivered via ${result.via}. Receipt ${result.message_id.slice(0, 8)}…` });
      setComposeText("");
      await refresh();
    } catch (error) {
      setSendState({ kind: "failed", text: `Not delivered: ${error.message}` });
    } finally {
      setSending(false);
    }
  }

  const online = state.health?.status === "ok";
  const currentKey = contacts.find((entry) => entry.identity === selected);

  return (
    <MacksieShell activeWard="com" className="com-page" identity={state.identity} nodeName={state.identity?.node_name || state.device?.device_name} online={online} peerCount={Array.isArray(state.mesh) ? state.mesh.length : 0} onRefresh={refresh} title="Com">
      <div className="com-workspace">
        <aside className="com-conversations">
          <header><div><small>COM · SHARED COMMUNICATION</small><h1>Messages</h1></div><button type="button" aria-label="New conversation" onClick={() => setSelected("")}><FiPlus /></button></header>
          <label className="com-search"><FiSearch /><input type="search" placeholder="Find a person" disabled aria-label="Conversation search is in development" /></label>
          <div className="com-key-state">
            <FiKey /><span><strong>Device exchange key</strong><small>{Array.isArray(state.keys) && state.keys.some((key) => key.identity === state.identity?.identity) ? "Published" : "Not published"}</small></span>
            <button type="button" onClick={publishKey}>{Array.isArray(state.keys) && state.keys.some((key) => key.identity === state.identity?.identity) ? <FiRefreshCw /> : "Publish"}</button>
          </div>
          <nav aria-label="Encrypted conversations">
            {contacts.length > 0 ? contacts.map((contact) => (
              <button type="button" className={selected === contact.identity ? "active" : ""} onClick={() => { setSelected(contact.identity); setRecipient(""); setSendState(null); }} key={contact.publication_id}>
                <ContactMark identity={contact.identity} />
                <span><strong>{contact.identity.split(".")[0]}</strong><small>{contact.identity}</small></span>
                <time>{relativeTime(contact.published_at_unix)}</time>
              </button>
            )) : <div className="com-empty-list"><FiUsers /><strong>No contacts available</strong><span>Publish and exchange keys before beginning an encrypted conversation.</span></div>}
          </nav>
        </aside>

        <section className="com-thread">
          <header>
            <ContactMark identity={selected} />
            <div><strong>{selected ? selected.split(".")[0] : "New encrypted message"}</strong><small>{selected || "Choose an identity address below"}</small></div>
            <span className={online ? "online" : "offline"}><i />{online ? "Core available" : "Offline"}</span>
            <button type="button" disabled title="Voice rooms are in development" aria-label="Voice rooms are in development"><FiUsers /></button>
            <button type="button" disabled title="Video calls are in development" aria-label="Video calls are in development"><FiVideo /></button>
          </header>

          <div className="com-message-scroll">
            <div className="com-encryption-notice"><FiLock /><span><strong>End-to-end encrypted</strong><small>Core stores ciphertext. Decryption happens only when you request it on this device.</small></span></div>
            {conversation.length > 0 ? conversation.map((message) => (
              <article className="com-message incoming" key={message.message_id}>
                <ContactMark identity={message.identity} />
                <div><small>{message.identity} · {relativeTime(message.accepted_at_unix)}</small>
                  {decrypted[message.message_id] ? <p>{decrypted[message.message_id]}</p> : <button type="button" className="com-decrypt" onClick={() => decryptMessage(message)} disabled={decrypting[message.message_id]}><FiLock />{decrypting[message.message_id] ? "Decrypting…" : "Decrypt on this device"}</button>}
                </div>
              </article>
            )) : <div className="com-thread-empty"><SmileyMark /><strong>{selected ? "No messages in this conversation" : "Begin a private conversation"}</strong><p>{selected ? "The thread stays empty until encrypted messages arrive." : "Enter an identity with a published exchange key."}</p></div>}
          </div>

          <form className="com-composer" onSubmit={sendMessage}>
            {!selected && <input className="com-recipient" value={recipient} onChange={(event) => setRecipient(event.target.value)} placeholder="Recipient identity, e.g. scarlett.macksie.com" aria-label="Recipient identity" />}
            <div><button type="button" disabled title="Attachments require exact Vault grants and are in development" aria-label="Attachments are in development"><FiPaperclip /></button><textarea value={composeText} onChange={(event) => setComposeText(event.target.value)} rows={2} maxLength={64000} placeholder={online ? "Write an encrypted message…" : "Core is offline; delivery is unavailable"} disabled={!online} aria-label="Encrypted message" /><button type="submit" disabled={!online || sending || !(selected || recipient).trim() || !composeText.trim()} aria-label="Send encrypted message"><FiSend /></button></div>
            <footer><span><FiShield />Ciphertext only beyond this device</span><small>{composeText.length}/64000</small></footer>
            {sendState && <p className={`com-send-state ${sendState.kind}`} aria-live="polite">{sendState.kind === "delivered" && <FiCheck />}{sendState.text}</p>}
          </form>
        </section>

        <aside className="com-details">
          <ContactMark identity={selected} />
          <h2>{selected ? selected.split(".")[0] : "No recipient"}</h2>
          <p>{selected || "Select a conversation"}</p>
          <dl><div><dt>Encryption key</dt><dd>{currentKey ? "Published" : "Unknown"}</dd></div><div><dt>Device</dt><dd>{currentKey?.device_name || "Unknown"}</dd></div><div><dt>Delivery route</dt><dd>{Array.isArray(state.mesh) && state.mesh.some((peer) => peer.identity === selected) ? "Nearby mesh" : "Directory when available"}</dd></div><div><dt>Messages here</dt><dd>{conversation.length}</dd></div></dl>
          <div className="com-boundary"><FiShield /><strong>Honest state</strong><p>Delivered means the receiving Core accepted the ciphertext. It does not mean the person has read or decrypted it.</p></div>
          {Object.keys(errors).length > 0 && <div className="com-error"><strong>Some Core checks failed</strong><p>{Object.values(errors)[0]}</p></div>}
        </aside>
      </div>
    </MacksieShell>
  );
}
