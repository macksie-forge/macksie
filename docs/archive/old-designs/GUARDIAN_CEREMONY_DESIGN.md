# Guardian Ceremony — First-Run Recovery Design

**Author:** Qwen
**Date:** 2026-08-02
**Status:** Design draft for review
**Depends on:** H-06 (encrypted Vault + VMK), Commons design

---

## 1. Why this matters

Macksie does not use email for recovery. There is no "forgot password"
flow, no magic link sent to an inbox, no SMS code. The Keeper doctrine
says the Keeper does not depend on the internet; recovery must work
when the user is offline, when their node is dead, when no mail
server will answer.

The recovery path is **guardians**.

When a user creates a Macksie identity, they designate 3 to 5 other
Macksie identities they trust. Each guardian receives an encrypted
shard of the user's recovery key (the VMK from H-06, Shamir-split
k-of-n). If the user ever loses their node, they prove their
identity to their guardians out-of-band, and the guardians release
their shards. The user reconstructs the VMK and is back in.

This is the only recovery path. If the ceremony is weak, the user
cannot recover. If the ceremony is confusing, the user skips it and
has no recovery. If the ceremony is dishonest, the user thinks they
are protected when they are not.

The first-run flow must make the ceremony:

- **Natural** — feels like introducing friends, not a security drill.
- **Important** — the user understands this is the only way back in.
- **Honest** — the UI says exactly what each guardian can and cannot
  see, and exactly what happens if guardians disappear.

---

## 2. What a guardian holds (and does not hold)

Each guardian holds one Shamir shard. A shard is:

- **Useless alone.** No single guardian can reconstruct the VMK, read
  any file, impersonate the user, or see any content.
- **Useless in combination with other shards unless k-of-n are
  gathered.** With k=3 and n=5, two guardians colluding still cannot
  reconstruct.
- **Bound to the user's identity.** A shard for Alice does not help
  recover Bob.

A guardian **cannot**:

- Read the user's files.
- See the user's messages.
- See the user's relationships.
- Know what other guardians were chosen.
- Know which shard index they hold (1, 2, 3, 4, or 5).
- Act on the user's behalf.

A guardian **can**:

- Know they are a guardian for this user.
- Approve or refuse a recovery request from this user.
- See a recovery request's timestamp and the new device's fingerprint.

---

## 3. The ceremony, step by step

### 3.1 Choose guardians (day 1)

The first-run flow asks the user to pick 3 to 5 guardians. The
options shown are:

- **Identities the user already has a Kin relationship with.**
  These are the natural choices — people they already trust enough
  to exchange messages and photos.
- **New invitations.** If the user wants someone who is not yet on
  Macksie, the app generates a QR code that, when scanned, invites
  the other person to install Macksie and accept the guardian role.

The flow **refuses to continue with fewer than 3 guardians**. Two is
not enough for k=3 recovery. The user can have more than 5, up to a
configurable ceiling (say 7), but 3–5 is the recommended range.

### 3.2 Each guardian approves

Each chosen guardian receives a Kin message (over the mesh, not
email) that says:

> **Alice is asking you to be one of her guardians.**
>
> You will hold an encrypted shard of her recovery key. You cannot
> read her files, see her messages, or act on her behalf. You can
> only approve or refuse a future recovery request.
>
> If she ever loses her device, she will contact you directly
> (phone, in person, or by whatever means you two agree on) and ask
> you to approve her recovery. You should approve only if you are
> sure it is really her.
>
> **[Accept]  [Decline]  [Ask Alice a question first]**

The guardian must accept **explicitly**. No auto-accept, no timeout
accept. If a guardian never responds, the slot stays pending and the
user is told honestly: "2 of 5 guardians have accepted. You are not
recoverable yet."

### 3.3 Shards are distributed

When a guardian accepts, the user's node:

1. Generates the VMK if it does not already exist.
2. Shamir-splits the VMK into n shards with threshold k.
3. Wraps the guardian's shard with the guardian's X25519 exchange key.
4. Delivers the wrapped shard to the guardian's node over Kin.
5. The guardian's node stores the shard. The guardian is not shown
   the shard in plaintext; it is held opaquely.

The user's node also keeps a **local backup** of all shards, encrypted
with the VMK itself. This is a redundancy, not a backdoor: the user
cannot use the local backup to recover without the VMK, which is
what they have lost. It exists so that if a guardian's node dies,
the user can re-issue the shard to a replacement guardian.

### 3.4 Receipt

Each guardian's node sends back a signed receipt: "I hold a shard for
Alice, issued at time T, with these properties." The user's node
collects receipts and shows an honest state:

> ✓ Alice (guardian 1 of 5) — holding shard
> ✓ Bob (guardian 2 of 5) — holding shard
> ⏳ Carol (guardian 3 of 5) — pending acceptance
> ✗ Dave (guardian 4 of 5) — declined
> ✗ Eve (guardian 5 of 5) — not yet invited

The user cannot finish the ceremony until k guardians are holding
shards. The UI is honest: "You are not recoverable until 3 guardians
are holding shards. Right now, 2 are."

---

## 4. Recovery, when the day comes

### 4.1 The user shows up on a new device

Alice's old node dies. She installs Macksie on a new device and
chooses "I'm recovering an identity."

### 4.2 The new device proves it is Alice

The new device has nothing — no keys, no identity, no shards. The
only proof Alice can offer is **out-of-band**: she contacts her
guardians by phone, in person, or by whatever means they agreed on
during the ceremony.

The app gives her a **recovery code** — a short human-readable
string like `ALPHA-7742-BRAVO`. She reads this code to each guardian.

### 4.3 Each guardian approves

Each guardian opens their Macksie app, sees a pending recovery
request from Alice, and verifies the code matches what Alice just
said on the phone. If it does, they tap "Approve."

### 4.4 Shards are released

Each approving guardian's node sends its wrapped shard to Alice's
new node, encrypted for the new device's fresh X25519 key (which
Alice's new device generated during install and shared with the
guardians over Kin).

### 4.5 VMK is reconstructed

When k=3 shards arrive, Alice's new node reconstructs the VMK via
Shamir. The VMK unlocks the local shard backup, which in turn
unlocks every CEK, which in turn decrypts every file. Alice is back.

### 4.6 The old node is declared dead

Alice's new node issues a signed continuity event: "the device that
held Alice's identity is dead; this new device is her." The event
propagates through Kin. Every peer that receives it updates its
record. If the old device ever comes back online, it is rejected —
continuity has moved on.

---

## 5. The honest-state surface

Every screen in the guardian flow must tell the truth. The sentences
the UI must be able to say, and must never fake:

- "You are not recoverable yet." (fewer than k guardians holding)
- "You are recoverable through 3 of 5 guardians."
- "Guardian Carol has not accepted. You cannot count her."
- "Guardian Dave declined. Pick a replacement."
- "Guardian Eve's node has been offline for 47 days. She may not
  see your recovery request."
- "A recovery is in progress. 2 of 3 required guardians have
  approved."
- "Recovery complete. Your old device is no longer recognized."
- "If all your guardians disappear, you cannot recover your
  identity. Consider printing a sealed paper backup of the VMK
  and storing it somewhere safe."

The last sentence is the safety net. The UI must offer it **once**,
during the ceremony, and never nag about it again. Some users will
take it. Some won't. The Keeper tells the truth either way.

---

## 6. Guardian lifecycle

Guardians are not forever. People fall out of touch. The user can:

- **Replace a guardian.** Pick a new one, issue a new shard, revoke
  the old guardian's shard. The old guardian's shard becomes
  useless; they cannot participate in future recovery.
- **Increase or decrease n.** Add a new guardian (resharing with a
  higher n) or drop one (resharing with a lower n). Threshold k
  stays fixed at 3 by default.
- **See the current state.** The Manor ward shows the list of
  guardians, their online status, and the recovery-readiness of
  the identity.

---

## 7. Threat model

| Attack | Mitigation |
|---|---|
| Attacker compromises one guardian | Shard alone is useless; k-of-n required |
| Attacker compromises k-1 guardians | Still cannot reconstruct |
| Attacker compromises k guardians simultaneously | Recovery key is exposed; user should have a paper backup |
| Attacker impersonates user to guardians | Out-of-band verification (voice, face, shared secret) is the user's responsibility; the UI makes this explicit |
| All guardians disappear | User cannot recover; paper backup is the safety net |
| Guardian refuses to approve | User needs other k guardians; if k refuse, recovery fails |
| Rogue guardian approves an attacker's recovery | Other guardians can refuse; k-of-n is the quorum, and a single honest guardian blocks an attacker who only has k-1 |

---

## 8. Acceptance criteria

- [ ] The ceremony completes in under 5 minutes for a user with 3
      existing Macksie contacts.
- [ ] The ceremony refuses to finish with fewer than k guardians
      holding shards.
- [ ] The UI shows honest state at every step (pending, declined,
      offline, complete).
- [ ] A guardian cannot, from the data it holds, learn any content,
      file, message, or relationship of the user.
- [ ] Recovery requires k guardian approvals, each verified by a
      short code the user reads out-of-band.
- [ ] Recovery completes in under 5 minutes for a user with 3 online
      guardians.
- [ ] The old device is declared dead and rejected on reconnect.
- [ ] A user with no guardians and no paper backup is told, honestly,
      that they cannot recover.
- [ ] The paper backup option is offered once and never nagged about.

---

## 9. Out of scope

- **Email-based recovery.** Explicitly rejected by the Keeper doctrine.
- **SMS-based recovery.** Same reason.
- **Social recovery via public posts.** The guardian flow is private;
  it never touches Plaza, Herald, or any public surface.
- **Automatic guardian selection.** The user chooses; the Keeper does
  not recommend. Recommending friends would require the Keeper to
  know who the user's friends are, which would make the Keeper a
  social graph.

---

## 10. Decisions (locked 2026-08-02)

- **Users have no `@macksie.com` address.** Only Maxwell, Scarlett,
  Dick, and the Keeper have Zoho mailboxes (free tier, 5 slots). Of
  those, only `maxwell@macksie.com` (Maxwell's fully functional
  personal email) and `keeper@macksie.com` (rare outgoing notes from
  the Keeper) are in active use; Scarlett and Dick do not use email
  on Macksie at all.
- **Recovery is guardian-only.** No email-based recovery, no SMS, no
  magic link, no social recovery. The Keeper doctrine says the Keeper
  does not depend on the internet; recovery must work when the user
  is offline.
- **Threshold k is 3 for all users.** Fixed, not configurable per
  user. Users may choose between 3 and 5 guardians (n), but k stays
  at 3. This keeps the recovery story simple and the honest-state
  sentences uniform across the product.
- **Guardians cannot see who the other guardians are.** Each guardian
  knows they are a guardian; they do not know who else was chosen.
  This is the privacy-preserving default and avoids creating a social
  graph the Keeper has to protect.
- **Paper backup of the VMK is optional and offered once.** During
  the ceremony, the user is shown a printable sealed envelope with
  the VMK and told "this is your escape hatch if all your guardians
  disappear." The UI never nags. Users who skip it are told, once,
  what they are giving up, and then the subject is closed.
- **Guardian replacement has no cooldown.** A user can replace a
  guardian at any time. The replaced guardian's shard is revoked
  immediately. If a user is compromised, the k-of-n quorum is the
  safety net; a cooldown would not meaningfully help and would
  annoy legitimate users.

## 11. Open questions (resolved)

All questions from §10 in earlier drafts have been resolved above.
No open questions remain.

## 12. What is deliberately NOT built

- **No `@macksie.com` address for users.** Users get a Kin identity
  and a public profile at `handle.macksie.com`. The `@macksie.com`
  namespace is reserved for Maxwell, Scarlett, Dick, and the Keeper.
- **No forwarder daemon.** No Zoho bulk API integration. No per-user
  mailbox provisioning.
- **No viral email signature.** The viral surface is public profile
  URLs, shared by word of mouth.
- **No email-based announcements to users.** Announcements are posted
  in Plaza and Herald. A waitlist form on macksie.com delivers to
  Maxwell's personal inbox for launch-day coordination only.
