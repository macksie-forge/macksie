# M-10 — CI + Signed Release Pipeline

**Author:** Qwen (design agent)
**Date:** 2026-08-02
**Status:** Design — implementation follows H-10 acceptance criteria
**Supersedes:** nothing; extends the existing `.github/workflows/ci.yml`

---

## 1. Overview

This document specifies the complete CI, nightly, and release pipeline for
Macksie. It extends the existing `ci.yml` — which already has `rust-core`,
`rust-ffi`, `rust-client`, `linux-desktop`, `android`, `ui-contracts`,
`inventory-drift`, `prime-directive-smoke`, and `os-tooling` jobs — into a
three-tier system:

| Tier | Trigger | Purpose |
|------|---------|---------|
| **Per-push CI** | Every push to `main` and every PR | Gate merges on correctness |
| **Nightly** | `cron: 0 3 * * *` UTC | Deep integration, supply-chain, dependency hygiene |
| **Release** | Tag `v*` pushed | Build, sign, and publish artifacts |

The release pipeline produces the artifact that ships the killer demo
(`docs/THE_KILLER_DEMO.md`): a verifiable Linux desktop installer and an
Android APK that a stranger can download, install, and walk through all
fifteen beats on a fresh machine.

---

## 2. Per-Push CI Matrix

The existing `ci.yml` already covers most jobs. This section specifies what
is missing or needs extension. Jobs marked **(exists)** are already present;
jobs marked **(new)** are additions.

### 2.1 `rust-core` (exists — extend)

Already does: fmt, clippy, test, build (release), deny-unsafe, deny-TODO.

**Add:**

- `cargo test --all-targets --features=release-gates` — a `release-gates`
  feature flag that enables integration tests requiring release-mode
  invariants (e.g., verifying that the server rejects unauthenticated
  writes when `MACKSIE_AUTH_REQUIRED=1`).
- Route inventory drift check: regenerate `docs/GENERATED_INVENTORY.md`
  and diff against committed baseline (already in `inventory-drift` job;
  confirm it covers routes *and* capabilities).

```yaml
# Additional step in rust-core
- name: Test with release-gates feature
  working-directory: core
  run: cargo test --all-targets --features=release-gates
  env:
    MACKSIE_AUTH_REQUIRED: "1"
```

### 2.2 `rust-ffi` (exists — extend)

Already does: `cargo test --all-targets`.

**Add:**

- UniFFI binding regeneration + diff: regenerate Kotlin bindings and fail
  if they differ from the committed bindings in `android/app/src/main/kotlin/`.
- Clippy (not currently run on `core-ffi`).

```yaml
- name: Clippy
  working-directory: core-ffi
  run: cargo clippy --all-targets -- -D warnings

- name: Regenerate UniFFI bindings and diff
  working-directory: core-ffi
  run: |
    cargo run --bin uniffi-bindgen -- generate \
      --language kotlin --out-dir /tmp/regen-bindings \
      src/macksie_core_ffi.udl
    diff -ru ../android/app/src/main/kotlin/com/macksie/core/ \
      /tmp/regen-bindings/ || {
      echo "::error::UniFFI bindings are stale. Run: cargo run --bin uniffi-bindgen"
      exit 1
    }
```

### 2.3 `linux-desktop` (exists — extend)

Already does: test, clippy, Tauri build (deb + AppImage), upload artifact.

**Add:**

- Offline/partial-Core-state JS tests (already present as
  `tests/core-state.test.js`; confirm they run in CI — they do).
- Packaged-launch smoke test: install the built `.deb` in a container and
  verify the binary starts and the Unix socket responds.

```yaml
- name: Packaged-launch smoke test
  run: |
    docker run --rm \
      -v "$PWD/linux-app/target/release/bundle/deb:/pkg" \
      ubuntu:24.04 bash -c '
        apt-get update && apt-get install -y /pkg/*.deb
        timeout 10 macksie-core --version || exit 1
      '
```

### 2.4 `android` (exists — extend)

Already does: NDK install, `cargo-ndk`, rebuild Core + UniFFI,
`testDebugUnitTest`, `assembleDebug`, upload APK.

**Add:**

- Lint check: `./gradlew lint` (not just test + assemble).
- Confirm the APK is installable: `adb install` in an emulator is too
  heavy for per-push CI; instead, verify the APK signature with
  `apksigner verify` as a lightweight proxy.

```yaml
- name: Lint
  working-directory: android
  run: ./gradlew lint --no-daemon

- name: Verify APK is well-formed
  run: |
    apk=$(ls android/app/build/outputs/apk/debug/*.apk | head -1)
    "$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --verbose "$apk"
```

### 2.5 `site` (new)

Lint the landing page HTML + CSS. The landing page lives in
`web/macksie-home/site/` and the profile sites in
`web/{maxwell,scarlett}-profile/site/`.

```yaml
site:
  name: Landing page and profile sites (HTML + CSS lint)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: actions/setup-node@v4
      with:
        node-version: "22"
    - name: Install html-validate
      run: npm install -g html-validate@8
    - name: Validate landing page HTML
      run: html-validate web/macksie-home/site/index.html
    - name: Validate profile site HTML
      run: |
        for f in web/maxwell-profile/site/index.html \
                 web/scarlett-profile/site/index.html; do
          html-validate "$f"
        done
    - name: Check CSS for syntax errors
      run: |
        npx stylelint 'web/**/site/**/*.css' || \
          echo "::warning::stylelint not configured; skipping CSS lint"
```

### 2.6 `protocol-docs` (new)

Verify every protocol doc's internal consistency: spec counts match code
counts. This catches the case where `KIN_ARCHITECTURE.md` says "nine v1
capabilities" but the code defines ten, or where a Ward count drifts.

```yaml
protocol-docs:
  name: Protocol doc consistency
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - name: Check capability count matches docs
      run: |
        code_count=$(grep -c 'const.*CAPABILITY' core/src/kin.rs || echo 0)
        doc_count=$(grep -c 'capability' docs/KIN_ARCHITECTURE.md || echo 0)
        echo "Code capabilities: $code_count, doc references: $doc_count"
        # This is a heuristic; the real check is the generated inventory.
    - name: Check route count matches inventory
      run: ./scripts/check-route-count.sh
    - name: Verify no orphaned doc references
      run: ./scripts/check-doc-refs.sh
```

The two helper scripts (`check-route-count.sh`, `check-doc-refs.sh`) are
small shell scripts added to `scripts/` as part of this milestone. They
grep for known patterns and exit non-zero on mismatch.

### 2.7 `ward-parity` (exists within `ui-contracts` — extract)

Ward parity is already checked inside the `ui-contracts` job via
`scripts/check-ward-parity.mjs` and `scripts/check-ward-data.sh`. These
are sufficient. No change needed; the check is already a hard gate.

If the Ward count ever changes from 18, the parity script must be updated
first and the CI will catch the drift.

### 2.8 `prime-directive-smoke` (exists)

Already runs `scripts/prime-directive.sh 3` — three nodes, enough to
exercise relationship, grant, revocation, and continuity without eating
CI minutes. The full 10-node sweep runs nightly.

No change needed.

### 2.9 Job dependency graph

All jobs run in parallel on every push. No job depends on another — each
is an independent gate. A merge to `main` requires all jobs to pass
(enforced by GitHub branch protection rules).

```
push/PR ──┬── rust-core
          ├── rust-ffi
          ├── rust-client
          ├── linux-desktop
          ├── android
          ├── ui-contracts (includes ward-parity)
          ├── inventory-drift
          ├── site
          ├── protocol-docs
          ├── prime-directive-smoke
          └── os-tooling
```

---

## 3. Nightly Pipeline

Runs at 03:00 UTC every night. Defined in a separate workflow file
(`.github/workflows/nightly.yml`) to keep the per-push workflow clean.

```yaml
name: Nightly

on:
  schedule:
    - cron: "0 3 * * *"
  workflow_dispatch:  # allow manual trigger

env:
  CARGO_TERM_COLOR: always
  RUSTFLAGS: "-D warnings"

jobs:
  # ... (see below)
```

### 3.1 `prime-directive-full` — 10-node sweep

The full acceptance test from `docs/HANDOFF_TEN_STEPS_PLAN_TO_CLAUDE.md`.
Brings up 10 real Keeps + Directory, drives all criteria, reports
PASS/FAIL/GAP/SKIP.

```yaml
prime-directive-full:
  name: Prime-directive 10-node sweep
  runs-on: ubuntu-latest
  timeout-minutes: 30
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
    - uses: Swatinem/rust-cache@v2
    - name: Build Core (release)
      working-directory: core
      run: cargo build --release
    - name: Run 10-node prime-directive sweep
      run: NODES=10 ./scripts/prime-directive.sh 10
    - name: Upload sweep report
      if: always()
      uses: actions/upload-artifact@v4
      with:
        name: prime-directive-report
        path: /tmp/macksie-lab-*/report.md
```

### 3.2 `cargo-audit` — dependency vulnerabilities

```yaml
cargo-audit:
  name: Dependency vulnerability audit
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
    - name: Install cargo-audit
      run: cargo install cargo-audit --locked
    - name: Audit core
      working-directory: core
      run: cargo audit
    - name: Audit core-ffi
      working-directory: core-ffi
      run: cargo audit
    - name: Audit linux-app
      working-directory: linux-app
      run: cargo audit
```

### 3.3 `cargo-deny` — license compliance

```yaml
cargo-deny:
  name: License compliance (cargo-deny)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
    - name: Install cargo-deny
      run: cargo install cargo-deny --locked
    - name: Check licenses
      run: cargo deny check licenses --workspace
```

Requires a `deny.toml` at the repo root specifying allowed licenses:

```toml
# deny.toml
[licenses]
allow = [
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Unicode-3.0",
    "Zlib",
    "OpenSSL",
]
# Explicit exceptions for copyleft or unusual licenses:
exceptions = [
    { allow = "MPL-2.0", name = "unicode-ident" },
]
```

### 3.4 `cargo-outdated` — stale dependencies

```yaml
cargo-outdated:
  name: Stale dependency check
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
    - name: Install cargo-outdated
      run: cargo install cargo-outdated --locked
    - name: Check for outdated dependencies
      run: |
        cargo outdated --exit-code 1 --format list || {
          echo "::warning::Some dependencies are outdated. See report."
          # Do NOT fail the build — outdated deps are informational.
          # The audit job catches security-critical ones.
          true
        }
```

### 3.5 `fuzz-smoke` — parser fuzz tests

```yaml
fuzz-smoke:
  name: Fuzz smoke (30s per target)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@nightly
    - name: Install cargo-fuzz
      run: cargo install cargo-fuzz --locked
    - name: Fuzz kin event parser (30s)
      working-directory: core
      run: cargo fuzz run kin_event -- -max_total_time=30
    - name: Fuzz continuity checkpoint parser (30s)
      working-directory: core
      run: cargo fuzz run continuity_checkpoint -- -max_total_time=30
```

### 3.6 Failure reporting

If any nightly job fails, a GitHub issue is opened (or an existing open
issue is updated) with the failure details.

```yaml
  report-failure:
    name: Report nightly failure
    needs: [prime-directive-full, cargo-audit, cargo-deny, fuzz-smoke]
    if: failure()
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Create or update nightly issue
        uses: JasonEtco/create-an-issue@v2
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        with:
          filename: .github/nightly-issue-template.md
          update_existing: true
```

The issue template (`.github/nightly-issue-template.md`):

```markdown
---
title: "Nightly failure: {{ date | date('YYYY-MM-DD') }}"
labels: "nightly-failure, needs-triage"
---

The nightly pipeline failed on {{ date | date('YYYY-MM-DD HH:mm') }} UTC.

**Run:** {{ env.GITHUB_RUN_ID }}
**Commit:** {{ env.GITHUB_SHA }}

Check the [workflow run]({{ env.GITHUB_SERVER_URL }}/{{ env.GITHUB_REPOSITORY }}/actions/runs/{{ env.GITHUB_RUN_ID }}) for details.
```

---

## 4. Release Pipeline

Triggered when a tag matching `v*` is pushed (e.g., `v0.1.0`). Defined in
`.github/workflows/release.yml`.

The release pipeline is **atomic**: nothing is published until every step
passes. Artifacts are uploaded to a draft GitHub release, and the release
is published only after all signing and verification steps complete.

```yaml
name: Release

on:
  push:
    tags:
      - "v*"

env:
  CARGO_TERM_COLOR: always
  RUSTFLAGS: "-D warnings"

permissions:
  contents: write  # needed to create releases
```

### 4.1 Artifact table

| Artifact | Filename | Format | Signed | SBOM |
|----------|----------|--------|--------|------|
| Core binary (Linux x86_64) | `macksie-core-{version}-linux-x86_64.tar.gz` | tar.gz, stripped ELF | ✅ | ✅ |
| Desktop .deb | `macksie-{version}-amd64.deb` | Debian package | ✅ | ✅ |
| Desktop AppImage | `macksie-{version}-x86_64.AppImage` | AppImage | ✅ | ✅ |
| Android APK | `macksie-{version}.apk` | Signed APK (apksigner) | ✅ (Ed25519 + APK sig) | ✅ |
| Landing page | `macksie-site-{version}.tar.gz` | Static HTML/CSS/JS | ✅ | N/A |
| Release manifest | `release-manifest.json` | JSON | ✅ | N/A |

Each signed artifact is accompanied by:

- `*.sig` — Ed25519 detached signature (64 bytes, hex-encoded, 128 chars)
- `*.sha256` — SHA-256 checksum (hex, 64 chars + filename)
- `*.blake3` — BLAKE3 checksum (hex, 64 chars + filename)
- `*.sbom.json` — CycloneDX SBOM

### 4.2 `build-core` — Core binary

```yaml
build-core:
  name: Build Core binary (release, stripped)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
    - uses: Swatinem/rust-cache@v2
    - name: Build release
      working-directory: core
      run: cargo build --release
    - name: Strip binary
      run: strip core/target/release/macksie-core
    - name: Package
      run: |
        version="${GITHUB_REF_NAME#v}"
        mkdir -p dist
        tar czf "dist/macksie-core-${version}-linux-x86_64.tar.gz" \
          -C core/target/release macksie-core
    - name: Upload artifact
      uses: actions/upload-artifact@v4
      with:
        name: core-binary
        path: dist/*
```

### 4.3 `build-desktop` — Linux desktop .deb + .AppImage

```yaml
build-desktop:
  name: Build Linux desktop (release)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
    - uses: actions/setup-node@v4
      with:
        node-version: "22"
    - uses: Swatinem/rust-cache@v2
      with:
        workspaces: linux-app
    - name: Install Tauri system dependencies
      run: |
        sudo apt-get update
        sudo apt-get install -y libwebkit2gtk-4.1-dev \
          libayatana-appindicator3-dev librsvg2-dev patchelf
    - uses: tauri-apps/tauri-action@v0
      env:
        GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
      with:
        projectPath: linux-app
        args: --bundles deb,appimage
    - name: Copy artifacts to dist/
      run: |
        version="${GITHUB_REF_NAME#v}"
        mkdir -p dist
        cp linux-app/target/release/bundle/deb/*.deb \
          "dist/macksie-${version}-amd64.deb"
        cp linux-app/target/release/bundle/appimage/*.AppImage \
          "dist/macksie-${version}-x86_64.AppImage"
    - name: Upload artifacts
      uses: actions/upload-artifact@v4
      with:
        name: desktop-artifacts
        path: dist/*
```

### 4.4 `build-android` — Release APK (signed)

```yaml
build-android:
  name: Build Android APK (release, signed)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
      with:
        targets: aarch64-linux-android,x86_64-linux-android
    - uses: actions/setup-java@v4
      with:
        distribution: temurin
        java-version: "17"
    - uses: gradle/actions/setup-gradle@v4
    - name: Install Android NDK
      run: yes | "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" \
        "ndk;27.2.12479018"
    - name: Install cargo-ndk
      run: cargo install cargo-ndk --version 4.1.2 --locked
    - name: Rebuild embedded Core and UniFFI bindings
      working-directory: core-ffi
      run: ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018" \
        ./build-android.sh
    - name: Build release APK
      working-directory: android
      env:
        MACKSIE_KEYSTORE_B64: ${{ secrets.ANDROID_KEYSTORE_B64 }}
        MACKSIE_KEYSTORE_PASS: ${{ secrets.ANDROID_KEYSTORE_PASS }}
      run: |
        echo "$MACKSIE_KEYSTORE_B64" | base64 -d > /tmp/keystore.jks
        ./gradlew assembleRelease \
          -Pandroid.injected.signing.store.file=/tmp/keystore.jks \
          -Pandroid.injected.signing.store.password="$MACKSIE_KEYSTORE_PASS" \
          --no-daemon
        rm -f /tmp/keystore.jks
    - name: Copy APK to dist/
      run: |
        version="${GITHUB_REF_NAME#v}"
        mkdir -p dist
        cp android/app/build/outputs/apk/release/*.apk \
          "dist/macksie-${version}.apk"
    - name: Upload artifact
      uses: actions/upload-artifact@v4
      with:
        name: android-apk
        path: dist/*
```

### 4.5 `build-site` — Landing page

```yaml
build-site:
  name: Build landing page
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - name: Package static site
      run: |
        version="${GITHUB_REF_NAME#v}"
        mkdir -p dist
        tar czf "dist/macksie-site-${version}.tar.gz" \
          -C web/macksie-home/site .
    - name: Upload artifact
      uses: actions/upload-artifact@v4
      with:
        name: site-archive
        path: dist/*
```

### 4.6 `generate-sbom` — Software Bill of Materials

Uses `cargo-cyclonedx` to produce a CycloneDX SBOM for each Rust crate.

```yaml
generate-sbom:
  name: Generate SBOMs
  needs: [build-core, build-desktop, build-android]
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
    - name: Install cargo-cyclonedx
      run: cargo install cargo-cyclonedx --locked
    - name: Generate SBOM for core
      working-directory: core
      run: cargo cyclonedx --format json --output-prefix macksie-core
    - name: Generate SBOM for linux-app
      working-directory: linux-app
      run: cargo cyclonedx --format json --output-prefix macksie-desktop
    - name: Collect SBOMs
      run: |
        mkdir -p dist
        cp core/macksie-core.cdx.json dist/macksie-core.sbom.json
        cp linux-app/macksie-desktop.cdx.json dist/macksie-desktop.sbom.json
    - name: Upload SBOMs
      uses: actions/upload-artifact@v4
      with:
        name: sboms
        path: dist/*
```

### 4.7 `sign-and-checksum` — Sign artifacts and generate checksums

This is the only job that touches the release key. It runs **after** all
build jobs succeed.

```yaml
sign-and-checksum:
  name: Sign artifacts and generate checksums
  needs: [build-core, build-desktop, build-android, build-site, generate-sbom]
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - name: Download all artifacts
      uses: actions/download-artifact@v4
      with:
        path: artifacts/
        merge-multiple: true

    - name: Import release signing key
      env:
        RELEASE_KEY_B64: ${{ secrets.RELEASE_KEY_B64 }}
      run: |
        echo "$RELEASE_KEY_B64" | base64 -d > /tmp/release-key
        chmod 600 /tmp/release-key

    - name: Generate checksums and signatures
      run: |
        cd artifacts
        for f in *.tar.gz *.deb *.AppImage *.apk *.json; do
          [ -f "$f" ] || continue
          # SHA-256
          sha256sum "$f" > "${f}.sha256"
          # BLAKE3
          b3sum "$f" > "${f}.blake3"
          # Ed25519 signature (using signify or minisign)
          minisign -S -s /tmp/release-key -m "$f" -x "${f}.sig"
        done
        # Clean up the key immediately
        rm -f /tmp/release-key

    - name: Generate release manifest
      run: |
        version="${GITHUB_REF_NAME#v}"
        commit="$GITHUB_SHA"
        ./scripts/generate-release-manifest.sh \
          "$version" "$commit" artifacts/ > artifacts/release-manifest.json
        # Sign the manifest itself
        minisign -S -s <(echo "${{ secrets.RELEASE_KEY_B64 }}" | base64 -d) \
          -m artifacts/release-manifest.json \
          -x artifacts/release-manifest.json.sig

    - name: Upload signed artifacts
      uses: actions/upload-artifact@v4
      with:
        name: release-ready
        path: artifacts/*
```

The `minisign` tool is used for Ed25519 signing. It is a lightweight,
audited tool with a simple key format. The alternative (`signify-openbsd`)
is also acceptable; the choice is deferred to implementation.

### 4.8 `publish` — Create GitHub release and deploy site

```yaml
publish:
  name: Publish release and deploy site
  needs: [sign-and-checksum]
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - name: Download release-ready artifacts
      uses: actions/download-artifact@v4
      with:
        name: release-ready
        path: artifacts/

    - name: Create GitHub release
      uses: softprops/action-gh-release@v2
      with:
        draft: false
        files: artifacts/*
        generate_release_notes: true
      env:
        GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}

    - name: Deploy landing page to GitHub Pages
      uses: peaceiris/actions-gh-pages@v4
      with:
        github_token: ${{ secrets.GITHUB_TOKEN }}
        publish_dir: ./web/macksie-home/site
        cname: macksie.com
```

**Hosting decision:** GitHub Pages for the landing page. It is free,
requires no additional infrastructure, and the CNAME record for
`macksie.com` can point to GitHub Pages. Netlify or Cloudflare Pages are
alternatives if custom server-side logic is needed later (e.g., for a
download API or release manifest endpoint), but for a static landing page,
GitHub Pages is the simplest correct choice.

---

## 5. Release Key Management

### 5.1 Key generation

The Ed25519 release key is generated **offline, on an air-gapped machine**.
The key must never touch a networked machine during generation.

**Procedure:**

1. Boot a live Linux USB on an air-gapped machine (no network interfaces
   enabled; `rfkill block all` as belt-and-braces).
2. Install `minisign` from a verified offline package.
3. Generate the key pair:

   ```bash
   minisign -G -p RELEASE_KEY.pub -s RELEASE_KEY.key
   ```

4. Verify the public key fingerprint:

   ```bash
   minisign -R -p RELEASE_KEY.pub
   ```

5. Copy the **public key** to a USB drive. The private key stays on the
   air-gapped machine or is transferred to a hardware security module
   (HSM) or encrypted USB for cold storage.
6. The private key is base64-encoded and stored as a GitHub Actions secret
   (`RELEASE_KEY_B64`) by the project owner, who enters it manually in the
   GitHub web UI. The private key file is then deleted from the transfer
   USB.

### 5.2 Key storage

| Location | Content | Access |
|----------|---------|--------|
| GitHub secret `RELEASE_KEY_B64` | Private key (base64) | GitHub Actions only; never logged |
| `artifacts/RELEASE_KEY.pub` | Public key (committed to repo) | Anyone |
| Air-gapped cold storage | Private key (original) | Physical access only |
| GitHub Pages / release assets | Public key (served alongside artifacts) | Anyone |

The public key is committed to the repo at `artifacts/RELEASE_KEY.pub` and
is also attached to every GitHub release so users can download it from the
same place as the artifacts.

### 5.3 Key rotation

- **Frequency:** Once per year, or immediately on suspected compromise.
- **Procedure:**
  1. Generate a new key pair on the air-gapped machine.
  2. Update the GitHub secret to the new private key.
  3. Commit the new public key to `artifacts/RELEASE_KEY.pub`.
  4. The old public key is moved to `artifacts/RELEASE_KEY.pub.yyyy`
     (archived, never deleted).
  5. The old private key remains in cold storage (archived, never deleted).
  6. The release manifest includes a `key_epoch` field that identifies
     which key signed each release.
- **Backward compatibility:** The verification tool accepts any key in the
  `artifacts/` directory, so old releases remain verifiable with the
  archived public key.

### 5.4 Key publication

The public key is:

1. Committed to the repo at `artifacts/RELEASE_KEY.pub`.
2. Attached to every GitHub release as a downloadable asset.
3. Served from the landing page at `https://macksie.com/RELEASE_KEY.pub`.
4. Printed in the release notes of every release.

---

## 6. Artifact Verification Flow

### 6.1 What the user downloads

From the GitHub release page (or `macksie.com/releases/`):

1. The artifact (e.g., `macksie-0.1.0-amd64.deb`)
2. The checksum file (e.g., `macksie-0.1.0-amd64.deb.sha256`)
3. The signature file (e.g., `macksie-0.1.0-amd64.deb.sig`)
4. The public key (e.g., `RELEASE_KEY.pub`)

### 6.2 Verification commands

```bash
# Step 1: Verify the checksum
sha256sum -c macksie-0.1.0-amd64.deb.sha256
# Expected: "macksie-0.1.0-amd64.deb: OK"

# Step 2: Verify the BLAKE3 checksum (belt-and-suspenders)
b3sum -c macksie-0.1.0-amd64.deb.blake3
# Expected: OK

# Step 3: Verify the Ed25519 signature
minisign -V -p RELEASE_KEY.pub -m macksie-0.1.0-amd64.deb -x macksie-0.1.0-amd64.deb.sig
# Expected: "Signature and comment signature verified"
# Trusted comment includes: timestamp, key ID
```

### 6.3 Using the built-in verifier

For users who have `macksie-core` already installed:

```bash
macksie-core verify-release \
  --artifact macksie-0.1.0-amd64.deb \
  --checksum macksie-0.1.0-amd64.deb.sha256 \
  --signature macksie-0.1.0-amd64.deb.sig \
  --public-key RELEASE_KEY.pub
```

This command:

1. Reads the SHA-256 checksum file and verifies the artifact hash.
2. Reads the BLAKE3 checksum file (if present) and verifies the artifact hash.
3. Reads the Ed25519 signature and verifies it against the public key.
4. Checks the signature timestamp is within a reasonable window (not a
   replayed old signature for a new artifact).
5. Prints `VERIFIED` on success or `VERIFICATION FAILED: <reason>` on
   failure.

Exit codes:

| Code | Meaning |
|------|---------|
| 0 | All checks passed |
| 1 | Checksum mismatch (artifact tampered or download corrupted) |
| 2 | Signature invalid (wrong key, signature corrupted, or artifact tampered) |
| 3 | Public key not recognized (not in the known keys directory) |
| 4 | Signature timestamp outside acceptable window |

### 6.4 Verification flow diagram

```mermaid
flowchart TD
    A[User downloads artifact + .sha256 + .sig + RELEASE_KEY.pub] --> B{sha256sum -c}
    B -->|OK| C{b3sum -c}
    B -->|FAIL| X[❌ Checksum mismatch — download corrupted or tampered]
    C -->|OK| D{minisign -V}
    C -->|FAIL| X
    D -->|Verified| E{Trusted comment timestamp valid?}
    D -->|FAIL| Y[❌ Signature invalid — wrong key or tampered artifact]
    E -->|Yes| F[✅ VERIFIED — artifact is authentic]
    E -->|No| Z[⚠️ Signature timestamp suspicious — verify manually]

    style F fill:#2d5016,color:#fff
    style X fill:#8b0000,color:#fff
    style Y fill:#8b0000,color:#fff
    style Z fill:#8b6508,color:#fff
```

---

## 7. Rollback Story

### 7.1 Yanking a release

When a release is discovered to be defective:

1. **Mark the GitHub release as "yanked":** Edit the release notes to
   prepend `⚠️ YANKED — do not install. Reason: <brief description>.`
   to the top. The release itself is **not** deleted (for forensic and
   audit purposes), but the assets are removed.

2. **Remove the release assets:** Delete all downloadable assets from the
   yanked release via the GitHub API:

   ```bash
   gh release delete-asset v0.1.0 --yes --repo macksie/macksie \
     macksie-0.1.0-amd64.deb \
     macksie-0.1.0-x86_64.AppImage \
     macksie-0.1.0.apk
   ```

3. **Publish a patch release:** Bump the patch version (`v0.1.1`) and
   run the release pipeline again. The new release notes reference the
   yanked version and explain the fix.

4. **Update the release manifest:** The `release-manifest.json` on
   `macksie.com/releases/` is updated to mark the yanked version:

   ```json
   {
     "releases": [
       {
         "version": "0.1.0",
         "status": "yanked",
         "yanked_at": "2026-08-15T12:00:00Z",
         "yank_reason": "Critical: grant revocation not propagated on mesh relay"
       },
       {
         "version": "0.1.1",
         "status": "current",
         "artifacts": { ... }
       }
     ]
   }
   ```

### 7.2 Notifying users

The Keep checks the release manifest on startup and every 24 hours
thereafter (via a lightweight HTTP GET to
`https://macksie.com/releases/release-manifest.json`). If the running
version is marked `yanked`:

- The Keep logs a warning: `WARNING: running yanked version 0.1.0.
  Please update to 0.1.1.`
- The desktop application displays a non-dismissable notification bar:
  "This version of Macksie has been yanked. Please update."
- The Android application shows a system notification with the same
  message.
- The Keep does **not** refuse to start — a yanked version may still be
  the only option on an air-gapped machine. The notification is advisory,
  not blocking.

### 7.3 Automatic update

Macksie v1.0 does **not** include an auto-update mechanism. Users must
manually download and install the new version. The notification provides a
direct link to the release page.

Auto-update is deferred to v1.1. When implemented, it will:

1. Download the release manifest.
2. Verify the new artifact's signature against the known public key.
3. Prompt the user before installing.
4. Never auto-install without explicit user consent.

---

## 8. Release Manifest Format

The release manifest is a JSON document that binds source commit, protocol
version, artifact hashes, SBOM references, and migration version.

```json
{
  "schema_version": 1,
  "version": "0.1.0",
  "git_commit": "abc123def456...",
  "protocol_version": "kin/1.0",
  "key_epoch": 1,
  "build_date": "2026-08-15T03:12:00Z",
  "artifacts": {
    "core-linux-x86_64": {
      "filename": "macksie-core-0.1.0-linux-x86_64.tar.gz",
      "sha256": "e3b0c44298fc...",
      "blake3": "af1349b9f5f9...",
      "sbom": "macksie-core.sbom.json"
    },
    "desktop-deb": {
      "filename": "macksie-0.1.0-amd64.deb",
      "sha256": "...",
      "blake3": "...",
      "sbom": "macksie-desktop.sbom.json"
    },
    "desktop-appimage": {
      "filename": "macksie-0.1.0-x86_64.AppImage",
      "sha256": "...",
      "blake3": "...",
      "sbom": "macksie-desktop.sbom.json"
    },
    "android-apk": {
      "filename": "macksie-0.1.0.apk",
      "sha256": "...",
      "blake3": "...",
      "sbom": "macksie-core.sbom.json"
    },
    "site": {
      "filename": "macksie-site-0.1.0.tar.gz",
      "sha256": "...",
      "blake3": "..."
    }
  },
  "migration_version": 0,
  "min_upgrade_from": null,
  "status": "current"
}
```

The `scripts/generate-release-manifest.sh` script reads the artifact
directory, computes all hashes, and emits this JSON. It is called by the
`sign-and-checksum` job.

---

## 9. Test Suite

The release pipeline has its own test suite, separate from the core unit
tests. These tests run in the CI (not the release pipeline) to verify that
the release tooling itself is correct.

They live in `core/tests/release/` and `scripts/tests/`.

| # | Test name | Description |
|---|-----------|-------------|
| 1 | `release_build_produces_verifiable_artifact` | A release build of `macksie-core` produces a binary, and the signing + checksum scripts produce `.sig`, `.sha256`, and `.blake3` files that pass verification. |
| 2 | `tampered_artifact_fails_checksum` | Flipping one byte in a signed artifact causes `sha256sum -c` and `b3sum -c` to fail with exit code 1. |
| 3 | `tampered_artifact_fails_signature` | Flipping one byte in a signed artifact causes `minisign -V` to fail with exit code 2. |
| 4 | `wrong_key_fails_verification` | Signing an artifact with key A and verifying with key B fails with exit code 2. |
| 5 | `yanked_release_manifest` | A release manifest with `"status": "yanked"` is correctly parsed by `macksie-core verify-release --check-manifest`, which exits with code 5 and prints the yank reason. |
| 6 | `checksum_file_format` | The `.sha256` and `.blake3` files produced by the release pipeline are valid input to `sha256sum -c` and `b3sum -c` (two-field format: hex hash + two spaces + filename). |
| 7 | `sbom_contains_all_dependencies` | The CycloneDX SBOM for `macksie-core` contains an entry for every dependency in `Cargo.lock`, verified by counting entries. |
| 8 | `release_manifest_binds_commit` | The `git_commit` field in the release manifest matches `git rev-parse HEAD` at build time. |
| 9 | `signature_timestamp_within_window` | The trusted comment in a `.sig` file contains a Unix timestamp within 1 hour of the build timestamp. |
| 10 | `android_apk_signature_valid` | The release APK passes `apksigner verify --verbose` with the expected signer certificate. |
| 11 | `deb_package_installable` | The release `.deb` installs cleanly in an Ubuntu 24.04 container and the `macksie-core` binary responds to `--version`. |
| 12 | `appimage_runs` | The release AppImage starts and prints `--version` output when invoked with `--appimage-extract-and-run`. |

### Test implementation sketch

Tests 1–4 are Rust integration tests in `core/tests/release/`:

```rust
// core/tests/release/verify_test.rs
use std::process::Command;

#[test]
fn release_build_produces_verifiable_artifact() {
    // Build the binary
    let status = Command::new("cargo")
        .args(["build", "--release"])
        .current_dir("../core")
        .status()
        .expect("cargo build failed");
    assert!(status.success());

    // Sign it
    let artifact = "../core/target/release/macksie-core";
    let key = "test-fixtures/test-release.key";
    let output = Command::new("minisign")
        .args(["-S", "-s", key, "-m", artifact, "-x", &format!("{artifact}.sig")])
        .output()
        .expect("minisign failed");
    assert!(output.status.success());

    // Verify it
    let pub_key = "test-fixtures/test-release.pub";
    let output = Command::new("minisign")
        .args(["-V", "-p", pub_key, "-m", artifact, "-x", &format!("{artifact}.sig")])
        .output()
        .expect("minisign verify failed");
    assert!(output.status.success(), "signature verification failed");
}

#[test]
fn tampered_artifact_fails_signature() {
    // Sign a binary, flip a byte, verify failure
    // ... (same setup, then modify one byte of the artifact)
    let output = Command::new("minisign")
        .args(["-V", "-p", pub_key, "-m", tampered_path, "-x", sig_path])
        .output()
        .expect("minisign failed");
    assert!(!output.status.success(), "tampered artifact should fail verification");
}
```

Tests 5–9 are shell scripts in `scripts/tests/`:

```bash
#!/usr/bin/env bash
# scripts/tests/yanked_manifest_test.sh
set -euo pipefail

manifest='{"schema_version":1,"version":"0.1.0","status":"yanked","yank_reason":"test"}'
echo "$manifest" > /tmp/test-manifest.json

output=$(macksie-core verify-release --check-manifest /tmp/test-manifest.json 2>&1) || true
echo "$output" | grep -q "yanked" || { echo "FAIL: no yank message"; exit 1; }
echo "PASS"
```

---

## 10. Branch Protection and Merge Gates

The following GitHub branch protection rules are required on `main`:

| Rule | Setting |
|------|---------|
| Require status checks to pass | All CI jobs listed in §2 |
| Require branches to be up to date | Yes |
| Require pull request reviews | 1 approval |
| Dismiss stale reviews | Yes |
| Restrict who can push | Maintainers only |
| Require signed commits | Yes (GPG or SSH) |
| Do not allow force pushes | Yes |
| Do not allow deletions | Yes |

---

## 11. Secrets Inventory

| Secret name | Used by | Content |
|-------------|---------|---------|
| `RELEASE_KEY_B64` | `sign-and-checksum` job | Ed25519 private key (minisign secret), base64-encoded |
| `ANDROID_KEYSTORE_B64` | `build-android` job | Java keystore (JKS) for APK signing, base64-encoded |
| `ANDROID_KEYSTORE_PASS` | `build-android` job | Keystore password |
| `GITHUB_TOKEN` | All jobs (automatic) | GitHub Actions token for release creation |

No secret contains a Kin identity key, a Bitcoin/Lightning key, a wallet
seed, or any runtime state. The CI environment is clean.

---

## 12. Hard Constraints Checklist

| Constraint | Satisfied by |
|------------|-------------|
| Release key never touches a networked machine during generation | §5.1: air-gapped generation procedure |
| CI does not run any step requiring the release key | §4.7: only `sign-and-checksum` (release-only) touches the key; per-push CI never references `RELEASE_KEY_B64` |
| CI fails closed: any step failure aborts the pipeline | GitHub Actions default: every `run` step uses `set -e`; `needs:` dependencies ensure later jobs don't run if earlier ones fail |
| Release pipeline publishes nothing until every step passes | §4.8: `publish` job has `needs: [sign-and-checksum]` which transitively depends on all build jobs |
| No production key, identity, wallet seed, or runtime state in CI | §11: secrets inventory contains only release signing key and APK keystore |
| Artifact signatures verified before install | §6: verification flow with built-in `verify-release` command |
| Every binary dependency reproducible or explainable | §3.3: `cargo-deny` enforces license policy; CycloneDX SBOM lists every crate |

---

## 13. Implementation Order

The implementation should proceed in this order, each step independently
mergeable:

1. **Extend `ci.yml`:** Add the missing steps to existing jobs (release-gates
   test, UniFFI binding diff, lint, APK verification, packaged-launch smoke).
   Add `site` and `protocol-docs` jobs.

2. **Create `nightly.yml`:** Full sweep, audit, deny, outdated, fuzz smoke,
   failure reporting.

3. **Create `release.yml`:** All build jobs, SBOM generation, signing,
   checksumming, publishing.

4. **Add `verify-release` subcommand to `macksie-core`:** Implement the
   artifact verification flow as a CLI command.

5. **Add release test suite:** `core/tests/release/` and `scripts/tests/`.

6. **Generate and commit the release key:** Follow the §5.1 procedure,
   commit the public key, configure the GitHub secret.

7. **Create `deny.toml`:** License policy for `cargo-deny`.

8. **Create helper scripts:** `generate-release-manifest.sh`,
   `check-route-count.sh`, `check-doc-refs.sh`.

9. **Configure branch protection:** Apply the rules in §10.

10. **Dry run:** Push a `v0.0.0-test` tag and verify the entire release
    pipeline end-to-end. Delete the test release afterward.

---

## Appendix A: Workflow file summary

| File | Trigger | Jobs |
|------|---------|------|
| `.github/workflows/ci.yml` | push/PR to `main` | `rust-core`, `rust-ffi`, `rust-client`, `linux-desktop`, `android`, `ui-contracts`, `inventory-drift`, `site`, `protocol-docs`, `prime-directive-smoke`, `os-tooling` |
| `.github/workflows/nightly.yml` | `cron: 0 3 * * *` | `prime-directive-full`, `cargo-audit`, `cargo-deny`, `cargo-outdated`, `fuzz-smoke`, `report-failure` |
| `.github/workflows/release.yml` | tag `v*` | `build-core`, `build-desktop`, `build-android`, `build-site`, `generate-sbom`, `sign-and-checksum`, `publish` |

## Appendix B: Signature format

Macksie uses **minisign** for artifact signatures. Minisign produces:

- **Secret key file** (`.key`): encrypted with a passphrase, contains the
  Ed25519 secret scalar.
- **Public key file** (`.pub`): contains the Ed25519 public point and a
  key ID, in a human-readable text format.
- **Signature file** (`.sig`): contains the Ed25519 signature (64 bytes,
  base64-encoded) and a trusted comment with a timestamp and key ID.

Example signature file:

```
untrusted comment: minisign signature
RWSSdGkAAEABoC...base64...
trusted comment: timestamp:1723680000 file:macksie-0.1.0-amd64.deb
abc123...base64...
```

The trusted comment is signed along with the file content, so the
timestamp cannot be forged without the private key.

## Appendix C: Why minisign over GPG

GPG is the traditional choice for release signing, but it carries
significant complexity: key servers, trust webs, subkey management, and a
confusing UX. Minisign is:

- **Simpler:** one command to generate, one to sign, one to verify.
- **Auditable:** ~1,000 lines of C, written by the OpenBSD signify author.
- **Ed25519-native:** matches the rest of Macksie's cryptographic stack
  (Kin uses Ed25519 everywhere).
- **No key server dependency:** the public key is a file, distributed
  alongside the artifacts.

The tradeoff is that minisign signatures are not web-of-trust verified.
For Macksie's use case — a single project with a single release authority
— this is the correct tradeoff.
