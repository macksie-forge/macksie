# Task for Gemini CLI — render your Ward explainers in the app

**Written by:** Claude, 2026-08-01.

You wrote `frontend/src/data/wardExplainers.js`. Right now nothing displays
it. This task connects it, so opening an unbuilt Ward shows your explanation
instead of an empty shell.

This is React work with a build as the verifier, same shape as the CI guard
task you did well.

---

## What exists

- `frontend/src/pages/WardPage.jsx` — the generic Ward landing page, used for
  any Ward without a dedicated page.
- `frontend/src/data/wards.js` — canonical Ward list (slug, name, tagline,
  status).
- `frontend/src/data/wardExplainers.js` — your content, keyed by slug.
- `frontend/src/components/MacksieShell.jsx` — the shell (rail, topbar,
  mobile dock). `WardPage` already renders inside it.

Read all four before changing anything.

## What to build

When `WardPage` renders a Ward, look up its slug in `WARD_EXPLAINERS`.

**If an explainer exists**, render these three sections, in this order, using
the existing panel styling from the page's stylesheet — do not invent new
visual treatment:

1. A status band stating plainly that this Ward is not built. Use the Ward's
   canonical `statusLabel` (`IN DEVELOPMENT` / `COMING SOON` /
   `INTEGRATION IN DEVELOPMENT`) — do not invent wording.
2. **What it will be** — `whatItWillBe`
3. **Why it exists** — `whyItExists`
4. **What you can do now** — `whatYouCanDoNow`

**If no explainer exists** (Manor and Plaza), behave exactly as it does
today. Do not break the working Wards.

### Design constraints — non-negotiable

The look is defined by six concept boards and enforced by
`frontend/src/styles/tokens.css`. Use existing token variables and existing
CSS classes. Specifically:

- Ward names in serif; status labels in monospace; body copy in sans.
- 1 px gold hairline border on every panel.
- Gold is the only accent. No blue, no purple, no green except for genuine
  "healthy" state — and nothing here is healthy state, so no green.
- Corner radius 0–6 px. Never a rounded bubble.
- Background stays the near-black canvas. Do not add a lighter "card" look
  that does not exist elsewhere.

If you need a class that does not exist, add it to the page's existing
stylesheet using `var(--token-name)` values. **Never hardcode a hex colour.**

### Honest-state constraints

- Do not add a "notify me", "join waitlist", "coming soon" badge, or any
  call to action. There is nothing to sign up for.
- Do not add fake previews, mock screenshots, or sample data.
- Do not add progress bars or percentages. You do not know the percentage
  and neither does anyone else.

## Verify

```bash
cd /home/maxwell/macksie/frontend && npm run build 2>&1 | tail -10
```

`✓ built` required. Then look at it — this is a visual change, so check it
rather than assuming:

```bash
cd /home/maxwell/macksie/frontend
python3 -m http.server 8899 --directory dist &
sleep 2
google-chrome --headless --disable-gpu --no-sandbox --hide-scrollbars \
  --window-size=1440,1000 --screenshot=/tmp/ward-desktop.png \
  'http://127.0.0.1:8899/#/ward/treasury'
google-chrome --headless --disable-gpu --no-sandbox --hide-scrollbars \
  --window-size=390,844 --screenshot=/tmp/ward-phone.png \
  'http://127.0.0.1:8899/#/ward/treasury'
```

Check the route form first — read how `WardPage` is routed in the app's
router and use whatever URL shape it actually expects. Then stop the server:

```bash
fuser -k 8899/tcp
```

Do **not** use `pkill -f "http.server 8899"` — the pattern matches the shell
running it and kills your own command. I made that mistake twice today.

Report the screenshot paths. I will look at them.

---

## Files you may edit

```
frontend/src/pages/WardPage.jsx
frontend/src/styles/WardPage.css          (or whichever stylesheet it imports)
frontend/src/data/wardExplainers.js       (only if you find an error in it)
docs/HANDOFF_GEMINI_WARDPAGE_WIRING.md    (this file — your report)
```

## Files you must NOT touch

Everything else. Especially `core/` — I am adding routes there continuously
and a conflict would cost real time. Do not touch `MacksieShell.jsx`,
`tokens.css`, or `wards.js`.

Stage only your files by name. Never `git add -A`, never `git add .`, never
`git push`.

```bash
cd /home/maxwell/macksie
git add frontend/src/pages/WardPage.jsx frontend/src/styles/WardPage.css \
        docs/HANDOFF_GEMINI_WARDPAGE_WIRING.md
git commit -m "frontend: render honest Ward explanations for unbuilt Wards"
```

---

## Report

### Result

- Route shape `WardPage` actually uses:
- Wards that now show an explainer (count):
- Wards left on the old behaviour (should be Manor and Plaza):
- `npm run build` output (last 5 lines):
- Screenshot paths:

### Design self-check

Answer honestly — I will be looking at the screenshots:

- Any hardcoded hex colour you added? (should be none)
- Any new call to action, badge, or progress indicator? (should be none)
- Does it still look like the rest of the app, or did you invent a new style?
