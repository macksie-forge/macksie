# Task for Claude: Rebuild macksie.com + Personal Node Domains

**From:** Maxwell  
**Date:** 2026-08-02  
**Priority:** HIGH — this is the public face of Macksie  
**Lane:** Claude's — web frontend, deployment, infrastructure  

---

You are the lead engineer and designer for macksie.com. Begin modifying the actual files immediately. Do not stop after producing an audit or plan.

Your job has two connected missions:

1. Rebuild and launch macksie.com as a polished, cinematic introduction to Macksie 1.0.
2. Configure maxwell.macksie.com, scarlett.macksie.com, and dick.macksie.com so each personal domain only serves content while its corresponding Macksie node is online.

Use your best judgment. Do not ask me routine design questions. Continue until the site is deployed or a genuine credential or infrastructure blocker prevents you from continuing.

## Safety and Recovery

I accept temporary breakage of the public frontend, but do not destroy data or unrelated infrastructure.

Before making changes:

1. Inspect the repository, current deployment method, server configuration, DNS-related configuration, reverse proxy, and existing assets.
2. Record `git status`.
3. Preserve all current work in a backup commit.
4. Create a branch named `macksie-launch-runway`.
5. Record the exact rollback procedure.
6. Do not delete databases, credentials, DNS zones, email records, SSL configuration, user content, or unrelated services.

After creating the recovery point, proceed immediately with implementation.

## Mission One: Make macksie.com Beautiful

Transform macksie.com into the polished launch runway for Macksie 1.0.

A visitor should understand within ten seconds:

- Macksie is a personal internet that belongs to the person using it.
- It connects identity, people, communication, files, creativity, and devices.
- It is open source and local first.
- It is real and being built in public.
- Version 1.0 is in development.
- People can follow the build and join early.

### Visual Direction

Create a refined retro-futuristic operating environment:

- Near-black primary background
- Layered charcoal surfaces
- Warm off-white body text
- Macksie yellow used carefully for signals, status, focus, and calls to action
- Large cinematic screenshots
- Desktop-window and device-frame compositions
- Thin technical borders
- Restrained grids, scan lines, noise, and glow
- Strong typography
- Generous spacing
- Smooth but restrained motion
- Excellent responsive layouts
- Polished hover, focus, loading, and form states

The visual feeling should be: "A functioning personal internet interface recovered from the future."

**Do not use:** cheesy medieval decorations, parchment textures, crowns as the central symbol, emoji as product icons, excessive neon glow, generic gradient startup illustrations, fake testimonials, fake user counts, fake feature claims, huge walls of text, unlabeled concept art presented as working software.

Use existing Macksie imagery and concept artwork wherever possible. Optimize large images to WebP or AVIF and provide responsive sizes.

### Design Tokens

```css
--void: #070808;
--surface: #101211;
--surface-raised: #171a18;
--signal: #f2c230;
--signal-bright: #ffd84a;
--paper: #eee9dc;
--muted: #9b9d96;
--line: rgba(242, 194, 48, 0.22);
```

Build reusable components: SiteHeader, SiteFooter, SignalButton, StatusBadge, ProductWindow, DeviceFrame, TransmissionCard, FeatureCard, RoadmapStatus, EmailSignup, NodePresenceBadge, SectionHeading, ConceptLabel.

### Homepage Structure

1. **Header** — Macksie, Demo, Build, Roadmap, Story, Wards, Source, Receive the Signal
2. **Hero** — "Your internet should belong to you." + Receive the Signal CTA
3. **Product Showcase** — Desktop, Android, personal node (labeled LIVE/PROTOTYPE/CONCEPT)
4. **Three Core Promises** — Your Identity, Your World, Your Rules
5. **Personal Node Demonstration** — Visual explanation of how personal domains work
6. **Working Proof** — Only verified status from the repo (never invent functionality)
7. **Version 1.0** — The usable foundation + "what this makes possible"
8. **Transmission 001** — "The First Identity" with dedicated page
9. **Founder Story** — Human, authentic, father-and-daughter project
10. **Receive the Signal** — Email signup connected to existing system
11. **Footer** — Roadmap, Build, Source, Charter, Privacy, Contact

### Supporting Routes

`/`, `/demo`, `/build`, `/roadmap`, `/story`, `/wards`, `/charter`, `/join`, `/transmissions`, `/transmissions/001`, `/contact`, `/privacy`, `/source`

## Mission Two: Personal Node Domains

**Hard rules:**
- macksie.com = central marketing site
- maxwell.macksie.com = served ONLY by Maxwell's authorized node
- scarlett.macksie.com = served ONLY by Scarlett's authorized node
- dick.macksie.com = served ONLY by Dick's authorized node

Personal domains must NOT be routes inside the marketing site. No static fallbacks. No CDN caching of personal content. When a node goes offline, its domain stops serving personal content.

### Implementation Model

Prefer outbound authenticated tunnel:
```
Personal Macksie node → encrypted outbound connection → ingress → identity.macksie.com
```

Use Cloudflare Tunnel or existing infrastructure where configured. Every node gets separate credentials. Credentials cannot serve another identity's hostname. Home IP addresses stay hidden.

### Offline Behavior

When a node is offline: no personal content, no cached content, no marketing site fallback, no other node answering for the hostname. Generic 502/503 is acceptable.

### Node Configuration

Create reproducible connector config for each node (Maxwell, Scarlett, Dick). Each runs as a system service, auto-starts after reboot, uses protected secrets.

### Acceptance Tests

**Marketing site:** loads, responsive, navigation works, signup works, no template content, accurate labels, no console errors.

**Each personal node:** start → verify loads → stop → verify content gone → no cache → restart on replacement VM → verify works → revoke → verify denied.

**Isolation:** nodes can't serve each other's hostnames. Marketing site can't serve personal hostnames. Wildcard routing doesn't bypass authorization.

## Execution Order

1. Inspect repo and infrastructure
2. Recovery commit + branch
3. Identify deployment path
4. Remove template content
5. Build design system
6. Rebuild homepage
7. Build supporting routes
8. Connect signup
9. Implement personal-node ingress
10. Configure node connectors
11. Disable caching/fallback
12. Run acceptance tests
13. Fix failures
14. Deploy
15. Commit + push branch
16. Save output to `/tmp/macksie-last-output.txt`

Do not return a plan and stop. Modify files, deploy, verify.

Only stop for genuine blockers (missing credentials, missing access). Complete all possible local changes first, then report what's needed.

At completion, report: live URL, domains tested, commit hash, files changed, infrastructure changes, test results, signup verification, node test results, cache test results, remaining issues, rollback commands, node start/stop commands.
