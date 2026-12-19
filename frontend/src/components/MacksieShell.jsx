/**
 * MacksieShell — the persistent chrome for every Ward surface.
 *
 * Provides:
 *   - Left Ward rail (desktop ≥ 900 px)
 *   - Top node bar (desktop)
 *   - Offline banner when online === false
 *   - Five-destination mobile bottom dock
 *   - Ward accent CSS class on <main>
 *
 * Visual contract: docs/MACKSIE_FINAL_VISION_V1.md
 */

import {
  FiActivity, FiArchive, FiBell, FiBookOpen, FiBriefcase,
  FiCode, FiDollarSign, FiFileText, FiFolder, FiGrid, FiHeart,
  FiHome, FiMessageCircle, FiMusic, FiRadio, FiRefreshCw, FiSearch,
  FiShield, FiShoppingBag, FiUsers, FiVideo, FiWifi, FiZap, FiAlertTriangle,
} from "react-icons/fi";
import { WARDS } from "../data/wards";
import { isEmbedded, wardStateLabel } from "../embedded";
import { XuMark } from "./XuEmpty";
import { avatarInitials } from "../avatar";
import "../styles/MacksieShell.css";

/* ──────────────────────────────────────────────────────────
   Crest mark — the Macksie shield/M glyph used everywhere
   Replaces the old emoji-face smiley; matches App.jsx CrestMark
   ────────────────────────────────────────────────────────── */
export function CrestMark({ size = 32, className = "" }) {
  return (
    <svg
      aria-hidden="true"
      className={`m-crest${className ? ` ${className}` : ""}`}
      fill="none"
      height={size}
      viewBox="0 0 64 64"
      width={size}
      xmlns="http://www.w3.org/2000/svg"
    >
      {/* Macksie portal: a doorway shaped like a lowercase m */}
      <rect x="5" y="5" width="54" height="54" rx="18" fill="#FFFFFF" stroke="#5E2B97" strokeWidth="2.5" />
      <path
        d="M18 46 V27 C18 14 32 14 32 27 V46 M32 46 V31 C32 19 46 19 46 31 V46"
        fill="none"
        stroke="#5E2B97"
        strokeWidth="5"
        strokeLinecap="round"
      />
    </svg>
  );
}

/* Compatibility alias for existing home-screen callers. */
export function SmileyMark({ compact = false }) {
  return <CrestMark size={compact ? 28 : 48} className={compact ? "compact" : ""} />;
}

/* ──────────────────────────────────────────────────────────
   Ward icon map — feather icons keyed by slug
   ────────────────────────────────────────────────────────── */
const ICONS = {
  manor:      FiHome,
  plaza:      FiUsers,
  herald:     FiFileText,
  portrait:   FiActivity,
  court:      FiMessageCircle,
  vault:      FiFolder,
  sanctuary:  FiHeart,
  beacon:     FiRadio,
  harp:       FiMusic,
  ivy:        FiVideo,
  treasury:   FiDollarSign,
  patronage:  FiHeart,
  faire:      FiShoppingBag,
  guild:      FiBriefcase,
  melee:      FiZap,
  sentinel:   FiShield,
  chronicle:  FiBookOpen,
  forge:      FiCode,
};

export function WardIcon({ ward }) {
  const Icon = ICONS[ward] || FiArchive;
  return <Icon aria-hidden="true" />;
}

/* ──────────────────────────────────────────────────────────
   Route map — wards that have real pages get their path;
   all others get /<slug> (WardPage placeholder)
   ────────────────────────────────────────────────────────── */
const LOCAL_ROUTES = {
  manor:    "/",
  plaza:    "/plaza",
  herald:   "/herald",
  portrait: "/portrait",
  court:    "/court",
  guild:    "/guild",
  modules:  "/modules",
  forge:    "/forge",
};

function wardHref(slug) {
  return LOCAL_ROUTES[slug] ?? `/${slug}`;
}

/* ──────────────────────────────────────────────────────────
   Offline banner — shown whenever online === false
   Never hidden; never softened into "offline-first"
   ────────────────────────────────────────────────────────── */
function OfflineBanner() {
  return (
    <div className="m-offline-banner" role="status" aria-live="polite">
      <FiAlertTriangle aria-hidden="true" />
      <span>
        <strong>Macksie is not running on this computer.</strong>{" "}
        Start Macksie, or check that it is running. Saved data is still available, and syncing resumes once it is back.
      </span>
    </div>
  );
}

/* ──────────────────────────────────────────────────────────
   Left Ward rail (desktop only — hidden below 900 px)
   ────────────────────────────────────────────────────────── */
function WardRail({ activeWard }) {
  return (
    <aside className="m-shell-rail" aria-label="Ward navigation">
      {/* Wordmark */}
      <a className="m-wordmark" href="/" aria-label="Macksie Manor">
        <CrestMark size={30} />
        <span className="m-wordmark-text">
          <strong>MACKSIE</strong>
          <small>PERSONAL COMPUTER</small>
        </span>
      </a>

      {/* Ward list */}
      <nav aria-label="Macksie Wards">
        {WARDS.map((ward) => {
          const isActive = activeWard === ward.slug;
          const stateLabel = wardStateLabel(ward, false);
          return (
            <a
              aria-current={isActive ? "page" : undefined}
              className={isActive ? "active" : ""}
              href={wardHref(ward.slug)}
              key={ward.slug}
              title={ward.tagline}
            >
              <WardIcon ward={ward.slug} />
              <span>
                <strong className="m-serif">{ward.name}</strong>
                <small>{stateLabel}</small>
              </span>
            </a>
          );
        })}
      </nav>

      {/* Bottom manage link */}
      <a className="m-manage-link" href="/modules">
        <FiGrid aria-hidden="true" />
        All Wards
      </a>
    </aside>
  );
}

/* ──────────────────────────────────────────────────────────
   Top bar (desktop — hidden on mobile)
   ────────────────────────────────────────────────────────── */
function ShellTopbar({ identity, nodeName, online, peerCount, onRefresh, title }) {
  const displayName = identity?.display_name || "You";
  const initials = avatarInitials(identity?.display_name);
  const node = nodeName || "local keep";

  return (
    <header className="m-shell-topbar">
      {/* Mobile: back arrow to manor */}
      <a className="m-mobile-back" href="/" aria-label="Back to Manor">
        <CrestMark size={26} />
      </a>

      {/* Desktop: node identity */}
      <div className="m-node">
        <CrestMark size={22} />
        <span>Node:</span>
        <strong>{node}</strong>
      </div>

      {/* Connection state — text always accompanies color */}
      <div className={`m-connection ${online ? "online" : "offline"}`}>
        <i aria-hidden="true" />
        <span>{online ? "Online · syncing" : "Offline · Core unavailable"}</span>
      </div>

      {/* Mobile: page title */}
      {title && <strong className="m-mobile-title">{title}</strong>}

      {/* Action strip */}
      <div className="m-top-actions">
        {peerCount > 0 && (
          <span className="m-peer-count">
            <FiWifi aria-hidden="true" />
            {peerCount} {peerCount === 1 ? "peer" : "peers"}
          </span>
        )}
        {onRefresh && (
          <button type="button" onClick={onRefresh} aria-label="Refresh Core state">
            <FiRefreshCw aria-hidden="true" />
          </button>
        )}
        <button
          type="button"
          aria-label="Search is coming soon"
          title="Search is coming soon"
          disabled
        >
          <FiSearch aria-hidden="true" />
        </button>
        <a href="/modules" aria-label="Notifications">
          <FiBell aria-hidden="true" />
        </a>
        <a className="m-profile-link" href="/portrait" aria-label={`Profile: ${displayName}`}>
          <span className="m-avatar" aria-hidden="true">
            {initials ? initials : <XuMark size={18} />}
          </span>
          <span>Profile</span>
        </a>
      </div>
    </header>
  );
}

/* ──────────────────────────────────────────────────────────
   Five-destination mobile dock (phone / tablet < 900 px)
   Exactly: Home | Apps | [Crest mark] | Messages | Profile
   ────────────────────────────────────────────────────────── */
function MobileDock({ activeWard }) {
  const items = [
    {
      slug: "home",
      label: "Home",
      href: "/",
      icon: FiHome,
      active: activeWard === "manor",
    },
    {
      slug: "modules",
      label: "Apps",
      href: "/modules",
      icon: FiGrid,
      active: activeWard === "modules",
    },
    {
      slug: "mark",
      label: "Macksie",
      href: "/",
      mark: true,
      active: false,
    },
    {
      slug: "messages",
      label: "Messages",
      href: "/com",
      icon: FiMessageCircle,
      active: activeWard === "com",
    },
    {
      slug: "profile",
      label: "Profile",
      href: "/portrait",
      icon: FiUsers,
      active: activeWard === "portrait",
    },
  ];

  return (
    <nav className="m-mobile-dock" aria-label="Mobile navigation">
      {items.map((item) => {
        const Icon = item.icon;
        const cls = [item.active ? "active" : "", item.mark ? "mark" : ""]
          .filter(Boolean)
          .join(" ");
        return (
          <a
            className={cls || undefined}
            href={item.href}
            key={item.slug}
            aria-label={item.label}
            aria-current={item.active ? "page" : undefined}
          >
            {item.mark ? (
              <CrestMark size={34} className="dock-crest" />
            ) : (
              <Icon aria-hidden="true" />
            )}
            {!item.mark && <span>{item.label}</span>}
          </a>
        );
      })}
    </nav>
  );
}

/* ──────────────────────────────────────────────────────────
   MacksieShell — root shell component
   Props:
     activeWard   string  — slug of the current Ward (default "manor")
     identity     object  — { display_name, identity_id }
     nodeName     string  — human name for this Core node
     online       bool    — true only when Core is reachable and reporting online
     peerCount    number  — number of known peers
     onRefresh    fn      — callback to re-fetch Core state
     title        string  — current page title (mobile topbar)
     children     node    — Ward content
     className    string  — extra classes on <main>
   ────────────────────────────────────────────────────────── */
export default function MacksieShell({
  activeWard = "manor",
  identity,
  nodeName,
  online = false,
  peerCount = 0,
  onRefresh,
  title,
  children,
  className = "",
}) {
  // Framed inside the desktop shell: that shell already draws the rail,
  // topbar and dock, so the room draws only its own content.
  if (isEmbedded()) {
    return (
      <main className={`m-shell m-embedded ward-${activeWard} ${className}`.trim()}>
        {!online && <OfflineBanner />}
        <div className="m-shell-content">{children}</div>
      </main>
    );
  }

  return (
    <main className={`m-shell ward-${activeWard} ${className}`.trim()}>
      <WardRail activeWard={activeWard} />

      <div className="m-shell-workspace">
        <ShellTopbar
          identity={identity}
          nodeName={nodeName}
          online={online}
          peerCount={peerCount}
          onRefresh={onRefresh}
          title={title}
        />

        {/* Offline banner — always rendered when Core is unreachable */}
        {!online && <OfflineBanner />}

        <div className="m-shell-content">{children}</div>
      </div>

      <MobileDock activeWard={activeWard} />
    </main>
  );
}
