# Relics — Collectible, Edition, and Provenance Layer

> Optional provenance and scarcity for Macksie objects. Not NFTs. Not
> automatic. Use a Relic only when scarcity, edition numbering,
> collectibility, transferability, or public provenance genuinely matters.

**Status: DESIGN ONLY** — no Relic type exists in code.

---

## 1. What Relics Are Not

Relics are **not NFTs.** A normal purchase on Macksie does not automatically
produce a Relic. There is no blockchain minting by default, no gas fees, no
speculative marketplace, no "everything is a token" philosophy.

Relics exist for the specific cases where **verifiable scarcity and
provenance add genuine value** — signed limited-edition photographs, numbered
album releases, founder badges, transferable event tickets.

If a creator simply wants to sell a photograph, they use a FIXED_PRICE unlock.
No Relic needed.

---

## 2. When to Use a Relic

Use a Relic when one or more of these genuinely matter:

- **Scarcity** — the creator wants to limit how many copies exist
- **Edition numbering** — each copy has a specific number (7 of 100)
- **Collectibility** — the object has value as a collectible, not just content
- **Transferability** — the buyer may transfer ownership to someone else
- **Public provenance** — the chain of ownership is publicly verifiable
- **Resale with royalties** — the creator receives a percentage on resale
- **Authenticity history** — the object's history matters (who owned it, when)

If none of these apply, **don't use a Relic.**

---

## 3. Three Classes

### Keepsakes (Non-Transferable)

Achievements, founder badges, certificates, participation tokens. The owner
cannot transfer them to another identity. They prove something happened or
was earned.

Examples:
- "First Keeper" badge for the first 100 Macksie node operators
- Achievement for completing a Melee tournament
- Certificate of completion for a Guild course
- "Supported the founding" badge for early Patronage supporters

### Editions (Limited Releases)

Numbered releases of creative work. Each copy has a unique edition number
within a fixed edition size. The owner possesses one specific numbered copy.
Transfer may or may not be allowed depending on the creator's policy.

Examples:
- Signed photograph, edition of 50 (each numbered, each with the creator's signature)
- Limited album release, edition of 500 (numbered, with bonus content)
- Book first edition, edition of 100 (numbered, with author's note)

### Tradable Relics (Transferable)

Collectibles, tickets, passes, and other objects where ownership transfer
is a feature. The chain of custody is recorded in Chronicle and verifiable.

Examples:
- Collectible trading cards (Melee game assets)
- Event tickets (transferable to another attendee)
- Membership passes (transferable to a friend)
- Rare in-game items (Forge mods with provenance)

---

## 4. What Relics Must Never Tokenize

The following must never become Relics, because doing so would compromise
the protocol's security or privacy guarantees:

| Must not tokenize | Reason |
|-------------------|--------|
| Kin identity | Identity is not an asset; it cannot be bought, sold, or transferred |
| Personal names / domains | Identity layer, not commerce layer |
| Device authorization | Security credential, not a collectible |
| Recovery authority | Security mechanism — tokenizing it creates attack surface |
| Vault keys | Encryption keys must not become tradeable objects |
| Private relationships | Relationship grants are not assets |
| Protected-account status | Scarlett's child-protection status must never be publicly tradeable |
| Core admin permissions | System authority, not a collectible |

---

## 5. How Relics Work Natively

Relics work through the **existing Macksie protocol stack** without requiring
external infrastructure:

| Component | Role in Relics |
|-----------|---------------|
| **Kin** | Signs the Relic manifest, records ownership, handles transfers |
| **Chronicle** | Records provenance chain: creation → sale → transfer → transfer |
| **Vault** | Stores the Relic's protected content with edition-specific metadata |
| **Treasury** | Handles payment for initial sale and resale |
| **Faire** | Optional marketplace for listing and discovering Relics |

**No blockchain required for native operation.** A Relic's provenance is
established through Kin signatures and Chronicle entries — the same
cryptographic guarantees that protect all Macksie objects.

---

## 6. Optional Blockchain Anchoring

Blockchain minting is an **optional future adapter**, not a requirement:

- A creator may choose to anchor a Relic's provenance to a blockchain for
  interoperability with external marketplaces or for additional immutability
- The adapter is write-only: Macksie publishes a hash of the provenance
  chain to the blockchain, not the content itself
- Large media is never stored on-chain (cost-prohibitive and unnecessary)
- External marketplace royalty enforcement is **not promised** — Macksie
  can publish royalty metadata, but cannot force external platforms to honor it

**Native provenance is sufficient for most use cases.** Blockchain anchoring
is for creators who specifically need cross-platform interoperability or
who want to participate in external collector markets.

---

## 7. Relic Manifest Fields

A Relic extends the Macksie Object manifest with edition-specific fields:

| Field | Type | Purpose |
|-------|------|---------|
| `relic_class` | enum | KEEPSAKE, EDITION, TRADABLE |
| `edition_size` | u64 | Total number in the edition (1 for unique) |
| `edition_number` | u64 | This specific Relic's number |
| `transferable` | bool | Whether ownership may be transferred |
| `resale_policy` | enum | ALLOWED, CREATOR_APPROVAL, PROHIBITED |
| `royalty_percent` | Option<f64> | Creator royalty on resale (0-100) |
| `provenance_chain` | Vec<ProvenanceEntry> | Ordered list of ownership events |

Each `ProvenanceEntry` records:
- Owner identity (Kin)
- Acquisition method (PURCHASED, TRANSFERRED, MINTED)
- Timestamp
- Transaction reference (if applicable)
- Creator signature on the transfer

---

## 8. Design Constraints

- Relics must not introduce speculative token mechanics
- Relics must not create investment expectations
- Relics must not implement gambling mechanics (loot boxes, random draws
  with monetary value)
- Relics must not require blockchain for basic operation
- Relics must not expose private identity or relationship information
- Relic transfers must be recorded in Chronicle with the same integrity
  guarantees as all other events

---

*See also: [`UNIVERSAL_VALUE_LAYER.md`](../product/UNIVERSAL_VALUE_LAYER.md),
[`MACKSIE_OBJECTS.md`](MACKSIE_OBJECTS.md),
[`../security/VALUE_LAYER_THREAT_MODEL.md`](../security/VALUE_LAYER_THREAT_MODEL.md)*
