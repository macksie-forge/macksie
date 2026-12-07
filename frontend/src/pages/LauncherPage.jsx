import { useEffect, useState } from "react";
import {
  FiActivity, FiBell, FiChevronDown, FiChevronRight, FiChevronUp,
  FiFolder, FiGrid, FiHeart, FiMessageCircle, FiPlus, FiRadio, FiSettings,
  FiShield, FiUsers, FiWifi, FiX,
} from "react-icons/fi";
import MacksieShell, { SmileyMark } from "../components/MacksieShell";
import { MANOR_WIDGETS, useManorLayout } from "../hooks/useManorLayout";
import { useManorState } from "../hooks/useManorState";
import "../styles/LauncherPage.css";

function relativeTime(epochSeconds) {
  if (!epochSeconds) return "now";
  const elapsed = Math.max(0, Math.floor(Date.now() / 1000) - epochSeconds);
  if (elapsed < 60) return "now";
  if (elapsed < 3600) return `${Math.floor(elapsed / 60)}m`;
  if (elapsed < 86400) return `${Math.floor(elapsed / 3600)}h`;
  return `${Math.floor(elapsed / 86400)}d`;
}

const WIDGET_NAMES = {
  activity: "Activity", network: "Beacon", sentinel: "Sentinel", com: "Com",
  chronicle: "Backups", vault: "Vault", kin: "Kin",
};

function WidgetFrame({ id, customizing, onMove, onHide, children }) {
  return (
    <div className={`manor-widget widget-${id}`}>
      {customizing && (
        <div className="widget-controls" aria-label={`${WIDGET_NAMES[id]} layout controls`}>
          <span>{WIDGET_NAMES[id]}</span>
          <button type="button" onClick={() => onMove(id, -1)} aria-label={`Move ${WIDGET_NAMES[id]} earlier`}><FiChevronUp /></button>
          <button type="button" onClick={() => onMove(id, 1)} aria-label={`Move ${WIDGET_NAMES[id]} later`}><FiChevronDown /></button>
          <button type="button" onClick={() => onHide(id)} aria-label={`Hide ${WIDGET_NAMES[id]}`}><FiX /></button>
        </div>
      )}
      {children}
    </div>
  );
}

function NetworkCard({ online, identity, mesh }) {
  const peers = Array.isArray(mesh) ? mesh.slice(0, 5) : [];
  return (
    <section className="launcher-card network-card">
      <div className="card-heading"><span><FiRadio /> Beacon</span><small>Local network</small></div>
      <div className="network-map">
        <div className="network-core"><SmileyMark compact /><strong>{identity?.node_name || "This device"}</strong></div>
        {(peers.length ? peers : [{}, {}, {}]).map((peer, index) => (
          <div className={`network-peer peer-${index + 1}`} key={peer.device_id || index}>
            <span>{index === 0 ? <FiGrid /> : index === 1 ? <FiWifi /> : <FiShield />}</span>
            <small>{peer.device_name || ["PHONE", "HOME NODE", "LAPTOP"][index]}</small>
            <b>{peer.device_name ? "Seen" : online ? "Ready" : "Waiting"}</b>
          </div>
        ))}
      </div>
      <a href="/dashboard">View network <FiChevronRight /></a>
    </section>
  );
}

function ActivityCard({ notifications, messages, online }) {
  const recentNotifications = Array.isArray(notifications) ? [...notifications].reverse().slice(0, 3) : [];
  const recentMessages = Array.isArray(messages) ? [...messages].reverse().slice(0, 3) : [];
  const activity = recentNotifications.map((item) => ({
    id: item.id,
    icon: <FiBell />,
    title: item.source_identity || item.kind || "Macksie",
    summary: item.summary,
    at: item.created_at_unix,
  }));
  if (activity.length === 0) {
    activity.push(...recentMessages.map((item) => ({
      id: item.message_id,
      icon: <FiMessageCircle />,
      title: item.identity,
      summary: item.content_type === "application/vnd.macksie.e2ee" ? "Encrypted message received." : "Message received.",
      at: item.accepted_at_unix,
    })));
  }

  return (
    <section className="launcher-card activity-card">
      <div className="card-heading"><span><FiUsers /> Activity</span><a href="/dashboard">View all</a></div>
      {activity.length > 0 ? activity.map((item, index) => (
        <article key={item.id}>
          <span className={`activity-avatar${index === 0 ? " gold" : ""}`}>{item.icon}</span>
          <div><strong>{item.title}</strong><p>{item.summary}</p></div>
          <small>{relativeTime(item.at)}</small>
        </article>
      )) : (
        <div className="manor-empty">
          <FiActivity />
          <strong>{online ? "All quiet at the Manor" : "Core activity unavailable"}</strong>
          <span>{online ? "New local events will appear here." : "Reconnect to read current activity."}</span>
        </div>
      )}
    </section>
  );
}

function StatusCard({ online, protocol, identity, mesh, errors, pendingDelivery }) {
  const securityKnown = online && identity && protocol;
  return (
    <section className="launcher-card status-card">
      <div className="card-heading"><span><FiShield /> Sentinel</span><small>System health</small></div>
      <div className="health-crest"><FiActivity /></div>
      <p>Status</p><strong className={securityKnown ? "healthy" : "waiting"}>{securityKnown ? "Core checks available" : "Core state unknown"}</strong>
      <ul>
        <li><i className={online ? "ok" : "warn"} />Core <b>{online ? "Active" : "Offline"}</b></li>
        <li><i className={identity ? "ok" : "warn"} />Identity <b>{identity ? "Owned" : "Waiting"}</b></li>
        <li><i className={protocol ? "ok" : "warn"} />Protocol <b>v{protocol?.version || "—"}</b></li>
        <li><i className={mesh ? "ok" : "warn"} />Beacon <b>{mesh ? "Ready" : "Unknown"}</b></li>
        <li><i className={pendingDelivery ? "warn" : online ? "ok" : "warn"} />Messages waiting to send <b>{pendingDelivery ?? "Unknown"}</b></li>
      </ul>
      {Object.keys(errors).length > 0 && <small className="status-note">Some checks could not be read.</small>}
    </section>
  );
}

function ModuleCard({ icon: Icon, title, label, children, href = "/dashboard" }) {
  return (
    <section className="launcher-card module-card">
      <div className="card-heading"><span><Icon /> {title}</span><small>{label}</small></div>
      <div className="module-body">{children}</div>
      <a href={href}>Open {title} <FiChevronRight /></a>
    </section>
  );
}

export default function LauncherPage() {
  const { data, errors, loading, refresh } = useManorState();
  const layout = useManorLayout();
  const [customizing, setCustomizing] = useState(false);

  useEffect(() => {
    document.title = "Manor — Your Personal Computer · Macksie";
  }, []);

  const online = data.health?.status === "ok";
  const peerCount = Array.isArray(data.mesh) ? data.mesh.length : 0;
  const trustedCount = Array.isArray(data.trustedDevices) ? data.trustedDevices.length : null;
  const fileCount = Array.isArray(data.files) ? data.files.length : null;
  const pendingDelivery = data.kinDelivery?.pending;

  const widgets = {
    activity: <ActivityCard notifications={data.notifications} messages={data.messages} online={online} />,
    network: <NetworkCard online={online} identity={data.identity} mesh={data.mesh} />,
    sentinel: <StatusCard online={online} protocol={data.protocol} identity={data.identity} mesh={data.mesh} errors={errors} pendingDelivery={pendingDelivery} />,
    com: (
      <ModuleCard icon={FiMessageCircle} title="Com" label="Private messages" href="/com">
        <p><strong>{Array.isArray(data.messages) ? `${data.messages.length} local messages` : "Messages unavailable"}</strong><span>Encrypted content stays out of the Home preview.</span></p>
        <p><strong>{pendingDelivery == null ? "Delivery unknown" : pendingDelivery === 0 ? "Outbox delivered" : `${pendingDelivery} waiting for peers`}</strong><span>Pending and delivered remain distinct.</span></p>
      </ModuleCard>
    ),
    chronicle: (
      <ModuleCard icon={FiShield} title="Backups" label="Device continuity">
        <p><strong>{data.continuity ? `${data.continuity.sibling_count} other Macksie computers you own` : "Continuity unknown"}</strong><span>Known peers are not proof of a backup copy.</span></p>
        <p><strong>Restore not verified</strong><span>Recovery requires independent evidence.</span></p>
      </ModuleCard>
    ),
    vault: (
      <ModuleCard icon={FiFolder} title="Vault" label="Local storage">
        <div className="storage-ring"><span>{fileCount == null ? "—" : fileCount}</span></div>
        <p><strong>{fileCount == null ? "Vault unavailable" : `${fileCount} local files`}</strong><span>Storage is not access.</span></p>
      </ModuleCard>
    ),
    kin: (
      <ModuleCard icon={FiHeart} title="Kin" label="Trusted people">
        <p><strong>{trustedCount == null ? "Trusted devices unknown" : `${trustedCount} trusted devices`}</strong><span>Each device has explicit authority.</span></p>
        <p><strong>Future access is revocable</strong><span>Received plaintext cannot be erased remotely.</span></p>
      </ModuleCard>
    ),
  };

  return (
    <MacksieShell
      activeWard="manor"
      className="launcher-page"
      identity={data.identity}
      nodeName={data.identity?.node_name || data.device?.device_name}
      online={online}
      peerCount={peerCount}
      onRefresh={refresh}
      title="Manor"
    >
      <div className="manor-toolbar">
        <div><strong>Manor workspace</strong><span>{layout.visible.length} of {MANOR_WIDGETS.length} modules visible</span></div>
        <button type="button" className={customizing ? "active" : ""} onClick={() => setCustomizing((value) => !value)} aria-pressed={customizing}><FiSettings />{customizing ? "Done" : "Customize"}</button>
      </div>
      {customizing && layout.hidden.length > 0 && (
        <div className="manor-widget-tray" aria-label="Hidden Manor modules">
          <span>Hidden modules</span>
          {layout.hidden.map((id) => <button type="button" key={id} onClick={() => layout.show(id)}><FiPlus />{WIDGET_NAMES[id]}</button>)}
          <button type="button" onClick={layout.reset}>Reset layout</button>
        </div>
      )}
      <div className="launcher-dashboard" aria-busy={loading}>
          <section className="launcher-hero">
            <div className="hero-grid" />
            <SmileyMark />
            <p>Welcome home{data.identity?.display_name ? "," : ""}</p>
            <h1>{data.identity?.display_name || ""}</h1>
            <strong>Your internet. Your people. Your rules.</strong>
            <p className="hero-what">Manor is your home page: your messages, files, devices and apps in one place, kept on your own computer.</p>
            <div className={`hero-state ${online ? "online" : "offline"}`}><i />{online ? "Everything begins locally" : "Macksie is not running on this computer — this page still works"}</div>
          </section>
          {layout.visible.map((id) => (
            <WidgetFrame key={id} id={id} customizing={customizing} onMove={layout.move} onHide={layout.hide}>
              {widgets[id]}
            </WidgetFrame>
          ))}
      </div>
    </MacksieShell>
  );
}
