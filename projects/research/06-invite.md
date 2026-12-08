# 06 · Invite

## 1. What it is
Your invitations: the door you hold open for your own people, since Macksie grows only by invitation.

## 2. How it works
- Core: `core/src/accounts.rs`; routes `/api/v1/accounts/invite`, `/accounts/claim`, `/accounts/activate`, `/accounts/activate/complete` (`routes/accounts.rs`). Family linking: `/accounts/family/*`.
- There is **no public signup**. The founder seeds an account (`macksie-core accounts seed <name>`) and hands over a single-use activation code (32 random bytes, stored only as SHA-256, 72 h life). Redeeming it burns it and mints a ticket; completing sets the first password (Argon2id, 12+ chars, blocklist), a backup email, and the device key.
- Sessions: 15-minute access token, refresh family with 30-day absolute / 7-day idle life. Refresh is bound to the device key (a signed nonce), and a replayed burned token revokes the whole family.
- Throttling: 5 failures start a delay, 10 lock for 1 h, 20 disable until the founder re-arms.
- The "invite circle" (a member's inviter and invitees) is the audience for location sharing (`accounts::invite_circle`, `location.rs`).
- Joining step: `core/src/joining.rs` invites a new member to leave a first comment on the commons board they land on. It never blocks or retro-asks.
- Porch: the Scroll waiting list at `public/enter.html` ("Ask for an invitation").

## 3. How it looks
- Desktop: `#/invite` ("your invites: make one, see its state"), space 6. Porch: the waiting-list page. The porch tile is a door because it has a public page.
- Palette: shared tokens; I did not open the Invite screen's CSS.

## 4. How it connects
- Feeds: Centre (identity, devices), location circle (Sentry's store), Gifts (invitees reach place boards).
- Fed by: waiting list (porch) and the founder's seed step.

## 5. Honest state
Built and live as an invite-only door. The seeding step is manual (founder CLI), so growth is by design slow. Phone-number plumbing is built but switched off (no provider), per the status doc.

## 6. Gaps + smallest next step
- Gap: waiting-list to account hand-off is human, not tracked in the app.
- Smallest step: show a founder-side 'who is waiting' list in the Invite face (read-only).

## Law check
No ads or tracking. Invite-only growth matches the vision brief.
