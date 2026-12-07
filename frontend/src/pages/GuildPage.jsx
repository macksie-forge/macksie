import { useCallback, useEffect, useState } from "react";
import { FiBriefcase, FiCheck, FiChevronRight, FiClock, FiPlus, FiShield, FiUserPlus, FiUsers } from "react-icons/fi";
import { coreRequest } from "../api/coreClient";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import "../styles/GuildPage.css";
import { XuMark } from "../components/XuEmpty";

function Empty({ title, text }) { return <div className="guild-empty"><XuMark /><strong>{title}</strong><p>{text}</p></div>; }

export default function GuildPage() {
  const manor = useManorState();
  const [guilds, setGuilds] = useState(null);
  const [guildId, setGuildId] = useState(null);
  const [members, setMembers] = useState(null);
  const [tasks, setTasks] = useState(null);
  const [dialog, setDialog] = useState(null);
  const [draft, setDraft] = useState({ name: "", purpose: "", identity: "", role: "member", title: "", detail: "", assignee_identity: "" });
  const [notice, setNotice] = useState(null);
  const [busy, setBusy] = useState(false);

  const refreshGuilds = useCallback(async () => {
    try { const next = await coreRequest("/api/v1/guilds"); setGuilds(next); setGuildId((current) => current || next[0]?.guild_id || null); }
    catch (error) { setGuilds(null); setNotice({ kind: "error", text: error.message }); }
  }, []);

  const refreshGuild = useCallback(async (selected) => {
    if (!selected) { setMembers([]); setTasks([]); return; }
    const [memberResult, taskResult] = await Promise.allSettled([
      coreRequest(`/api/v1/guilds/${encodeURIComponent(selected)}/members`),
      coreRequest(`/api/v1/guilds/${encodeURIComponent(selected)}/tasks`),
    ]);
    setMembers(memberResult.status === "fulfilled" ? memberResult.value : null);
    setTasks(taskResult.status === "fulfilled" ? taskResult.value : null);
    if (memberResult.status === "rejected" || taskResult.status === "rejected") setNotice({ kind: "error", text: "Some Guild state could not be read." });
  }, []);

  useEffect(() => { document.title = "Guild — Macksie"; refreshGuilds(); }, [refreshGuilds]);
  useEffect(() => { refreshGuild(guildId); }, [guildId, refreshGuild]);

  async function submit(event) {
    event.preventDefault();
    setBusy(true);
    setNotice(null);
    try {
      if (dialog === "guild") {
        const created = await coreRequest("/api/v1/guilds", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ name: draft.name, purpose: draft.purpose }) });
        setGuildId(created.guild_id);
        await refreshGuilds();
      } else if (dialog === "member") {
        await coreRequest(`/api/v1/guilds/${encodeURIComponent(guildId)}/members`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ identity: draft.identity, role: draft.role }) });
        await refreshGuild(guildId);
      } else if (dialog === "task") {
        await coreRequest(`/api/v1/guilds/${encodeURIComponent(guildId)}/tasks`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ title: draft.title, detail: draft.detail, assignee_identity: draft.assignee_identity.trim() || null }) });
        await refreshGuild(guildId);
      }
      setDialog(null);
      setDraft({ name: "", purpose: "", identity: "", role: "member", title: "", detail: "", assignee_identity: "" });
      setNotice({ kind: "ok", text: "Signed Guild record stored locally." });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  async function advanceTask(task) {
    const next = task.state === "open" ? "in_progress" : task.state === "in_progress" ? "complete" : "open";
    setBusy(true);
    try {
      await coreRequest(`/api/v1/guilds/tasks/${encodeURIComponent(task.task_id)}/state`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ state: next }) });
      await refreshGuild(guildId);
      setNotice({ kind: "ok", text: `Task is now ${next.replace("_", " ")}.` });
    } catch (error) { setNotice({ kind: "error", text: error.message }); }
    finally { setBusy(false); }
  }

  const active = guilds?.find((guild) => guild.guild_id === guildId);
  const online = manor.data.health?.status === "ok";
  const complete = tasks?.filter((task) => task.state === "complete").length || 0;

  return (
    <MacksieShell activeWard="guild" className="guild-page" identity={manor.data.identity} nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online} peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0} onRefresh={() => { manor.refresh(); refreshGuilds(); refreshGuild(guildId); }} title="Guild">
      <header className="guild-heading"><div><span>GROUPS · COLLABORATE · ACHIEVE</span><h1>{active?.name || "Guild"}</h1><p>{active?.purpose || "Create a signed local workspace for people and shared work."}</p></div><button type="button" onClick={() => setDialog("guild")}><FiPlus />New Guild</button></header>
      {notice && <div className={`guild-notice ${notice.kind}`}>{notice.kind === "ok" ? <FiCheck /> : <FiShield />}{notice.text}</div>}
      {dialog && <form className="guild-dialog" onSubmit={submit}><header><strong>{dialog === "guild" ? "Create Guild" : dialog === "member" ? "Add scoped member" : "Create task"}</strong><button type="button" onClick={() => setDialog(null)}>Cancel</button></header>{dialog === "guild" && <><label>Name<input required maxLength={128} value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} /></label><label>Purpose<textarea required maxLength={8192} rows={4} value={draft.purpose} onChange={(event) => setDraft({ ...draft, purpose: event.target.value })} /></label></>}{dialog === "member" && <><label>Identity<input required placeholder="person.macksie.com" value={draft.identity} onChange={(event) => setDraft({ ...draft, identity: event.target.value })} /></label><label>Role<select value={draft.role} onChange={(event) => setDraft({ ...draft, role: event.target.value })}><option value="member">Member</option><option value="steward">Steward</option></select></label></>}{dialog === "task" && <><label>Task title<input required maxLength={128} value={draft.title} onChange={(event) => setDraft({ ...draft, title: event.target.value })} /></label><label>Detail<textarea rows={4} maxLength={8192} value={draft.detail} onChange={(event) => setDraft({ ...draft, detail: event.target.value })} /></label><label>Assignee identity, optional<input value={draft.assignee_identity} onChange={(event) => setDraft({ ...draft, assignee_identity: event.target.value })} /></label></>}<footer><span><FiShield />Role labels stay inside this Guild; Kin grants remain separate authority.</span><button type="submit" disabled={busy}>{busy ? "Signing…" : "Sign and store"}</button></footer></form>}
      <div className="guild-layout">
        <aside className="guild-list"><header><strong>My Guilds</strong><small>{Array.isArray(guilds) ? guilds.length : "Unknown"}</small></header>{guilds?.length ? guilds.map((guild) => <button type="button" className={guildId === guild.guild_id ? "active" : ""} onClick={() => setGuildId(guild.guild_id)} key={guild.guild_id}><FiBriefcase /><div><strong>{guild.name}</strong><small>{guild.founder_identity}</small></div><FiChevronRight /></button>) : <Empty title={Array.isArray(guilds) ? "No Guilds yet" : "Guild state unavailable"} text={Array.isArray(guilds) ? "Create the first owner-controlled workspace." : "Reconnect Core to read Guild state."} />}</aside>
        <main className="guild-work"><header><div><small>SHARED TASKS</small><h2>{active ? `${complete}/${tasks?.length || 0} complete` : "No workspace selected"}</h2></div><button type="button" disabled={!active} onClick={() => setDialog("task")}><FiPlus />Task</button></header>{tasks?.length ? <div className="guild-task-grid">{tasks.map((task) => <article className={`state-${task.state}`} key={task.task_id}><header><span>{task.state.replace("_", " ")}</span><small>{task.signature.slice(0, 9)}…</small></header><h3>{task.title}</h3><p>{task.detail || "No additional detail."}</p><footer><span><FiUsers />{task.assignee_identity || "Unassigned"}</span><button type="button" disabled={busy} onClick={() => advanceTask(task)}>{task.state === "complete" ? "Reopen" : task.state === "open" ? "Start" : "Complete"}</button></footer></article>)}</div> : <Empty title={Array.isArray(tasks) ? "No tasks yet" : "Tasks unavailable"} text={active ? "Create a signed task for this Guild." : "Choose or create a Guild."} />}</main>
        <aside className="guild-members"><header><strong><FiUsers />Members</strong><button type="button" disabled={!active} onClick={() => setDialog("member")}><FiUserPlus /></button></header>{members?.map((member) => <article key={member.membership_id}><span>{member.identity.slice(0, 1).toUpperCase()}</span><div><strong>{member.identity}</strong><small>{member.role} · signed</small></div></article>)}<div className="guild-role-boundary"><FiShield /><strong>Scoped means scoped</strong><p>A Guild role is signed collaboration metadata. It never grants global account, Core, Vault, or recovery power.</p></div><div className="guild-progress"><FiClock /><div><span>Task progress</span><strong>{tasks?.length ? Math.round((complete / tasks.length) * 100) : 0}%</strong></div></div></aside>
      </div>
    </MacksieShell>
  );
}
