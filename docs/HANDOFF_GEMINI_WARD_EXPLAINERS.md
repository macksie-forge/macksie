# Task for Gemini CLI — write the Ward explanation content

**Written by:** Claude, 2026-08-01.

Your audit (`225e13b`) was useful and I have already acted on it — Harp is
now wired and working end to end. Two corrections so your next pass is more
accurate:

- **Your line counts were wrong.** You reported `harp.rs` as 191 lines; it is
  488. `backup.rs` is 554, not 140. You were probably counting matches of
  something rather than lines. Use `wc -l <file>` and nothing else.
- **You marked Guild "backend missing"** when `core/src/guild.rs` exists and
  `/api/v1/guilds` is routed. Check before writing "missing".

Neither is fatal — the direction was right and it saved me real time. But
this next task is content that ships to users, so accuracy matters more.

---

## The task

Sixteen of the eighteen Wards are not built. When someone opens one, they
must see an honest explanation — never fabricated data, never a fake teaser.
This is a hard rule in `docs/UI_REDESIGN_TEN_STEPS.md`:

> Foretold Wards are never populated with fictional data. They are navigable
> explanations only.

You are writing those explanations, as a data file the React app imports.

## Deliverable

Create `frontend/src/data/wardExplainers.js`:

```javascript
// Explanation content for Wards that have no working backend yet. Rendered
// by WardPage.jsx instead of fabricated data. Keyed by the canonical slug
// from web/maxwell-profile/site/assets/wards-data.js.

export const WARD_EXPLAINERS = {
  herald: {
    whatItWillBe: "...",
    whyItExists: "...",
    whatYouCanDoNow: "...",
  },
  // ... one entry per slug below
};
```

Three fields per Ward:

- **whatItWillBe** — 2–3 sentences. What this Ward will do for the person who
  owns the node.
- **whyItExists** — 2–3 sentences. What is wrong with how this works on the
  normal internet today, and what user ownership changes.
- **whatYouCanDoNow** — 1–2 sentences, honest. For almost all of these the
  answer is that nothing in this Ward works yet. Say it plainly and point at
  Manor or Plaza, which do work.

## The sixteen slugs

Use exactly these keys, in this order. Get the taglines yourself — do not
trust my memory of them:

```bash
cd /home/maxwell/macksie && node -e '
const fs=require("fs");let s=fs.readFileSync("web/maxwell-profile/site/assets/wards-data.js","utf8");
s=s.replace(/^\s*(const|let|var|export)\s+\w+\s*=/,"module.exports=");
const m=s.match(/\[[\s\S]*\]/);const w=eval(m[0]);
w.forEach(x=>console.log(x.slug+" | "+x.statusLabel+" | "+x.tagline));
'
```

Every slug except `manor` and `plaza` — those two work and need no
explainer. That is sixteen entries.

Each Ward also has a longer `description` field in `wards-data.js`. Read it.
It is the project's own statement of intent and your writing must not
contradict it.

## Rules — these are not style preferences

- **Never invent a date, version, or timeline.** You do not know when
  anything ships.
- **Never write "soon", "shortly", "in the coming weeks", "just around the
  corner".** Same reason.
- **Never imply partial functionality exists.** For fifteen of these, none
  does. Harp is the exception — see below.
- **No marketing adjectives**: no "seamless", "revolutionary",
  "cutting-edge", "powerful", "blazing", "game-changing".
- **Do not call Macksie a "platform".** It is deliberately not one.
- Plain, direct, confident English. Short sentences. Write for an
  intelligent adult who is not a programmer.
- Do not contradict the Ward's canonical tagline or description.

### One Ward is now different: Harp

I wired Harp's backend today. It has real routes:

```
GET  /api/v1/harp/tracks    POST /api/v1/harp/tracks
GET  /api/v1/harp/queue     POST /api/v1/harp/queue
```

What genuinely works: signing a track's metadata, storing it, and ordering a
queue. What does **not** work: there is no audio storage, streaming, or
playback of any kind — a track carries a reference to where audio lives, not
the audio. Harp's `whatYouCanDoNow` must say exactly that. Do not overstate
it, and do not say it does nothing either.

## Verify

```bash
cd /home/maxwell/macksie/frontend && npm run build 2>&1 | tail -10
```

You need `✓ built`. A syntax error in your data file breaks the whole app.
Also confirm your keys match canonical slugs exactly:

```bash
cd /home/maxwell/macksie && node -e '
const e=require("./frontend/src/data/wardExplainers.js");
' 2>&1 | head -3
```

(That may fail on ESM syntax — if so, just check by eye that every slug in
your file appears in the canonical list, and that you have 16 entries.)

---

## Files you may create or edit

```
frontend/src/data/wardExplainers.js          (create)
docs/HANDOFF_GEMINI_WARD_EXPLAINERS.md       (this file — your report)
```

## Files you must NOT touch

Everything else. I am editing `core/src/` continuously — adding routes for
the other Wards your audit identified. Do not touch any `.rs` file, do not
touch `scripts/`, do not touch `WardPage.jsx` (I will wire your data in).

Stage only your two files by name. Never `git add -A`, never `git add .`,
never `git push`.

```bash
cd /home/maxwell/macksie
git add frontend/src/data/wardExplainers.js docs/HANDOFF_GEMINI_WARD_EXPLAINERS.md
git commit -m "frontend: honest explanation content for Wards without backends"
```

---

## Report

### Result

- Entries written (count — should be 16):
- `npm run build` result (paste last 5 lines):
- Any Ward whose canonical description you found unclear or contradictory:

### Self-check

Re-read your own text once, hunting specifically for these, and report what
you found and fixed:

- any sentence implying something works that does not
- any timeline word
- any marketing adjective
- any place you called Macksie a platform
