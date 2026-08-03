# Dick's Laptop — Idle OS Baseline (pre-Macksie)

**Measured on:** 2026-08-02T01:24:00Z (2026-08-01 20:23 CDT, local)
**Hostname:** fedora
**OS:** Fedora 44 (XFCE)
**Kernel:** 7.1.4-202.fc44.x86_64 (PREEMPT_DYNAMIC)
**CPU:** Intel(R) Celeron(R) N4120 @ 1.10GHz (4 cores)
**Governor:** schedutil
**Boot:** up 7:04

## Memory (`free -h`)

| Metric          | Value  |
|-----------------|--------|
| Total           | 3.6 GiB |
| Used            | 1.4 GiB |
| Free            | 455 MiB |
| Buff/cache      | 2.2 GiB |
| Available       | 2.2 GiB |
| Swap total      | 3.6 GiB |
| Swap used       | 0 B     |

**Available free memory for Macksie = free + reclaimable ≈ 2243 MiB** (via `available`).

## Load / Uptime

- `uptime`: 20:23:51 up 7:04, 2 users, load average: 0.00, 0.01, 0.12
- System idle at time of capture (load ~0).

## Storage (`df -h`)

| Mount       | Size | Used | Avail | Use% |
|-------------|------|------|-------|------|
| / (mmcblk0p3) | 56 G | 8.6 G | 46 G | 16% |
| /boot       | 2.0 G | 445 M | 1.4 G | 25% |
| /boot/efi   | 599 M | 21 M | 579 M | 4% |

## Top 10 processes by RSS

```
USER         PID %CPU %MEM    VSZ   RSS TTY      STAT START   TIME COMMAND
macksie     5636 10.9  5.5 75647452 209512 ?     SLl  15:42  30:43 /usr/libexec/webkit2gtk-4.1/WebKitWebProcess 4 31
root        2374  0.0  5.2 922044 196356 ?       Ssl  13:20   0:15 /usr/sbin/dnf5daemon-server
macksie     5594 10.3  4.7 75394480 179720 ?     Sl   15:42  29:08 macksie
macksie     1606  0.3  2.9 886940 111324 ?       Sl   13:20   1:16 /usr/bin/python3 /usr/bin/dnfdragora-updater
macksie    10601  0.7  2.8 1309844 107968 ?      Sl   20:04   0:09 deskflow
root         942  6.1  2.7 867328 102404 tty1    Ssl+ 13:19  25:58 /usr/libexec/Xorg -core -noreset :0 ...
macksie     1463  1.3  2.1 1554488 79664 ?       Sl   13:20   5:53 xfwm4
macksie     1568  0.0  1.6 897368 61188 ?        Sl   13:20   0:01 /usr/bin/python3 -sPE /usr/bin/blueman-applet
macksie     1505  0.0  1.5 1548184 56604 ?       Sl   13:20   0:03 xfdesktop
macksie     5620  0.0  1.4 73565728 56048 ?      SLl  15:42   0:00 /usr/libexec/webkit2gtk-4.1/WebKitNetworkProcess 1 20
macksie     2295  0.1  1.3 672464 51628 ?        Sl   13:20   0:42 /usr/bin/python3 -sPE /usr/bin/blueman-tray
```

## Top 10 processes by CPU

```
USER         PID %CPU %MEM    VSZ   RSS TTY      STAT START   TIME COMMAND
macksie    11201  100  0.1 234872  4592 ?        R    20:23   0:00 ps aux --sort=-%cpu
macksie     5636 10.9  5.5 75647452 209512 ?     SLl  15:42  30:43 /usr/libexec/webkit2gtk-4.1/WebKitWebProcess 4 31
macksie     5594 10.3  4.7 75394480 179720 ?     Sl   15:42  29:08 macksie
root       11160  7.5  0.3  17996 13088 ?        Ss   20:23   0:00 sshd-session: macksie [priv]
root         942  6.1  2.7 867328 102404 tty1    Ssl+ 13:19  25:58 /usr/libexec/Xorg -core -noreset :0 ...
macksie     1463  1.3  2.1 1554488 79664 ?       Sl   13:20   5:53 xfwm4
macksie    10601  0.7  2.8 1309844 107968 ?      Sl   20:04   0:09 deskflow
root        5775  0.5  0.0      0     0 ?        I    15:42   1:40 [kworker/2:0-events]
macksie    10912  0.4  0.6 230992 26060 ?        Sl   20:10   0:03 /usr/bin/deskflow-core client
systemd+     545  0.3  0.1  15836  7016 ?        Ss   13:19   1:29 /usr/lib/systemd/systemd-oomd
macksie     1606  0.3  2.9 886940 111324 ?       Sl   13:20   1:16 /usr/bin/python3 /usr/bin/dnfdragora-updater
```

## Observations

- A pre-existing Tauri desktop-app process named `macksie` (PID 5594, from
  `~/.local/bin/macksie`) was already running when the baseline was captured,
  along with its WebKit subprocesses (PIDs 5636, 5620). These account for the
  bulk of current RAM use (~380 MiB combined) and background CPU. They belong
  to the H-08 desktop-app lane, not M-04's headless Keep, and were left
  untouched.
- No `~/.config/macksie` directory and no macksie systemd unit existed yet —
  the machine was otherwise clean for a Macksie install.
- Swap is 3.6 GiB on disk, currently unused (0 B).
- `dnfdragora-updater` (GUI package updater) and `deskflow` (KVM software,
  installed 2026-08-01 20:04) are present — noted as intermittent background
  consumers.
