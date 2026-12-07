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
  return <MacksieShell activeWard="patronage" title="Patronage" identity={manor.data.identity} online={manor.data.health?.status === "ok"} onRefresh={() => { manor.refresh(); refresh(); }}>
    <main className="patronage-page"><header><span>PEOPLE SUPPORT PEOPLE</span><h1>Patronage</h1><p>Plan a campaign, publish its terms to your LAN, and keep supporters updated. Payments are not connected; no funds are collected.</p><button onClick={exportCampaigns}>Export campaigns</button><button onClick={refresh}>Refresh</button></header>
    {notice && <p role="alert">{notice}</p>}
    <section><h2>{editing ? "Edit draft" : "New campaign"}</h2><form onSubmit={save}>
      <label>Title<input {...field("title")} required maxLength={256}/></label>
      <label>What are you building?<textarea {...field("description")} required maxLength={65536}/></label>
      <label>Goal in sats (optional, informational)<input {...field("goal_sats")} type="number" min="1" step="1"/></label>
      <label>Closes at (optional, your local time)<input {...field("closes_at")} type="datetime-local"/></label>
      <label>Refund and support terms<textarea {...field("refund_terms")} required maxLength={8192}/></label>
      <button disabled={busy}>{busy ? "Saving…" : "Save private draft"}</button>{editing && <button type="button" onClick={() => { setEditing(null); setDraft(EMPTY); }}>Cancel editing</button>}
    </form></section>
    <section><h2>Your campaigns</h2>{campaigns === null ? <p>Campaigns have not loaded. Use Refresh to retry.</p> : campaigns.length === 0 ? <XuEmpty className="xu-empty--compact" text="No campaigns yet. Start with a private draft." /> : campaigns.map(campaign => <article key={campaign.campaign_id}>
      <small>{campaign.status.toUpperCase()} · revision {campaign.revision}{campaign.closes_at_unix && campaign.closes_at_unix <= Date.now() / 1000 ? " · DEADLINE PASSED" : ""}</small><h3>{campaign.title}</h3><p>{campaign.description}</p><p>{campaign.goal_sats ? `Goal: ${campaign.goal_sats.toLocaleString()} sats · no payments collected` : "No goal set"}</p><p>{campaign.refund_terms}</p>
      {campaign.status === "draft" && <button disabled={busy} onClick={() => edit(campaign)}>Edit draft</button>}
      {(campaign.status === "draft" || campaign.status === "paused") && <button disabled={busy} onClick={() => mutate(`/api/v1/patronage/campaigns/${campaign.campaign_id}/status`, { status: "open" })}>Publish to LAN</button>}
      {campaign.status === "open" && <button disabled={busy} onClick={() => mutate(`/api/v1/patronage/campaigns/${campaign.campaign_id}/status`, { status: "paused" })}>Pause publication</button>}
      {["open", "paused"].includes(campaign.status) && <><button disabled={busy} onClick={() => { if (window.confirm("Close this campaign permanently?")) mutate(`/api/v1/patronage/campaigns/${campaign.campaign_id}/status`, { status: "closed" }); }}>Close campaign</button><form onSubmit={async event => { event.preventDefault(); const form = event.currentTarget; const data = new FormData(form); if (await mutate(`/api/v1/patronage/campaigns/${campaign.campaign_id}/updates`, { title: data.get("title"), body: data.get("body") })) form.reset(); }}><label>Update title<input name="title" required maxLength={256}/></label><label>Campaign update<textarea name="body" required maxLength={32768}/></label><button disabled={busy}>Post signed update</button></form></>}
      {campaign.updates.map(update => <div key={update.update_id}><h4>{update.title}</h4><p>{update.body}</p><small>{new Date(update.created_at_unix * 1000).toLocaleString()}</small></div>)}
    </article>)}</section></main>
  </MacksieShell>;
}
