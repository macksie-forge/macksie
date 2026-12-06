import { useEffect, useState } from "react";
import "../styles/LiveDemo.css";

const modes = {
  COM: {
    eyebrow: "MACKSIE COM",
    title: "Every conversation in one place.",
    description:
      "Messages, calls, groups, email and private media move through one interface while remaining under your control.",
    items: [
      ["Maxwell", "Homepage redesign complete.", "NOW"],
      ["Scarlett", "New drawing uploaded.", "2M"],
      ["Macksie Builders", "Frontend milestone complete", "8M"],
    ],
  },
  AI: {
    eyebrow: "MACKSIE AI",
    title: "One doorway to every intelligence.",
    description:
      "Use private models running at home, powerful cloud models or specialized assistants without rebuilding your workflow.",
    items: [
      ["Macksie Local", "Your private model is online", "LOCAL"],
      ["Design Assistant", "Homepage analysis ready", "READY"],
      ["Automation", "Three routine tasks completed", "LIVE"],
    ],
  },
  WEB: {
    eyebrow: "MACKSIE WEB",
    title: "Publish from a place you own.",
    description:
      "Your profile, work, media and services live at your address—not inside someone else’s closed platform.",
    items: [
      ["maxwell.macksie.com", "Public profile", "LIVE"],
      ["maxwell.macksie.com/music", "Music library", "SYNC"],
      ["maxwell.macksie.com/home", "Private dashboard", "LOCKED"],
    ],
  },
  SYNC: {
    eyebrow: "MACKSIE SYNC",
    title: "Your devices become your network.",
    description:
      "Trusted nodes continue working through outages and automatically exchange approved data when they reconnect.",
    items: [
      ["Core", "Primary home node", "ONLINE"],
      ["Vault", "Encrypted storage node", "ONLINE"],
      ["Relay", "Communications node", "SYNCED"],
    ],
  },
};

const order = ["COM", "AI", "WEB", "SYNC"];

export default function LiveDemo() {
  const [active, setActive] = useState("COM");
  const [paused, setPaused] = useState(false);

  useEffect(() => {
    if (paused) return undefined;

    const timer = window.setInterval(() => {
      setActive((current) => {
        const index = order.indexOf(current);
        return order[(index + 1) % order.length];
      });
    }, 5500);

    return () => window.clearInterval(timer);
  }, [paused]);

  const mode = modes[active];

  return (
    <section
      className="demo-shell"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
    >
      <div className="demo-copy">
        <p className="eyebrow">{mode.eyebrow}</p>

        <h2>{mode.title}</h2>

        <p className="demo-description">
          {mode.description}
        </p>

        <div className="demo-tabs">
          {order.map((item) => (
            <button
              key={item}
              className={`demo-tab ${active === item ? "active" : ""}`}
              onClick={() => setActive(item)}
              type="button"
            >
              {item}
            </button>
          ))}
        </div>
      </div>

      <div className="demo-window">
        <div className="window-bar">
          <div className="dots">
            <span />
            <span />
            <span />
          </div>

          <p>macksie://home</p>

          <div className="connection-state">
            <i />
            CONNECTED
          </div>
        </div>

        <div className="window-body">
          <div className="window-sidebar">
            <p className="mini-logo">M</p>

            {order.map((item) => (
              <button
                type="button"
                key={item}
                className={active === item ? "selected" : ""}
                onClick={() => setActive(item)}
              >
                {item}
              </button>
            ))}
          </div>

          <div className="window-content">
            <div className="content-heading">
              <div>
                <p className="content-label">
                  {mode.eyebrow}
                </p>
                <h3>{mode.title}</h3>
              </div>

              <div className="pulse">
                <span />
                LIVE
              </div>
            </div>

            <div className="activity-list">
              {mode.items.map(([name, message, state], index) => (
                <div
                  className="activity-item"
                  key={name}
                  style={{ animationDelay: `${index * 90}ms` }}
                >
                  <div className="activity-avatar">
                    {name.charAt(0)}
                  </div>

                  <div className="activity-text">
                    <strong>{name}</strong>
                    <span>{message}</span>
                  </div>

                  <small>{state}</small>
                </div>
              ))}
            </div>

            <div className="command-box">
              <span className="command-symbol">›</span>
              <p>
                Ask, message, publish or automate from here…
              </p>
              <kbd>⌘ ↵</kbd>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
