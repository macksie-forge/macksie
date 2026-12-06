# Macksie Native Messages

## Overview

Macksie native messages are the primary communication format within the Macksie network. They flow directly between personal nodes (Keeps) using the Kin protocol for authentication and the Herald/Com ward for delivery and display. They are independent of conventional SMTP email and do not require an external mailbox.

## Identity

Messages use the sender's and recipient's Macksie identity:

```
maxwell @macksie.com → scarlett @macksie.com
```

Both identities are verified through Kin relationships. A message cannot be forged without the sender's Ed25519 key, and delivery requires an active Kin relationship between sender and recipient.

## Trust and Authentication

- **Kin-authenticated**: Sender and receiver are verified through existing Kin relationships. No relationship, no delivery.
- **Signed**: Every message carries an Ed25519 signature from the sender's identity key.
- **Capability-gated**: Sending requires a `ComMessageSend` grant; receiving requires a `ComMessageReceive` grant. These are explicit Kin capabilities that the recipient controls.
- **Revocable**: The recipient can revoke message grants at any time. Revocation propagates through the Kin protocol as far as the mesh reaches.

## Encryption

- **End-to-end encrypted where designed**: Messages between Keeps that have completed the Com E2EE key exchange are encrypted with per-conversation keys.
- Plaintext is never stored on relay infrastructure by design.
- The recipient's personal node is the primary long-term store. Once delivered, the message lives in the recipient's Vault-governed storage.

## Delivery

Messages are delivered through the Herald/Com ward:

1. **Sender writes** a message in Herald/Com.
2. The Keep **signs** the message with the sender's identity key.
3. If E2EE is active, the Keep **encrypts** the message for the recipient.
4. The signed (and optionally encrypted) message is **delivered to the recipient's node** — directly over Kin transport, LAN mesh, Tailscale, or any path the mesh supports.
5. The recipient's Keep **verifies** the signature and **decrypts** if needed.
6. Herald/Com **displays** the message to the recipient.

## Storage

- Primary store: the recipient's personal node (their Keep).
- Messages are subject to the recipient's Vault retention policies.
- Macksie does not promise remote erasure of delivered plaintext. Once a recipient's node has decrypted and stored a message, the sender cannot compel its deletion through the protocol. The honest UI states this clearly.

## Relationship to Conventional Email

Macksie native messages are **not** SMTP email. They:

- Do not traverse external mail servers.
- Do not require DNS MX records or SPF/DKIM/DMARC.
- Are not interoperable with Gmail, Outlook, or other SMTP services without the Mail Bridge (see `MAIL_BRIDGE.md`).

For communication with people outside the Macksie network, the optional Mail Bridge translates between native messages and conventional email.

## Implementation Status

**PROTOTYPE.** `core/src/routes/com.rs` implements signed message send/receive and E2EE key exchange between Keeps. No real cross-node delivery has been proven yet — messages currently round-trip within a single Keep or between test nodes on the same host.

### What works

- Message creation with Ed25519 sender signature.
- E2EE key exchange handshake.
- `ComMessageSend` / `ComMessageReceive` grant enforcement.
- Local storage and retrieval through Herald/Com routes.

### What is not yet proven

- Cross-node delivery over Kin transport to a remote Keep.
- Offline queuing and retry when the recipient's node is unreachable.
- Mesh relay delivery (LAN, BLE, satellite fallback paths).
- Real-time delivery notifications.

### Next steps

- Prove end-to-end delivery between two independent Keeps (e.g., Maxwell → Scarlett test nodes).
- Implement offline queuing with honest delivery status (delivered, queued, failed — never a false "delivered" claim).
- Integrate with Beacon for node discovery when direct addressing is unavailable.
