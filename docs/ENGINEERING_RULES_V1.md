# Macksie Engineering Rules v1

Every coding agent working on Macksie must read and accept these rules
before editing any code. They are the non-negotiable constraints for
all implementation work.

---

## 1. Kin is not a social graph

Kin must never become a public social graph, a central identity provider,
a master family key, a surveillance or reputation database, a
one-process monolith, a blockchain with personal content, a proof-of-work
or token-required-to-communicate system, a storage botnet, a system where
Bitcoin keys are derived from identity keys, or a promise that revocation
erases received plaintext.

## 2. Three separate permissions

Storage, content access, and recovery are three independent permissions.
A backup-storage node never receives file keys. A paying customer
receives the work — not authority over the creator.

## 3. Protected-child status is private

Protected-child status is private account policy, never a public label.

## 4. Bitcoin keys are separate

Bitcoin keys remain completely separate from Kin identity keys. People
do not need Bitcoin to speak. Bitcoin is used when people voluntarily
exchange value. The money follows the work.

## 5. Authorization fails closed

Every authorization check must fail closed. If a check cannot be
performed, the default is denial. No implicit trust. No fallback to
permissive behavior.

## 6. Honest state over comforting UI

The interface must always tell the truth about connection and
synchronization state. It must never claim a save the Keeper did not
confirm. It must never invent a local queue that does not exist. If a
revocation has not synchronized, the UI says so. Already-downloaded
copies cannot be erased remotely.

## 7. Read documentation before editing code

Existing documentation must be read before related code is edited.
Do not change behavior without understanding the current design.
Do not assume a module works a certain way without reading its source
and its spec.

## 8. Zero unsafe, zero TODO

No `unsafe` code in release builds. No `TODO` comments in release
code. Every TODO must be resolved or explicitly deferred with a
justification and an issue reference.

## 9. Ed25519 everywhere

All identity and signature operations use Ed25519. No other signature
scheme for identity. No hardcoded secrets. Secret files are mode
`0600`. The config directory is mode `0700`.

## 10. Local-first, mesh-ready

Everything must work on one device before it works on two. The Keeper
does not depend on the internet. Any two Macksie nodes that can
exchange signed events continue the timeline — LAN, Tailscale, BLE,
mesh radio, USB, satellite.

## 11. Compression before encryption

All data is compressed before encryption. No cross-identity convergent
encryption.

## 12. Troll mode is pseudonymous

Troll mode allows anonymous posting but the account remains accountable.
The owner link is never public. Troll mode is not a public label.

## 13. No Dame in v1.0

Dame (the private AI) is a separate project, out of v1.0 scope. The
Core and Kin must not import, launch, discover, advertise, require, or
grant implicit authority to Dame.

## 14. No Macksie OS in v1.0

Macksie OS (bootable Linux ISO) is a separate project, out of v1.0 scope.
Do not spend v1 effort on it.

## 15. Reference this doc

Every agent prompt that involves implementation work must reference
`docs/ENGINEERING_RULES_V1.md` and require the agent to confirm it has
read and accepted the rules before starting.
