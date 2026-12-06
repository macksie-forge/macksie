# Macksie Mail Bridge

## Overview

The Mail Bridge is an optional daemon that connects conventional SMTP email to the Macksie network. It translates between external email and Herald/Com native messages, allowing Macksie users to communicate with people who use ordinary email services (Gmail, Outlook, etc.) without requiring those people to run a Macksie node.

The Mail Bridge is **not** a permanent central mailbox. It is a translation layer. The personal node remains the primary long-term store for all communication.

## Architecture

```
External SMTP world                    Macksie network
┌─────────────┐                    ┌──────────────────┐
│ Gmail, etc. │ ──── inbound ────▶ │   Mail Bridge    │
└─────────────┘                    │   (daemon)       │
                                   │                  │
┌─────────────┐                    │  translate ↔     │
│ External    │ ◀─── outbound ──── │  Herald/Com      │
│ recipient   │                    └────────┬─────────┘
└─────────────┘                             │
                                   ┌────────▼─────────┐
                                   │  Personal Node   │
                                   │  (the Keep)      │
                                   └──────────────────┘
```

## Inbound Flow (External → Macksie)

1. An external sender sends email to the user's Macksie-associated address.
2. The Mail Bridge receives the SMTP message.
3. The Bridge converts the email into a Herald/Com message format.
4. The user's Keep retrieves the converted message from the Bridge.
5. Herald/Com displays the message alongside native Macksie messages.

## Outbound Flow (Macksie → External)

1. The user composes a message in Herald/Com addressed to an external recipient.
2. Herald/Com passes the message to the Mail Bridge.
3. The Mail Bridge converts the native message into a standard SMTP email.
4. The Bridge sends the email through its configured SMTP relay.
5. The external recipient receives a normal email in their inbox.

## Identity and Trust

- The Mail Bridge is **separate from Kin identity ownership**. It does not own or hold the user's Kin identity keys. It operates under a delegated capability granted by the Keep.
- Inbound messages from external senders are **not Kin-authenticated**. They carry whatever trust the SMTP ecosystem provides (SPF, DKIM, DMARC — which is to say, limited and forgeable).
- Outbound messages are signed by the sender's Keep before reaching the Bridge. The Bridge may add standard email authentication headers (DKIM, etc.) but the Kin signature does not survive translation to SMTP.
- The Bridge does not grant external senders any Kin relationship or capability. Receiving email from someone does not create a Kin bond.

## What the Mail Bridge Is Not

- **Not a Gmail replacement.** It does not provide a permanent central inbox. Messages pass through the Bridge to the personal node; the Bridge itself is a conduit, not a store.
- **Not an identity provider.** The Bridge does not verify identity beyond what SMTP provides.
- **Not a Macksie node.** It does not run the Kin protocol, hold fragments, or participate in the continuity ledger.

## Central Mail Infrastructure

The Mail Bridge may rely on central Macksie mail infrastructure for:

- **SMTP interop**: Sending and receiving through standard mail protocols.
- **Spam and abuse controls**: Filtering obvious abuse before it reaches the user's node.
- **Temporary delivery queues**: Holding outbound messages when the SMTP relay is unreachable, or holding inbound messages when the user's node is offline.
- **Retry coordination**: Re-attempting delivery on a schedule.
- **Delivery status reporting**: Telling the Keep whether delivery succeeded, is queued, or failed.

None of these functions constitute permanent storage. Queued messages are deleted after delivery or after a configured expiry window.

## Offline Behavior

When the user's personal node is offline:

- **Inbound**: The external SMTP sender's server retries on its own schedule (standard SMTP behavior, typically for up to 72 hours). If the Mail Bridge is running, it may also queue the converted message temporarily and delete it after delivery to the Keep or after expiry.
- **Outbound**: Herald/Com queues the message locally. When the node comes back online, the Bridge processes the queue.

In all cases, the honest UI reports actual delivery state: delivered, queued, failed, or unknown. No false assurances.

## Privacy Honesty Requirements

These are hard constraints. The Mail Bridge must never misrepresent the privacy properties of conventional email:

1. **Ordinary outside email is NOT automatically end-to-end encrypted.** Unless the sender and recipient have independently arranged PGP, S/MIME, or another E2E layer, SMTP email is plaintext-readable by every relay it touches.

2. **The SMTP relay may process readable content.** Unless actual encryption protects the message body, any server in the delivery path can read it. The Mail Bridge itself processes message content in cleartext during translation.

3. **Do NOT claim zero-knowledge handling for ordinary email without evidence.** If the Bridge or its supporting infrastructure can read a message, say so. Honest state over comforting UI.

4. **Native Macksie messages remain E2E encrypted.** The Bridge only decrypts native messages for outbound SMTP translation when the user explicitly sends to an external address. The encryption boundary is clearly marked in the UI.

## Configuration

The Mail Bridge daemon is configured per-Keep:

- **SMTP relay**: Outbound mail server (host, port, credentials).
- **Inbound address**: The email address that routes to this Keep.
- **Queue expiry**: How long the Bridge holds undeliverable messages before discarding them.
- **Bridge mode**: Inbound only, outbound only, or both.

All configuration lives in the Keep's config directory (`~/.config/macksie/`), with credentials stored at `0600` permissions alongside other secrets.

## Implementation Status

**DESIGN ONLY.** The interface and trust boundaries are documented here. No Mail Bridge code exists yet.

For the founder-network milestone (Maxwell ↔ Scarlett), the Mail Bridge remains **DESIGN ONLY** or a minimal **PROTOTYPE** at most. Native Macksie messages are the priority; SMTP interop is a secondary capability that can wait until cross-node native delivery is proven.

### When to build it

- After native cross-node delivery is working and proven.
- When a real use case demands SMTP interop (e.g., Scarlett needs to receive email from her school's system).
- With a clear threat model for the SMTP relay path.
