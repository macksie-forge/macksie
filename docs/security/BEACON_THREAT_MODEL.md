# Beacon Threat Model

**Status:** Architecture baseline (2026-08-02)  
**Scope:** Beacon private device networking, its Directory, discovery, relay,
private names, and explicit bridge routes. Sentinel privacy exits and the
Public Node Connector are separate systems and are not granted Beacon
authority.

## Security objectives and assumptions

Beacon carries encrypted device traffic for Kin-authorized devices. A Beacon
membership grant is not Vault access, content access, recovery authority,
device-enrollment authority, or permission to publish a profile. WireGuard
keys authenticate a device; Kin authorization decides whether that device may
join and what it may reach. The Directory may coordinate peers but must never
be able to decrypt user traffic. Maxwell's devices and Scarlett's approved
device are the reference examples; no other identities are assumed.

The assets to protect are device/network private keys, signed authorization
objects, peer maps, private DNS records, route approvals, relay capacity,
availability of authorized paths, and the confidentiality/integrity of packets
carried over those paths. The primary trust boundaries are the device agent,
Kin/Directory control plane, untrusted discovery and relay infrastructure, and
the local operating system that stores keys.

## Threat register

### 1. Stolen device

**Scenario:** A device containing Maxwell's or Scarlett's Beacon private key is
lost or taken and attempts to reconnect.

**Prevention:** Keep the networking key in OS-protected storage with least
privilege; require a signed Kin device grant with expiry; use short-lived
sessions and do not treat possession of an address as authorization. Separate
Beacon membership from Vault and content grants.

**Detection:** Directory and agents record signed enrollment/session events,
last-seen time, key identifier, and unusual endpoint or reconnect behavior.
Alert on a device appearing after an owner-marked loss or from an implausible
burst of endpoints.

**Revocation:** Maxwell (or the authorized Kin administrator for the relevant
identity) revokes the device key and its Beacon authorization object. Directory
peer maps omit it, relays terminate sessions, and agents reject the revoked
key on the next control-plane check. Revocation is fail-closed when freshness
cannot be established.

**Recovery:** Enroll a replacement device with a new key; never restore the
stolen private key. Reissue only the narrow grants needed and verify direct
and relay paths before restoring service.

**Remaining risk:** A thief can use the device while it is offline and before
revocation reaches it; already downloaded plaintext cannot be erased remotely.

### 2. Stolen networking key

**Scenario:** Beacon's WireGuard private key is copied without the entire
device, while Maxwell's Kin identity key remains safe.

**Prevention:** Keep Beacon and Kin keys separate; protect both at rest; bind
the network key to a device key and signed, expiring authorization. Do not
derive network keys from identity keys.

**Detection:** Track key IDs and authorization epochs, reject duplicate active
registrations where policy disallows them, and log failed signature, nonce, and
epoch checks without logging key material.

**Revocation:** Revoke the stolen network key/device grant and rotate the
Beacon key epoch. Directory and relays invalidate sessions for that key;
authorized Kin identity keys can sign a replacement grant.

**Recovery:** Maxwell re-enrolls the legitimate device with a fresh key and
confirms peer-map and route state. Scarlett's device receives only the
permissions explicitly reissued to it.

**Remaining risk:** Until epoch/revocation state propagates, a copied key may
connect where stale control-plane state is still accepted.

### 3. Compromised relay

**Scenario:** A Beacon relay operator or host is malicious, breached, or
curious.

**Prevention:** Relay only forwards already encrypted WireGuard packets; it
has no session keys, Vault keys, or plaintext DNS/content. Authenticate relay
registration and bound relay buffering, bandwidth, and connection counts.

**Detection:** Agents verify packet/session integrity end-to-end; monitor relay
disconnects, altered framing, drops, latency spikes, abuse limits, and
unexpected relay selection. Relay audit records are metadata-minimized.

**Revocation:** Remove the relay's signed operator/device authorization from
the Directory, stop advertising it, and terminate its sessions. Agents fall
back to direct paths or another approved relay.

**Recovery:** Rotate relay credentials, rebuild from a trusted image, and
re-enroll only after integrity checks. Affected devices can use direct Beacon
links while the relay is unavailable.

**Remaining risk:** A relay can observe traffic timing, sizes, endpoints, and
availability and can censor or degrade traffic, even though it cannot decrypt
payloads.

### 4. Malicious Directory

**Scenario:** Directory software or its operator supplies false peer maps,
unauthorized devices, addresses, or route data.

**Prevention:** Require Kin authorization and signed device grants; sign peer
maps and route approvals; agents verify signatures, network ID, expiry, key
epoch, and expected issuer. Directory is coordination only and carries no
user traffic.

**Detection:** Agents reject invalid/expired maps, conflicting epochs,
unknown issuers, duplicate addresses, and unauthorized routes. Keep a local
last-known-good map and record verification failures for review.

**Revocation:** Revoke the Directory's operator/service authorization, rotate
the affected signing epoch, and distribute a signed deny/revocation event
through any available trusted path. Do not accept a map that cannot be
verified.

**Recovery:** Rebuild peer maps from independently held Kin events or a
trusted Directory instance; re-enroll devices and reconcile signed state.

**Remaining risk:** A Directory can cause temporary denial of service or
withhold fresh revocations from disconnected devices; it cannot legitimately
grant access without a valid Kin signature.

### 5. Replay attacks

**Scenario:** An observer replays enrollment, authorization, route, relay, or
packet-control messages.

**Prevention:** Use cryptographic nonces, signed timestamps with bounded clock
skew, monotonically increasing sequence numbers, key epochs, session IDs, and
short authorization/session expiry. WireGuard provides packet-level replay
protection for data traffic.

**Detection:** Reject reused nonces, stale timestamps, duplicate sequence
numbers, old epochs, and session IDs that are no longer active; rate-limit
repeated failures.

**Revocation:** Invalidate the affected session/authorization epoch and rotate
keys if reuse indicates compromise. Relay sends a signed termination where
possible.

**Recovery:** Establish a fresh challenge-response session and rebuild from
the last verified signed state. If clocks are unreliable, require online
revalidation rather than widening the acceptance window.

**Remaining risk:** A stolen live session credential may be usable until its
short expiry or explicit revocation; replay controls do not prevent traffic
analysis.

### 6. Route hijacking

**Scenario:** A malicious or mistaken device advertises a route to Maxwell's
LAN, a Vault service, or another private subnet.

**Prevention:** Never auto-advertise an entire LAN. Every bridge route is an
explicit, signed approval naming prefix, advertising device, purpose,
expiry, and allowed consumers. Agents install only approved, non-overlapping
routes and apply least-privilege ACLs.

**Detection:** Compare installed routes with the signed approval set; alert on
unexpected prefixes, route conflicts, path changes, or traffic to denied
subnets.

**Revocation:** Withdraw the route approval, remove it from signed peer maps,
and flush it from every agent. Revoke the advertising device if it continues
to announce it.

**Recovery:** Restore the last-known-good route set and test service reachability
from Maxwell's and Scarlett's authorized devices before re-approving a route.

**Remaining risk:** A compromised approved bridge can inspect or alter traffic
on the bridged subnet; Beacon encryption does not make an untrusted LAN host
safe.

### 7. DNS poisoning

**Scenario:** An attacker returns a false address for `node.maxwell`,
`phone.maxwell`, `vault.maxwell`, or `phone.scarlett`.

**Prevention:** Beacon names resolve only inside the authorized network.
Directory-signed records bind names to Beacon keys/addresses and include
epochs and expiry. Agents validate signatures and refuse public-DNS fallback
for private names.

**Detection:** Detect invalid signatures, conflicting records, unexpected key
changes, stale TTL/expiry, and answers outside the authorized address pools.

**Revocation:** Revoke the compromised name-record signer or device key,
rotate the record epoch, and publish a signed tombstone/new record. Flush
caches after verification.

**Recovery:** Rebuild the private zone from signed records held by Maxwell's
and Scarlett's trusted agents; verify the target key before connecting.

**Remaining risk:** A compromised endpoint can still lie locally or deny DNS;
record signing does not hide query timing from an observer.

### 8. Reconnect storms

**Scenario:** A network flap, mass reboot, or attacker causes Maxwell's and
Scarlett's agents to reconnect simultaneously, exhausting the Directory,
relay, or local resources.

**Prevention:** Exponential backoff with jitter, bounded concurrent handshakes,
per-device and per-identity quotas, cached last-known-good peer maps, and
separate control/data-plane budgets.

**Detection:** Monitor handshake rates, queue depth, failed challenges,
backoff violations, and resource saturation; emit aggregate metrics without
private payloads.

**Revocation:** Temporarily quarantine abusive device/session keys and require
a fresh signed challenge; disable relay registration for an identity that
exceeds policy limits.

**Recovery:** Let healthy sessions drain and retry with randomized backoff;
restore Directory/relay capacity gradually and verify revocation freshness.

**Remaining risk:** A deliberate distributed storm can still reduce
availability, especially for a single self-hosted Directory or relay.

### 9. Relay resource exhaustion

**Scenario:** An attacker opens many relay sessions or sends oversized/high-
rate encrypted packets to consume CPU, memory, bandwidth, or file descriptors.

**Prevention:** Authenticate before allocation, enforce per-identity and
per-device connection limits, packet/message size caps, bounded buffers,
token-bucket bandwidth limits, idle timeouts, and global circuit breakers.

**Detection:** Track resource usage by identity/session, rejected-limit counts,
queue growth, and anomalous packet sizes/rates. Alert before hard exhaustion.

**Revocation:** Terminate offending sessions, quarantine the device key, and
revoke relay authorization when abuse persists. Preserve an emergency admin
path for Maxwell.

**Recovery:** Restart or fail over the relay from a bounded state, then
re-admit trusted devices gradually. Direct paths remain preferred when
available.

**Remaining risk:** The relay remains a denial-of-service target and its
bandwidth is finite; limits trade abuse resistance for possible false
positives.

### 10. Accidental lockout during Tailscale migration

**Scenario:** Beacon is enabled or Tailscale is removed before direct and
relay paths are proven, leaving Maxwell unable to reach a node or recover
administration.

**Prevention:** Keep Tailscale enabled and unchanged until Beacon passes the
two-node enrollment, direct-connect, relay-fallback, revocation, reboot, and
rollback proofs. Maintain console/LAN access, export configuration safely,
and stage reversible service changes with an explicit owner and checkpoint.

**Detection:** Run health checks from Maxwell's primary node and approved
Scarlett device; verify private names, service ports, route state, revocation
freshness, and an out-of-band recovery path before each cutover step.

**Revocation:** If a migration step is unsafe, stop Beacon advertising and
restore the previous route/service state; do not delete Tailscale state until
the rollback checkpoint is validated.

**Recovery:** Re-enable the last known-good Tailscale service/configuration,
use local console or LAN access, repair Beacon enrollment, and repeat the
cutover in smaller stages. Keep a written rollback command sequence that
contains no secrets.

**Remaining risk:** A simultaneous host failure, bad firewall change, or loss
of both in-band and out-of-band access can still require physical recovery.

## Cross-cutting controls and review gates

1. **Fail closed:** No verified authorization, no Beacon membership; stale
   Directory state may preserve availability only within a bounded expiry and
   never bypasses revocation checks.
2. **Separate planes:** Beacon, Sentinel, and Public Node Connector have
   independent services, keys, permissions, health checks, and rollback. A
   Beacon outage must not publish/unpublish Maxwell's profile, and Sentinel
   permissions must not appear in Beacon grants.
3. **Minimize evidence:** Logs contain identifiers, event types, counters, and
   timestamps—not private keys, tokens, packet plaintext, Vault data, or
   Scarlett's private content.
4. **Test before cutover:** Security review requires two-node Linux proof,
   relay fallback, revoked-device rejection, signed-map tamper tests, route
   approval tests, DNS signature tests, resource-limit tests, reboot tests,
   and a documented Tailscale rollback rehearsal.
5. **Residual-risk ownership:** Maxwell explicitly accepts availability and
   metadata risks for any self-hosted Directory/relay; each new bridge route,
   relay operator, and provider receives a separate approval and expiry.

This model is an architecture gate, not a claim that Beacon is production
secure. Implementation, integration tests, and operational evidence must
demonstrate each control before Tailscale is retired.
