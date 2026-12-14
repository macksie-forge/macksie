# Sentry synthetic camera (test tool — no hardware)

`synth_camera.py` is a stdlib-only Python helper (plus the machine's own
ffmpeg) that serves generated pictures on **127.0.0.1 only**:

    python3 -I scripts/sentry-synth/synth_camera.py [--mode rtsp|mjpeg] [--port N] [--auth user:pass]

It prints `PORT=<n>` when ready. Paths: `/testsrc` (colour bars), `/still`
(flat gray, never any motion), `/motion` (white square sweeping across gray,
continuous), `/pulse` (quiet 0-6 s, motion 6-10 s, quiet 10-40 s, repeating —
motion on demand), `/ch0` and `/ch1` (aliases of `/pulse`).

Why a custom server: ffmpeg can push RTSP but not serve it (its
`-rtsp_flags listen` is the receiving side), and neither mediamtx nor go2rtc
is installed. Nothing was installed system-wide.
