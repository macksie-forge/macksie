import { useEffect, useState, useCallback, useRef } from "react";
import "../styles/DashboardPage.css";
import XuEmpty from "../components/XuEmpty";

const API = "/api/v1";

async function apiFetch(path, options = {}) {
  const response = await fetch(path, options);
  const text = await response.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    throw new Error(`Invalid response from ${path}`);
  }
  if (!response.ok) {
    throw new Error(data?.error || `Request failed: ${response.status}`);
  }
  return data;
}

function formatBytes(size) {
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / (1024 * 1024)).toFixed(1)} MB`;
}

function Brand() {
  return (
    <a className="dash-brand" href="/" aria-label="Macksie home">
      <span className="dash-brand-mark">M</span>
      <span>
        <strong>MACKSIE</strong>
        <small>PERSONAL COMPUTER</small>
      </span>
    </a>
  );
}

function Card({ title, count, wide, children, stat })  {
  return (
    <section className={`dash-card${wide ? " wide" : ""}${stat ? " stat" : ""}`}>
      <h2>{title}{count != null && <span className="dash-count">{count}</span>}</h2>
      {children}
    </section>
  );
}

function readAsBase64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result.split(",")[1] ?? "");
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

function toLocal(epochSeconds) {
  return new Date(epochSeconds * 1000).toLocaleString();
}

function toTime(epochSeconds) {
  return new Date(epochSeconds * 1000).toLocaleTimeString();
}

export default function DashboardPage() {
  const [health, setHealth] = useState(null);
  const [identity, setIdentity] = useState(null);
  const [device, setDevice] = useState(null);
  const [network, setNetwork] = useState(null);
  const [trusted, setTrusted] = useState(null);
  const [messages, setMessages] = useState(null);
  const [files, setFiles] = useState(null);
  const [ballots, setBallots] = useState(null);
  const [comKeys, setComKeys] = useState(null);
  const [errors, setErrors] = useState({});

  const [pairing, setPairing] = useState(null);
  const [pairingLoading, setPairingLoading] = useState(false);
  const [pairingError, setPairingError] = useState(null);

  const [uploadFile, setUploadFile] = useState(null);
  const [uploadPublic, setUploadPublic] = useState(false);
  const [uploadStatus, setUploadStatus] = useState(null);
  const fileInputRef = useRef(null);

  const fetchAll = useCallback(async () => {
    const newErrors = {};
    let h, id, dv, nw, tr, ms, fi, bl;

    try { h = await apiFetch(`${API}/health`); } catch (e) { newErrors.health = e.message; }
    try { id = await apiFetch(`${API}/identity`); } catch (e) { newErrors.identity = e.message; }
    try { dv = await apiFetch(`${API}/device`); } catch (e) { newErrors.device = e.message; }
    try { nw = await apiFetch(`${API}/network`); } catch (e) { newErrors.network = e.message; }
    try { tr = await apiFetch(`${API}/trusted-devices`); } catch (e) { newErrors.trusted = e.message; }
    try { ms = await apiFetch(`${API}/messages`); } catch (e) { newErrors.messages = e.message; }
    try { fi = await apiFetch(`${API}/files`); } catch (e) { newErrors.files = e.message; }
    try { bl = await apiFetch(`${API}/governance/ballots`); } catch (e) { newErrors.ballots = e.message; }
    try { newErrors.comKeys = null; const ck = await apiFetch(`${API}/com/key`); if (ck) setComKeys(ck); } catch (e) { newErrors.comKeys = e.message; }

    if (h) setHealth(h);
    if (id) setIdentity(id);
    if (dv) setDevice(dv);
    if (nw) setNetwork(nw);
    if (tr) setTrusted(tr);
    if (ms) setMessages(ms);
    if (fi) setFiles(fi);
    if (bl) setBallots(bl);
    setErrors(newErrors);
  }, []);

  useEffect(() => {
    fetchAll();
    const interval = setInterval(fetchAll, 10000);
    return () => clearInterval(interval);
  }, [fetchAll]);

  useEffect(() => {
    document.title = "Macksie Dashboard — Core Status";
  }, []);

  async function startPairing() {
    setPairingLoading(true);
    setPairingError(null);
    try {
      const result = await apiFetch(`${API}/pairing/start`, { method: "POST" });
      setPairing(result);
    } catch (e) {
      setPairingError(e.message);
    } finally {
      setPairingLoading(false);
    }
  }

  async function handleUpload() {
    if (!uploadFile) return;
    setUploadStatus("Uploading…");
    try {
      const contentBase64 = await readAsBase64(uploadFile);
      await apiFetch(`${API}/files`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          file_name: uploadFile.name,
          content_type: uploadFile.type || "application/octet-stream",
          visibility: uploadPublic ? "public" : "private",
          content_base64: contentBase64,
        }),
      });
      setUploadStatus("Uploaded");
      setUploadFile(null);
      fileInputRef.current.value = "";
      fetchAll();
    } catch (e) {
      setUploadStatus(`Failed: ${e.message}`);
    }
  }

  const online = health?.status === "ok";

  return (
    <main className="dash-page">
      <header className="dash-header">
        <Brand />
        <nav aria-label="Dashboard navigation">
          <a href="/">Home</a>
          <a href="/com">Com</a>
          <a href="/pic">Pic</a>
          <a href="/files">Files</a>
          <a href="/vote">Vote</a>
          <a href="/charter">Charter</a>
          <a href="/git">Git</a>
        </nav>
        <span className={`dash-status${health && !online ? " error" : ""}`}>
          {health === null ? "…" : online ? "CORE ONLINE" : "CORE ERROR"}
        </span>
      </header>

      <div className="dash-main">
        <h1>Dashboard <span>Core status &amp; live data</span></h1>

        <div className="dash-grid">
          <Card title="Health" stat>
            {errors.health ? (
              <div className="dash-error">{errors.health}</div>
            ) : !health ? (
              <div className="dash-loader">Loading…</div>
            ) : (
              <dl className="dash-kv">
                <dt>Status</dt><dd>{health.status}</dd>
                <dt>Service</dt><dd>{health.service}</dd>
                <dt>Version</dt><dd>{health.version}</dd>
              </dl>
            )}
          </Card>

          <Card title="Identity" stat>
            {errors.identity ? (
              <div className="dash-error">{errors.identity}</div>
            ) : !identity ? (
              <div className="dash-loader">Loading…</div>
            ) : (
              <dl className="dash-kv">
                <dt>Address</dt><dd>{identity.identity}</dd>
                <dt>Name</dt><dd>{identity.display_name}</dd>
                <dt>Node</dt><dd>{identity.node_name}</dd>
              </dl>
            )}
          </Card>

          <Card title="Device" stat>
            {errors.device ? (
              <div className="dash-error">{errors.device}</div>
            ) : !device ? (
              <div className="dash-loader">Loading…</div>
            ) : (
              <dl className="dash-kv">
                <dt>Name</dt><dd>{device.device_name}</dd>
                <dt>Type</dt><dd>{device.device_type}</dd>
                <dt>ID</dt><dd>{device.device_id}</dd>
              </dl>
            )}
          </Card>

          <Card title="Network" stat>
            {errors.network ? (
              <div className="dash-error">{errors.network}</div>
            ) : !network ? (
              <div className="dash-loader">Loading…</div>
            ) : (
              <dl className="dash-kv">
                <dt>Local URL</dt><dd>{network.local_url}</dd>
                <dt>LAN</dt><dd>{network.lan_enabled ? network.lan_url || "Enabled" : "Disabled"}</dd>
                <dt>LAN Port</dt><dd>{network.lan_port}</dd>
              </dl>
            )}
          </Card>

          <Card title="Pair a Device" wide>
            <p>Create a five-minute code for a new Macksie device.</p>
            <div className="dash-card-actions">
              <button className="dash-btn" onClick={startPairing} disabled={pairingLoading}>
                {pairingLoading ? "Starting…" : "Start Pairing"}
              </button>
            </div>
            {pairingError && <div className="dash-error">{pairingError}</div>}
            {pairing && (
              <div className="dash-pairing-box">
                <div className="dash-pairing-code">{pairing.code}</div>
                <div className="dash-pairing-expiry">
                  Expires at {toTime(pairing.expires_at_unix)}
                  {pairing.one_time ? " · One-time use" : ""}
                </div>
              </div>
            )}
          </Card>

          <Card title="Trusted Devices" count={trusted?.length}>
            {errors.trusted ? (
              <div className="dash-error">{errors.trusted}</div>
            ) : !trusted ? (
              <div className="dash-loader">Loading…</div>
            ) : trusted.length === 0 ? (
              <XuEmpty className="xu-empty--compact" text="No trusted devices yet." />
            ) : (
              trusted.map((d) => (
                <div className="dash-item" key={d.device_id}>
                  <strong>{d.device_name}</strong>
                  <div className="dash-item-meta">
                    {d.device_type} · {d.device_id} · {d.identity}
                  </div>
                </div>
              ))
            )}
          </Card>

          <Card title="Messages" count={messages?.length}>
            {errors.messages ? (
              <div className="dash-error">{errors.messages}</div>
            ) : !messages ? (
              <div className="dash-loader">Loading…</div>
            ) : messages.length === 0 ? (
              <XuEmpty className="xu-empty--compact" text="No messages yet." />
            ) : (
              [...messages].reverse().map((m) => (
                <div className="dash-item" key={m.message_id}>
                  <strong>{m.body}</strong>
                  <div className="dash-item-meta">
                    {m.identity} · {toLocal(m.accepted_at_unix)}
                  </div>
                </div>
              ))
            )}
          </Card>

          <Card title="Vault" count={files?.length} wide>
            <p>Files stored on this computer, reachable from your paired devices.</p>
            <p>
              <a className="dash-file-link" href="/vault-sharing">
                Share a private file with a member, or open what was shared with you
              </a>
            </p>
            <div className="dash-file-upload">
              <label className="dash-file-label">
                {uploadFile ? uploadFile.name : "Choose File"}
                <input
                  type="file"
                  ref={fileInputRef}
                  onChange={(e) => setUploadFile(e.target.files[0] || null)}
                />
              </label>
              <label style={{ color: "#5C6862", fontSize: "0.8rem", display: "flex", gap: 6, alignItems: "center" }}>
                <input
                  type="checkbox"
                  checked={uploadPublic}
                  onChange={(e) => setUploadPublic(e.target.checked)}
                />
                Public
              </label>
              <button className="dash-btn" onClick={handleUpload} disabled={!uploadFile}>
                Upload
              </button>
              {uploadStatus && <span className="dash-upload-status">{uploadStatus}</span>}
            </div>
            {errors.files ? (
              <div className="dash-error">{errors.files}</div>
            ) : !files ? (
              <div className="dash-loader">Loading…</div>
            ) : files.length === 0 ? (
              <XuEmpty className="xu-empty--compact" text="No files yet." />
            ) : (
              [...files].reverse().map((f) => (
                <div className="dash-item" key={f.file_id}>
                  <a className="dash-file-link" href={`${API}/files/${f.file_id}/content`}>
                    {f.file_name}
                  </a>
                  <div className="dash-item-meta">
                    {formatBytes(f.size_bytes)} · {f.visibility || "private"} · {toLocal(f.uploaded_at_unix)}
                  </div>
                </div>
              ))
            )}
          </Card>

          <Card title="E2EE Com" count={comKeys?.length} wide>
            {errors.comKeys ? (
              <div className="dash-error">{errors.comKeys}</div>
            ) : !comKeys ? (
              <div className="dash-loader">Loading…</div>
            ) : comKeys.length === 0 ? (
              <XuEmpty className="xu-empty--compact" text="No exchange keys published yet." />
            ) : (
              [...comKeys].reverse().map((k) => (
                <div className="dash-item" key={k.publication_id}>
                  <strong>{k.identity}</strong>
                  <div className="dash-item-meta">
                    {[k.device_name, k.device_id, k.published_at_unix ? `published ${toLocal(k.published_at_unix)}` : ""].filter(Boolean).join(" · ")}
                  </div>
                </div>
              ))
            )}
            <div className="dash-card-actions">
              <button
                className="dash-btn"
                onClick={async () => {
                  try {
                    await apiFetch(`${API}/com/key`, {
                      method: "POST",
                      headers: { "Content-Type": "application/json" },
                      body: JSON.stringify({
                        identity: identity?.identity || "",
                        exchange_public_key_base64: "",  // server fills this
                        device_id: device?.device_id || "",
                        device_name: device?.device_name || "",
                      }),
                    });
                    fetchAll();
                  } catch (e) {
                    alert(`Publish failed: ${e.message}`);
                  }
                }}
              >
                Publish Key
              </button>
            </div>
          </Card>

          <Card title="Governance" count={ballots?.length} wide>
            <p>Votes, proposals, and moderation actions on this computer.</p>
            {errors.ballots ? (
              <div className="dash-error">{errors.ballots}</div>
            ) : !ballots ? (
              <div className="dash-loader">Loading…</div>
            ) : ballots.length === 0 ? (
              <XuEmpty className="xu-empty--compact" text="No ballots yet." />
            ) : (
              [...ballots].reverse().map((b) => (
                <div className="dash-item" key={b.ballot_id}>
                  <strong>{b.title}</strong>
                  <div className="dash-item-meta">
                    {b.choices.length} choices · {b.status} · {toLocal(b.created_at_unix)}
                  </div>
                </div>
              ))
            )}
          </Card>
        </div>
      </div>

      <footer className="dash-footer">
        Macksie Core Dashboard
      </footer>
    </main>
  );
}
