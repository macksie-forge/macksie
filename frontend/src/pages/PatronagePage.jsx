import { useCallback, useEffect, useState } from "react";
import { coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/PatronagePage.css";
import XuEmpty from "../components/XuEmpty";

const EMPTY = { title: "", description: "", goal_sats: "", closes_at: "", refund_terms: "No payments are accepted by this campaign prototype." };
export default function PatronagePage() {
  const manor = useManorState();
  const [campaigns, setCampaigns] = useState(null);
  const [draft, setDraft] = useState(EMPTY);
  const [editing, setEditing] = useState(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const refresh = useCallback(async () => {
    try { setCampaigns(await coreRequest("/api/v1/patronage/campaigns")); }
    catch (error) { setNotice(error.message); }
  }, []);
  useEffect(() => { document.title = "Patronage — Macksie"; refresh(); }, [refresh]);
  async function mutate(path, body, method = "POST") {
    setBusy(true); setNotice("");
    try {
      await coreRequest(path, { method, headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
      await refresh();
      return true;
    } catch (error) { setNotice(error.message); return false; }
    finally { setBusy(false); }
  }
  async function save(event) {
    event.preventDefault();
    if (draft.goal_sats && (!Number.isSafeInteger(Number(draft.goal_sats)) || Number(draft.goal_sats) <= 0)) { setNotice("Enter a positive whole-number goal."); return; }
    const body = { title: draft.title, description: draft.description, refund_terms: draft.refund_terms, goal_sats: draft.goal_sats ? Number(draft.goal_sats) : null, closes_at_unix: draft.closes_at ? Math.floor(new Date(draft.closes_at).getTime() / 1000) : null };
    if (await mutate(`/api/v1/patronage/campaigns${editing ? `/${editing}` : ""}`, body, editing ? "PUT" : "POST")) { setDraft(EMPTY); setEditing(null); }
  }
  function edit(campaign) {
    setEditing(campaign.campaign_id);
    const date = campaign.closes_at_unix ? new Date(campaign.closes_at_unix * 1000) : null;
    const localDate = date ? new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString().slice(0, 16) : "";
    setDraft({ title: campaign.title, description: campaign.description, refund_terms: campaign.refund_terms, goal_sats: campaign.goal_sats ?? "", closes_at: localDate });
  }
  async function exportCampaigns() {
    try {
      const data = await coreRequest("/api/v1/patronage/export");
      const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: "application/json" }));
      const link = document.createElement("a"); link.href = url; link.download = "macksie-patronage.json"; link.click(); setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (error) { setNotice(error.message); }
  }
  const field = (key) => ({ value: draft[key], onChange: event => setDraft(current => ({ ...current, [key]: event.target.value })) });
  const STATUS_WORDS = { draft: "Draft", open: "Open", paused: "Paused", closed: "Closed" };
  const act = (campaign, status) => mutate(`/api/v1/patronage/campaigns/${campaign.campaign_id}/status`, { status });
  return <MacksieShell activeWard="patronage" title="Patronage" identity={manor.data.identity} online={manor.data.health?.status === "ok"} onRefresh={() => { manor.refresh(); refresh(); }}>
    <main className="patronage-page">
    <header className="patronage-heading"><div><span>PEOPLE SUPPORT PEOPLE</span><h1>Patronage</h1><p>Plan a campaign, publish its terms to your network, and keep supporters updated. Payments are not connected; no funds are collected.</p></div>
      <div className="patronage-actions"><button type="button" className="secondary" onClick={exportCampaigns}>Export campaigns</button><button type="button" className="secondary" onClick={refresh}>Refresh</button></div></header>
    {notice && <p className="patronage-notice" role="alert">{notice}</p>}
    <div className="patronage-layout">
    <section className="patronage-card patronage-editor"><header className="patronage-card-head"><h2>{editing ? "Edit draft" : "New campaign"}</h2><small>Saved privately until you publish</small></header><form onSubmit={save}>
      <label>Title<input {...field("title")} required maxLength={256} placeholder="A short name for the campaign"/></label>
      <label>What are you building?<textarea {...field("description")} required maxLength={65536} placeholder="Say what it is, who it is for and what the money would do"/></label>
      <div className="patronage-row">
        <label>Goal in sats (optional)<input {...field("goal_sats")} type="number" min="1" step="1" placeholder="For example 500000"/><small>Informational only. No payments are taken.</small></label>
        <label>Closes at (optional)<input {...field("closes_at")} type="datetime-local"/><small>Your local time.</small></label>
      </div>
      <label>Refund and support terms<textarea {...field("refund_terms")} required maxLength={8192} placeholder="How refunds work and how backers can reach you"/></label>
      <div className="patronage-form-actions"><button disabled={busy}>{busy ? "Saving…" : "Save private draft"}</button>{editing && <button type="button" className="secondary" onClick={() => { setEditing(null); setDraft(EMPTY); }}>Cancel editing</button>}</div>
    </form></section>
    <section className="patronage-card patronage-campaigns"><header className="patronage-card-head"><h2>Your campaigns</h2><small>{campaigns ? `${campaigns.length} in total` : ""}</small></header>{campaigns === null ? <p className="patronage-quiet">Campaigns have not loaded. Use Refresh to retry.</p> : campaigns.length === 0 ? <XuEmpty className="xu-empty--compact" title="No campaigns yet" text="Start with a private draft. Nothing is published until you choose." /> : campaigns.map(campaign => <article key={campaign.campaign_id} className={`patronage-campaign status-${campaign.status}`}>
      <div className="patronage-meta"><span className={`patronage-status status-${campaign.status}`}>{STATUS_WORDS[campaign.status] || campaign.status}</span><small>Revision {campaign.revision}</small>{campaign.closes_at_unix && campaign.closes_at_unix <= Date.now() / 1000 ? <span className="patronage-status status-passed">Deadline passed</span> : null}</div>
      <h3>{campaign.title}</h3><p className="patronage-description">{campaign.description}</p>
      <p className="patronage-goal">{campaign.goal_sats ? <><strong>{campaign.goal_sats.toLocaleString()} sats</strong> goal · no payments collected</> : "No goal set"}</p><p className="patronage-terms"><b>Terms</b>{campaign.refund_terms}</p>
      <div className="patronage-card-actions">
      {campaign.status === "draft" && <button className="secondary" disabled={busy} onClick={() => edit(campaign)}>Edit draft</button>}
      {(campaign.status === "draft" || campaign.status === "paused") && <button disabled={busy} onClick={() => act(campaign, "open")}>Publish to your network</button>}
      {campaign.status === "open" && <button className="secondary" disabled={busy} onClick={() => act(campaign, "paused")}>Pause publishing</button>}
      {["open", "paused"].includes(campaign.status) && <button className="secondary patronage-danger" disabled={busy} onClick={() => { if (window.confirm("Close this campaign permanently?")) act(campaign, "closed"); }}>Close campaign</button>}
      </div>
      {["open", "paused"].includes(campaign.status) && <form className="patronage-update-form" onSubmit={async event => { event.preventDefault(); const form = event.currentTarget; const data = new FormData(form); if (await mutate(`/api/v1/patronage/campaigns/${campaign.campaign_id}/updates`, { title: data.get("title"), body: data.get("body") })) form.reset(); }}><label>Update title<input name="title" required maxLength={256} placeholder="A short headline for this update"/></label><label>Campaign update<textarea name="body" required maxLength={32768} placeholder="Tell backers what has changed or what comes next"/></label><button className="secondary" disabled={busy}>Post update</button></form>}
      {campaign.updates.length > 0 && <div className="patronage-updates"><h4>Updates</h4>{campaign.updates.map(update => <div key={update.update_id}><strong>{update.title}</strong><p>{update.body}</p><small>{new Date(update.created_at_unix * 1000).toLocaleString()} · signed</small></div>)}</div>}
    </article>)}</section></div></main>
  </MacksieShell>;
}
