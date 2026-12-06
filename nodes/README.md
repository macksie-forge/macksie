# Persistent Macksie Nodes

This stack runs Maxwell and Scarlett as separate, always-on Macksie Cores.
Each identity has an independent data volume containing its identity, device
key, trusted devices, and messages.

The Cores register LAN-reachable addresses with the Macksie Directory. Public
internet reachability is deliberately a later proxy/router step.

Deploy from the Forge desktop with:

```text
bash scripts/deploy-nodes.sh
```

Operational status is available through `dame kingdom`.

The exposed Core API is experimental. Do not forward ports 7501 or 7601 to the
public internet yet: message listing and several local-management endpoints do
not have a complete public authentication boundary.
