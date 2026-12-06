# Macksie Kin v1

Status: product and protocol design for the first real Macksie network

## Promise

Kin is the private trust center for a person's Macksie network.

It answers five questions clearly:

1. Who is this person to me?
2. What may we do together?
3. Which devices currently carry those permissions?
4. What is waiting to synchronize?
5. How do I remove access without pretending downloaded data can be erased?

Kin begins with Maxwell and Scarlett. It is useful for a two-person family
before it becomes useful for households, friends, creative teams, guardians,
or recovery circles.

Kin does not publish a social graph, infer relationships from behavior, suggest
contacts from private data, or turn family membership into a universal role
that grants every permission.

## Kin across Macksie

Kin is the shared authorization vocabulary for every Macksie service. It does
not move each service's private data into one database and does not give a
person universal access merely because they are trusted.

Each module asks one narrow question:

```text
Com:       may this identity contact me or join this conversation?
Pic:       may this identity read or contribute to this album?
Files:     may this identity read this exact resource?
Relay:     may this node carry this opaque envelope until it expires?
Commons:   may this node store these opaque encrypted fragments within quota?
Backup:    may this node hold a fragment, verify possession, or assist restore?
Recovery:  may this guardian authorize an identity-root rotation?
Hearth:    may this identity see or change this household item?
```

The answer is always capability-, direction-, resource-, device-, and
time-scoped. `family`, `friend`, `guardian`, and `trusted node` are human
labels, not master permissions.

## Kin private cloud

Kin makes a voluntary private cloud from owned devices and trusted friends'
devices, while keeping storage trust separate from content access.

### Non-negotiable rule

**A node authorized to store a backup does not receive the file key.**

The source device:

1. generates a fresh random data-encryption key for each object;
2. encrypts the object locally with authenticated encryption;
3. divides and erasure-codes the ciphertext;
4. assigns opaque fragments to authorized Kin nodes under signed leases;
5. retains encrypted metadata needed to locate, verify, and reconstruct it;
6. distributes recovery authority separately from storage participation.

A storage node receives only:

```text
opaque fragment ID
opaque ciphertext fragment
integrity/proof material
lease expiry
disk and bandwidth budget
authorized requester key
```

It does not receive:

```text
file name
owner's public profile
relationship label
album or folder name
plaintext hash
data-encryption key
complete encrypted object
recovery or Bitcoin key
```

Trusted friends may knowingly volunteer their hardware, but ordinary storage
operation should not tell them whose file a fragment represents. Network and
timing observations can still leak information; Macksie must not promise
perfect anonymity without a reviewed transport and placement design.

### Three permissions that must never collapse

1. **Storage:** a node may keep an opaque fragment.
2. **Content access:** a person may receive a wrapped object key and decrypt a
   named resource.
3. **Recovery:** a guardian may participate in a threshold process that
   authorizes identity rotation or releases separately protected recovery
   material.

One person may hold any combination, but each grant is explicit. A friend who
stores fragments cannot read them. A family member who can view an album does
not become a recovery guardian. A recovery guardian does not automatically
receive files or learn which volunteer node stores them.

### Continuous safety

“Backed up at all times” is a desired service level, not an absolute promise.
Kin should show measurable state:

```text
encrypted locally
3 of 5 fragments verified
survives loss of 2 assigned fragments
last possession proof: 4 minutes ago
repair queued on an owned device
monthly volunteer bandwidth remaining
restore drill last passed: date
```

The owner chooses minimum redundancy, failure domains, proof frequency,
repair budget, metered-network behavior, battery limits, and whether a managed
node may participate. Core reports degraded redundancy immediately and never
shows `safe` merely because upload completed once.

### Revocation

Revocation depends on what was granted:

- **Storage revocation:** stop assigning fragments, request deletion, expire
  the lease, rotate opaque identifiers, and repair redundancy elsewhere. The
  system verifies replacement before claiming the backup is healthy.
- **Content-access revocation:** stop future key delivery, rotate the resource
  key or group epoch, and encrypt future versions for remaining recipients.
- **Device revocation:** remove the device from future authorization and key
  epochs without ending the human relationship.
- **Recovery revocation:** replace the guardian share through the declared
  threshold policy and verify the new recovery set.

Revocation cannot erase plaintext or keys legitimately downloaded while
content access was active. The product must say this plainly. Storage-only
nodes never had plaintext access, so their revocation does not require
pretending to claw back readable files.

If a storage node ignores deletion, its fragments remain encrypted and become
useless after leases and relevant keys rotate. Macksie still records the
failed deletion acknowledgement and stops trusting that node; cryptography
limits damage but does not turn an uncooperative machine into a cooperative
one.

## Research applied

Macksie should reuse mature protocol ideas without copying another product's
ownership model.

- [MLS Architecture, RFC 9750](https://datatracker.ietf.org/doc/html/rfc9750)
  separates secure group membership from application-level authorization,
  supports asynchronous operation, rotates secrets when membership changes,
  and models multiple devices as distinct clients. Kin should therefore issue
  explicit application grants and treat devices separately even when future
  Com encryption uses MLS.
- [MLS Protocol, RFC 9420](https://datatracker.ietf.org/doc/html/rfc9420)
  assumes an authentication service and a largely untrusted delivery service.
  Kin should authenticate relationships through owned identity keys while
  letting Relay or Directory remain replaceable delivery infrastructure.
- [Matrix rooms and events](https://matrix.org/docs/matrix-concepts/rooms_and_events/)
  show how replicated event histories and explicit power rules can converge
  across independently operated servers. Kin grants should be signed,
  append-only events rather than mutable rows with invisible history.
- [Matrix room versions](https://spec.matrix.org/latest/rooms/) demonstrate
  why changes to authorization rules need explicit versions. Kin policies and
  relationship contracts must declare a version rather than silently changing
  old meanings.
- [Signal groups](https://support.signal.org/hc/en-us/articles/360007319331-Group-chats)
  demonstrate that useful group membership and administration need not give
  the service a readable group title, member list, or attributes. Macksie's
  infrastructure should not receive the Kin graph merely because it helps
  deliver encrypted events.
- [Google Family Link contact controls](https://support.google.com/families/answer/15843584?hl=en)
  distinguish open contact, approved-contact groups, and parent-added contacts,
  including an approval request flow. Kin should offer similarly understandable
  contact gates while enforcing them across Macksie modules rather than only a
  subset of phone applications.
- [Google's supervision description](https://support.google.com/families/answer/9499456?hl=en)
  explicitly describes limits on what a parent can see, such as not remotely
  listening to calls or viewing a child's screen. Kin must make parental powers
  bounded and visible, never imply that protection requires total surveillance.
- [Apple Family Sharing](https://support.apple.com/en-us/105062) keeps each
  member on an individual account even while sharing selected services. Kin
  identities remain independently owned; joining a family does not merge keys,
  files, preferences, or personhood.
- [Nextcloud file sharing](https://docs.nextcloud.com/server/latest/Nextcloud_User_Manual.pdf)
  uses adjustable rights, acceptance choices, expirations, and unsharing. Kin
  should issue resource-specific grants instead of copying a file into an
  undifferentiated family bucket.

## Core model

### Relationship

A relationship is mutual recognition, not authority.

```text
relationship_id
party_a_identity
party_b_identity
party_a_label
party_b_label
created_at
state: proposed | active | declined | ended
protocol_version
```

Labels such as `parent`, `child`, `family`, `friend`, `guardian`, and
`collaborator` are understandable context. They do not automatically grant
permissions. The signed grants do.

The two parties may use different private labels. Scarlett can recognize
Maxwell as a parent while Maxwell recognizes Scarlett as a child without
publishing either label to unrelated peers.

### Grant

Each grant has one capability, direction, scope, duration, and issuer.

```text
grant_id
relationship_id
issuer_identity
recipient_identity
capability
resource_scope
constraints
issued_at
expires_at
supersedes
signature
```

Initial capabilities:

- `com.message.send`
- `com.message.receive`
- `presence.read`
- `pic.album.read`
- `pic.album.contribute`
- `files.resource.read`
- `backup.fragment.store`
- `backup.restore.assist`
- `recovery.guardian.participate`

Recovery participation is never implied by family membership. Photo access
never implies recovery authority. Messaging never implies location access.
Every module asks Core for the exact capability and resource scope.

### Request

A request is not a grant and gives no temporary access.

```text
request_id
requested_by
requested_from
requested_capability
resource_scope
reason
created_at
expires_at
state: pending | approved | declined | withdrawn | expired
```

Requests should be quiet, rate-limited, and blockable. Declining one does not
require an explanation.

### Revocation

Revocation is a signed append-only event referencing the exact grant.

```text
revocation_id
grant_id
revoked_by
revoked_at
effective_epoch
reason_code: optional
signature
```

It prevents future authorization as soon as the receiving node learns it. Kin
must display the honest limitation: a peer may retain content already
downloaded while access was valid. For encrypted groups, membership removal
must advance the key epoch so removed devices cannot read future content.

### Device binding

Identity grants authorize a person; device bindings determine which of their
currently trusted devices can exercise the grant.

```text
identity_id
device_id
device_key
trust_state
added_at
revoked_at
last_seen_epoch
```

A newly added device must not automatically receive historical private photos
or messages. Each module declares its history policy. Removing one compromised
device should not require ending the human relationship.

## Protected-child policy

Protected-child status is private account policy, not a public label or search
filter.

Default rules:

- anonymous and Troll identities cannot contact or discover the account;
- new named contacts require an approved relationship;
- group participation requires every participant to satisfy the group's child
  contact policy;
- location and presence are off unless separately granted;
- private pictures never become training, discovery, or recommendation data;
- recovery guardians and ordinary family contacts remain separate;
- the child sees which powers a parent or guardian has;
- parent access does not include remote microphone, screen viewing, private
  key extraction, or invisible impersonation;
- emergency changes are visible, narrowly scoped, time-limited, and reviewed;
- aging out or changing supervision appends a policy transition instead of
  silently rewriting the history.

Kin should support `guardian-only` and `child-and-guardian` approval policies
per capability. Existing grants do not silently change when the approval
policy changes; the UI prompts an explicit review.

## Product surface

### Home

The first screen answers:

```text
2 trusted people
1 device waiting to sync
0 urgent permission requests
All protected accounts within policy
```

It shows people rather than an administrative access-control table.

### Person

Each person card contains:

- private relationship label;
- trust establishment method and date;
- device count without unnecessary fingerprints;
- capability groups: Talk, See, Share, Protect, Recover;
- local/pending/synced/revoked state;
- requests awaiting a decision;
- `Review access` and `End relationship` as distinct actions.

### Permission sentence

Every grant has a sentence an ordinary person can verify:

```text
Scarlett may view Family Album on her two trusted devices until revoked.
Maxwell may help restore this identity only with one other guardian.
This friend may message you but cannot see presence or private pictures.
```

Advanced cryptographic details remain available without replacing the plain
sentence.

### Sync state

Use honest state labels:

- `On this device`
- `Waiting for Scarlett`
- `Synced to 2 trusted devices`
- `Revocation waiting for offline peer`
- `Revoked for future access`
- `Conflict needs review`

Never use a generic green checkmark when a revocation has not reached an
offline peer.

## Event flow

### Establish relationship

```text
Maxwell proposes relationship
  -> Scarlett independently accepts
  -> both verify identity/device proof
  -> both append relationship.accepted
  -> optional capability requests begin
```

Pairing a device is not the same as accepting a relationship.

### Share one album

```text
Maxwell creates album locally
  -> Pic asks Kin for pic.album.read grant
  -> Maxwell signs resource-scoped grant to Scarlett
  -> Relay delivers the grant; no content rides inside the authority event
  -> Scarlett accepts
  -> Scarlett signs an exact album read request including her device and
     X25519 recipient key
  -> Maxwell verifies her Directory key and the live Kin decision
  -> Pic returns only that album as an X25519/AES-GCM encrypted payload
  -> both display independent receipt state
```

The recipient exchange key is covered by Scarlett's request signature, so an
intermediary cannot substitute a key and redirect plaintext. The album catalog
stores immutable file references separately from Vault bytes. A
`pic.album.read` grant does not imply storage or recovery authority.

### Revoke album

```text
Maxwell signs grant.revoked
  -> local Pic immediately refuses new reads
  -> Relay delivers revocation
  -> group/resource encryption advances epoch
  -> Scarlett's node refuses future objects
  -> UI states that prior downloads cannot be recalled
```

## Storage and privacy

The Kin graph lives in encrypted private state on the person's own trusted
devices. Directory sees only what it needs for rendezvous. Public profiles,
analytics, recommendation systems, rooms, Troll identities, and ordinary
moderators never receive the Kin graph.

Events are append-only for auditability, but local retention remains bounded.
Superseded request bodies and optional reasons can expire while durable proof
of the permission transition remains.

Logs record event IDs, types, validation outcomes, and timing—not private
labels, album names, messages, or reasons.

## Adjacent apps unlocked by Kin

### Hearth

A private household dashboard for chores, shared calendars, grocery lists,
medication reminders, and household notices. Each item has an explicit
audience. Hearth never implies that everyone in a household can see every
person's location, messages, or files.

### Storybook

A family memory archive for pictures, recorded stories, recipes, scanned
letters, and oral history. Contributors retain attribution. Export produces a
portable directory and signed manifest rather than trapping memories in a
service.

### Safe Arrival

Time-limited check-ins such as `arrived at school`, `home`, or `need a ride`.
It favors deliberate status events over continuous location surveillance.
Location, when used, has a short expiry and a named recipient.

### Care Circle

A narrow coordination app for illness, disability, elder care, or recovery:
appointments, rides, meals, and emergency contacts. Medical details require
separate grants and should not enter general Kin events.

### Time Capsule

Encrypted messages and media released on a date or after a guardian-threshold
continuity event. It is not identity recovery and never stores Bitcoin keys.

### Family Library

Share legally owned books, music, open educational material, game saves, and
creative projects across trusted devices. Rights and provenance travel with
each item.

### Porch

A bounded visitor and neighbor surface: temporary camera-doorbell access,
package notices, local borrowing, and event invitations. Porch contacts never
inherit family or child permissions.

## Milestone

The first production Kin slice should do only this:

1. Maxwell and Scarlett independently accept a relationship.
2. Maxwell grants Scarlett read access to one private test album.
3. Scarlett's Linux or Android node receives the signed grant while offline
   sync and later reconnection are exercised.
4. An unrelated identity is rejected.
5. Maxwell revokes the grant.
6. Both nodes agree that future access is revoked.
7. The UI states honestly whether the offline revocation has synchronized and
   that a previously downloaded copy cannot be erased remotely.

Do not add recovery authority, continuous location, global discovery, or Troll
contacts until this slice is secure and understandable.
