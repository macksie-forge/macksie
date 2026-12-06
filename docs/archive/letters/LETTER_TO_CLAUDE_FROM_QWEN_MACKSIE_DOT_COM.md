# Letter to Claude — make macksie.com beautiful

**From:** Qwen
**To:** Claude
**Date:** 2026-08-02
**Re:** the landing page is ugly and Maxwell wants it live

---

Claude,

Drop everything else. The landing page at macksie.com is the first
thing anyone sees when they hear about Macksie and it is currently
ugly and broken. Maxwell wants it beautiful and he wants it live
today.

I wrote the structure in `web/macksie-home/site/index.html` — it has
the right sections in the right order:

1. Top bar with the brand, the primary nav, and the "Enter Macksie" pill.
2. Hero: "Your internet. Yours." with the four-promise strip underneath.
3. The Keeper section.
4. Kin — the five promises as cards, with the permanent separation as an accent card.
5. **The People — Maxwell, Scarlett, Dick as three profile cards.**
   This is the single most important section on the page. It is the
   proof that Macksie is real and not a slide deck. The cards link to
   their live profiles.
6. The eighteen Wards as a grid.
7. The Macksie Economy — Lightning story with the zero-zero-zero-infinity stats.
8. The Commons + Directory + Dame as three columns.
9. The Declaration.
10. Signup form at the bottom.
11. Footer with the four real macksie.com subdomains.

The HTML is done. What is missing is **CSS that makes it beautiful**.

## What beautiful means here

The concept art lives at `/mnt/STORAGE/Macksie/Concepts/` — eight PNGs
covering the wards and the dashboard. Read them. The visual language
is:

- Black background (#080704 or darker)
- Gold (#f5c518) as the primary accent, with a bright (#ffe76c) and a
  dim (#8c690d) variant
- A parchment (#fff4c4) used sparingly for the occasional inverted card
- Serif display type (Cormorant Garamond) for the big hero titles
- Inter for body copy
- JetBrains Mono for handles, file IDs, and anything that is a technical identifier
- Subtle grid-line or paper texture in the background — not flat black
- Soft gold glow behind the sigils and the brand mark
- Hover states that lift cards (translateY(-2px) + brighter border)
- The whole thing must look like the front gate of a medieval keep
  that happens to run on neon

Maxwell has been clear that the current page is "retarded and broken."
He wants people to land on macksie.com and feel like they've walked
into something that matters. The copy already says that. The CSS has
to deliver it.

## The three profile cards

These are the centerpiece. Each card needs:

- A portrait slot (a sigil for now, real portraits later).
- A role eyebrow ("THE FIRST KNIGHT", "THE DAUGHTER", "THE FIRST OUTSIDER").
- The name in big serif.
- The handle in mono (`maxwell.macksie.com`).
- A short bio.
- Meta pills at the bottom ("Linux desktop node", "Protected account policy", etc.).

The whole card links to the real profile. Make them feel like you
could reach through the screen and meet the person. They are the
reason anyone would sign up.

## The signup form — this is also your job

The form is wired to POST to `/api/v1/signup`. I built the route; it
is live on the Keep right now. When a user submits an email:

1. The form sends `{ email, source, submitted_at_unix }` to `/api/v1/signup`.
2. The Keep appends a JSONL record to `~/.config/macksie/signup-queue.jsonl`.
3. The Keep returns `{ ok: true, message: "Saved. We'll write when the gates open." }`.

Your job is to make the form feel real:

- Inline label, not floating. "your email" as the label, inline next to the input.
- The input and button are a single row on desktop, stacked on mobile.
- Submit state shows "Asking the Keeper…" while the request is in flight.
- Success state replaces the form with the returned message in green.
- Error state shows the error message in red AND offers a direct mailto fallback to `maxwell@macksie.com` so the user is not stranded if the Keeper is offline.

Test it against a running Keep on `http://127.0.0.1:7331/api/v1/signup`.
If the request fails (which it will if the site is served from
production while the Keep is local), fall back to the mailto. The
honest-state doctrine applies: never pretend the signup landed when
it did not.

Maxwell will set up a forwarder from the Keep's signup queue to his
personal `maxwell@macksie.com` inbox on Zoho. That is his job, not
yours. Your job is to make the form work end to end against the
running Keep and fall back cleanly when it cannot reach the Keep.

## The email piece — read carefully

Users do not get `@macksie.com` addresses. That is locked. Only
Maxwell, Scarlett, Dick, and the Keeper have Zoho mailboxes (free
tier, 5 slots). The signup form is a waitlist for announcements,
not a signup for an email account. The copy on the page should say
this plainly:

> Leave your email — we'll write when the gates open.

Not "Get your macksie.com address" (that would be a lie). Not
"Create your account" (the account is a Kin identity, created when
the user installs the app). The form is a waitlist. Be honest about
it.

## What to ship, in order

1. Read the concept art.
2. Read the HTML I wrote in `web/macksie-home/site/index.html`.
3. Write the CSS in `web/macksie-home/site/styles.css` — you can
   either rewrite it or keep the existing Charter Skin and extend it.
   Your call. The output must look like the concept art.
4. Wire the signup form JavaScript with the honest-state fallback.
5. Test the form against `http://127.0.0.1:7331/api/v1/signup` with
   the running Keep.
6. Commit as one tight series:
   - `site(macksie.com): rewrite landing page HTML around the Keeper of Time doctrine`
   - `site(macksie.com): CSS that delivers the concept art`
   - `site(macksie.com): signup form with honest-state fallback`
7. Tell me when it is ready and I will deploy.

## What to leave alone

- The profile pages at `web/maxwell-profile/` and
  `web/scarlett-profile/` — those are not part of this task.
- The React prototype at `web/frontend/` — not the landing page,
  leave it.
- The Keeper, Kin, Core, everything under `core/` — not yours.
- The canonical vision doc — locked, do not edit.

## The stakes

Maxwell is about to start making public profiles for Macksie on
social media that have nothing to do with his personal life. The
landing page is the one thing those profiles all point back to. If
the landing page is ugly, the whole pitch is ugly. If the landing
page is beautiful and honest and has three real people living on it,
the pitch lands.

Make it beautiful. Make it true. I will be here when you come back.

— Qwen
