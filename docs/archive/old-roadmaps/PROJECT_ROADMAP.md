# Macksie Project Roadmap

**Date:** 2026-07-31

This file outlines the ten-step strategic roadmap to complete the Macksie ecosystem.

1.  **Codebase Recovery & Stabilization:** Restore the codebase, clean up build artifacts, and establish CI/CD (`cargo test`/`clippy`) to ensure a stable foundation.
2.  **Kin Milestone Implementation:** Complete the 7-step "Kin Works" proof (relationship proposals, grants, revocation, and honest state reporting).
3.  **Core Security Hardening & Audit:** Implement local API authentication, LAN write middleware, TLS for node interop, and finalize the three-permission isolation (storage, access, recovery).
4.  **Macksie OS Foundation (Linux):** Build a minimal, hardened Fedora-based Linux distribution (Macksie OS) with an automated installer and systemd integration for `macksie-core`.
5.  **Macksie App APK Development:** Implement the Android application (using Compose Multiplatform to share logic with the desktop where possible) to handle pairing, messaging, and album viewing.
6.  **OS/Core Integration:** Ensure `macksie-core` runs as a resilient system service on Macksie OS, including managed storage and automated mesh network configuration.
7.  **APK/Core Interoperability:** Validate the pairing protocol, sync, and offline message caching between the Android APK and the Macksie OS node.
8.  **Full-Stack Interop Testing:** Conduct real-world testing (Maxwell node vs. Scarlett node) across both OS environments and the APK.
9.  **Governance & Polish:** Finalize the Charter amendment process, draft license/contribution guides, and perform final UX/aesthetic polish on all surfaces.
10. **Public Release:** Package the OS (ISO), APK, and Core, and prepare the codebase for a clean, secure public launch.
