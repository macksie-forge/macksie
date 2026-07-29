# Dame

Dame is Macksie's scalable, local-first AI coordinator. Dame is one assistant
whose underlying intelligence can change without changing her identity,
permissions, or relationship with Maxwell.

## Modes

- `whisper`: smallest, fastest local model
- `local`: balanced local model
- `deep`: strongest configured local model
- `cloud`: an explicitly unlocked online provider
- `roundtable`: independent local and online answers

Intelligence and authority are separate. `advise`, `assist`, and `work`
autonomy modes describe what Dame may do; changing models never grants more
authority.

Cloud access and spending are locked by default.

## Kingdom health

`dame kingdom` checks the deployed Directory, registration freshness, and
actual Core reachability for Maxwell and Scarlett. By default it performs the
checks through the `macksie-server` SSH host so loopback and LAN-only services
can be inspected safely from the Forge desktop.

Override the defaults with:

- `DAME_KINGDOM_SSH`
- `DAME_DIRECTORY_URL`
- `DAME_KINGDOM_IDENTITIES` (comma-separated)
