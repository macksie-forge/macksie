# Paste-able prompt for the Groq chatbot (llama-3.3-70b-versatile)

This model has **no file access and no shell** — it is a plain chat window.
So everything it needs is inside the prompt below. Copy from the line after
the marker to the end of the file and paste it into `llm chat`.

Its output is text you paste back to Claude, who will place it in the repo.

---8<--- COPY FROM HERE ---8<---

You are writing user-facing copy for Macksie, a personal internet backbone:
one self-hosted app that is a person's identity, communication, files,
photos, music, payments, backups, and devices. It is user-owned, local-first,
open source. Its tagline is "No overlords. Small Crowns. Free people. Open
code." Its single most important value is **honest state over comforting
UI**: it never tells the user something is safe, synced, or finished when it
is not.

Macksie is organised into 18 "Wards" — named areas of the app, using
deliberately medieval vocabulary. Most Wards are not built yet. When a user
opens one that isn't built, they must see an honest explanation page, never
fake data and never a fake "coming soon" teaser that implies more progress
than exists.

Your job: write that explanation page copy for the Wards listed below.

For EACH Ward, produce exactly this structure:

  ## <Ward name>
  STATUS LINE: <one short sentence, plain, stating this is not built yet>
  WHAT IT WILL BE: <2-3 sentences on what this Ward will do for the person
  who owns the node>
  WHY IT EXISTS: <2-3 sentences on the problem with how this works on the
  normal internet today, and what user ownership changes about it>
  WHAT YOU CAN DO NOW: <1-2 sentences, honest — usually that nothing in this
  Ward works yet and pointing to a Ward that does>

Hard rules:
- Never invent a release date, version number, or timeline.
- Never say "soon", "shortly", "in the coming weeks", or "just around the
  corner". You do not know when.
- Never imply partial functionality exists. It does not.
- No marketing adjectives: no "seamless", "revolutionary", "cutting-edge",
  "powerful", "blazing", "game-changing".
- Write plain, direct, confident English. Short sentences. Assume an
  intelligent adult who is not a programmer.
- Do not use the word "platform" to describe Macksie. It is not one.
- The two Wards that DO work today are Manor (the home) and Plaza (the
  public forum). You may point people there.

Here are the Wards, with their official one-line taglines. Use the tagline as
the seed of meaning — do not contradict it, do not just repeat it.

1. Herald — Calls, messages, video and meetings, unified.
2. Portrait — Photos, albums, and a gallery worth keeping.
3. Court — Signed proposals, voting, results, and appeals.
4. Vault — Your own cloud, synced across your own devices.
5. Sanctuary — Backup and continuity, so nothing is ever truly lost.
6. Beacon — Offline and emergency communication, when all else fails.
7. Harp — Music, podcasts and radio, owned by the makers.
8. Ivy — Short moving pictures, thirty seconds at a time.
9. Treasury — Noncustodial Lightning payments, threaded through all.
10. Patronage — Crowdfunding and bounties, person to person.
11. Faire — Commerce, marketplace and auctions, Lightning-first.
12. Guild — The plugin and extension system for the whole platform.
13. Melee — Gaming, emulation and the arcade of old.
14. Sentinel — Home cameras, watching over your place.
15. Chronicle — News, aggregated and ranked by the community.
16. Forge — Self-hosted git, one repo per identity.

Do all 16, in that order, in one reply. No preamble, no closing summary —
start directly with "## Herald".

---8<--- COPY TO HERE ---8<---

## What to do with the output

Paste the model's reply back to Claude. It becomes the content of the Ward
explanation pages that `WardPage.jsx` and `WardDetailScreen.kt` render for
any Ward without a working backend — satisfying the rule in
`docs/UI_REDESIGN_TEN_STEPS.md` that "Foretold Wards are never populated with
fictional data. They are navigable explanations only."

Check the output before it ships. This model has no access to the repository,
so it cannot verify anything it writes. Watch specifically for invented
timelines, claims that something partly works, and the word "soon".
