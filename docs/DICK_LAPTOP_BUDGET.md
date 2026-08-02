# Dick's Laptop Performance Budget

**Measured on:** 2026-08-02T01:30:00Z (2026-08-01 20:35 CDT, local)
**Laptop hostname:** fedora
**Kernel:** 7.1.4-202.fc44.x86_64 (Fedora 44 XFCE)
**Macksie binary:** 2abe5b14766246105d861ebf97ceb6c472687f48 (working tree)
**Macksie version:** 0.0.1 (release, x86_64-unknown-linux-gnu)

| Metric              | Gate    | Measured | Verdict  |
|---------------------|---------|----------|----------|
| Keep idle RSS       | ≤ 75 MiB| 10.1 MiB | EXCEEDS  |
| Keep idle CPU       | < 5%    | 0.0%     | EXCEEDS  |
| Cold startup        | ≤ 8 s   | 0.044 s  | EXCEEDS  |
| Disk footprint      | ≤ 600 MiB | 16.1 MiB | EXCEEDS |

## Per-metric detail

- **Keep idle RSS — 10.1 MiB** (`ps -o rss`: 10200 KiB immediately after
  start; 10316 KiB after 5-minute soak; `VmSwap: 0 kB`). Proposal of
  ≤ 75 MiB is far inside reality; budget can be tightened.
- **Keep idle CPU — 0.0%** (three `top -b` samples, 2 s apart, before and
  after soak). Total process CPU time was `0:00.02` after 5+ minutes —
  effectively zero background burn on the Celeron.
- **Cold startup — 43–44 ms to first line** ("Macksie Core 0.0.1"),
  **46 ms to port listening** (127.0.0.1:17331). Three runs, consistent.
  Proposal of ≤ 8 s was 180× conservative.
- **Disk footprint — 16.1 MiB**: binary `~/.local/bin/macksie-core` is
  16,857,976 bytes (16.08 MiB); `~/.config/macksie/` is 24 KiB (identity,
  device, keys, core.json, auth-token). Proposal of ≤ 600 MiB is far inside
  reality.

## Suggested v1.0 budget (tightened to measured)

| Metric         | Proposed gate | Tightened budget |
|----------------|---------------|------------------|
| Keep idle RSS  | ≤ 75 MiB      | ≤ 25 MiB         |
| Keep idle CPU  | < 5%          | < 1%             |
| Cold startup   | ≤ 8 s         | ≤ 2 s            |
| Disk footprint | ≤ 600 MiB     | ≤ 100 MiB        |

Tightened gates leave headroom for growth (extra wards, larger identity
graph, LAN/mesh listeners, richer auth) while staying honest to what a
Celeron N4120 with 3.6 GiB RAM actually needs.

## Notes

- **No remediation required** — no metric MISSES.
- **Port collision with the H-08 desktop app:** the laptop already had the
  Tauri desktop app (`~/.local/bin/macksie`, PID 5594, started 15:38) which
  binds `127.0.0.1:7331` and mesh relay `47332`. The headless Keep was
  therefore started with `listen_port: 17331` in `~/.config/macksie/core.json`
  (original saved as `core.json.bak-m04`). The Keep logs a non-fatal
  "Mesh relay listener could not bind" because the desktop app owns 47332 —
  it serves fine otherwise. If Macksie v1 expects Keep + desktop app to
  coexist on one host, ports need to be configurable/non-conflicting by
  design (this is already true for the local port; mesh relay is not per-instance).
- **Memory headroom on the laptop:** 3.6 GiB total, 2.2 GiB available at
  idle. The Keep's ~10 MiB RSS is negligible; even the desktop app's ~380 MiB
  (WebKit web process + app) plus the Keep leaves ~1.8 GiB free. The
  3.6 GiB/2.2 GiB-available figure is the real constraint for heavier
  futures, not the Keep.
- **Startup path is I/O-friendly:** 43 ms cold start on eMMC with no
  measurable degradation; no swap used at any point.
- **System quiet at idle:** baseline load average 0.00/0.01/0.12, governor
  `schedutil`. No thermal throttling observed during the soak (no `throttled`
  in `dmesg` at measurement time; laptop is nearly blank with no Macksie
  systemd unit yet).
- The existing desktop-app process (`macksie` 5594 + WebKit) is H-08's lane
  and was left running and untouched.
