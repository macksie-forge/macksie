# Retired — legacy Android app

This directory (`android/`, package `com.macksie.home`) is the
**retired legacy Android app**. It is not built, not shipped, and
not the app anyone installs.

- The delivered Macksie Android app lives in the separate
  **app-android tree** and is built and shipped from there.
- Nothing in the shipping build references this directory: no
  root build file points at it, and no run in the modern era has
  touched it. It survives in the repo for reference only.
- The old dev scripts that mention it (`scripts/android-pair-test.sh`,
  `scripts/android-dev.sh`) are stale leftovers from this app's
  era; they do not describe the shipping app either.

Do not build on this code. New Android work belongs in the
app-android tree. (Retirement noted in run #17, 2026-12-06;
the directory is kept, not deleted, so the history stays
readable.)
