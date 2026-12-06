# Kin Glass v1 — explainable authority receipts

Status: implemented protocol primitive and authenticated local Core API

Kin Glass turns an authorization result into a signed, portable explanation.
It exists because `true` and `false` are insufficient security interfaces.

Every receipt binds:

- the evaluator identity and device;
- audience identity and device;
- exact capability and resource;
- evaluation time and allowed/denied outcome;
- a stable reason code and plain-language summary;
- the controlling grant ID when access is allowed;
- permanent limitations on what the receipt proves;
- a content-derived receipt ID and Ed25519 signature.

Receipts are evidence, not authority. They do not replace the grant,
revocation, relationship ledger, or a fresh local authorization check. A
receipt proves one evaluator's decision at one time. It never claims that
revocation erases received plaintext, and it repeats that storage, access,
restoration, and recovery are distinct.

The v1 implementation is `core/src/glass.rs`. An authenticated local caller
may request a fresh receipt with `POST /api/v1/kin/glass`, providing the
audience identity, audience device ID, capability, and resource ID. Core—not
the caller—sets the evaluation time, evaluates its live ledger, and signs the
result with its device key.

UI work may display or export receipts, but must verify them locally and must
not treat a stale allowed receipt as permission to perform a new action.
