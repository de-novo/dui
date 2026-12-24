import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { normalizeTag, normalizeVersion } from "./generate-homebrew-formula.mts";

export function releaseChannel(tag: string, base: string) {
  assert.match(base, /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/);
  if (tag === `v${base}`) return "stable";
  assert.ok(tag.startsWith(`v${base}-`), "Tag must match workspace version");
  const suffix = tag.slice(base.length + 2);
  if (/^rc\.(0|[1-9]\d*)$/.test(suffix)) return "rc";
  const nightly = /^nightly\.(\d{4})(\d{2})(\d{2})\.(0|[1-9]\d*)$/.exec(suffix);
  assert.ok(nightly, "Unsupported release channel");
  const date = `${nightly[1]}-${nightly[2]}-${nightly[3]}`;
  assert.equal(new Date(date).toISOString().slice(0, 10), date);
  return "nightly";
}

export function installer(version: string, tag = `v${version}`) {
  assert.equal(normalizeVersion(version), version);
  assert.equal(normalizeTag(tag, version), tag);
  return readFileSync(new URL("./install.sh.in", import.meta.url), "utf8")
    .replace("@VERSION@", version)
    .replace("@TAG@", tag);
}

if (import.meta.main) {
  const { EVENT_NAME, REF_TYPE, REF_NAME, INPUT_TAG, DRY_RUN, GITHUB_OUTPUT } = process.env;
  const version = process.argv[2]!;
  const push = EVENT_NAME === "push" && REF_TYPE === "tag";
  const publish = push || (EVENT_NAME === "workflow_dispatch" && DRY_RUN === "false");
  const tag = push ? REF_NAME : publish || INPUT_TAG?.startsWith("v") ? INPUT_TAG : `v${version}`;
  assert.ok(tag && GITHUB_OUTPUT);
  let channel = "preview";
  if (publish) {
    const metadata = JSON.parse(
      execFileSync("cargo", ["metadata", "--locked", "--no-deps", "--format-version", "1"], {
        encoding: "utf8",
      }),
    );
    const base: string = metadata.packages.find(
      (pkg: { name: string }) => pkg.name === "dui",
    ).version;
    channel = releaseChannel(tag, base);
    const git = (...args: string[]) => execFileSync("git", args, { encoding: "utf8" }).trim();
    assert.equal(
      git("rev-parse", "--verify", `refs/tags/${tag}^{commit}`),
      git("rev-parse", "HEAD"),
    );
    const dev = `${base}-dev+${git("rev-parse", "--short=12", "HEAD")}`;
    assert.ok(
      version === base || (channel !== "stable" && version === dev),
      "Unexpected archive version",
    );
  }
  writeFileSync("dist/assets/install.sh", installer(version, tag));
  appendFileSync(
    GITHUB_OUTPUT,
    `version=${version}\ntag=${tag}\npublish=${publish}\nchannel=${channel}\n`,
  );
}
