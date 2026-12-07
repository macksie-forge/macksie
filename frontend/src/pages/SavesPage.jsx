import { useCallback, useEffect, useState } from "react";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import {
  SAVES_BACKUPS_HEADING, SAVES_CEMU_NOT_FOUND, SAVES_INTRO, SAVES_MULTIPLAYER_HEADING,
  SAVES_PRETENDO_EXPLAINER, SAVES_PRETENDO_SELECTED, SAVES_RESTORE_CONFIRM, SAVES_RESTORED,
  SAVES_SPLIT_SCREEN, SAVES_TITLE, fetchBackups, fetchGames, fetchMultiplayer, fetchStatus,
  localSetup, noSaveWords, restoreSave, selectPretendo, syncNow,
} from "../api/saves";
import "../styles/SavesPage.css";
import XuEmpty from "../components/XuEmpty";

export default function SavesPage() {
  const manor = useManorState();
  const [games, setGames] = useState(null);
  const [statusByGame, setStatusByGame] = useState({});
  const [backupsByGame, setBackupsByGame] = useState({});
  const [multiplayer, setMultiplayer] = useState(null);
  const [failed, setFailed] = useState(false);
  const [note, setNote] = useState(null);
  const [pendingRestore, setPendingRestore] = useState(null);
  const [pretendoDone, setPretendoDone] = useState(false);
  const [cemuDir, setCemuDir] = useState("");

  const refresh = useCallback(async () => {
    try {
      const [gamesView, status, mp] = await Promise.all([fetchGames(), fetchStatus(), fetchMultiplayer()]);
      const backups = {};
      for (const game of gamesView.games) backups[game.id] = (await fetchBackups(game.id)).backups;
      setGames(gamesView.games); setStatusByGame(status.byGame);
      setBackupsByGame(backups); setMultiplayer(mp); setFailed(false);
    } catch { setFailed(true); }
  }, []);

  useEffect(() => { document.title = "Game saves — Macksie"; refresh(); }, [refresh]);

  async function onSyncNow() {
    try { const answer = await syncNow(); if (answer && answer.note) setNote(answer.note); } catch { /* refresh shows the state */ }
    await refresh();
  }

  async function onRestore() {
    if (!pendingRestore) return;
    const { gameId, backupId } = pendingRestore;
    setPendingRestore(null);
    await restoreSave(gameId, backupId);
    setNote(SAVES_RESTORED);
    await refresh();
  }

  async function onSelectPretendo() {
    const view = await selectPretendo();
    setMultiplayer(view); setPretendoDone(true);
  }

  async function onLocalSetup(event) {
    event.preventDefault();
    await localSetup(cemuDir);
    await refresh();
  }

  const online = manor.data.health?.status === "ok";
  const anyCemuMissing = games?.some((g) => statusByGame[g.id] && !statusByGame[g.id].cemuFound);

  return (
    <MacksieShell activeWard="games" className="saves-page" identity={manor.data.identity}
      nodeName={manor.data.identity?.node_name || manor.data.device?.device_name} online={online}
      peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0}
      onRefresh={() => { manor.refresh(); refresh(); }} title={SAVES_TITLE}>
      <header className="saves-heading"><div><span>GAME SAVES</span><h1>{SAVES_TITLE}</h1><p>{SAVES_INTRO}</p></div></header>
      {note && <div className="saves-notice">{note}</div>}
      {failed ? <p>Game saves could not be read just now. Check your connection and try again.</p>
        : games === null ? <p>Reading your game saves…</p>
        : games.map((game) => {
          const status = statusByGame[game.id];
          const backups = backupsByGame[game.id] || [];
          return (
            <section key={game.id} className="saves-card" aria-label={game.name}>
              <h2>{game.name}</h2>
              {game.platform && <p className="saves-platform">{game.platform}</p>}
              <p>{status?.hasSave ? status.words : noSaveWords(game.name)}</p>
              <button type="button" onClick={onSyncNow}>Sync now</button>
              {status && !status.cemuFound && (
                <form className="saves-local-setup" onSubmit={onLocalSetup}>
                  <p>{SAVES_CEMU_NOT_FOUND}</p>
                  <label>Cemu data folder
                    <input value={cemuDir} onChange={(e) => setCemuDir(e.target.value)} placeholder="The folder that holds your Cemu data" />
                    <small>Tell Macksie where Cemu keeps its data on this computer.</small>
                  </label>
                  <button type="submit">Save</button>
                </form>
              )}
              <h3>{SAVES_BACKUPS_HEADING}</h3>
              {backups.length === 0 ? <XuEmpty className="xu-empty--compact" text="No older saves are kept yet." />
                : backups.map((backup) => (
                  <div key={backup.id} className="saves-backup-row">
                    <span>{backup.words}</span>
                    <button type="button" onClick={() => setPendingRestore({ gameId: game.id, backupId: backup.id })}>Put this save back</button>
                  </div>
                ))}
            </section>
          );
        })}
      {pendingRestore && (
        <div className="saves-confirm" role="dialog" aria-label="Put this save back">
          <p>{SAVES_RESTORE_CONFIRM}</p>
          <button type="button" onClick={onRestore}>Put this save back</button>
          <button type="button" onClick={() => setPendingRestore(null)}>Cancel</button>
        </div>
      )}
      {multiplayer && (
        <section className="saves-card" aria-label={SAVES_MULTIPLAYER_HEADING}>
          <h2>{SAVES_MULTIPLAYER_HEADING}</h2>
          <p>{SAVES_SPLIT_SCREEN}</p>
          <p>{SAVES_PRETENDO_EXPLAINER}</p>
          {pretendoDone ? <p>{SAVES_PRETENDO_SELECTED}</p> : <>
            <p>{multiplayer.words}</p>
            {multiplayer.canSelectPretendo && <button type="button" onClick={onSelectPretendo}>Point Cemu at Pretendo</button>}
          </>}
          {anyCemuMissing && <p>{SAVES_CEMU_NOT_FOUND}</p>}
        </section>
      )}
    </MacksieShell>
  );
}
