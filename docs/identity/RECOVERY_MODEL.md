# Recovery Model

**Status:** Design specification. Not yet implemented.
**Derived from:** Macksie Founder Network handoff specification.
**Last updated:** 2026-08-02

---

## Overview

A person can lose any combination of: their address, their device, their data, their node. These are four distinct failures, and Macksie treats them as four distinct recovery operations. Conflating them creates privilege escalation — a common failure mode in every centralized identity system that has ever existed.

**The rule is absolute:** recovering an address does not auto-decrypt content. Recovering a VM does not grant identity ownership. Recovering data does not restore the address. Each operation has its own proof requirements, its own audit trail, and its own scope of authority.

---

## The Four Recovery Operations

### 1. Address Recovery

**Regains control of:**
- `name.macksie.com` (hostname and published profile)
- `name@macksie.com` (messaging address)

**Mechanism:** Updates the central registry binding the name to a new identity key or device set.

**Does NOT grant:**
- Decryption keys for any Vault object
- Access to message history
- Identity-key ownership
- Any Kin capability held by the prior device set

Address recovery restores the name. It does not restore the person.

### 2. Identity Recovery

**Authorizes:** Replacement devices while preserving the Kin identity — the same Ed25519 key epoch chain, the same relationships, the same grants and revocations.

**Mechanism:** A new device is introduced into the identity's trust chain with signed authorization from an existing proof-of-identity.

**Does NOT grant:**
- Content-decryption keys (those live in the Vault, separately)
- Automatic address recovery (the name may still be pointed elsewhere)
- Node administration authority

Identity recovery keeps the person intact across a hardware transition. It is the operation Kin was designed to make honest.

### 3. Content Recovery

**Restores access to:** Encrypted Vault data, messages, files, and backups.

**Mechanism:** The Vault's per-object key hierarchy is re-wrapped to a new device key, using a recovery seed, an authorized recovery contact's attestation, or an existing device that still holds the wrapping key.

**Does NOT grant:**
- Address control
- Identity-key authority beyond the recovered content
- Node administration

Content recovery restores what the person stored. It is governed by the Vault's own permission model — storage, content access, and recovery are three separate permissions, and this operation exercises only the third.

### 4. Node Recovery

**Rebuilds or migrates:** The personal-node software and storage onto new hardware. This is the Macksie Core binary, its configuration, its mesh peer cache, its local database, and its replication fragments.

**Mechanism:** Software installation, configuration restoration, fragment re-replication from the Commons.

**Does NOT grant:**
- Identity ownership
- Content decryption
- Address control
- Any Kin capability

Node recovery restores the machine. The person, the name, and the data are separate concerns.

---

## Preferred Recovery Methods

In order of trust strength:

1. **Existing authorized device** — strongest proof; the identity already trusts this hardware
2. **Passkey** — platform-authenticated, phishing-resistant
3. **Second passkey** — independent of the first, held separately
4. **Hardware security key** — FIDO2/WebAuthn device, physically separate
5. **Printed recovery kit** — offline, air-gapped, physical possession required
6. **Encrypted recovery file** — stored separately from the primary device, decrypted with a key the user controls
7. **Approved recovery contact** — a person the identity has pre-authorized to attest on their behalf
8. **Guardian recovery authority** — for protected accounts (see Scarlett's Recovery and Protection below)

Each method may be used alone for low-risk operations or combined for sensitive recovery.

---

## Optional Supporting Methods

These may supplement the preferred methods but cannot independently authorize recovery:

- **Outside email notification** — sends a recovery alert to a non-Macksie email address, providing an out-of-band signal
- **Telephone notification** — voice or text alert to a registered number
- **Delayed assisted-recovery process** — a time-locked procedure that allows existing trusted devices to cancel before it completes

---

## Methods That Must Never Independently Authorize Recovery

No single one of the following may be sufficient to recover any Macksie identity, address, content, or node:

- SMS code
- Email link
- Customer-support discretion
- Security questions
- Name and birthdate
- Billing information
- Control of the person's `@macksie.com` address (circular — sending recovery to the inaccessible address is the failure, not the solution)

These methods are either too easily intercepted, too easily socially engineered, or logically circular in the failure they are meant to resolve.

---

## High-Risk Recovery Protocol

When recovery involves a lost primary device, no existing authorized device, or a sensitive protected account, the following protocol applies in full:

1. **Notify all trusted devices** — every device currently authorized under the identity receives a recovery-in-progress alert
2. **Notify optional outside contacts** — non-Macksie email or phone, if registered
3. **Freeze hostname transfers temporarily** — the address cannot be reassigned during the cooling-off window
4. **Freeze public publishing temporarily** — no new public content from the identity while recovery is in flight
5. **Allow existing trusted device to cancel** — any still-active authorized device can veto the recovery
6. **Cooling-off period if no strong device proof** — if the recovery relies only on weak or supporting methods, enforce a mandatory delay before the recovery completes
7. **Revoke lost device keys after success** — the key epoch advances; the lost device's signing key is tombstoned in the continuity ledger
8. **Generate fresh recovery material** — new recovery kit, new passkeys, new encrypted recovery file; the old material is no longer valid
9. **Record in private audit log** — every step, timestamped, signed, stored in the identity's private Chronicle
10. **Never expose recovery status publicly** — no public profile field, no registry entry, no error message, no metadata leak reveals that a recovery is in progress or has occurred

---

## Two Independent Proofs for Sensitive Recovery

Sensitive recovery (lost primary device, protected account, or full identity restoration) requires two independent proofs drawn from different categories. Valid combinations include:

- Recovery kit + trusted contact
- Existing device + new passkey
- Recovery kit + verified outside email
- Two authorized recovery contacts

Two proofs from the same category (e.g., two recovery kits stored in the same location) do not satisfy this requirement. Independence means a single point of physical or social compromise cannot satisfy both.

---

## Scarlett's Recovery and Protection

Scarlett's account is a protected account. Maxwell is the designated Guardian with narrow, enumerated authority. The design principle is: a Guardian maintains the infrastructure; the Guardian does not become the person.

### Maxwell MAY

- Maintain the VM that hosts Scarlett's node (hardware, OS, uptime)
- Install signed software updates to Scarlett's node
- Operate backups of Scarlett's node storage (encrypted fragments in the Commons; Maxwell's node does not hold Scarlett's file keys)
- Assist Scarlett through the recovery process when she requests it
- Approve publishing decisions that Scarlett initiates (parental gate, not editorial control)
- Manage safety restrictions configured under Sanctuary Ward policy

### Maxwell MUST NOT automatically

- Read Scarlett's private messages
- Read Scarlett's Vault objects
- Impersonate Scarlett (send messages, sign events, publish as Scarlett)
- Export Scarlett's identity key
- Publish content under Scarlett's identity without her initiating the action
- Remove or alter Scarlett's audit history
- Grant himself new capabilities over Scarlett's account that were not part of the original Guardian designation

These restrictions are enforced by Kin's capability model: Maxwell's Guardian authority is five separate, narrowly-scoped capabilities, not a blanket administrative grant.

### Five Separate Guardian Authorities

| Authority | Scope |
|-----------|-------|
| Storage | Manage the encrypted fragments Scarlett's node holds and replicates for others; does not include decryption |
| Content | Assist with content-recovery operations; does not include reading the recovered content |
| Recovery | Initiate or assist identity or address recovery; does not include identity ownership |
| Publishing | Approve or block publishing decisions Scarlett initiates; does not include initiating publications |
| Node administration | Maintain the VM, install updates, manage backups; does not include reading node-local data |

Each authority can be granted, revoked, or audited independently.

### Protected-Account Status Is Private

Scarlett's status as a protected account is **private account policy**. It must never be exposed through:

- Public profile fields
- Registry metadata
- API error messages
- Directory listings
- Attestation responses
- Any observable difference in protocol behavior visible to an unauthenticated or unauthorized party

To the outside network, Scarlett's node responds identically to any other node. The Guardian relationship is visible only to Scarlett, to Maxwell (in his Guardian role), and to the private audit log.

### Default Publishing Policy for Protected Accounts

Until Scarlett (or her Guardian, acting within enumerated authority) explicitly changes these defaults:

- **No indexing** — the public profile is not submitted to search engines
- **No stranger messaging** — messages from identities without an existing Kin relationship are rejected or held for review
- **No public location, school, or device information** — these fields are suppressed from all public surfaces regardless of what the profile contains
- **No automatic photo publication** — photos require explicit approval before appearing on any public surface
- **Explicit approval before publishing** — every publication action requires a deliberate, confirmed decision; there is no "publish by default" mode for protected accounts

---

## Implementation Status

| Component | Status |
|-----------|--------|
| Four-operation separation (design) | Specified |
| Recovery methods and proof requirements | Specified |
| High-risk recovery protocol | Specified |
| Two-independent-proof requirement | Specified |
| Guardian authority model (Scarlett) | Specified |
| Vault per-object key re-wrapping for content recovery | Not yet implemented (depends on H-06 Encrypted Vault) |
| Key-epoch advancement on device revocation | Implemented in Kin (`core/src/kin.rs`) |
| Continuity ledger tombstones for revoked keys | Implemented (`core/src/continuity.rs`) |
| Recovery kit generation and storage | Not yet implemented |
| Recovery contact attestation flow | Not yet implemented |
| Guardian capability scoping in Kin | Not yet implemented |
| Protected-account status privacy enforcement | Not yet implemented |
| Default publishing policy enforcement | Not yet implemented (depends on Herald Ward) |
| Audit log recording of recovery events | Partially implemented (Chronicle Ward exists; recovery-specific entries not yet added) |
| Address registry update mechanism | Not yet implemented |
| Cooling-off period enforcement | Not yet implemented |

---

## Relationship to Other Documents

- **Kin Architecture** (`KIN_ARCHITECTURE.md`) — key epochs, grants, revocations, and the capability model that underpins identity recovery
- **Encrypted Vault Design** (`ENCRYPTED_VAULT_DESIGN.md`) — per-object keys and the separation of storage, content access, and recovery permissions
- **Continuity Ledger** (`KIN_CONTINUITY_LEDGER_V1.md`) — tombstones for revoked device keys and the Merkle-root proof that recovery advanced the epoch honestly
- **Attestation and Recovery** (`archive/old-designs/KIN_ATTESTATION_RECOVERY_V1.md`) — earlier design exploring attestation-based verification; this document supersedes its recovery provisions where they conflict
