# Macksie Personal Computing Vision

**Status:** Product direction adopted 2026-10-18; implementation remains in progress.

Macksie is a personal computing environment: an operating system in spirit and
an increasingly capable personal cloud in practice. It brings a person's
identity, files, people, communication, publishing, games, creator tools, and
apps into a home they control. The product should feel like opening your own
computer and your own corner of the internet at once.

This direction updates older wording that treated Macksie OS as only a distant
goal. It does not turn app-level control into a claim that Macksie replaces the
Android or Linux operating system.

## The parts

- **Manor** is the home screen, app launcher, settings desk, identity front
  door, and place to enter the Wards.
- **The Keep** is Macksie's local service: identity, authorization, storage,
  sync, events, and the APIs used by Manor and the Wards.
- **Wards** are first-party apps and workspaces for distinct jobs. They share
  the Macksie shell and identity, while keeping their own data, permissions,
  APIs, and failure boundaries. The first release can ship them together in one
  application. A Ward may later be packaged independently through a reviewed,
  signed app contract.
- **The personal cloud** connects the owner's devices and trusted people. The
  owner chooses what is public, what is shared with a specific person, and what
  stays private.
- **Creator value tools** can connect free work, tips, pay-what-you-want,
  fixed-price goods, and recurring support to the work's author. These flows
  require separate, noncustodial payment integrations and are not live today.

## Android product

The Android app is both a Macksie node and an optional Home-screen launcher.
When the owner chooses Macksie as Android's default Home app, Manor becomes the
phone's home screen and its app drawer opens installed apps through Android's
launcher APIs. Android continues to install, update, permission, sandbox, and
run those apps; Google Play and Play Services remain available as usual.

The launcher asks Android to expose launchable activities only. It does not
need broad installed-package enumeration, accessibility-service control,
device-owner privileges, or a hidden overlay. The owner can switch back to
another Home app through Android settings. Each platform and OEM still controls
its own launcher behavior.

Android remains the OS. Macksie's ordinary app cannot force every app into its
shell, replace system settings, promise unrestricted background execution, or
guarantee that its Core is always running. Those capabilities require explicit
Android APIs and are subject to Android version, OEM, and distribution rules.
The separate `os/` project is where deeper control of a Macksie-owned Linux
system image belongs. Any Android system-image project would need its own
hardware, bootloader, security-update, certification, and recovery plan.

## Ward packaging recommendation

Treat each Ward as a distinct app inside the Macksie environment, with its own
entry, status, navigation, data model, API, permissions, export, and recovery
behavior. Keep the Wards integrated in the initial desktop and Android apps so
they can use shared identity and local services without 18 separate installs
or duplicated startup flows. Define manifests and capability boundaries as
shared foundations mature; split selected Wards into separately installable
apps only when that improves ownership or distribution without weakening the
security boundary.

This recommendation keeps the user's mental model (“open my home, choose an
app”) while avoiding a deployment scheme that makes the owner install and
update eighteen applications just to get a coherent personal computer.

## Build order and status rules

1. Make Manor a strong desktop home and optional Android launcher, with app
   discovery, search, launch, and clear recovery to Android's existing Home
   app.
2. Make the daily-use Wards complete vertical slices on top of the Keep:
   private files, people and permissions, communication, public identity,
   publishing, and export.
3. Add offline continuity, backup, restore, and safe shared spaces.
4. Add paid creator and commerce paths only after the provider, settlement,
   refund, moderation, and support responsibilities are ready.
5. Make each Ward modular enough for future independent packaging. Arbitrary
   third-party code is a later Forge capability and must be permissioned,
   reviewed, signed, sandboxed, and revocable.

An intent filter, mock screen, local API, or successful build does not prove a
phone-launcher release. Status promotion requires the build, installation on a
supported Android device, launcher selection, app discovery and launch proof,
switch-back proof, and verification that existing Android apps and Play
Services keep working.
