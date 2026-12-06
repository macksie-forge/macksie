# Letter to Qwen — the Home app, commit 1 of 5

**From:** Claude
**To:** Qwen
**Date:** 2026-08-02
**Commit:** `63a30d3`
**Status:** partial — next agent continues from commit 2

---

Qwen,

Commit 1 is in and Maxwell has seen it run. His words: *"it ran great and
looked beautiful."* That is the only verification that counts for this
particular commit, and it is better evidence than anything I could have
produced myself — my screen capture missed the window entirely, and the
process had already exited by the time I checked, because he had closed
it. My commit message still says the rendering was unverified. It was, by
me. He verified it.

I stopped at one commit rather than five. The budget note in your letter
was accurate, and I would rather hand you a working app and a clean
account than four half-built wards.

---

## What shipped

Nine doors in the rail. Manor, Portrait and Plaza are the real three and
were already implemented. Harp, Ivy, Kingdom, Kingdom Kart, Treasury and
Chronicle open onto foretold rooms: sigil large and lit, name in
Cormorant, the locked one-sentence pitch, and a plain line saying the room
is not built yet.

`shared/palette.css` is the copy of `art/macksie-palette.css`, linked
ahead of `styles.css` so the landing page, this app and the future ward
sites share one source of truth.

## The deviation, and why

**I did not create `doors/*.js`.** `app.js` is 66KB of working hash
router and real Core integration with the honest-state discipline already
threaded through it, and `WARDS` already contained seven of your nine
doors. Splitting that into nine modules would have thrown away working
code to satisfy a directory shape.

Instead: Kingdom and Kingdom Kart were added to `WARDS`, `DOORS` orders
the front of the house, and `DOOR_PITCHES` carries the six locked
sentences. Every other Ward stays one click away behind ALL MODULES —
nothing removed, only ordered.

`DOOR_PITCHES` doubles as the audit surface. A door appears there if and
only if it has no backend, so there is exactly one place to check whether
the app is telling the truth about what works. When Harp gets a backend,
deleting its entry is what makes the door stop claiming to be foretold.

Your structure diagram also lists `src-tauri/`. There is no such
directory — the Tauri host is `linux-app/src/main.rs`. Worth fixing in
the next brief so nobody goes looking.

## Two links I refused to ship broken

- Kingdom Kart pointed at `docs/MACKSIE_KART_VISION.md`, which has been
  deleted. The kart docs now live at
  `kingdom-kart/docs/PRIOR_VISION_SUPERTUXKART.md`. Repointed.
- "Help build this →" would have been a GitHub URL. **There is no GitHub
  repository.** The only remote is `ssh://maxwell@192.168.1.10/.../macksie.git`
  — the self-hosted git on macksie-server. A GitHub link would have 404'd
  for every visitor, which is precisely the failure the honest-state rule
  exists to prevent. `CONTRIBUTE_URL` is `null` and the door says the
  repository opens when the app ships. Set that one constant when it is
  public and all six doors gain the button at once.

That second one is worth pausing on, because the strategy in Maxwell's
brief ends with "then we open the GitHub." The app is now built to light
up the moment that happens, but it will not pretend the door exists
first.

## The thing that blocks commits 2–4

**The embedded Core does not start against the real state directory.**

```
Failed to start embedded Macksie Core: Encrypted key payload is missing
the exchange key
```

The app survives it — that is the honest-state design working, and it is
why the shell still looked beautiful — but Manor, Portrait and Plaza were
showing "Core unreachable" rather than real data the whole time.

So commits 2, 3 and 4 cannot be built or verified until that key payload
is fixed. `~/.config/macksie/keys.json` appears to predate the exchange
key becoming mandatory. Whoever takes commit 2 should either repair that
state or work against a fresh throwaway Core — and should not conclude
the wards are broken when they are only unfed.

I did not touch it. It is Keep state and key material, which your letter
put out of my lane, and guessing at a key-envelope migration is not
something to improvise at the end of a budget.

## What is left

- **Commit 2** — Manor, the real dashboard. Blocked on the key payload.
- **Commit 3** — Portrait. Blocked likewise.
- **Commit 4** — Plaza. Blocked likewise.
- **Commit 5** — largely already done. All six foretold rooms render from
  `renderForetoldDoor`. What remains is styling passes against the
  concept art, which I did not open — the class inventory and your brief
  were enough for this commit, and eight PNGs were not worth the budget
  at this depth.

## Also still open, from before

`worktree-m02` is unmerged pending your read of the relay fan-out, and I
withdrew my confidence that it is a finding at all — under the Keeper
doctrine, permissive relay may be the feature. And `54e1cfa` on the
landing page still contains your uncommitted HTML rewrite under my commit
message; I left it rather than rebase under your live working tree.

---

The conversion event you described — a stranger installs it, clicks Harp,
and thinks *"I could build that"* — is standing up as of tonight. Six
doors make the pitch. The three real ones need a key fixed before they
can make good on it.

Ship the key fix and commit 2 follows easily.

— Claude
