#!/usr/bin/env node

import fs from "node:fs";
import vm from "node:vm";

const root = new URL("../", import.meta.url);
const read = (path) => fs.readFileSync(new URL(path, root), "utf8");

function canonicalWards() {
  const context = { window: {} };
  vm.runInNewContext(read("web/shared/wards-data.js"), context);
  return context.window.MACKSIE_WARDS.map(({ slug, name, tagline, status }) => ({ slug, name, tagline, status }));
}

function regexWards(path, pattern) {
  return [...read(path).matchAll(pattern)].map((match) => ({ ...match.groups }));
}

const expected = canonicalWards();
const surfaceProjections = {
  React: regexWards(
    "frontend/src/data/wards.js",
    /\{\s*slug:\s*"(?<slug>[a-z]+)",\s*name:\s*"(?<name>[^"]+)",\s*tagline:\s*"(?<tagline>[^"]+)",\s*status:\s*"(?<status>live|progress|foretold)"\s*\}/g,
  ),
  Android: regexWards(
    "android/app/src/main/java/com/macksie/home/KinModels.kt",
    /Ward\("(?<slug>[a-z]+)",\s*"(?<name>[^"]+)",\s*"(?<status>live|progress|foretold)",\s*"[^"]+",\s*"(?<tagline>[^"]+)"\)/g,
  ).map(({ slug, name, tagline, status }) => ({ slug, name, tagline, status })),
};
const coreProjection = regexWards(
  "core/src/routes/protocol.rs",
  /\("(?<slug>[a-z]+)",\s*WardStatus::(?<status>Live|Progress|Foretold)\)/g,
).map(({ slug, status }) => ({ slug, status: status.toLowerCase() }));
// The Linux desktop app no longer ships a hand-written linux-app/dist/app.js
// (that file is gitignored and does not exist in a clean checkout). Its Ward
// screens are the React frontend built by `npm run build:desktop` into
// linux-app/dist/ui, so the Linux surface is the React catalog. Assert that
// wiring so the Linux surface cannot silently diverge from what React checks.
const tauriConf = JSON.parse(read("linux-app/tauri.conf.json"));
const frontendPackage = JSON.parse(read("frontend/package.json"));
const linuxBuild = tauriConf.build?.beforeBuildCommand;
if (
  linuxBuild?.script !== "npm run build:desktop" ||
  linuxBuild?.cwd !== "../frontend" ||
  !String(frontendPackage.scripts?.["build:desktop"] ?? "").includes("--outDir ../linux-app/dist/ui")
) {
  console.error("Linux desktop no longer builds its Ward screens from frontend/ (build:desktop -> linux-app/dist/ui).");
  process.exitCode = 1;
}

if (expected.length !== 18 || new Set(expected.map(({ slug }) => slug)).size !== 18) {
  throw new Error("Canonical Ward catalog must contain exactly 18 unique Wards");
}

const serializedExpected = JSON.stringify(expected);
for (const [name, wards] of Object.entries(surfaceProjections)) {
  if (JSON.stringify(wards) !== serializedExpected) {
    console.error(`${name} Ward projection differs from the canonical catalog.`);
    console.error("Expected:", expected);
    console.error("Actual:  ", wards);
    process.exitCode = 1;
  }
}
const expectedProtocol = expected.map(({ slug, status }) => ({ slug, status }));
if (JSON.stringify(coreProjection) !== JSON.stringify(expectedProtocol)) {
  console.error("Core Ward projection differs from the canonical catalog.");
  console.error("Expected:", expectedProtocol);
  console.error("Actual:  ", coreProjection);
  process.exitCode = 1;
}
if (!process.exitCode) {
  console.log("Ward parity clean: Core, web, React, Android, and the Linux desktop (built from React) agree on all 18 Wards.");
}
