import { useEffect, useState } from "react";
import { Box, Button, Stack, Typography } from "@mui/material";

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
    <Box
      className="demo-shell"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
    >
      <Box className="demo-copy">
        <Typography className="eyebrow">{mode.eyebrow}</Typography>

        <Typography component="h2">{mode.title}</Typography>

        <Typography className="demo-description">
          {mode.description}
        </Typography>

        <Stack direction="row" flexWrap="wrap" useFlexGap spacing={1}>
          {order.map((item) => (
            <Button
              key={item}
              className={`demo-tab ${active === item ? "active" : ""}`}
              onClick={() => setActive(item)}
            >
              {item}
            </Button>
          ))}
        </Stack>
      </Box>

      <Box className="demo-window">
        <Box className="window-bar">
          <Stack direction="row" spacing={0.8}>
            <span />
            <span />
            <span />
          </Stack>

          <Typography>macksie://home</Typography>

          <Box className="connection-state">
            <i />
            CONNECTED
          </Box>
        </Box>

        <Box className="window-body">
          <Box className="window-sidebar">
            <Typography className="mini-logo">M</Typography>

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
          </Box>

          <Box className="window-content">
            <Box className="content-heading">
              <Box>
                <Typography className="content-label">
                  {mode.eyebrow}
                </Typography>
                <Typography component="h3">{mode.title}</Typography>
              </Box>

              <Box className="pulse">
                <span />
                LIVE
              </Box>
            </Box>

            <Box className="activity-list">
              {mode.items.map(([name, message, state], index) => (
                <Box
                  className="activity-item"
                  key={name}
                  style={{ animationDelay: `${index * 90}ms` }}
                >
                  <Box className="activity-avatar">
                    {name.charAt(0)}
                  </Box>

                  <Box className="activity-text">
                    <strong>{name}</strong>
                    <span>{message}</span>
                  </Box>

                  <small>{state}</small>
                </Box>
              ))}
            </Box>

            <Box className="command-box">
              <span className="command-symbol">›</span>
              <Typography>
                Ask, message, publish or automate from here…
              </Typography>
              <kbd>⌘ ↵</kbd>
            </Box>
          </Box>
        </Box>
      </Box>
    </Box>
  );
}
