# 26 · Wake

## 1. What it is
A silent knock that tells a sleeping phone that someone wants you, without saying who or what.

## 2. How it works
- Core: `core/src/wake.rs`. When a Talk message lands, the Core POSTs a body of just `talk:<newest message id>` to a self-hosted ntfy topic (`CoreConfig::wake_base_url`). No content, no sender name.
- Topic: first N hex chars of SHA-256 of the member's per-member wake secret, under a fixed prefix. The secret is revealed only to that member's session via `/api/v1/accounts/me`; the Android codec carries an identical test vector (stated in the header, not verified by me).
- Fire-and-forget: a dead ntfy never fails a send. FCM is refused on principle ("two wake channels, not one").
- The phone, on a knock, fetches the words from the Core with its own session.

## 3. How it looks
- Desktop: no face ("The Wake is the phone's ear — a knock, not a room"). Porch: tile says it lives in the app. The phone has a Wake panel (status doc and header); not verified here.

## 4. How it connects
- Talk (the only trigger found), Accounts (wake secret), Planner reminders (the status doc lists Wake as a locked reminder channel; not verified in code).

## 5. Honest state
Built (Core half); phone half unverified. It depends on a self-hosted ntfy being up.

## 6. Gaps + smallest next step
- Gap: confirm the ntfy is running and the phone subscribes; other apps (Mail, Gifts) do not knock.
- Smallest step: a Core status line "wake server reachable: yes/no" in the Centre.

## Law check
Strong: content-free, no third-party push vendor.
