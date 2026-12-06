# Tailscale Migration Audit

**Date:** 2026-08-02  
**Host:** megadesk  
**Scope:** read-only inventory for Beacon migration

This audit records what can be verified on megadesk and separates live
observations from repository history. No Tailscale state, keys, credentials, or
network configuration was changed or copied.

## Executive summary

The Tailscale client and daemon binaries are installed (`1.98.9`), but the
daemon is not reachable in this execution environment. Consequently, no
current tailnet membership, 100.x address, peer list, exit-node state, subnet
route, MagicDNS record, firewall rule, or Tailscale SSH setting can be claimed
as live fact. The migration must therefore remain in a **discovery/hold** phase
until the commands in [Live verification](#live-verification) are run on the
host with access to the system daemon and netlink.

The repository does contain operational references that Beacon must replace or
make optional:

| Dependency | Evidence | Category | Beacon migration action |
| --- | --- | --- | --- |
| Keep LAN listener on TCP 7332 | `~/.config/macksie/core.json` has `lan_enabled=true`, `lan_address=0.0.0.0`, `lan_port=7332`; README calls this LAN/Tailscale | **Must replace** for remote private-node access | Prove Beacon reachability and retain LAN as an independent transport |
| Keep loopback API on TCP 7331 | `core.json` binds `127.0.0.1:7331` | **Convenient** (not a Tailscale dependency) | Leave local API unchanged |
| Federation provisioning | `scripts/federation-nodes.sh` uses historical 100.x addresses and orders its unit after `tailscaled.service` | **Must replace** before Beacon-only operation | Make address/ordering Beacon-aware; verify on Maxwell and Scarlett nodes |
| Diagnostic helpers | `mdev`, `mnode`, and `mhealth` invoke `tailscale` | **Convenient** | Add Beacon diagnostics, then remove Tailscale checks after cutover |
| SSH to the remote server | One SSH alias is configured; its transport is not inferable without resolving the alias | **Unknown** | Test SSH over Beacon and retain an out-of-band recovery path |
| Macksie Core hardening comment | `deploy/systemd/.../50-hardening.conf` mentions LAN + Tailscale | **Obsolete/documentation-only** | Update wording once Beacon is proven |
| Historical docs, fixtures, and web copy | Multiple documents and UI strings mention Tailscale or 100.x examples | **Obsolete/documentation-only** | Revise in a separate documentation sweep; do not treat prose as live topology |

## Live verification

The requested commands were attempted without mutation. Results:

| Check | Result |
| --- | --- |
| `tailscale status` | Could not connect to local `tailscaled`; daemon reported not running |
| `tailscale ip` | Unix socket connection denied/not running |
| `tailscale whois` | Requires a peer argument; no peer list was available to select one |
| `systemctl status tailscaled` | System bus access denied in this environment |
| `cat /etc/resolv.conf` | systemd-resolved stub (`127.0.0.53`); search domains include a `ts.net` suffix and `attlocal.net` |
| `ip route show table 52` | Netlink access denied; no route result available |
| `tailscale debug netcheck` | Installed CLI reports this subcommand is unavailable |
| `ls -la /var/lib/tailscale/` | Permission denied; contents intentionally not inspected |
| `ip -brief addr`, `ss -ltnup` | Netlink access denied; live bindings cannot be enumerated |
| firewall (`firewall-cmd`, `nft`) | System bus/netlink access denied; rules cannot be enumerated |
| process scan | No `tailscaled` process was observable outside the audit sandbox |

The sandbox restrictions explain the access failures; they are not proof that
the physical host is configured identically. Run the verification block below
directly on megadesk as an administrator. Save only redacted summaries (peer
names, roles, addresses, and booleans), never state files or credentials.

```bash
tailscale status
tailscale ip
tailscale debug netcheck
systemctl status tailscaled --no-pager
cat /etc/resolv.conf
ip route show table 52
ss -ltnup
firewall-cmd --list-all || true
nft list ruleset
```

For `tailscale whois`, query only a known peer address after `tailscale status`
and redact the result before storing it. Do not run `cat` on
`/var/lib/tailscale`; record only safe metadata such as directory existence,
ownership, and mode.

## Inventory answers and current gaps

### Tailnet devices

No current device list is verifiable from this run. Repository history describes
a previous multi-node tailnet containing megadesk, a remote Macksie server,
test virtual machines, and Android devices, but that historical account is not
evidence of current connectivity. Confirm each device, last-seen time, and
role from `tailscale status` before migration.

### Services and Core ports

The current local configuration explicitly exposes the LAN listener on
`0.0.0.0:7332` and keeps the local API at `127.0.0.1:7331`. The wildcard bind
does not establish that a Tailscale interface is present or that a firewall
allows it. Beacon acceptance requires proving that TCP/UDP paths to 7332 work
over Beacon while 7331 remains loopback-only.

### SSH, Android, MagicDNS, exit nodes, and subnet routes

These are **unknown** from the permitted live checks. The SSH configuration has
one named server alias, but its resolved address and whether it uses Tailscale
must be tested without printing private configuration. Android membership,
MagicDNS names, exit-node selection, and advertised subnet routes require a
daemon-backed `tailscale status`/admin-console check. Treat all as **Must
replace** if any production workflow depends on them; otherwise classify as
**Convenient** after a successful alternate-path test.

## Migration gates

Do not stop or uninstall Tailscale until all gates pass for Maxwell and
Scarlett's approved devices:

1. Beacon enrollment, signed authorization, revocation, and re-enrollment are
   tested with the two devices offline and online.
2. Core 7332 health, private messaging, and required service names work over
   Beacon; 7331 remains local-only.
3. SSH administration, VM maintenance, Android synchronization, and any
   remote backups have a tested Beacon or LAN path.
4. Public profile publication remains independent: stopping Beacon does not
   publish/unpublish the public site, and stopping the public connector does
   not affect Beacon.
5. A physical/LAN/console recovery path is documented and tested.

Keep Tailscale enabled in parallel through at least one complete offline,
reconnect, revocation, and rollback exercise.

## Rollback plan

| Migration step | Rollback trigger | Reversible action |
| --- | --- | --- |
| Add Beacon agent and routes | Any packet loss, authorization ambiguity, or route leak | Disable Beacon interface/routes; leave Tailscale untouched |
| Move Core 7332 peer advertisements to Beacon | Any failed health, sync, or admin check | Restore the previous address advertisement and restart only Core |
| Move SSH/VM/Android workflows | Any lost operator access or failed backup | Use the documented console/LAN path; re-enable the prior Tailscale path |
| Disable Tailscale routes/exit behavior | Internet or private-network regression | Restore prior route/exit settings; verify kill-switch and DNS state |
| Stop `tailscaled` | Beacon and out-of-band access both proven | Start `tailscaled` and restore its prior unit/configuration |
| Uninstall/remove state | Only after an explicit retention decision and tested export | Reinstall the same package and re-authenticate; never delete state as part of a first cutover |

Never revoke the tailnet device or delete `/var/lib/tailscale` in the first
cutover. Preserve a signed, offline recovery record and at least one access
path that does not depend on either overlay.

## Follow-up owner checklist

- Run the live verification block on megadesk outside the restricted audit
  environment and attach a redacted result.
- Resolve the remote SSH alias and test Beacon-only access.
- Enumerate actual listening sockets and firewall zones, then map each 7332
  consumer to Beacon permissions.
- Replace historical 100.x addresses in provisioning and operational scripts
  with Beacon addressing after the addressing design is approved.
- Re-run this audit immediately before cutover; this document is not a license
  to disable Tailscale while any item remains **Unknown**.
