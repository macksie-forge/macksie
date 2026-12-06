# Macksie Voluntary AI Compute Protocol v1

Status: first protocol proof; not yet a network service.

## Purpose

Macksie nodes may voluntarily offer spare AI inference capacity to their own
devices or trusted relationships. The Macksie backbone authenticates the
people, devices, consent, limits, and result provenance. An optional attached
adapter runs the model. OpenCode, Ollama, llama.cpp, or a compatible remote
provider can be adapters; none becomes part of the trusted identity core.

This is resource sharing through **The Commons**, governed by explicit consent.
It is not permission to install software, mine resources, execute arbitrary
code, inspect another person's files, or submit private data to an online
provider.

## First trust boundary

Version 1 supports only:

- the owner's other trusted devices; and
- explicitly trusted relationships.

There is no anonymous public compute market in v1. Public discovery, payment,
reputation, bidding, and room-wide pooling require separate designs.

Core handles:

- signed, expiring compute offers;
- signed, expiring job metadata;
- identity and device authorization;
- hard input, output, runtime, and concurrency limits;
- replay protection and an append-only receipt trail.

The attached compute adapter handles:

- payload encryption and decryption;
- model availability;
- a process/container sandbox;
- inference execution;
- cancellation, accounting, and result encryption.

Core never passes a general shell, repository, home directory, environment,
API key, or arbitrary tool permission to a remote requester.

## Offer

A provider device signs a short-lived `ComputeOffer` containing:

- protocol and offer IDs;
- provider identity and device ID;
- adapter name and exact model identifiers;
- audience (`own_devices` or `trusted_relationships`);
- maximum input bytes, output bytes, runtime, and parallel jobs;
- issue time, expiry, and a unique nonce.

Protocol-wide ceilings are deliberately small: 1 MiB encrypted input, 4 MiB
encrypted output, one hour runtime, eight parallel jobs, sixteen models, and a
24-hour offer lifetime. A provider normally advertises much smaller limits.
The provider may pause or withdraw an offer locally at any time.

## Job

A requester chooses a live offer and signs a `ComputeJobRequest` containing:

- job and offer IDs;
- requester identity and device ID;
- one model named by the offer;
- the BLAKE3 digest and size of a separately encrypted input attachment;
- requested output and runtime ceilings;
- creation time and expiry.

Every requested bound must fit inside the selected offer. A job cannot outlive
its offer and must expire within one hour. The provider rechecks relationship
authorization, offer state, quotas, signature, digest, expiry, and replay
status immediately before dispatch.

The encrypted attachment format and recipient encryption key agreement remain
open work. Until that format receives security review, Core must not advertise
private-payload support or transfer private prompts under this protocol.

## Safe execution contract

The first adapter accepts inference-only requests: prompt in, model response
out. It has:

- no shell or tool execution;
- no host filesystem mounts;
- no inherited secrets or provider API keys visible to the job;
- no network access unless the node owner explicitly selected an online
  provider and the request UI states that the payload leaves the node;
- fixed CPU/GPU/RAM/time limits and immediate local cancellation;
- encrypted temporary storage with short retention where practical.

OpenCode is useful for local development of the adapter, but an unrestricted
OpenCode coding session is never offered as shared compute. Coding-agent tool
access is a separate, much higher-risk permission.

## Receipt and result

A later milestone adds signed accept, reject, cancel, progress, and result
events. A result references the job ID, encrypted result digest, actual runtime,
model identity, adapter identity, completion status, and deletion deadline.
Usage claims are informative until independently metered.

Neither party should trust model output merely because it was signed. The
signature proves which authorized device produced the envelope, not that the
answer is correct or safe.

## Implementation milestones

1. Signed offer and job envelope types with deterministic proofs and tests.
2. Local offer registry, expiry, withdrawal, quotas, and replay protection.
3. Reviewed encrypted attachment and result format.
4. Inference-only Ollama/llama.cpp adapter with a locked-down sandbox.
5. Same-owner Maxwell device-to-device demonstration.
6. Explicit Maxwell-to-trusted-relationship grant, revocation, and audit.
7. Beacon and Directory discovery that reveals only the minimum capability.
8. Optional accounting or payment only after privacy and abuse review.
