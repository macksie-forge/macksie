# Dame / Macksie protocol boundary

Status: hard architecture boundary  
Owner decision: Maxwell, 2026-08-01

Dame is Maxwell's private personal AI. Dame is not part of Macksie Core or the
Kin protocol.

Therefore Macksie Core and Kin must never:

- import, embed, launch, supervise, discover, or require Dame;
- name Dame as a coordinator, security authority, task assigner, service,
  capability, envelope type, identity mode, Ward, or protocol participant;
- store Dame's identity, memory, conversations, policy, credentials, or runtime
  state in Macksie state;
- give Dame implicit access to identities, relationships, messages, files,
  recovery, devices, moderation, or governance;
- make Macksie availability or correctness depend on Dame.

An independently installed personal tool may use a documented Macksie client
interface only under an explicit, narrow, revocable capability. It receives no
special protocol status and must be replaceable or absent without changing
Core behavior.

The immutable Genesis Charter may contain historical language about named
intelligences. That text does not create a runtime integration or authority and
does not override this boundary.
