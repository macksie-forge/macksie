#!/usr/bin/env node

import fs from "node:fs";
import vm from "node:vm";

const root = new URL("../", import.meta.url);
const read = (path) => fs.readFileSync(new URL(path, root), "utf8");

function canonicalWards() {
  const context = { window: {} };
  vm.runInNewContext(read("web/maxwell-profile/site/assets/wards-data.js"), context);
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
const linuxProjection = regexWards(
  "linux-app/dist/app.js",
  /\["(?<slug>[a-z]+)",\s*"(?<name>[^"]+)",\s*"(?<tagline>[^"]+)"\]/g,
);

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
const expectedMetadata = expected.map(({ slug, name, tagline }) => ({ slug, name, tagline }));
if (JSON.stringify(linuxProjection) !== JSON.stringify(expectedMetadata)) {
  console.error("Linux Ward projection differs from the canonical catalog.");
  console.error("Expected:", expectedMetadata);
  console.error("Actual:  ", linuxProjection);
  process.exitCode = 1;
}

if (!process.exitCode) {
  console.log("Ward parity clean: Core, web, React, Android, and Linux agree on all 18 Wards.");
}
