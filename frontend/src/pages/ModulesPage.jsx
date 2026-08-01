import { useEffect } from "react";
import { FiBox, FiCheckCircle, FiClock, FiPlusCircle } from "react-icons/fi";
import MacksieShell, { WardIcon } from "../components/MacksieShell";
import { ATTACHED_MODULES, STATUS_LABEL, WARDS } from "../data/wards";
import { useManorState } from "../hooks/useManorState";
import "../styles/ModulesPage.css";

const ROUTES = { manor: "/", plaza: "/plaza", herald: "/com", portrait: "/portrait", court: "/court", guild: "/guild", forge: "/git" };

function moduleHref(module) { return ROUTES[module.slug] || `/${module.slug}`; }

export default function ModulesPage() {
  const { data, refresh } = useManorState();
  const online = data.health?.status === "ok";
  useEffect(() => { document.title = "All Modules — Macksie"; }, []);

  return (
    <MacksieShell activeWard="modules" className="modules-page" identity={data.identity} nodeName={data.identity?.node_name || data.device?.device_name} online={online} peerCount={Array.isArray(data.mesh) ? data.mesh.length : 0} onRefresh={refresh} title="All Modules">
      <header className="modules-heading"><div><span>One identity · shared resources · explicit authority</span><h1>All Wards</h1><p>Eighteen lightweight worlds inside one owner-controlled app.</p></div><div className={`modules-core ${online ? "online" : "offline"}`}><i />{online ? "Local Core available" : "Local Core unavailable"}</div></header>
      <section className="modules-launcher" aria-label="Macksie module launcher">
        {WARDS.map((module) => <a href={moduleHref(module)} key={module.slug} className={`module-launch-card state-${module.status}`}><WardIcon ward={module.slug} /><strong>{module.name}</strong><p>{module.tagline}</p><small>{module.status === "live" ? <FiCheckCircle /> : <FiClock />}{STATUS_LABEL[module.status]}</small></a>)}
      </section>
      <section className="attached-modules"><header><span><FiBox />Attached modules</span><small>Optional · outside lightweight Core</small></header>{ATTACHED_MODULES.map((module) => <a href={module.href} key={module.slug}><WardIcon ward={module.slug} /><div><strong>{module.name}</strong><span>{module.tagline}</span></div><small><FiCheckCircle />Attached</small></a>)}<button type="button" disabled title="Optional module installation is in development"><FiPlusCircle />Attach optional module</button></section>
    </MacksieShell>
  );
}
