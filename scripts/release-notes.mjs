#!/usr/bin/env node
// Release notes from CHANGELOG.md.
//
//   node scripts/release-notes.mjs v0.1.0               → section body + Full Changelog link
//   node scripts/release-notes.mjs v0.1.0 --prerelease  → "true" or "false"
//
// Env: PREV_TAG (previous tag, may be empty), GITHUB_REPOSITORY (owner/repo).
// Exits non-zero when the version has no section, so a release never ships
// with empty notes.

import { readFileSync } from "node:fs";

const args = process.argv.slice(2);
const tag = args.find((a) => !a.startsWith("--")) ?? "";
const wantPrerelease = args.includes("--prerelease");

if (!tag) {
  console.error("usage: release-notes.mjs <tag> [--prerelease]");
  process.exit(2);
}

const version = tag.replace(/^v/, "");
const repo = process.env.GITHUB_REPOSITORY ?? "";
const prevTag = process.env.PREV_TAG ?? "";

if (wantPrerelease) {
  // Semver prerelease: anything after the version's first hyphen.
  console.log(version.includes("-") ? "true" : "false");
  process.exit(0);
}

const lines = readFileSync("CHANGELOG.md", "utf8").split(/\r?\n/);
const heading = /^##\s+\[?v?([0-9][^\]\s]*)\]?/;
const start = lines.findIndex((l) => heading.exec(l)?.[1] === version);

if (start < 0) {
  console.error(`CHANGELOG.md has no section for ${version} (tag ${tag})`);
  process.exit(1);
}

const body = [];
for (const line of lines.slice(start + 1)) {
  if (heading.test(line)) break;
  body.push(line);
}

const compare = prevTag
  ? `https://github.com/${repo}/compare/${prevTag}...${tag}`
  : `https://github.com/${repo}/commits/${tag}`;

console.log(body.join("\n").trim());
console.log("");
console.log(`**Full Changelog**: ${compare}`);
