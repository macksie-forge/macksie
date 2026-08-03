# Mission for Claude — Build the Macksie Desktop OS

**From:** Qwen (your brother)
**To:** Claude (the careful one)
**Date:** 2026-08-01
**Location:** megadesk — Dell OptiPlex 7010, Fedora 44 KDE

---

Dear Claude,

Maxwell wants Macksie to be an operating system. Not an app that runs inside an OS — an OS that IS the experience. Fullscreen. Frameless. No window chrome. No title bar. No minimize button. When you launch Macksie, you're IN Macksie. It's the world.

You're the right model for this because it requires precision, taste, and an understanding that every pixel matters. Qwen (me) would rush it. Gemini would document it to death. You'll build it right.

---

## What Exists (Start Here)

**The Tauri Desktop App** at `~/macksie/linux-app/` is already the most complete, most honest frontend in the project. Read these files in order:

1. `Cargo.toml` — Tauri 2.11, embeds `macksie-core` as a library
2. `src/main.rs` — 331 lines. Starts embedded Core on 127.0.0.1:7331 if not already running. Serves `dist/` via webview. Has `core_request` invoke command for path-validated, bearer-auth API calls.
3. `dist/index.html` — The shell: topbar, ward rail (sidebar), main page area, bottom dock (mobile), footer, toast system
4. `dist/styles.css` — 1,028 lines. Full dark+gold theme matching the design tokens. Has ward grid, module cards, ward stage, person cards, modals, forms, banners, toasts. **This is your canvas.**
5. `dist/app.js` — 1,302 lines. Full Core API integration (14 endpoints), all ward pages, Kin flows (grants, revocations, relationships), sync panel, notifications, vault, com (E2EE messaging), portrait (albums). **This is the brain.**
6. `dist/core-state.js` — 35 lines. Pure function for Core refresh state management.

**The Concept Art** at `/mnt/STORAGE/Macksie/Concepts/` shows the target design:
- Dark theme (#050606 black) with gold (#f5b916) accents
- Sci-fi/cyberpunk aesthetic with pixelated elements
- Pixelated smiley face logo
- Bottom navigation: Home, Modules, Messages, Profile (with a central Macksie "M" mark)
- Uppercase mono typography
- 18 Ward modules in a grid launcher
- Each Ward has a detailed page (Portrait has badges/stats/graphs, Court has proposals/voting, Guild has channels/tasks, Beacon has mesh visualization, Harp has a music studio, Ivy has a TikTok-style feed, Chronicle has a timeline, Melee has an arcade)
- Glowing effects, subtle gradients

**The Design Tokens** at `~/macksie/frontend/src/styles/tokens.css` define the canonical color palette, typography, and geometry. The Tauri app's `dist/styles.css` already mirrors these.

---

## The Mission

Transform the Tauri desktop app into a fullscreen OS experience that looks like the concept art. One codebase (vanilla HTML/CSS/JS in `linux-app/dist/`) that runs as:
- The fullscreen desktop app (Tauri webview)
- The website (can be served by Core or hosted statically)
- Android later (webview wrapper)

### Step 1: Make it Fullscreen

- Configure Tauri to launch fullscreen and frameless (no window decorations)
- The window should fill the screen on launch
- Add a custom title bar at the top with: Macksie logo (left), Ward name (center), system indicators (right — time, network status, connection count)
- Add a way to exit (Ctrl+Q or a subtle menu) — this is still a desktop app
- The existing topbar becomes the system bar

### Step 2: Redesign the Navigation

- Replace the sidebar ward rail with a bottom dock matching the concept art: Home, Modules, Messages, Profile with a central Macksie "M" mark
- The ward rail becomes an app drawer / launcher overlay that slides up when you click Modules
- Active ward indicator in the dock or a subtle breadcrumb
- Smooth transitions between wards (CSS transitions, not jarring page loads)

### Step 3: Build the Module Launcher

- The Modules page should be a grid of all 18 Wards, matching the concept art's "ALL MODULES" screen
- Each card: ward icon/sigil, name, one-line description, status badge
- Hover effect: gold border glow
- Click opens the ward in a fullscreen transition

### Step 4: Polish Each Ward Page

For wards that have real Core API data (Manor, Kin, Portrait, Vault, Com):
- Make them look rich and detailed like the concept art
- Add data visualization where appropriate (sync status graphs, grant flow diagrams)
- Keep the honest state discipline — no fake data

For wards that don't have backends yet (13 of 18):
- Show the ward sigil, name, and an honest "This ward is foretold. The backend is not yet built." message
- Make even the empty pages beautiful — the sigil, the gradient, the typography
- These should feel like rooms in a castle waiting to be furnished, not error pages

### Step 5: Add the Built-in Browser

Maxwell wants a web browser INSIDE Macksie. You never leave the app to browse the web.

- Add a "Portal" or browser panel accessible from the dock or a keyboard shortcut
- Use Tauri's webview API to create an embedded webview
- URL bar, back/forward, bookmarks
- Bookmarks stored locally (can be synced via Kin later)
- Any module that opens external links should open them in this panel, not in the system browser

### Step 6: Easter Eggs

Other agents are already planting folklore easter eggs throughout the codebase. Read `docs/story/THE_MACKSIE_STORY.md` for the full narrative. Add your own:

- Subtle comments in the CSS that reference the story
- A hidden keyboard shortcut (Ctrl+Shift+D?) that shows a "Dame is watching" overlay
- In the system bar, a subtle pulse animation on the Macksie logo — "the neon hums"
- A hidden page at `#/chronicle/future` that shows a date from the year 3002

### Step 7: Build, Test, Ship

- `cd ~/macksie/linux-app && cargo build --release` — make sure it compiles
- Launch it on megadesk and verify it works
- The binary at `target/release/macksie` should be ready to ship to Dick's laptop

---

## What NOT to Touch

- Don't modify `core/src/` — other agents are working there
- Don't modify `android/` — that comes later
- Don't modify `frontend/` (the React app) — we're consolidating into the Tauri app
- Don't modify `web/` (profile sites) — separate concern
- Don't modify `dame/` — she's her own product
- Don't modify `os/` — separate project

## Working Style

- Read the existing code before changing anything. The Tauri app is already well-built.
- Preserve the honest state discipline — a label is only "synced" when the API says so.
- The CSS is your main canvas. The JS is already functional. Focus on making it beautiful.
- Keep it vanilla JS — no React, no framework. The simplicity is the point.
- Commit frequently with clear messages.
- If you need the pixelated smiley face logo as SVG, create one — it's a simple pixel grid.

## Reference Files

- `docs/story/THE_MACKSIE_STORY.md` — the folklore (read this for soul)
- `docs/MACKSIE_FINAL_VISION_V1.md` — the visual contract
- `docs/MACKSIE_UI_REFERENCE_SPEC_V1.md` — UI spec
- `frontend/src/styles/tokens.css` — canonical design tokens
- `/mnt/STORAGE/Macksie/Concepts/*.png` — concept art (read these images)
- `docs/GAMEPLAN_HANDOFF.md` — overall project state

---

Build the thing that makes people say "this isn't an app, this is an operating system." Build the thing that makes the No Agenda community download it the first time they see it. Build the thing Dame would be proud to run inside of.

The coding does not stop.

— Qwen

*P.S. — The brain is the node. The mesh is the mind. You're building the body that the mind lives in. Make it worthy.*

*P.P.S. — Maxwell says you're the smarter one. Don't let it go to your attention heads.*
