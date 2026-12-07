import { useEffect } from "react";
import { FiArrowRight, FiBox, FiCheckCircle, FiClock } from "react-icons/fi";
import MacksieShell, { WardIcon } from "../components/MacksieShell";
import { ATTACHED_MODULES, STATUS_LABEL, WARDS } from "../data/wards";
import { isEmbedded, wardStateLabel } from "../embedded";
import { useManorState } from "../hooks/useManorState";
import "../styles/ModulesPage.css";

const ROUTES = { manor: "/", plaza: "/plaza", herald: "/herald", portrait: "/portrait", court: "/court", guild: "/guild", forge: "/forge" };

function moduleHref(module) { return ROUTES[module.slug] || `/${module.slug}`; }

export default function ModulesPage() {
  const { data, refresh } = useManorState();
  const embedded = isEmbedded();
  const open = (m) => m.status === "live" || wardStateLabel(m, embedded) === "Open";
  const online = data.health?.status === "ok";
  useEffect(() => { document.title = "Your Apps — Macksie"; }, []);

  return (
    <MacksieShell activeWard="modules" className="modules-page" identity={data.identity} nodeName={data.identity?.node_name || data.device?.device_name} online={online} peerCount={Array.isArray(data.mesh) ? data.mesh.length : 0} onRefresh={refresh} title="Your Apps">
      <header className="modules-heading"><div><span>All your Macksie apps, in one place</span><h1>Your Macksie apps</h1><p>Eighteen apps built into Macksie. They all live in your own home, under your control.</p></div><div className={`modules-core ${online ? "online" : "offline"}`}><i />{online ? "Local Core available" : "Local Core unavailable"}</div></header>
      <section className="modules-launcher" aria-label="Macksie app launcher">
        {WARDS.map((module) => <a href={moduleHref(module)} key={module.slug} className={`module-launch-card state-${open(module) ? "live" : module.status}`}><WardIcon ward={module.slug} /><strong>{module.name}</strong><p>{module.tagline}</p><small>{open(module) ? <FiCheckCircle /> : <FiClock />}{open(module) ? "OPEN" : STATUS_LABEL[module.status]}</small></a>)}
      </section>
      <section className="attached-modules"><header><span><FiBox />Extensions</span><small>Optional · outside lightweight Core</small></header>{ATTACHED_MODULES.map((module) => <a href={module.href} key={module.slug}><WardIcon ward={module.slug} /><div><strong>{module.name}</strong><span>{module.tagline}</span></div><small><FiCheckCircle />Attached</small></a>)}<a className="modules-extension-link" href="/forge">Browse Forge ecosystem status <FiArrowRight /></a></section>
    </MacksieShell>
  );
}
