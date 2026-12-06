# Protocol Drift Audit — Macksie

**Date:** 2026-08-01
**Auditor:** Gemini (Maxwell's Assistant)

This document maps the divergence between the formal protocol specifications (`protocol/`) and the Rust implementation (`core/src/`).

## 1 Executive Summary

The code is ahead of the specification in many areas. The most critical issue is the **Identity-Neutrality** architectural shift, which is not yet reflected in the specs. Many protocol specs still assume the Core node directly manages identity keys and routes JSON payloads containing identity strings.

## 2 Findings (Ranked by Blast Radius)

| Disagreement | Spec | Code | Fix | Blast Radius |
| :--- | :--- | :--- | :--- | :--- |
| **Identity Management** | Identity lives in Core | Core is neutral | Update specs | High |
| **Governance `protocol_version`** | None in `SignedBallot` | In `BallotProof` | Update spec | High |
| **Directory Schema** | `address`, `public_key` | `id`, `tls`, `last_seen` | Update spec | Medium |
| **Message `content_type`** | None in envelope | Included in struct | Update spec | Low |
| **Sync Interval** | 45s (sync) / 60s (reg) | Both 60s | Doc fix | Low |

## 3 Detailed Drift Audit

### COM (Communication)
*   **Drift:** The spec assumes the Core stores and looks up keys *by identity string* (`/api/v1/com/key/{identity}`).
*   **Architecture Issue:** Core should authorize access based on signed capabilities (Kin), not by looking up an identity in a central registry. The registry should be a separate service.
*   **Action:** Update COM spec to clarify that key lookup is an authorization-gated capability request, not a public directory lookup.

### KIN (Authorization)
*   **Drift:** The implementation (`kin.rs`) and specification (`KIN.md`) are largely aligned on the structure of `Grant` and `Revocation`.
*   **Identity-Neutrality:** KIN is well-positioned for the neutral architecture, as it relies on signed events between `issuer_identity` and `audience_identity`, rather than having identity stored inside Core itself.
*   **Action:** None required.

### VAULT (Storage)
*   **Drift:** Spec mentions `visibility: "private"` and `"public"`. Code (`files.rs`) implements this via the `Visibility` enum. They are aligned.
*   **Identity-Neutrality:** The Vault spec assumes that a request for a `FileList` is unauthenticated if local, or signed if remote. This is consistent with identity neutrality *if* authentication is purely capability-based (which it is, via `device_id` and signatures in `FileListRequest`).
*   **Action:** None required.

## 4 Recommended Action Plan

1.  **Immediate Spec Updates:** Update specs to match implementation (Directory schema, message `content_type`, sync interval).
2.  **Architectural Spec Overhaul:** Update COM, GOVERNANCE, and FEDERATION specs to explicitly remove assumptions that Core manages identity state.
3.  **Governance Decision:** Decide if `protocol_version` should be in `SignedBallot`. Code has it, spec does not. Recommendation: Add to spec to match implementation.

---
*End of Audit.*
