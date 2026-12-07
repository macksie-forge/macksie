import { useCallback, useEffect, useState } from "react";
import { FiArrowLeft, FiEye, FiFolder, FiShare2, FiXCircle } from "react-icons/fi";
import MacksieShell from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import {
  listSharedWithMe,
  listVaultFiles,
  listVaultShares,
  openSharedFile,
  revokeVaultShare,
  shareVaultFile,
} from "../api/vault";
import "../styles/VaultPage.css";
import XuEmpty from "../components/XuEmpty";

/* The Vault sharing face: share one of your private Vault
 * items with a member by name, see who an item is shared
 * with, take a share back, and open what was shared with
 * you. Every control says what it does in plain words, and
 * the way back to the dashboard is at the top and bottom. */

function downloadOpened(opened) {
  const bytes = Uint8Array.from(atob(opened.content_base64), (ch) => ch.charCodeAt(0));
  const url = URL.createObjectURL(
    new Blob([bytes], { type: opened.content_type || "application/octet-stream" }),
  );
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = opened.file_name || "shared-file";
  anchor.click();
  URL.revokeObjectURL(url);
}

function SharedWithMe({ onNotice }) {
  const [items, setItems] = useState(null);

  const load = useCallback(async () => {
    try {
      const data = await listSharedWithMe();
      setItems(data.items || []);
    } catch (error) {
      onNotice(error.message);
      setItems([]);
    }
  }, [onNotice]);

  useEffect(() => { load(); }, [load]);

  async function open(item) {
    try {
      downloadOpened(await openSharedFile(item.file_id));
    } catch (error) {
      onNotice(error.message);
    }
  }

  return (
    <section className="vault-card">
      <header>
        <span>SHARED WITH YOU</span>
        <h2>Files other members shared with you</h2>
      </header>
      <p>These files stay private. Only you can open them, and the owner can take a share back at any time.</p>
      {!items ? (
        <p>Loading…</p>
      ) : items.length === 0 ? (
        <XuEmpty className="xu-empty--compact" text="Nothing has been shared with you yet." />
      ) : (
        <ul className="vault-list">
          {items.map((item) => (
            <li key={item.share_id} className="vault-row">
              <span>
                <strong>{item.file_name}</strong>
                <small>Shared by {item.shared_by}</small>
              </span>
              <button type="button" onClick={() => open(item)}>
                <FiEye /> Open this file
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function MyFiles({ onNotice }) {
  const [files, setFiles] = useState(null);
  const [names, setNames] = useState({});
  const [shares, setShares] = useState({});

  const load = useCallback(async () => {
    try {
      setFiles(await listVaultFiles());
    } catch (error) {
      onNotice(error.message);
      setFiles([]);
    }
  }, [onNotice]);

  useEffect(() => { load(); }, [load]);

  async function share(file) {
    const recipient = (names[file.file_id] || "").trim();
    if (!recipient) {
      onNotice("Type the name of the member to share with first.");
      return;
    }
    try {
      await shareVaultFile(file.file_id, recipient);
      onNotice(`Shared “${file.file_name}” with ${recipient}.`);
      setNames((current) => ({ ...current, [file.file_id]: "" }));
      showShares(file);
    } catch (error) {
      onNotice(error.message);
    }
  }

  async function showShares(file) {
    try {
      const data = await listVaultShares(file.file_id);
      setShares((current) => ({ ...current, [file.file_id]: data.shares || [] }));
    } catch (error) {
      onNotice(error.message);
    }
  }

  async function revoke(file, share) {
    try {
      await revokeVaultShare(file.file_id, share.share_id);
      onNotice(`Stopped sharing “${file.file_name}” with ${share.recipient}.`);
      showShares(file);
    } catch (error) {
      onNotice(error.message);
    }
  }

  const privateFiles = (files || []).filter((file) => (file.visibility || "private") === "private");

  return (
    <section className="vault-card">
      <header>
        <span>YOUR PRIVATE FILES</span>
        <h2>Share one of your files with a member</h2>
      </header>
      <p>Sharing gives one named member their own key to one file. The file stays private — it is never published, and nobody else can open it.</p>
      {!files ? (
        <p>Loading…</p>
      ) : privateFiles.length === 0 ? (
        <XuEmpty className="xu-empty--compact" text="You have no private files in the Vault yet. Add one from the dashboard first." />
      ) : (
        <ul className="vault-list">
          {privateFiles.map((file) => (
            <li key={file.file_id} className="vault-file">
              <div className="vault-row">
                <span>
                  <strong>{file.file_name}</strong>
                  <small>Private file</small>
                </span>
                <button type="button" onClick={() => showShares(file)}>
                  See who this is shared with
                </button>
              </div>
              <div className="vault-share-form">
                <label>
                  Member name
                  <input
                    type="text"
                    value={names[file.file_id] || ""}
                    onChange={(event) =>
                      setNames((current) => ({ ...current, [file.file_id]: event.target.value }))
                    }
                    placeholder="Type the member's name"
                  />
                </label>
                <button type="button" onClick={() => share(file)}>
                  <FiShare2 /> Share this file
                </button>
              </div>
              {shares[file.file_id] && (
                shares[file.file_id].length === 0 ? (
                  <p className="vault-none">This file is not shared with anyone.</p>
                ) : (
                  <ul className="vault-list">
                    {shares[file.file_id].map((share) => (
                      <li key={share.share_id} className="vault-row">
                        <span>
                          <strong>{share.recipient}</strong>
                          <small>Can open this file</small>
                        </span>
                        <button type="button" onClick={() => revoke(file, share)}>
                          <FiXCircle /> Stop sharing
                        </button>
                      </li>
                    ))}
                  </ul>
                )
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export default function VaultPage() {
  const manor = useManorState();
  useEffect(() => { document.title = "Vault sharing — Macksie"; }, []);
  const online = manor.data.health?.status === "ok";
  const [notice, setNotice] = useState("");
  const onNotice = useCallback((message) => setNotice(message), []);

  return (
    <MacksieShell
      activeWard="vault"
      className="vault-page"
      identity={manor.data.identity}
      nodeName={manor.data.identity?.node_name || manor.data.device?.device_name}
      online={online}
      peerCount={Array.isArray(manor.data.mesh) ? manor.data.mesh.length : 0}
      onRefresh={manor.refresh}
      title="Vault sharing"
    >
      <div className="vault-heading">
        <div>
          <span>VAULT · EXACT SHARING</span>
          <h1>Share a private file with one member</h1>
          <p>
            Pick a file, name the member, and they get their own key to that file only.
            You can see every share and take any of them back.
          </p>
        </div>
        <FiFolder />
      </div>

      <p>
        <a className="vault-back" href="/dashboard">
          <FiArrowLeft /> Back to the dashboard
        </a>
      </p>

      {notice && <p className="vault-notice" role="status">{notice}</p>}

      <MyFiles onNotice={onNotice} />
      <SharedWithMe onNotice={onNotice} />

      <p>
        <a className="vault-back" href="/dashboard">
          <FiArrowLeft /> Back to the dashboard
        </a>
      </p>
    </MacksieShell>
  );
}
