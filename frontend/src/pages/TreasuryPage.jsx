import { useCallback, useEffect, useState } from "react";
import { FiAlertTriangle, FiCheck, FiCopy, FiLock, FiPlus, FiZap } from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import { fetchBank } from "../api/bank";
import { svgPath } from "../api/qr";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/TreasuryPage.css";
import XuEmpty, { XuMark } from "../components/XuEmpty";
import ScoreCard from "../components/ScoreCard";
import { TipJarEditor } from "../components/TipJar";

const EMPTY = { content_id: "", collaborators: "", suggested_sats: "", visibility: "private" };

function parseCollaborators(source) {
  return source.split("\n").map(line => line.trim()).filter(Boolean).map((line) => {
    const [identity, percent] = line.split("=").map(part => part.trim());
    if (!identity || !percent || !Number.isFinite(Number(percent))) throw new Error(`Use one identity=percent pair per line. Invalid line: ${line}`);
    return { identity, split_percent: Number(percent) };
  });
}

function formatSats(msat) {
  if (msat == null) return "No suggested amount";
  return `${(msat / 1000).toLocaleString(undefined, { maximumFractionDigits: 3 })} sats suggested`;
}

function creatorShare(block) {
  return 100 - block.collaborators.reduce((sum, person) => sum + person.split_percent, 0);
}

function downloadBlocks(blocks) {
  const blob = new Blob([`${JSON.stringify(blocks, null, 2)}\n`], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url; link.download = "macksie-treasury-value-blocks.json"; link.click();
  URL.revokeObjectURL(url);
}

export default function TreasuryPage() {
  const manor = useManorState();
  const [blocks, setBlocks] = useState(null);
  const [draft, setDraft] = useState(EMPTY);
  const [composing, setComposing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState(null);
  const [bank, setBank] = useState(undefined);

  useEffect(() => {
    let live = true;
    fetchBank().then((view) => { if (live) setBank(view); }).catch(() => { if (live) setBank(null); });
    return () => { live = false; };
  }, []);

  const bankQr = bank && bank.state === "set" ? svgPath(bank.uri) : null;

  async function copyAddress() {
    try { await navigator.clipboard.writeText(bank.address); setNotice({ kind: "ok", text: "Copied. The address is on your clipboard." }); }
    catch { setNotice({ kind: "error", text: "Clipboard access is unavailable. Select and copy the address manually." }); }
  }

  const refresh = useCallback(async () => {
    try { setBlocks(await coreRequest("/api/v1/treasury/blocks")); }
    catch (error) { setBlocks(null); setNotice({ kind: "error", text: error.message }); }
  }, []);

  useEffect(() => { document.title = "Treasury · Macksie"; refresh(); }, [refresh]);

  async function save(event) {
    event.preventDefault(); setBusy(true); setNotice(null);
    try {
      const sats = draft.suggested_sats.trim() === "" ? null : Number(draft.suggested_sats);
      if (sats != null && (!Number.isFinite(sats) || sats < 1 || sats > 21_000_000_000)) throw new Error("Enter a suggested amount from 1 sat to 21,000,000,000 sats, or leave it blank.");
      const saved = await coreRequest("/api/v1/treasury/blocks", {
        method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          content_id: draft.content_id.trim(), collaborators: parseCollaborators(draft.collaborators),
          suggested_amount_msat: sats == null ? null : Math.round(sats * 1000), visibility: draft.visibility,
        }),
      });
      setDraft(EMPTY); setComposing(false);
      setNotice({ kind: "ok", text: `Creator terms signed and saved · ${saved.block_id}` });
      await refresh();
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  async function copy(value) {
    try { await navigator.clipboard.writeText(value); setNotice({ kind: "ok", text: "Copied value-block ID." }); }
    catch { setNotice({ kind: "error", text: "Clipboard access is unavailable. Select and copy the ID manually." }); }
  }

  const online = manor.data.health?.status === "ok";
  return <MacksieShell activeWard="treasury" className="treasury-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Treasury">
    <header className="treasury-heading"><div><span>THE TREASURY · SCORE · TIPS · SPLITS</span><h1>Bank</h1><p>Your Score, your tips, and fair splits for work you make with others.</p></div><FiZap aria-hidden="true"/></header>
    <ScoreCard />
    <section className="treasury-tipjar"><header className="treasury-section-heading"><div><span>YOUR TIP JAR</span><h2>Let people tip you</h2></div></header><TipJarEditor /></section>
    <section className="treasury-honesty"><FiLock/><p><strong>This Treasury slice records terms only.</strong> It does not connect to a wallet, request or verify payments, unlock content, or hold funds. Each manifest is signed by this Core’s device key; identity-to-key certification remains a separate step.</p></section>
    {notice && <div className={`treasury-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck/> : <FiAlertTriangle/>}{notice.text}</div>}
    <section className="treasury-bank" aria-label="The Bank: Bitcoin tips">
      <header className="treasury-section-heading"><div><span>THE BANK</span><h2>Bitcoin tips</h2></div></header>
      {bank === undefined ? <p>Loading…</p> : bank === null ? <p>The Bank could not be read from this Core. Reconnect and try again.</p> : <>
        <p>{bank.intro}</p>
        {bank.state === "empty" ? <p>{bank.words}</p> : <>
          <p>{bank.words}</p>
          <div className="bank-address-row"><code className="bank-address">{bank.address}</code><button type="button" onClick={copyAddress}><FiCopy/>Copy the address</button></div>
          {bankQr && <svg className="bank-qr" viewBox={`0 0 ${bankQr.size + 8} ${bankQr.size + 8}`} role="img" aria-label={`QR code for the Bitcoin address ${bank.address}`}><rect width={bankQr.size + 8} height={bankQr.size + 8} fill="#FFFFFF"/><g transform="translate(4 4)"><path d={bankQr.path} fill="#1D2521"/></g></svg>}
        </>}
      </>}
    </section>
    <header className="treasury-section-heading"><div><span>YOUR CREATOR MANIFESTS</span><h2>Value blocks</h2></div><div><button className="treasury-export" disabled={!blocks?.length} onClick={() => downloadBlocks(blocks)}>Export JSON</button><button onClick={() => { setDraft(EMPTY); setComposing(value => !value); }}><FiPlus/>{composing ? "Cancel" : "New terms"}</button></div></header>
    {composing && <form className="treasury-editor" onSubmit={save}>
      <label>Content ID<input required maxLength={256} value={draft.content_id} onChange={event => setDraft({ ...draft, content_id: event.target.value })} placeholder="vault/<file-id>, harp:track:…, plaza:post:…"/><small>A stable identifier for the work these terms describe.</small></label>
      <label>Collaborator splits<textarea rows={4} value={draft.collaborators} onChange={event => setDraft({ ...draft, collaborators: event.target.value })} placeholder={"collaborator.macksie.com=25\nartist.macksie.com=10"}/><small>One identity=percent per line. The creator receives the remaining share.</small></label>
      <div className="treasury-form-row"><label>Suggested Lightning amount (sats)<input type="number" min="1" step="1" value={draft.suggested_sats} onChange={event => setDraft({ ...draft, suggested_sats: event.target.value })} placeholder="Optional"/></label><label>Visibility<select value={draft.visibility} onChange={event => setDraft({ ...draft, visibility: event.target.value })}><option value="private">Private to this Core</option><option value="public">Public on this node’s LAN</option></select></label></div>
      <footer><span>Creating new terms does not change older signed blocks.</span><button type="submit" disabled={busy}>{busy ? "Signing…" : "Sign creator terms"}</button></footer>
    </form>}
    {blocks?.length ? <div className="treasury-block-list">{[...blocks].sort((a,b) => b.created_at_unix - a.created_at_unix).map(block => <article key={block.block_id}>
      <header><div><span className={block.visibility === "public" ? "treasury-badge public" : "treasury-badge"}>{block.visibility === "public" ? "PUBLIC · LAN" : "PRIVATE"}</span><small>{formatSats(block.suggested_amount_msat)}</small></div><button onClick={() => copy(block.block_id)} aria-label="Copy value-block ID"><FiCopy/></button></header>
      <h3>{block.content_id}</h3><p>Creator share · {creatorShare(block).toFixed(2)}%</p>
      {block.collaborators.length ? <ul>{block.collaborators.map(person => <li key={person.identity}><span>{person.identity}</span><strong>{person.split_percent}%</strong></li>)}</ul> : <XuEmpty className="xu-empty--compact" text="No collaborator splits." />}
      <footer><code>{block.block_id}</code><small>Signed terms · payment not verified</small></footer>
    </article>)}</div> : <div className="treasury-empty"><XuMark /><strong>{blocks ? "No creator terms yet." : "Treasury is unavailable."}</strong><p>{blocks ? "Create a signed value block to describe attribution and a suggested amount." : notice?.text || "Reconnect to this Core."}</p></div>}
    <footer className="treasury-boundary">Suggested sats are labels, not a price engine or invoice. Public blocks are readable on the node’s LAN; private blocks remain in the authenticated local API. Lightning wallet connections, card checkout, settlement verification, receipts, refunds, and recurring billing remain to be implemented.</footer>
  </MacksieShell>;
}
