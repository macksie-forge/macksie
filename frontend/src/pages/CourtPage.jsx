import { useCallback, useEffect, useState } from "react";
import { FiAlertCircle, FiBarChart2, FiCheck, FiClock, FiFileText, FiPlus, FiShield, FiUsers } from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/CourtPage.css";
import XuEmpty, { XuMark } from "../components/XuEmpty";

function CourtEmpty({ available }) {
  return <div className="court-empty"><XuMark /><strong>{available ? "No proposals yet" : "Court state unavailable"}</strong><p>{available ? "A signed local proposal can begin here." : "Reconnect Core to read signed governance state."}</p></div>;
}

export default function CourtPage() {
  const manor = useManorState();
  const [ballots, setBallots] = useState(null);
  const [selected, setSelected] = useState(null);
  const [result, setResult] = useState(null);
  const [creating, setCreating] = useState(false);
  const [draft, setDraft] = useState({ title: "", body: "", choices: "Yes\nNo", durationHours: 24, secret: false });
  const [notice, setNotice] = useState(null);
  const [busy, setBusy] = useState(false);
  const [myNotices, setMyNotices] = useState([]);
  const [myAppeals, setMyAppeals] = useState([]);
  const [appealDrafts, setAppealDrafts] = useState({});

  const refreshAppeals = useCallback(async () => {
    const identity = manor.data.identity?.identity;
    if (!identity) return;
    try {
      const [notices, appeals] = await Promise.all([
        coreRequest(`/api/v1/governance/moderation/${encodeURIComponent(identity)}`),
        coreRequest("/api/v1/governance/appeals"),
      ]);
      setMyNotices(notices);
      setMyAppeals(appeals.filter((appeal) => appeal.appellant_identity === identity));
    } catch {
      setMyNotices([]);
      setMyAppeals([]);
    }
  }, [manor.data.identity?.identity]);

  const refresh = useCallback(async () => {
    try {
      const next = await coreRequest("/api/v1/governance/ballots");
      setBallots(next);
      setSelected((current) => current || next[0]?.ballot_id || null);
    } catch (error) {
      setBallots(null);
      setNotice({ type: "error", text: error.message });
    }
  }, []);

  useEffect(() => {
    document.title = "Court — Macksie";
    refresh();
  }, [refresh]);

  useEffect(() => { refreshAppeals(); }, [refreshAppeals]);

  useEffect(() => {
    if (!selected) { setResult(null); return; }
    coreRequest(`/api/v1/governance/ballots/${encodeURIComponent(selected)}/result`)
      .then(setResult)
      .catch(() => setResult(null));
  }, [selected, ballots]);

  const active = ballots?.find((ballot) => ballot.ballot_id === selected) || null;
  const online = manor.data.health?.status === "ok";

  async function createBallot(event) {
    event.preventDefault();
    const choices = draft.choices.split("\n").map((choice) => choice.trim()).filter(Boolean);
    setBusy(true);
    try {
      const created = await coreRequest("/api/v1/governance/ballots", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ title: draft.title, body: draft.body, choices, closes_in_seconds: Number(draft.durationHours) * 3600, secret: draft.secret }),
      });
      setCreating(false);
      setSelected(created.ballot_id);
      setNotice({ type: "ok", text: "Proposal signed and stored by this Core." });
      await refresh();
    } catch (error) {
      setNotice({ type: "error", text: error.message });
    } finally {
      setBusy(false);
    }
  }

  async function castVote(choice) {
    if (!active || busy) return;
    setBusy(true);
    try {
      await coreRequest("/api/v1/governance/votes", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ballot_id: active.ballot_id, choice }),
      });
      setNotice({ type: "ok", text: "Vote signed by this device and recorded locally." });
      await refresh();
    } catch (error) {
      setNotice({ type: "error", text: error.message });
    } finally {
      setBusy(false);
    }
  }

  async function submitAppeal(eventId) {
    const statement = (appealDrafts[eventId] || "").trim();
    if (!statement || busy) return;
    setBusy(true);
    try {
      await coreRequest("/api/v1/governance/appeals", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ event_id: eventId, statement }),
      });
      setAppealDrafts((drafts) => ({ ...drafts, [eventId]: "" }));
      setNotice({ type: "ok", text: "Appeal submitted to this Core." });
      await refreshAppeals();
    } catch (error) {
      setNotice({ type: "error", text: error.message });
    } finally {
      setBusy(false);
    }
  }

  return (
    <MacksieShell activeWard="court" className="court-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refresh(); }} title="Court">
      <div className="court-heading"><div><span>Signed local governance</span><h1>Court</h1><p>Proposals, ballots, results, and appeals—recorded as evidence, never platform decree.</p></div><button type="button" onClick={() => setCreating((value) => !value)}><FiPlus />New proposal</button></div>
      {notice && <div className={`court-notice ${notice.type}`}>{notice.type === "ok" ? <FiCheck /> : <FiAlertCircle />}{notice.text}</div>}
      {creating && <form className="court-create" onSubmit={createBallot}><header><strong>Create signed proposal</strong><small>Stored on this computer</small></header><label>Title<input required maxLength={180} value={draft.title} onChange={(event) => setDraft({ ...draft, title: event.target.value })} /></label><label>Proposal body<textarea required rows={5} value={draft.body} onChange={(event) => setDraft({ ...draft, body: event.target.value })} /></label><label>Choices, one per line<textarea required rows={3} value={draft.choices} onChange={(event) => setDraft({ ...draft, choices: event.target.value })} /></label><label>Duration in hours<input required type="number" min="1" max="8760" value={draft.durationHours} onChange={(event) => setDraft({ ...draft, durationHours: event.target.value })} /></label><label className="court-secret"><input type="checkbox" checked={draft.secret} onChange={(event) => setDraft({ ...draft, secret: event.target.checked })} /><span>Secret ballot (fails closed unless commitments exist)</span></label><button type="submit" disabled={busy}>Sign proposal</button></form>}
      <div className="court-layout">
        <aside className="court-list"><header><strong>Proposals</strong><small>{Array.isArray(ballots) ? ballots.length : "Unknown"}</small></header>{ballots?.length ? ballots.map((ballot) => <button type="button" className={selected === ballot.ballot_id ? "active" : ""} onClick={() => setSelected(ballot.ballot_id)} key={ballot.ballot_id}><span><b>{ballot.status}</b>{ballot.secret && <i>Secret</i>}</span><strong>{ballot.title}</strong><small>{ballot.author_identity}</small></button>) : <CourtEmpty available={Array.isArray(ballots)} />}</aside>
        <main className="court-detail">{active ? <><header><div><span>{active.status} · {active.secret ? "Secret ballot" : "Public tally"}</span><h2>{active.title}</h2><p>{active.body}</p></div><small><FiClock />Closes {new Date(active.closes_at_unix * 1000).toLocaleString()}</small></header><section className="court-choices"><h3><FiUsers />Cast a signed vote</h3>{active.choices.map((choice) => <button type="button" disabled={active.status !== "open" || busy} onClick={() => castVote(choice)} key={choice}><span>{choice}</span><b>{result?.choices?.[choice] == null ? "—" : `${result.choices[choice]} ${result.choices[choice] === 1 ? "vote" : "votes"}`}</b></button>)}<p>A signed vote is bound to your identity and device. Eligibility, quorum, and threshold are not claimed unless the ballot supplies and Core evaluates them.</p></section></> : <CourtEmpty available={Array.isArray(ballots)} />}</main>
        <aside className="court-evidence"><header><strong><FiShield />Evidence</strong><small>Live result</small></header><div className="court-result"><FiBarChart2 /><span>Total votes</span><strong>{result?.total_votes ?? "—"}</strong></div><dl><div><dt>Status</dt><dd>{result?.status || "Unknown"}</dd></div><div><dt>Outcome</dt><dd>{result?.outcome || "Not decided"}</dd></div><div><dt>Signature</dt><dd>{active?.signature ? `${active.signature.slice(0, 12)}…` : "Unavailable"}</dd></div><div><dt>Appeals</dt><dd>Separate signed record</dd></div></dl></aside>
      </div>
      <section className="court-appeals">
        <header><div><span>Private to this Core</span><h2>Your moderation notices</h2><p>File an appeal against a notice addressed to your identity. Submission is stored locally; it does not automatically suspend or reverse an action.</p></div><button type="button" onClick={refreshAppeals}>Refresh</button></header>
        {!myNotices.length && <XuEmpty className="xu-empty--compact" text="No moderation notices are recorded for this identity on this computer." />}
        {myNotices.map((item) => {
          const filed = myAppeals.find((appeal) => appeal.event_id === item.event_id);
          return <article key={item.event_id}>
            <div className="court-appeal-notice"><strong>{item.action} · {item.rule}</strong><p>{item.public_explanation}</p><small>Issued {new Date(item.issued_at_unix * 1000).toLocaleString()} · appeal deadline {new Date(item.appeal_deadline_unix * 1000).toLocaleString()}</small></div>
            {filed ? <div className="court-appeal-filed"><strong>Appeal {filed.result ? `reviewed: ${filed.result}` : "filed"}</strong><p>{filed.statement}</p><small>Filed {new Date(filed.submitted_at_unix * 1000).toLocaleString()} · submission signed by {filed.appellant_device_id || "an older device record"}.</small>{filed.result && <small>Local review by {filed.reviewed_by_identity} · signature {filed.review_signature ? `${filed.review_signature.slice(0, 12)}…` : "unavailable on older records"}. Device keys are self-asserted here; cross-node verification and enforcement are not connected.</small>}</div> : <form onSubmit={(event) => { event.preventDefault(); submitAppeal(item.event_id); }}><label htmlFor={`appeal-${item.event_id}`}>Your statement</label><textarea id={`appeal-${item.event_id}`} rows={3} maxLength={4000} required value={appealDrafts[item.event_id] || ""} onChange={(event) => setAppealDrafts((drafts) => ({ ...drafts, [item.event_id]: event.target.value }))} /><button type="submit" disabled={busy}>Submit appeal</button></form>}
          </article>;
        })}
      </section>
    </MacksieShell>
  );
}
