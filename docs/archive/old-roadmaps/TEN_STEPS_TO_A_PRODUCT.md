# Ten steps from here to a product people want

**Written by:** Claude, 2026-08-01. Supersedes the UI-only ten-step plan for
sequencing purposes; that document remains the visual contract.

Ordered by dependency, not by appeal. Step 1 protects data that is currently
at risk; nothing else matters if that is lost.

---

## 1. Stop the data bleeding  ·  today

The 2 TB in macksie-server is failing with 967 GB of Nextcloud data on it.

- Run `sudo bash ~/fix-macksie-backups.sh` — gives both backup units a
  `HOME`, clears the 30-hour stale restic lock, removes the start timeout.
- Run `sudo bash ~/setup-emergency-usb.sh` then
  `sudo bash ~/install-emergency-timer.sh` — hourly copy of the ~500 MB of
  irreplaceable things to the USB stick.
- Verify a restore actually works. **A backup you have never restored is a
  rumour.** Restore one file from the megadesk repo and diff it.

**Done when:** both timers green, a test restore verified byte-for-byte.

## 2. Get Nextcloud off the dying disk  ·  this week

Copy `/storage/nextcloud-data` (967 GB) to megadesk's empty 931 GB Seagate.
It does not fit with room to spare, so stage to the 2.7 TB Hitachi first if
needed. Re-point the Nextcloud container at the new path.

Nextcloud keeps running exactly as it does now. Nothing about daily use
changes. The failing disk stops being load-bearing.

**Done when:** Nextcloud serves from healthy storage and the WDC holds
nothing you would miss.

## 3. Make monitoring reach a human  ·  half a day

`macksie-smart-check` has been logging "your disk is dying" nightly since at
least 31 July and told nobody. Wire it to a notification you actually see.

**Done when:** a deliberately-failed check produces something on your phone
or in your inbox.

## 4. Directory on HTTPS  ·  half a day

Core now refuses a plain-HTTP `directory_url`, which is why federation is
disabled on megadesk right now. Put the Directory behind TLS on the server —
nginx-proxy-manager is already there.

This one blocker gates every multi-device thing below it.

**Done when:** megadesk's `core.json` has an `https://` directory_url and
Core starts with federation on.

## 5. The three-machine lab  ·  a weekend

megadesk + always-on laptop + always-on phone, static addresses, one
identity. Install the `.deb` on the laptop, the debug APK on the phone.

This closes the last SKIP in the readiness sweep — cross-surface runtime
interop — with real hardware rather than a simulation.

**Done when:** a Kin grant issued on megadesk is visible on the phone, and
revoking it on the phone is honoured on the laptop.

## 6. Make the phone survive the night  ·  a few days

The Android app compiles. That is all that is proven. A permanent node has
to survive doze, reboot, and a week of backgrounding.

**Done when:** the phone has held its node role unattended for seven days
and Beacon still lists it.

## 7. Wire the remaining Ward backends  ·  ongoing

Harp is done — it went from unreachable to working today. The same pattern
applies to code that already exists and is already tested:

| Ward | Module | Lines |
|---|---|---|
| Sanctuary | `backup.rs` | 554 |
| Treasury | `value.rs` | 466 (needs a store first) |
| Sentinel | `security_log.rs` | 581 |
| Chronicle | `continuity.rs` | 1219 |

**Done when:** each Ward's screen shows real Core data or an honest empty
state — never fabricated.

## 8. Vault becomes a real home for files  ·  weeks

This is the step that lets Macksie replace Nextcloud rather than sit beside
it. Vault needs to hold ~1 TB, sync across three devices, and survive one of
them dying.

Do not turn Nextcloud off until this is genuinely better. Running both for a
while is the correct, boring answer.

**Done when:** a file added on the phone appears on megadesk and the laptop,
survives a device wipe, and restores from Sanctuary.

## 9. Macksie OS on megadesk  ·  weeks

Only after step 8. megadesk is the machine holding your data; reinstalling
its OS is the last thing you do, not the first. Test the install on a VM
destructively as many times as it takes.

**Done when:** megadesk boots Macksie OS, keeps its identity and data, and
still passes the readiness sweep.

## 10. The thing strangers can use  ·  after all of it

Everything above serves one person. A product needs the parts nobody enjoys
building:

- A `LICENSE` — still unchosen, still blocking public release.
- An install path that does not involve `cargo build`.
- Recovery that works when the user has lost the device *and* the password.
- Honest first-run: what works, what does not, what it will never do.
- A reason to switch, stated plainly, that is true.

**Done when:** someone who is not you installs it, uses it for a week, and
does not need you.

---

## What "finished" means

Macksie does not become a product when all 18 Wards light up. It becomes one
when a person can trust it with something they cannot afford to lose.

That is why steps 1, 2, 3 and 8 outrank every feature. Today's finding — a
failing disk quietly holding everything, with a monitor that told nobody —
is exactly the failure the product exists to prevent. Fixing it for yourself
first is not a detour from building Macksie. It is the first honest test of
whether Macksie is worth building.
