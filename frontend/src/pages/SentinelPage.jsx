import { useCallback, useEffect, useState } from "react";
import { FiAlertTriangle, FiCheck, FiFlag, FiRefreshCw, FiShield } from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/SentinelPage.css";
import { XuMark } from "../components/XuEmpty";

const EMPTY_REPORT = { target_identity: "", source: "plaza", source_reference: "", reason: "", details: "" };

function when(unix) {
  const date = new Date(unix * 1000);
  return Number.isFinite(date.getTime()) ? date.toLocaleString() : "Time unknown";
}

export default function SentinelPage() {
  const manor = useManorState();
  const [items, setItems] = useState(null);
  const [reportDraft, setReportDraft] = useState(EMPTY_REPORT);
  const [decisionNotes, setDecisionNotes] = useState({});
  const [composing, setComposing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState(null);

  const refresh = useCallback(async () => {
    try { setItems(await coreRequest("/api/v1/sentinel/reports")); }
    catch (error) { setItems(null); setNotice({ kind: "error", text: error.message }); }
  }, []);

  useEffect(() => { document.title = "Sentinel — Macksie"; refresh(); }, [refresh]);

  async function submitReport(event) {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setNotice(null);
    try {
      await coreRequest("/api/v1/sentinel/reports", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ...reportDraft, source_reference: reportDraft.source_reference || null, details: reportDraft.details || null }),
      });
      setReportDraft(EMPTY_REPORT);
      setComposing(false);
      setNotice({ kind: "ok", text: "Report saved to this Core’s private review queue." });
      await refresh();
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  async function decide(reportId, disposition) {
    if (busy) return;
    const note = decisionNotes[reportId]?.trim() || "";
    if (!note) {
      setNotice({ kind: "error", text: "Add a short review note before recording a decision." });
      return;
    }
    setBusy(true);
    setNotice(null);
    try {
      await coreRequest(`/api/v1/sentinel/reports/${encodeURIComponent(reportId)}/decision`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ disposition, note }),
      });
      setDecisionNotes((current) => ({ ...current, [reportId]: "" }));
      setNotice({ kind: "ok", text: "Signed review decision saved on this computer." });
      await refresh();
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  const openCount = items?.filter((item) => !item.decision || item.decision.disposition === "needs_follow_up").length ?? 0;
  const online = manor.data.health?.status === "ok";

  return (
    <MacksieShell activeWard="sentinel" className="sentinel-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Sentinel">
      <header className="sentinel-heading"><div><span>REPORTS · REVIEW · ACCOUNTABILITY</span><h1>Sentinel</h1><p>A private inbox for concerns raised to this Core, with a signed record of each local review.</p></div><div className="sentinel-actions"><button type="button" onClick={refresh}><FiRefreshCw />Refresh</button><button className="sentinel-primary" type="button" onClick={() => setComposing((value) => !value)}><FiFlag />New report</button></div></header>
      {notice && <div className={`sentinel-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck /> : <FiAlertTriangle />}{notice.text}</div>}
      {composing && <form className="sentinel-composer" onSubmit={submitReport}>
        <header><strong><FiFlag />Create a report for this Core</strong><button type="button" onClick={() => setComposing(false)}>Cancel</button></header>
        <div className="sentinel-form-grid"><label>Target identity<input required maxLength={256} value={reportDraft.target_identity} onChange={(event) => setReportDraft({ ...reportDraft, target_identity: event.target.value })} /></label><label>Source<input required maxLength={128} value={reportDraft.source} onChange={(event) => setReportDraft({ ...reportDraft, source: event.target.value })} /></label></div>
        <label>Content reference (optional)<input maxLength={512} value={reportDraft.source_reference} onChange={(event) => setReportDraft({ ...reportDraft, source_reference: event.target.value })} placeholder="Post ID, event ID, or local reference" /></label>
        <label>Reason<input required maxLength={256} value={reportDraft.reason} onChange={(event) => setReportDraft({ ...reportDraft, reason: event.target.value })} placeholder="What concern should be reviewed?" /></label>
        <label>Details (optional)<textarea rows={4} maxLength={8192} value={reportDraft.details} onChange={(event) => setReportDraft({ ...reportDraft, details: event.target.value })} /></label>
        <footer><span>This report is private to this Core’s owner.</span><button type="submit" className="sentinel-primary" disabled={busy}>{busy ? "Saving…" : "Save report"}</button></footer>
      </form>}
      <main className="sentinel-inbox">
        <header><div><FiShield /><strong>Local review queue</strong><span>{openCount} open</span></div><small>{items?.length ?? "Unknown"} total · newest first</small></header>
        {items?.length ? items.map(({ report, decision }) => { const closed = decision && decision.disposition !== "needs_follow_up"; return <article key={report.report_id} className={closed ? "resolved" : "open"}>
          <header><div><span className={`sentinel-state ${decision ? `state-${decision.disposition}` : "state-open"}`}>{decision?.disposition?.replaceAll("_", " ") || "OPEN"}</span><strong>{report.reason}</strong></div><time>{when(report.received_at_unix)}</time></header>
          <dl><div><dt>Target</dt><dd>{report.target_identity}</dd></div><div><dt>Reporter</dt><dd>{report.reporter_identity}</dd></div><div><dt>Source</dt><dd>{report.source}{report.source_reference ? ` · ${report.source_reference}` : ""}</dd></div></dl>
          {report.details && <p className="sentinel-details">{report.details}</p>}
          {decision && <section className="sentinel-decision"><strong>{decision.disposition.replaceAll("_", " ")} · {decision.reviewer_identity}</strong><p>{decision.note}</p><small>{when(decision.decided_at_unix)} · signed review entry</small></section>}
          {!closed && <form className="sentinel-review" onSubmit={(event) => event.preventDefault()}><label>{decision ? "Follow-up note" : "Review note"}<textarea rows={2} maxLength={4096} value={decisionNotes[report.report_id] || ""} onChange={(event) => setDecisionNotes((current) => ({ ...current, [report.report_id]: event.target.value }))} placeholder="Record what you checked and why" /></label><footer><button type="button" disabled={busy} onClick={() => decide(report.report_id, "dismissed")}>Dismiss with note</button><button type="button" disabled={busy} onClick={() => decide(report.report_id, "needs_follow_up")}>Needs follow-up</button><button type="button" disabled={busy} onClick={() => decide(report.report_id, "referred")}>Refer with note</button></footer></form>}
          <small className="sentinel-proof">Core receipt signature · {report.signature.slice(0, 14)}…</small>
        </article>; }) : <div className="sentinel-empty"><XuMark /><strong>{items ? "The queue is clear." : "Sentinel is unavailable."}</strong><p>{items ? "Reports received by this Core will appear here." : "Reconnect to this Core to review private reports."}</p></div>}
      </main>
      <footer className="sentinel-boundary">Scope: this queue and its signed decisions stay on this computer. It does not enforce a ban, publish reports, notify a reporter on another node, connect to Court appeals, or provide 24/7 human moderation. A local review note is not a legal or platform-wide finding.</footer>
    </MacksieShell>
  );
}
