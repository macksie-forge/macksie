import { useEffect, useState, useCallback } from "react";

const CORE_URL = "http://127.0.0.1:7331";

async function api(path) {
  try {
    const r = await fetch(`${CORE_URL}${path}`);
    if (!r.ok) throw new Error(`HTTP ${r.status}`);
    return await r.json();
  } catch (e) {
    return null;
  }
}

const STATUS_COLORS = { live: "#f5c518", progress: "#e8912d", foretold: "#666" };
const STATUS_LABELS = { live: "LIVE", progress: "IN DEV", foretold: "COMING" };

function StatusDot({ status }) {
  return (
    <span
      style={{
        display: "inline-block",
        width: 8,
        height: 8,
        borderRadius: "50%",
        backgroundColor: STATUS_COLORS[status] || "#666",
        marginRight: 6,
      }}
    />
  );
}

function Brand() {
  return (
    <div style={{ display: "flex", alignItems: "center", gap: 12, marginBottom: 24 }}>
      <svg width={40} height={40} viewBox="0 0 64 64">
        <path d="M32 4 58 12 58 30C58 47 46 57 32 62 18 57 6 47 6 30L6 12Z" fill="#080704" />
        <path d="M32 4 58 12 58 30C58 47 46 57 32 62 18 57 6 47 6 30L6 12Z" fill="none" stroke="#f5c518" strokeWidth="3" />
        <path d="M14 18 22 18 32 32 42 18 50 18 50 48 42 48 42 26 32 40 22 26 22 48 14 48Z" fill="#f5c518" />
      </svg>
      <div>
        <h1 style={{ margin: 0, fontSize: 24, color: "#f5c518" }}>MACKSIE</h1>
        <small style={{ color: "#999", letterSpacing: 2 }}>PERSONAL INTERNET</small>
      </div>
    </div>
  );
}

function NodeCard({ protocol, identity, mesh }) {
  const online = protocol !== null;
  return (
    <div style={{
      background: "#111", border: "1px solid #333", borderRadius: 8,
      padding: 16, marginBottom: 16,
    }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <h2 style={{ margin: 0, fontSize: 16, color: "#f5c518" }}>THE KEEP</h2>
        <span style={{
          padding: "2px 8px", borderRadius: 4, fontSize: 11, fontWeight: 700,
          background: online ? "#1a3a1a" : "#3a1a1a",
          color: online ? "#4caf50" : "#f44",
        }}>
          {online ? "ONLINE" : "OFFLINE"}
        </span>
      </div>
      {online && (
        <div style={{ marginTop: 8, fontSize: 13, color: "#aaa" }}>
          <div><strong style={{ color: "#ddd" }}>{identity?.display_name || "—"}</strong> · {identity?.identity}</div>
          <div>Device: {identity?.node_name} · Protocol v{protocol?.version}</div>
          <div>Message types: {protocol?.message_types?.length || 0}</div>
          {mesh && <div>Mesh peers: {mesh.length}</div>}
        </div>
      )}
      {!online && (
        <p style={{ color: "#888", fontSize: 13, marginTop: 8 }}>
          The Keep is not running. Start it with <code>systemctl --user start macksie-core</code>
        </p>
      )}
    </div>
  );
}

function WardGrid({ wards }) {
  const sorted = [...wards].sort((a, b) => {
    const order = { live: 0, progress: 1, foretold: 2 };
    return (order[a.status] || 9) - (order[b.status] || 9);
  });

  return (
    <div style={{
      display: "grid",
      gridTemplateColumns: "repeat(auto-fill, minmax(200px, 1fr))",
      gap: 10,
    }}>
      {sorted.map((w) => (
        <a
          key={w.ward}
          href={`https://maxwell.macksie.com/${w.ward}/`}
          style={{
            display: "flex", alignItems: "center", padding: "10px 14px",
            background: "#111", border: "1px solid #222", borderRadius: 6,
            textDecoration: "none", color: "#ddd", fontSize: 14,
            transition: "border-color 0.2s",
          }}
          onMouseOver={(e) => e.currentTarget.style.borderColor = "#f5c518"}
          onMouseOut={(e) => e.currentTarget.style.borderColor = "#222"}
        >
          <StatusDot status={w.status} />
          <span style={{ flex: 1 }}>{w.ward.charAt(0).toUpperCase() + w.ward.slice(1)}</span>
          <span style={{ fontSize: 10, color: STATUS_COLORS[w.status], fontWeight: 700 }}>
            {STATUS_LABELS[w.status]}
          </span>
        </a>
      ))}
    </div>
  );
}

function QuickLinks() {
  const links = [
    { label: "Manor", url: "https://maxwell.macksie.com", desc: "Your profile" },
    { label: "Plaza", url: "https://maxwell.macksie.com/plaza/", desc: "Public forum" },
    { label: "Forge", url: "https://git.macksie.com", desc: "Build modules" },
    { label: "Charter", url: "https://maxwell.macksie.com/charter/", desc: "The covenant" },
    { label: "Com", url: "/com", desc: "Private messaging" },
    { label: "Dashboard", url: "/dashboard", desc: "Core admin" },
    { label: "Protocol", url: "https://maxwell.macksie.com/maxi/", desc: "The wire format" },
  ];

  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: 8, marginBottom: 16 }}>
      {links.map((l) => (
        <a
          key={l.label}
          href={l.url}
          style={{
            padding: "8px 14px", background: "#1a1a1a", border: "1px solid #333",
            borderRadius: 6, textDecoration: "none", color: "#f5c518",
            fontSize: 13, fontWeight: 600,
          }}
        >
          {l.label}
          <span style={{ display: "block", fontSize: 10, color: "#888", fontWeight: 400 }}>
            {l.desc}
          </span>
        </a>
      ))}
    </div>
  );
}

function ProtocolBanner() {
  return (
    <div style={{
      background: "linear-gradient(135deg, #1a1500, #0a0a0a)",
      border: "1px solid #f5c51844",
      borderRadius: 8, padding: 16, marginBottom: 16,
      textAlign: "center",
    }}>
      <p style={{ margin: 0, color: "#f5c518", fontSize: 15, fontWeight: 600 }}>
        The Macksie Protocol
      </p>
      <p style={{ margin: "4px 0 0", color: "#999", fontSize: 12, fontStyle: "italic" }}>
        A good virus of free people's data. Always looking for another Macksie server.
      </p>
    </div>
  );
}

export default function LauncherPage() {
  const [protocol, setProtocol] = useState(null);
  const [identity, setIdentity] = useState(null);
  const [announce, setAnnounce] = useState(null);
  const [mesh, setMesh] = useState(null);

  const refresh = useCallback(async () => {
    const [p, id, a, m] = await Promise.all([
      api("/api/v1/protocol/info"),
      api("/api/v1/identity"),
      api("/api/v1/protocol/announce"),
      api("/api/v1/mesh/peers"),
    ]);
    setProtocol(p);
    setIdentity(id);
    setAnnounce(a);
    setMesh(m);
  }, []);

  useEffect(() => {
    document.title = "Macksie — Your Personal Internet";
    refresh();
    const interval = setInterval(refresh, 15000);
    return () => clearInterval(interval);
  }, [refresh]);

  const wards = announce?.payload?.capabilities || [];

  return (
    <main style={{
      minHeight: "100vh",
      background: "#090909",
      color: "#ddd",
      fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif",
      padding: "24px 16px",
      maxWidth: 720,
      margin: "0 auto",
    }}>
      <Brand />
      <ProtocolBanner />
      <NodeCard protocol={protocol} identity={identity} mesh={mesh} />
      <QuickLinks />
      <h2 style={{ fontSize: 14, color: "#888", marginBottom: 10, letterSpacing: 1 }}>
        WARDS ({wards.length})
      </h2>
      {wards.length > 0 ? (
        <WardGrid wards={wards} />
      ) : (
        <p style={{ color: "#666", fontSize: 13 }}>
          {protocol ? "Loading ward capabilities..." : "Connect to the Keep to see your Wards."}
        </p>
      )}
      <footer style={{ marginTop: 32, textAlign: "center", fontSize: 11, color: "#555" }}>
        <p>Macksie Protocol v{protocol?.version || "—"} · {protocol?.message_types?.length || 0} message types</p>
        <p style={{ fontStyle: "italic" }}>The white blood cell of the digital world.</p>
      </footer>
    </main>
  );
}
