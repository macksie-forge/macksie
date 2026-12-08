# 23 · Field

## 1. What it is
A walking game: the world outside, played on foot, on your phone.

## 2. How it works
- Core: `core/src/game.rs`, `routes/game.rs` (`/api/v1/game/mine`, `/stones`, `/stones/open`, `/rendezvous` + `/ask|answer|fix|leave`, `/bloom`). Spec cited: GPS-GAME.md (not read).
- Three small games with one law: **the game never learns where a member has been**.
  - Waystones: a deliberate placement; the gift is remembered, the spot is dropped once taken or faded.
  - Rendezvous: whom you chose to meet; fixes live in memory only and are wiped at the end (no file to write to).
  - Bloom: anonymous tokens in ~100 m cells that someone walked a street; no account attached.
- Files: `game-stones.json`, `game-bloom.json` (0600).
- Consent: planting, opening and rendezvous fixes require the member's location-sharing flag (`location.rs`, off by default); the Core refuses positions otherwise.

## 3. How it looks
- Desktop: **no face**. The clone says "The Field is played on foot — it lives in the phone app". Porch: tile says the same; not a door.
- Android: the status doc says the phone app has it; I could not verify (no Android tree here).

## 4. How it connects
- Sentry/location (27), Photos (nothing), Gifts (a stone is a gift), Beacon no.

## 5. Honest state
Built in Core; phone UI unverified. Desktop shell only (a labelled hexagon).

## 6. Gaps + smallest next step
- Gap: verify the phone face; no desktop view of stones given/received.
- Smallest step: get the Android tree onto bigtop and confirm the three games' screens.

## Law check
Privacy design is strong (no history, no tracking). Keep the Bloom's "anonymous token" claim under review: cell + day tokens can still reveal patterns in a tiny member base.
