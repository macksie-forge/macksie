# M-01 — Systemd Sandbox Hardening

**Author:** Qwen  
**Date:** 2026-08-02  
**Status:** Design — drop-in exists at `deploy/systemd/macksie-core.service.d/50-hardening.conf`; this document justifies every line and specifies what to add.  
**Depends on:** H-01 (auth rate-limit), H-02 (bearer token / UDS)  
**Blocks:** nothing — can be applied at any time after the Keep is running.

---

## 1. The Existing Drop-In — Directive-by-Directive Justification

The drop-in file is `deploy/systemd/macksie-core.service.d/50-hardening.conf`. It is installed as a user-service override at `~/.config/systemd/user/macksie-core.service.d/50-hardening.conf`. Every directive below is quoted from that file and justified against what the Keep actually does at runtime.

### 1.1 Filesystem Isolation

| Directive | Value | Justification |
|---|---|---|
| `ProtectSystem` | `strict` | Makes the entire `/usr`, `/boot`, `/etc`, and `/var` trees read-only to the Keep process. The Keep writes only under `~/.config/macksie/`; it has no reason to touch system paths. Without this, a compromised Keep could overwrite binaries in `/usr/local/bin` or plant cron-like state under `/var/spool`. **Risk if too strict:** none — the Keep never writes to a system path in any code path (verified: `paths::state_dir` resolves to `$HOME/.config/macksie`, and `paths::write_private_file` is the sole file-creation path). |
| `ProtectHome` | `read-only` | Makes `$HOME` read-only except where `ReadWritePaths` overrides it. The Keep reads its binary from `~/.local/bin/macksie-core` and nothing else outside its state dir. Without this, a compromised Keep could read `~/.ssh/`, `~/.gnupg/`, `~/Documents/`, or write to `~/Desktop/`. **Risk if `true` (fully invisible):** the Keep could not read its own binary at `~/.local/bin/macksie-core`, but `ExecStart` is resolved before sandbox restrictions apply (systemd opens the binary for `execve` before the namespace is constructed). However, `ProtectHome=true` would hide `/etc/resolv.conf` and `/etc/ssl/certs` from the reqwest TLS stack. `read-only` is the right balance. |
| `ReadWritePaths` | `%h/.config/macksie %h/.local/share/macksie` | The Keep writes identity state, keys, grants, revocations, vault files, mesh peer cache, the auth token, the signup queue, and the Unix socket all under `~/.config/macksie/`. `%h/.local/share/macksie` is reserved for a future XDG-compliant data split (the Keep currently stores nothing there, but the path is whitelisted so the migration does not require a drop-in edit). **If a write path is missing:** the Keep crashes at startup with "Could not create …" when it first attempts `fs::create_dir_all` inside `write_private_file`. |
| `ReadOnlyPaths` | `%h/.local/bin` | The binary itself is opened by systemd for `execve` before the sandbox applies, but if the Keep ever needs to re-exec or read a co-located helper binary, this path is readable. Harmless forward-compatibility. |
| `UMask` | `0077` | Ensures every file the Keep creates is owner-only (0600/0700) even if a code path forgets to call `fs::set_permissions`. This is defense-in-depth on top of `paths::write_private_file`, which already sets 0600 explicitly. |

### 1.2 Process Isolation

| Directive | What it prevents |
|---|---|
| `NoNewPrivileges=true` | Blocks `execve` of setuid/setgid binaries and `prctl(PR_SET_NO_NEW_PRIVS)` reversal — a compromised Keep cannot escalate by running `/usr/bin/sudo` or a setuid helper. |
| `LockPersonality=true` | Prevents `personality(2)` calls that could switch the process to 32-bit mode or enable legacy address-space layouts that weaken ASLR. |
| `RestrictRealtime=true` | Blocks `sched_setscheduler` with `SCHED_FIFO`/`SCHED_RR` — the Keep cannot starve other processes of CPU by claiming realtime priority. |
| `RestrictSUIDSGID=true` | Prevents the Keep from creating setuid/setgid files, even inside its writable state directory. |
| `MemoryDenyWriteExecute=true` | Blocks `mmap(PROT_WRITE\|PROT_EXEC)` and `mprotect(PROT_EXEC)` on writable pages — stops JIT-spray and shellcode injection into writable memory regions. |
| `ProtectClock=true` | Makes `clock_settime`, `settimeofday`, and `adjtimex` read-only — the Keep cannot set the system clock backward to replay expired grants or directory entries. |
| `ProtectHostname=true` | Blocks `sethostname` and `setdomainname` — the Keep cannot change the machine's hostname to impersonate another node on the LAN. |

### 1.3 Kernel Isolation

| Directive | What it prevents |
|---|---|
| `ProtectKernelTunables=true` | Makes `/proc/sys`, `/proc/sysrq-trigger`, `/proc/latency_stats`, and `/sys` read-only — the Keep cannot toggle kernel parameters like `net.ipv4.ip_forward`. |
| `ProtectKernelModules=true` | Blocks `init_module`, `finit_module`, `delete_module` — the Keep cannot load or unload kernel modules. |
| `ProtectKernelLogs=true` | Blocks `syslog(2)` with `SYSLOG_ACTION_READ_ALL` — the Keep cannot read kernel ring buffer messages that might contain other processes' addresses or secrets. |
| `ProtectControlGroups=true` | Makes `/sys/fs/cgroup` read-only — the Keep cannot manipulate cgroups to starve other services or escape resource limits. |

### 1.4 Address Families

```
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK
```

| Family | Why the Keep needs it |
|---|---|
| `AF_INET` | TCP listeners on `127.0.0.1:7331` (local API) and `0.0.0.0:7332` (LAN API); UDP mesh announce and relay; outbound HTTP/HTTPS to the Directory and peer Cores. |
| `AF_INET6` | Same as AF_INET on dual-stack hosts; reqwest resolves some directory addresses to IPv6. Removing it would break federation on IPv6-only networks. |
| `AF_UNIX` | The Unix domain socket at `~/.config/macksie/macksie-core.sock`, which is the desktop application's preferred transport (H-02). Without it, the desktop app falls back to TCP and the peer-uid gate is lost. |
| `AF_NETLINK` | **The Keep does not actually use AF_NETLINK.** The comment in the drop-in says "route discovery," but `routes::system::local_ipv4()` uses a UDP-connect trick (`UdpSocket::bind("0.0.0.0:0")` → `connect("192.0.2.1:80")` → read local address). No dependency in `Cargo.toml` opens a netlink socket. `reqwest` with `rustls` does not use netlink either. **AF_NETLINK should be removed from the allowlist** — it was included speculatively and grants the Keep the ability to query routing tables, neighbor caches, and interface addresses, which is more than it needs. |

**Recommendation:** Remove `AF_NETLINK`. If a future dependency requires it, re-add it with a comment naming the specific caller.

### 1.5 Capabilities

```
CapabilityBoundingSet=
AmbientCapabilities=
```

Both are set to empty — every Linux capability is dropped. The Keep:

- **Does not need `CAP_NET_BIND_SERVICE`** — it binds ports 7331, 7332, 47331, and 47332, all above 1024. Even if a user configured `listen_port: 443`, the correct response is to run a reverse proxy, not to grant the Keep raw privilege.
- **Does not need `CAP_NET_RAW`** — it uses `SOCK_DGRAM` (UDP) and `SOCK_STREAM` (TCP), never `SOCK_RAW`.
- **Does not need `CAP_DAC_OVERRIDE`** — all its files are owned by the running user.
- **Does not need `CAP_SYS_ADMIN`** — it performs no mount, namespace, or device operations.

`AmbientCapabilities=` is empty to prevent any capability from being inherited across `execve`, even though `NoNewPrivileges` already blocks that path.

### 1.6 Syscall Filtering

```
SystemCallArchitectures=native
```

Blocks execution of 32-bit (x86) syscalls on an x86-64 host, and vice versa. The Keep is a pure Rust binary compiled for the native architecture; there is no FFI to a 32-bit library. This prevents a compromised Keep from using compat-mode syscalls to bypass the filter.

```
SystemCallFilter=@system-service
SystemCallFilter=~@mount @reboot @swap @clock @cpu-emulation @debug @module @obsolete @raw-io @privileged
```

The first line allows the `@system-service` group — the set systemd considers safe for long-running daemons (file I/O, networking, memory, signals, epoll, futex, etc.). The second line subtracts ten dangerous groups:

| Removed group | What it blocks | Why the Keep doesn't need it |
|---|---|---|
| `@mount` | `mount`, `umount2`, `pivot_root`, `chroot` | The Keep never mounts filesystems or changes its root. |
| `@reboot` | `reboot`, `kexec_load` | The Keep cannot reboot the machine. |
| `@swap` | `swapon`, `swapoff` | The Keep cannot manipulate swap. |
| `@clock` | `clock_settime`, `settimeofday`, `adjtimex` | Redundant with `ProtectClock=true`, but defense-in-depth. |
| `@cpu-emulation` | `modify_ldt`, `vm86` | No reason for the Keep to run 16-bit code or modify the LDT. |
| `@debug` | `ptrace`, `process_vm_readv`, `process_vm_writev` | The Keep cannot inspect or inject into other processes' memory. |
| `@module` | `init_module`, `finit_module`, `delete_module` | Redundant with `ProtectKernelModules=true`. |
| `@obsolete` | `afs_syscall`, `break`, `ftime`, `getpmsg`, etc. | Legacy syscalls no modern program needs. |
| `@raw-io` | `ioperm`, `iopl`, `pciconfig_read`, `pciconfig_write` | The Keep has no reason to touch hardware I/O ports. |
| `@privileged` | `bpf`, `fanotify_init`, `lookup_dcookie`, `perf_event_open`, `setns`, `unshare`, `userfaultfd` | The Keep does not create BPF programs, trace other processes, or manipulate namespaces at runtime. |

### 1.7 Miscellaneous

| Directive | Value | Justification |
|---|---|---|
| `PrivateTmp` | `true` | Gives the Keep its own `/tmp` and `/var/tmp`. Test code uses `std::env::temp_dir()` but production code never writes to `/tmp`. Isolating `/tmp` prevents a compromised Keep from planting files that another process reads. |
| `ProtectProc` | `invisible` | Hides `/proc/<pid>` for every process except the Keep itself. A compromised Keep cannot enumerate other processes, read their command lines, or inspect their memory maps. |
| `ProcSubset` | `pid` | Restricts `/proc` to only pid-related entries. Removes `/proc/cpuinfo`, `/proc/meminfo`, `/proc/net/*`, etc. — information a compromised Keep could use for fingerprinting or side-channel attacks. |
| `RemoveIPC` | `true` | Removes SysV IPC and POSIX shared memory objects owned by the user when the service stops. Prevents stale IPC from a crashed Keep from persisting across restarts. |
| `RestrictNamespaces` | `true` | Blocks `unshare` and `clone(CLONE_NEW*)` — the Keep cannot create new user, mount, network, or PID namespaces to escape the sandbox. |

---

## 2. What Is Missing — Recommended Additions

### 2.1 `PrivateDevices=true`

**What it does:** Replaces `/dev` with a minimal set (`/dev/null`, `/dev/zero`, `/dev/full`, `/dev/random`, `/dev/urandom`, `/dev/tty`). Hides `/dev/sda`, `/dev/mem`, `/dev/kmsg`, GPU devices, etc.

**Why the Keep needs it:** The Keep has no reason to open any device node. It reads entropy via Rust's `getrandom` crate (which uses the `getrandom(2)` syscall, not `/dev/urandom`). Even the TLS stack (`rustls`) uses `getrandom`, not device files.

**What breaks without it:** A compromised Keep could read `/dev/sda` to exfiltrate raw disk content, or write to `/dev/kmsg` to inject kernel log messages.

**Risk:** None. The Keep does not open any device file in any code path.

### 2.2 `PrivateUsers=true`

**What it does:** Maps the Keep into a user namespace where it sees itself as root (uid 0 inside, real uid outside), and all other host users appear as `nobody`. Prevents the Keep from mapping its uid to other users' resources.

**Why the Keep needs it:** Defense-in-depth. If a compromised Keep tries to `setuid` to another user, the user namespace makes the call meaningless.

**Risk:** **Moderate.** `PrivateUsers=true` requires kernel support for unprivileged user namespaces (`kernel.unprivileged_userns_clone=1`), which is the default on Fedora 44 but may be disabled on hardened hosts. It also changes the uid the Keep sees internally, which could break the Unix socket's `SO_PEERCRED` gate: the peer uid on the socket would be the *namespaced* uid (0), not the real host uid, and the `require_owner_uid` check in `server.rs` compares against the host uid read from `stat(/proc/self)`. **Test before applying.** If it breaks the UDS, keep it out.

**Recommendation:** Add to the drop-in but gate behind a test. If the UDS breaks, document the conflict and remove it.

### 2.3 `RestrictNamespaces=~user`

**What it does:** Already present as `RestrictNamespaces=true` (blocks all). This is adequate. No change needed.

### 2.4 Additional `SystemCallFilter` Denials

The current filter removes ten groups. Two specific syscalls should be added to the deny list:

- **`~personality`** — already blocked by `LockPersonality=true`, but adding an explicit deny provides defense-in-depth.
- **`~memfd_create`** — creates anonymous in-memory files that can carry executable code. The Keep has no reason to create memfd objects; a compromised Keep could use them to stage shellcode that `MemoryDenyWriteExecute` would otherwise block.

**Recommendation:** Append `~memfd_create` to the existing `SystemCallFilter` deny line. `personality` is already covered by `LockPersonality` and does not need a separate entry.

### 2.5 `ReadOnlyPaths` for Sensitive Host Paths

```
ReadOnlyPaths=/etc/shadow /etc/gshadow /etc/ssh
```

**What it does:** Even though `ProtectSystem=strict` already makes `/etc` read-only, explicit `ReadOnlyPaths` for credential files provides a second layer — if `ProtectSystem` were relaxed in the future (e.g., to `full`), these paths would remain read-only.

**Risk:** None. The Keep never reads `/etc/shadow`, `/etc/gshadow`, or `/etc/ssh/*`.

### 2.6 Remove `AF_NETLINK` from `RestrictAddressFamilies`

As argued in §1.4, the Keep does not use netlink. The allowlist should be:

```
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
```

**Risk:** If a future reqwest or tokio version begins using netlink for interface enumeration, the Keep would fail to start. This is the correct behavior — a new address family should be an explicit, audited decision.

### 2.7 `IPAddressDeny` / `IPAddressAllow` (Network ACL)

**Not recommended for v1.**

The Keep talks to:
- `127.0.0.1` / `::1` (local API, self)
- Any LAN IP on port 7332 (LAN API)
- Any IP on ports 47331/47332 (mesh UDP)
- The Directory's IP (configurable, currently `macksie-server` at `192.168.1.10`)
- Any peer Core's IP resolved via the Directory or mesh

The set of legitimate peer IPs is dynamic and unknowable in advance. An `IPAddressAllow` list would either be so broad as to be useless (`0.0.0.0/0`) or would break federation with new peers. `PrivateNetwork=true` is right out — it would kill all networking.

**Future work:** If the Keep is deployed on a host with multiple interfaces (e.g., a public-facing VPS), `BindReadOnlyPaths=/proc/net/fib_trie` plus `IPAddressAllow=192.168.0.0/16 10.0.0.0/8` could restrict the LAN listener to private subnets. This is a deployment-specific decision, not a general hardening measure.

### 2.8 Summary of Recommended Additions

| Directive | Priority | Risk | Action |
|---|---|---|---|
| `PrivateDevices=true` | High | None | Add immediately. |
| Remove `AF_NETLINK` | High | None | Edit the `RestrictAddressFamilies` line. |
| `~memfd_create` syscall deny | Medium | None | Append to the `SystemCallFilter` deny line. |
| `ReadOnlyPaths=/etc/shadow /etc/gshadow /etc/ssh` | Low | None | Add for defense-in-depth. |
| `PrivateUsers=true` | Medium | Breaks UDS peer-uid gate | Test first; add only if UDS still works. |

---

## 3. Application Procedure

### 3.1 Prerequisites

- The Keep is running as a user systemd service (`systemctl --user status macksie-core.service`).
- The binary is at `~/.local/bin/macksie-core`.
- State is at `~/.config/macksie/`.

### 3.2 Install the Drop-In

```bash
# 1. Create the drop-in directory.
mkdir -p ~/.config/systemd/user/macksie-core.service.d

# 2. Copy the hardened drop-in.
cp ~/macksie/deploy/systemd/macksie-core.service.d/50-hardening.conf \
   ~/.config/systemd/user/macksie-core.service.d/

# 3. Reload the unit file. daemon-reload is sufficient to pick up the
#    drop-in's directives; it does NOT restart the service.
systemctl --user daemon-reload

# 4. Restart the Keep. A restart is required because systemd applies
#    sandbox directives only at process start, not on reload.
systemctl --user restart macksie-core.service
```

### 3.3 Why a Restart Is Required

Systemd sandbox directives (`ProtectSystem`, `NoNewPrivileges`, `SystemCallFilter`, etc.) are applied during the `execve` of the service process. `daemon-reload` re-reads unit files but does not affect a running process. The Keep must be restarted for the sandbox to take effect.

### 3.4 State Preservation Across Restart

The Keep's state is fully on disk:

- **Identity, keys, device** — `~/.config/macksie/identity.json`, `keys.json`, `device.json` (loaded by `lib.rs::load_or_create_*` at startup).
- **Configuration** — `~/.config/macksie/core.json`.
- **Auth token** — `~/.config/macksie/auth-token` (regenerated on each start; the desktop app reads it fresh from disk).
- **Kin state** — `~/.config/macksie/kin/grants.json`, `revoked_grants.json`, `relationships.json` (loaded by `KinStore::load`).
- **Messages** — `~/.config/macksie/messages.json`.
- **Vault files** — `~/.config/macksie/vault_index.json` + `vault_files/` directory.
- **Mesh peers** — `~/.config/macksie/mesh_peers.json` (persisted by `MeshPeerTable::persist`; reloaded on startup).
- **Pairing state** — `~/.config/macksie/trusted_devices.json`.
- **All other stores** — JSON files under `~/.config/macksie/`.

Nothing is held solely in memory that is not reconstructed from disk on startup. The restart is **lossless**. The only transient state lost is in-flight HTTP requests, which the caller retries.

### 3.5 Verify the Drop-In Took Effect

```bash
# 1. Confirm the service started cleanly.
systemctl --user status macksie-core.service

# 2. Confirm the drop-in is loaded.
systemctl --user show macksie-core.service -p ProtectSystem
# Expected: ProtectSystem=strict

systemctl --user show macksie-core.service -p NoNewPrivileges
# Expected: NoNewPrivileges=yes

systemctl --user show macksie-core.service -p RestrictAddressFamilies
# Expected: RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK

# 3. Confirm the Keep is serving requests.
curl -s http://127.0.0.1:7331/api/v1/health | jq .status
# Expected: "ok"

# 4. Confirm the LAN listener is up (if enabled).
curl -s http://0.0.0.0:7332/api/v1/health | jq .status

# 5. Confirm the Unix socket exists and is 0600.
ls -la ~/.config/macksie/macksie-core.sock
# Expected: srw------- (0600)

# 6. Confirm mesh announce port is bound.
ss -ulnp | grep 47331

# 7. Confirm mesh relay port is bound.
ss -ulnp | grep 47332
```

### 3.6 Rollback Procedure

If the drop-in breaks the Core:

```bash
# 1. Remove the drop-in.
rm ~/.config/systemd/user/macksie-core.service.d/50-hardening.conf

# 2. Reload and restart.
systemctl --user daemon-reload
systemctl --user restart macksie-core.service

# 3. Verify the Keep is running without the sandbox.
systemctl --user show macksie-core.service -p ProtectSystem
# Expected: ProtectSystem=full (from the base unit file)
```

The base unit file (`deploy/macksie-core.service`) already includes a minimal set of hardening directives (`ProtectSystem=full`, `ProtectHome=read-only`, `NoNewPrivileges=yes`, `PrivateTmp=yes`, `RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6`). Rollback returns to that baseline, not to zero hardening.

---

## 4. Threat Model

### 4.1 Without the Drop-In (Current Base Unit)

The base unit file provides `ProtectSystem=full` (writable `/var` and `/etc`), `ProtectHome=read-only`, `NoNewPrivileges=yes`, `PrivateTmp=yes`, and `RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6`.

A compromised Keep process can:

| Action | Possible? | Mechanism |
|---|---|---|
| Read any file in `$HOME` | Yes | `ProtectHome=read-only` allows reads to all of `$HOME` |
| Write to `/var/tmp`, `/var/log` | Yes | `ProtectSystem=full` leaves `/var` writable |
| Open `/dev/sda`, `/dev/mem` | Yes | No `PrivateDevices` |
| Load a kernel module | No | `ProtectKernelModules=yes` in base |
| Set system clock | Yes | No `ProtectClock` in base |
| Read kernel logs | Yes | No `ProtectKernelLogs` in base |
| `ptrace` another process | Yes | No `@debug` syscall filter |
| Create a raw socket | No | `RestrictAddressFamilies` blocks `AF_PACKET` |
| Spawn a setuid binary | No | `NoNewPrivileges=yes` in base |
| Exfiltrate data over the network | Yes | Full `AF_INET`/`AF_INET6` access |
| Enumerate other processes | Yes | No `ProtectProc` |
| Read `/etc/shadow` | Yes | `ProtectSystem=full` leaves `/etc` readable |
| Bind a privileged port (<1024) | No | `CapabilityBoundingSet` not set in base, but no capability is granted (user service) |

### 4.2 With the Drop-In

| Action | Possible? | Mechanism |
|---|---|---|
| Read any file in `$HOME` outside `ReadWritePaths` | No | `ProtectHome=read-only` + `ReadWritePaths` whitelist |
| Write to `/var/tmp`, `/var/log` | No | `ProtectSystem=strict` |
| Open `/dev/sda`, `/dev/mem` | Yes | **No `PrivateDevices` yet** (see §2.1) |
| Load a kernel module | No | `ProtectKernelModules=true` + `@module` syscall deny |
| Set system clock | No | `ProtectClock=true` + `@clock` syscall deny |
| Read kernel logs | No | `ProtectKernelLogs=true` |
| `ptrace` another process | No | `@debug` syscall deny |
| Create a raw socket | No | `RestrictAddressFamilies` excludes `AF_PACKET` |
| Spawn a setuid binary | No | `NoNewPrivileges=true` + `RestrictSUIDSGID=true` |
| Exfiltrate data over the network | Yes | Full `AF_INET`/`AF_INET6` access (required for federation) |
| Enumerate other processes | No | `ProtectProc=invisible` + `ProcSubset=pid` |
| Read `/etc/shadow` | No | `ProtectSystem=strict` makes `/etc` read-only, and the Keep has no `CAP_DAC_READ_SEARCH` |
| Inject shellcode via writable+executable memory | No | `MemoryDenyWriteExecute=true` |
| Use `memfd_create` to stage code | Yes | **Not yet denied** (see §2.4) |
| Query routing tables via netlink | Yes | **AF_NETLINK still allowed** (see §2.6) |
| Create a new namespace to escape | No | `RestrictNamespaces=true` |

### 4.3 Residual Risk (Even With All Recommended Additions)

| Risk | Severity | Mitigation |
|---|---|---|
| **Network exfiltration** — a compromised Keep can send data to any IP over TCP/UDP. | High | Inherent to a networked service. The Keep's data is encrypted at rest (keys.json, vault files) and in transit (TLS for directory, Ed25519 for federation). The proper mitigation is network-level monitoring, not sandboxing. |
| **State directory access** — the Keep has read/write access to `~/.config/macksie/`. A compromised Keep can read `keys.json` (plaintext Ed25519 signing key), `auth-token`, and all identity state. | High | Full-disk encryption (LUKS) is the mitigation. The Keep cannot be prevented from reading its own keys. |
| **Denial of service** — a compromised Keep can crash itself, consume CPU, or fill the state directory with garbage. | Medium | `Restart=on-failure` in the base unit recovers from crashes. CPU/memory limits (`MemoryMax`, `CPUQuota`) could be added but are out of scope for this milestone. |
| **Unix socket abuse** — a compromised Keep can accept connections on the Unix socket and serve forged responses to the desktop application. | Medium | The socket is 0600 and the peer-uid gate rejects non-owners. A compromised Keep *is* the legitimate server, so it can serve whatever it wants to the desktop app. This is not a sandbox problem — it is a "the server is compromised" problem. |
| **Mesh amplification** — a compromised Keep can send forged relay envelopes to mesh peers. | Low | Peers verify Ed25519 signatures on envelopes; forged envelopes are dropped. See `SECURITY_HARDENING_NOTES.md` §M-02 for the unauthenticated relay fan-out finding. |

---

## 5. Test Suite

Each test is run after installing the drop-in and restarting the Keep. Tests are integration-level: they exercise the running service through its public interfaces.

| # | Test Name | Description |
|---|---|---|
| 1 | `sandbox_startup_binds_sockets` | After restart with the drop-in, the Keep starts, binds the local TCP listener (7331), the LAN TCP listener (7332), the Unix domain socket, and both UDP mesh ports (47331, 47332). |
| 2 | `sandbox_blocks_outside_write` | After restart with the drop-in, the Keep cannot open a file for writing outside `ReadWritePaths` — verified by attempting `write_private_file("/tmp/escape-test", b"data")` from within the Keep's process context (or by exec-ing a test helper under the same cgroup) and confirming EACCES/EROFS. |
| 3 | `sandbox_blocks_privilege_escalation` | After restart with the drop-in, the Keep cannot spawn a process with elevated privileges — verified by attempting `execve("/usr/bin/sudo", ...)` from the Keep's process and confirming it is denied by `NoNewPrivileges`. |
| 4 | `sandbox_preserves_lan_and_local_sockets` | After restart with the drop-in, `curl http://127.0.0.1:7331/api/v1/health` returns `{"status":"ok"}` and `curl http://<lan-ip>:7332/api/v1/health` returns the same — confirming both listeners are operational. |
| 5 | `sandbox_preserves_directory_federation` | After restart with the drop-in, the Keep can resolve an identity via the Directory over HTTPS — verified by calling `POST /api/v1/federation/messages` with a valid signed message and confirming the Keep attempts delivery (observable in the journal as a reqwest request to the Directory URL). |
| 6 | `sandbox_preserves_mesh_udp` | After restart with the drop-in, the Keep broadcasts mesh announcements on UDP port 47331 — verified by running a second Core on the same host with a different config and confirming it discovers the first Core via `GET /api/v1/mesh/peers` within 30 seconds. |
| 7 | `sandbox_preserves_unix_socket` | After restart with the drop-in, the Unix domain socket at `~/.config/macksie/macksie-core.sock` exists, is mode 0600, and serves the local API to a client with the correct peer uid — verified by connecting and sending `GET /api/v1/health` over the socket. |
| 8 | `sandbox_blocks_process_enumeration` | After restart with the drop-in, the Keep cannot read `/proc/1/cmdline` — verified by attempting to open it from within the Keep's process context and confirming EACCES/ENOENT (enforced by `ProtectProc=invisible` + `ProcSubset=pid`). |

### Test Implementation Notes

Tests 2, 3, and 8 require executing code inside the sandboxed process. Two approaches:

1. **Test route (recommended for development):** Add a `#[cfg(debug_assertions)]` route `POST /api/v1/test/sandbox-check` that attempts the forbidden operation and returns the result. The route exists only in debug builds and is removed from release. This is consistent with the existing `--dev-dashboard` pattern.

2. **External probe:** Use `systemd-run --user --pty --same-dir --uid=$USER` with the same sandbox properties to run a test script. This does not test the actual Keep process but validates that the drop-in directives are effective.

---

## 6. Hard Constraints Verification

| Constraint | Satisfied? | Evidence |
|---|---|---|
| The drop-in must not prevent the killer demo from running. | **Yes.** | The killer demo requires: local API (port 7331), LAN API (port 7332), mesh discovery, Unix socket, federation over HTTPS, and file read/write in the state directory. All of these are explicitly permitted by the drop-in. The demo does not require access to `/dev`, kernel tunables, other users' files, or privileged syscalls. |
| The drop-in must not prevent mesh UDP from working. | **Yes.** | Mesh uses `AF_INET` UDP sockets (permitted). `socket2` is used for `SO_REUSEPORT` on the announce listener (a standard socket option, not blocked by any directive). The relay listener uses `tokio::net::UdpSocket` directly. No raw sockets, no `AF_PACKET`, no multicast IGMP — all permitted. |
| The drop-in must not prevent the systemd unit from starting on a fresh Fedora install. | **Yes.** | All directives used are supported by systemd 254+ (Fedora 39+). Fedora 44 ships systemd 257. `ProtectSystem=strict`, `PrivateTmp`, `NoNewPrivileges`, `ProtectProc`, `ProcSubset`, `RestrictNamespaces`, `SystemCallFilter`, `RestrictAddressFamilies`, `CapabilityBoundingSet`, and `MemoryDenyWriteExecute` are all stable, non-experimental directives. No directive requires a specific kernel configuration beyond the Fedora default. `PrivateUsers` is excluded from the initial drop-in because of the UDS risk. |

---

## 7. The Final Drop-In (Recommended)

The recommended drop-in is the existing `50-hardening.conf` with these changes applied:

```diff
 # ---- Address families -----------------------------------------------------
-RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK
+RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX

 # ---- Syscalls -------------------------------------------------------------
-SystemCallFilter=~@mount @reboot @swap @clock @cpu-emulation @debug @module @obsolete @raw-io @privileged
+SystemCallFilter=~@mount @reboot @swap @clock @cpu-emulation @debug @module @obsolete @raw-io @privileged memfd_create

 # ---- Misc -----------------------------------------------------------------
 PrivateTmp=true
+PrivateDevices=true
 ProtectProc=invisible
 ProcSubset=pid
 RemoveIPC=true
 RestrictNamespaces=true
+
+# ---- Defense-in-depth read paths ------------------------------------------
+ReadOnlyPaths=/etc/shadow /etc/gshadow /etc/ssh
```

These changes are backward-compatible with the base unit file and the running Keep. They should be applied and tested before merging.

---

## Appendix A: Socket and File Inventory

### Sockets Bound by the Keep

| Socket | Type | Address | Purpose |
|---|---|---|---|
| Local API | TCP | `127.0.0.1:7331` | Dashboard, desktop app (TCP fallback), local routes |
| LAN API | TCP | `0.0.0.0:7332` | Federation inbox, pairing, mesh HTTP relay |
| Unix socket | AF_UNIX | `~/.config/macksie/macksie-core.sock` | Desktop app preferred transport (H-02) |
| Mesh announce | UDP | `0.0.0.0:47331` | Beacon presence broadcast |
| Mesh relay | UDP | `0.0.0.0:47332` | Envelope relay over mesh |

### Files Written by the Keep

All under `~/.config/macksie/` (the state directory):

| File/Directory | Writer | Permissions |
|---|---|---|
| `identity.json` | `identity.rs` | 0600 |
| `keys.json` | `crypto.rs` | 0600 |
| `device.json` | `device.rs` | 0600 |
| `core.json` | `config.rs` | 0600 |
| `auth-token` | `auth.rs` | 0600 |
| `macksie-core.sock` | `socket.rs` | 0600 |
| `mesh_peers.json` | `mesh.rs` | 0600 |
| `messages.json` | `message.rs` | 0600 |
| `vault_index.json` | `files.rs` | 0600 |
| `vault_files/` | `files.rs` | 0700 |
| `kin/grants.json` | `kin.rs` | 0600 |
| `kin/revoked_grants.json` | `kin.rs` | 0600 |
| `kin/relationships.json` | `kin.rs` | 0600 |
| `tls/` (cert + key) | manual | 0600 |
| `signup.jsonl` | `routes/signup.rs` | 0600 |
| (and ~15 more store JSON files) | various | 0600 |

### Network Outbound

| Destination | Protocol | Module |
|---|---|---|
| Directory (configurable URL) | HTTPS (reqwest + rustls) | `federation.rs` |
| Peer Cores (Directory-resolved) | HTTP/HTTPS | `federation.rs` |
| Mesh peers (LAN addresses) | HTTP/HTTPS | `mesh.rs` → `federation::deliver_to_address` |
| Subnet broadcast | UDP | `mesh.rs::spawn_mesh_announcer` |
| Mesh relay peers | UDP | `mesh.rs::send_envelope_via_mesh` |
