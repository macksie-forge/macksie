# Attestation and Recovery — staying verified without an overlord

**Status:** design proposal, 2026-08-01. Extends Kin. Nothing implemented yet.

Goal, in Maxwell's words: *everyone verified, confirmed monthly, but
freedom-oriented.*

The tension is real. "A verified phone is required to have an account" makes
whoever checks the phone the authority over who exists. That is a central
identity provider, which the charter forbids, and it means the network stops
working when macksie.com does.

This design gets the verification without creating the authority.

---

## The three moves that resolve it

### 1. Separate *proof of control* from *identity validity*

The protocol never asks "is this person verified?" before letting them exist.
An identity is a keypair; it needs nobody's permission. What verification
produces is an **attestation** — a signed, expiring statement that somebody
checked something at a point in time.

Others then decide what an attestation is worth. That is a market of trust,
not a gate.

### 2. Anyone can be a verifier

macksie.com runs a verifier. So can a friend, a business, a community, a
family member. An attestation names who issued it, and each Ward or peer
chooses which issuers it trusts.

One verifier is a gatekeeper. Many verifiers is a reputation system. The
difference is whether refusing you costs the refuser anything.

### 3. Attestations expire rather than accounts being banned

Monthly re-confirmation is not an account check. It is a **renewal**. Miss
it and the badge goes stale — the identity is untouched, its data is
untouched, its Pocket is untouched.

The UI states this honestly, in the project's existing vocabulary:

```
CONTACT VERIFICATION
Phone      verified 3 days ago        ✔ current
Email      verified 41 days ago       ⚠ expired
```

Never "account suspended". Nobody has that power, deliberately.

---

## Attestation object

```
Attestation {
  attestation_id
  subject_identity        maxwell.macksie.com
  claim_type              phone_control | email_control | node_liveness | human_vouch
  claim_digest            HMAC(verifier_salt, claim_value)   // NOT the phone number
  issuer_identity         verify.macksie.com
  issued_at_unix
  valid_until_unix        issued_at + 30 days
  signature               Ed25519, by the issuer
}
```

Two properties matter more than the rest:

**The phone number is never stored.** The verifier keeps
`HMAC(salt, +1555...)`, not the number. That is enough to answer "has this
number already claimed an identity?" without ever holding a directory of
users' phone numbers. A breach of the verifier leaks nothing but opaque
hashes.

**The attestation lives on the subject's own node.** The verifier signs it
and hands it over. It is presented by the user, like a passport, not looked
up in a central register. The verifier can stop renewing; it cannot reach
into anyone's node and delete anything.

## Monthly renewal, automatically

The user's own Core does this — it is a background job on their machine, not
a summons from a server:

1. Core notices an attestation is within 7 days of expiry.
2. It asks the issuer for a challenge.
3. The user confirms — a tapped code, or a link in the email.
4. New attestation, new 30-day window.

If the issuer is unreachable, Core retries and reports the state honestly:
`verification renewal pending — issuer unreachable since Tuesday`. It does
not lock anything.

---

## Recovery — the part phones are bad at

Phone-based recovery is what SIM-swap attacks exist to defeat. So a phone is
allowed to be **one** factor and is never sufficient alone.

Recovery reuses the Treasury quorum idea, because it is the same problem:

```
RECOVERY SET                    3 of 5 required
  Phone (this device)           ✔ healthy
  Desktop                       ✔ healthy
  Laptop                        ✔ healthy
  Sister — scarlett.macksie.com ✔ accepted
  verify.macksie.com            ✔ current
```

- **Your own nodes** each hold a share. Devices you already control.
- **Kin relationships** can hold a share — a real person who knows you and
  must actively approve. This is the strongest factor and the one platforms
  cannot offer.
- **A verifier** may hold *at most one* share. Never enough to act alone.
  This is the load-bearing rule: it means macksie.com can never recover, and
  therefore never seize, an identity.

Recovery re-issues device keys under the existing identity. It does **not**
touch Treasury funds — those have their own quorum, deliberately separate, so
that compromising identity recovery does not compromise money.

### Threshold health is always visible

Never silently weaken. Removing a node that drops you to 2-of-5 warns first,
in plain words: *"You would have two ways back in. Losing one more device
would lock you out permanently. Nobody at Macksie can undo that."*

---

## So what does "required" mean?

Maxwell can require what he likes **in his own namespace**, because he owns
the domain and carries the abuse burden for it:

> To hold a free `NAME.macksie.com` identity, keep a current phone
> attestation.

That is a **namespace policy**, enforced by the registry that hands out
`*.macksie.com` names. It is not a protocol rule. The distinction is the
whole ballgame:

- Let the name lapse and you lose the *name*, not the identity, not the data,
  not the money. Your node keeps running under its key.
- Anyone self-hosting `me.mydomain.com` needs no phone, no email, nobody's
  approval.
- Scarlett, or anyone who should not have a phone number, can hold a name
  under a guardian's attestation instead.

Everyone on macksie.com ends up verified monthly, which is what was asked
for. And the network still works with macksie.com switched off, which is what
was promised.

---

## Zoho mailboxes

Per Maxwell's decision: an **optional perk, separate from identity**. Offered
at signup, never required, never load-bearing. If Zoho or macksie.com
vanishes, nobody's node notices.

---

## Implementation sketch

New Core module `attestation.rs`, following the existing shape of `kin.rs`:

1. `Attestation` type, Ed25519-signed, with expiry.
2. `AttestationStore` in the Core state dir, alongside the Kin ledger.
3. Routes: list, present, request renewal.
4. Renewal background job, same pattern as the outbox flusher.
5. Verifier service — a small separate binary, like `directory/`, so the
   trust boundary is visible in the source tree.
6. Recovery shares: Shamir over a recovery secret, shares delivered as Kin
   events to the chosen holders.
7. Sentinel Ward surfaces recovery-set health continuously.

Steps 1 to 4 are ordinary work. Step 6 touches key material and belongs in
the same review as the wallet.

---

## The rule to keep

**A verifier can decline to vouch. A verifier can never delete, freeze, or
recover an identity.**

If a future change would let macksie.com restore someone's account by itself,
that change has turned Macksie into the thing it exists to replace.
