import { useEffect } from "react";
import { FiAlertTriangle, FiCheckCircle, FiClock, FiDatabase, FiHardDrive, FiRadio, FiShield } from "react-icons/fi";
import MacksieShell, { WardIcon } from "../components/MacksieShell";
import { useManorState } from "../hooks/useManorState";
import { STATUS_LABEL } from "../data/wards";
import { WARD_EXPLAINERS } from "../data/wardExplainers";
import "../styles/WardPage.css";

const CONTRACTS = {
  vault: {
    eyebrow: "FILES · OWNERSHIP · EXACT SHARING",
    summary: "Files held by this Core. Storage, content access, and recovery remain separate permissions.",
    facts: (data) => [
      ["Stored objects", Array.isArray(data.files) ? data.files.length : "Unknown"],
      ["Private by default", "Yes"],
      ["Content grants", "Exact resource only"],
    ],
    available: ["Local file inventory", "Private/public upload", "Authenticated local download"],
    missing: ["General per-file Kin grant editor", "Encrypted-at-rest Vault object keys", "Portable selective export UI"],
    action: ["Open working Vault", "/dashboard"],
  },
  sanctuary: {
    eyebrow: "CONTINUITY · BACKUP · RECOVERY",
    summary: "Continuity evidence for this identity without treating a storage peer as a content reader.",
    facts: (data) => [
      ["Known sibling Cores", data.sanctuary?.sibling_count ?? "Unknown"],
      ["Continuity ledger", "Implemented"],
      ["Recovery authority", "Separate grant"],
    ],
    available: ["Signed continuity events", "Tombstones and repair", "Sibling sync status"],
    missing: ["Multi-host recovery ceremony UI", "Scheduled encrypted export", "Restore rehearsal dashboard"],
  },
  beacon: {
    eyebrow: "LOCAL NETWORK · DISCOVERY · SYNC",
    summary: "The visible edge of the local mesh: peers are observations, not automatic trust.",
    facts: (data) => [
      ["Discovered peers", Array.isArray(data.mesh) ? data.mesh.length : "Unknown"],
      ["Trusted devices", Array.isArray(data.trustedDevices) ? data.trustedDevices.length : "Unknown"],
      ["LAN gateway", data.network?.lan_enabled ? "Enabled" : data.network ? "Disabled" : "Unknown"],
    ],
    available: ["UDP peer discovery", "Signed announcements", "Mesh relay with bounded TTL"],
    missing: ["Topology canvas", "Peer trust ceremony in this surface", "Cross-host runtime proof"],
  },
  sentinel: {
    eyebrow: "SECURITY · HEALTH · HONEST EVIDENCE",
    summary: "Security posture without a false green badge. Unknown and unresolved findings stay visible.",
    facts: (data, errors) => [
      ["Core health", data.health?.status === "ok" ? "Responding" : "Unavailable"],
      ["State permissions", "Startup repair enabled"],
      ["Checks unavailable", Object.keys(errors).length],
    ],
    available: ["Owner-only state repair", "Signed security ledger", "Bearer-authenticated local mutations"],
    missing: ["Independent security review", "Hardware-bound key guarantee on every platform", "Operator-facing audit and incident workflow"],
    action: ["Read security evidence", "/dashboard"],
  },
  chronicle: {
    eyebrow: "HISTORY · MEMORY · PORTABILITY",
    summary: "A signed history can preserve provenance without turning a person’s life into a public feed.",
    facts: (data) => [
      ["Continuity events", "Signed"],
      ["Relationship records", Array.isArray(data.relationships) ? data.relationships.length : "Unknown"],
      ["Portable archive", "Partial"],
    ],
    available: ["Signed continuity history", "No-resurrection tombstones", "Encrypted backup export primitives"],
    missing: ["Personal timeline editor", "Selective memory publication", "Full portable Chronicle archive"],
  },
  harp: {
    eyebrow: "MUSIC · COLLECTION · PUBLISHING",
    summary: "A local music world whose creator and provenance records are signed.",
    facts: () => [["Track model", "Signed"], ["Queue", "Local"], ["Streaming UI", "Not connected"]],
    available: ["Signed track metadata", "Persistent local catalog", "Bounded radio queue"],
    missing: ["Audio upload and playback surface", "Kin audience controls", "Creator publishing workflow"],
  },
  ivy: {
    eyebrow: "SHORT VIDEO · SHARE · DISCOVER",
    summary: "Short video without an opaque global recommendation machine.",
    facts: () => [["Publishing", "Not connected"], ["Audience", "Must be explicit"], ["Feed ranking", "Not implemented"]],
    available: ["Ward route and shared identity shell"],
    missing: ["Video ingest", "Local-first feed", "Explicit audience and moderation controls"],
  },
  treasury: {
    eyebrow: "VALUE · WALLET · PAYMENTS",
    summary: "Noncustodial value tools must never derive money keys from identity keys.",
    facts: () => [["Custody", "None"], ["Wallet", "Not implemented"], ["Identity key reuse", "Forbidden"]],
    available: ["Signed value-split model"],
    missing: ["Independent wallet key ceremony", "Transaction engine", "Recovery and payment UI"],
  },
  patronage: {
    eyebrow: "SUPPORT · MEMBERSHIP · CAMPAIGNS",
    summary: "Direct support relationships built on explicit terms and portable identity.",
    facts: () => [["Campaigns", "Not implemented"], ["Payments", "Not connected"], ["Terms", "Must be signed"]],
    available: ["Ward route and shared identity shell"],
    missing: ["Campaign records", "Membership grants", "Independent payment integration"],
  },
  faire: {
    eyebrow: "MARKET · EXCHANGE · PEOPLE",
    summary: "Person-to-person exchange without a central marketplace owning the relationship.",
    facts: () => [["Listings", "Not implemented"], ["Escrow", "None"], ["Reputation", "Must be contextual"]],
    available: ["Ward route and shared identity shell"],
    missing: ["Signed listings", "Offers and fulfillment", "Dispute connection to Court"],
  },
  melee: {
    eyebrow: "GAMES · ARCADE · COMPETITION",
    summary: "Local game sessions and competition with signed, replay-resistant announcements.",
    facts: () => [["Session model", "Signed"], ["Discovery", "Implemented"], ["Arcade UI", "Not connected"]],
    available: ["Signed session announcements", "Expiry filtering", "Replay rejection"],
    missing: ["Game launcher", "Score evidence", "Tournament surface"],
  },
};

function EvidenceIcon({ ward }) {
  if (ward === "sentinel") return <FiShield />;
  if (ward === "beacon") return <FiRadio />;
  if (ward === "vault" || ward === "sanctuary") return <FiHardDrive />;
  return <FiDatabase />;
}

export default function WardPage({ ward }) {
  const { data, errors, refresh } = useManorState();
  const contract = CONTRACTS[ward.slug];
  const explainer = WARD_EXPLAINERS[ward.slug];
  const online = data.health?.status === "ok";
  const facts = contract ? contract.facts(data, errors) : [];

  useEffect(() => { document.title = `${ward.name} — Macksie`; }, [ward.name]);

  return (
    <MacksieShell activeWard={ward.slug} className={`ward-page ward-${ward.slug}`} identity={data.identity} nodeName={data.identity?.node_name || data.device?.device_name} online={online} peerCount={Array.isArray(data.mesh) ? data.mesh.length : 0} onRefresh={refresh} title={ward.name}>
      <header className="ward-heading">
        <div className="ward-heading-mark"><WardIcon ward={ward.slug} /></div>
        <div><span>{contract ? contract.eyebrow : "PRODUCT · ARCHITECTURE"}</span><h1>{ward.name}</h1><p>{ward.tagline}</p></div>
        <small className={`ward-state state-${ward.status}`}>{ward.status === "live" ? <FiCheckCircle /> : <FiClock />}{STATUS_LABEL[ward.status]}</small>
      </header>

      {!online && !explainer && <div className="ward-offline"><FiAlertTriangle />Local Core unavailable. Cached product boundaries remain visible; live counts are unknown.</div>}

      {explainer ? (
        <section className="ward-explainer">
          <h2>What it will be</h2>
          <p>{explainer.whatItWillBe}</p>
          <h2>Why it exists</h2>
          <p>{explainer.whyItExists}</p>
          <h2>What you can do now</h2>
          <p>{explainer.whatYouCanDoNow}</p>
        </section>
      ) : (
        <section className="ward-evidence" aria-label={`${ward.name} evidence`}>
          <header><EvidenceIcon ward={ward.slug} /><div><small>VERIFIED LOCAL VIEW</small><h2>What exists now</h2></div></header>
          <div className="ward-facts">{facts.map(([label, value]) => <dl key={label}><dt>{label}</dt><dd>{value}</dd></dl>)}</div>
        </section>
      )}

      {contract && (
        <>
          <div className="ward-columns">
            <section><header><FiCheckCircle />Available foundation</header><ul>{contract.available.map((item) => <li key={item}>{item}</li>)}</ul></section>
            <section className="ward-missing"><header><FiClock />Not complete yet</header><ul>{contract.missing.map((item) => <li key={item}>{item}</li>)}</ul></section>
          </div>

          <footer className="ward-boundary">
            <div><strong>Truth boundary</strong><p>This surface reports implemented primitives separately from the unfinished product workflow. “In development” and “foretold” never mean live.</p></div>
            {contract.action && <a href={contract.action[1]}>{contract.action[0]} →</a>}
          </footer>
        </>
      )}
    </MacksieShell>
  );
}
