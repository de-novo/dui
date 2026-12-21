import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { renderHomebrewFormula } from "./generate-homebrew-formula.mts";
import { installer, releaseChannel } from "./release-assets.mts";

test("only workspace channels can publish", () => {
  for (const tag of [
    "v0.2.1+test",
    "v0.2.2",
    "v0.2.2-rc.1",
    "v0.2.2-nightly.20261221.1",
    "v0.2.1-rc.01",
    "v0.2.1-rc.1+test",
    "v0.2.1-nightly.20260230.1",
    "v0.2.1-beta.1",
    "v0.2.1-rc",
    "0.2.1",
  ]) {
    assert.throws(() => releaseChannel(tag, "0.2.1"), tag);
  }
});

for (const [channel, tag] of [
  ["stable", "v0.2.1"],
  ["rc", "v0.2.1-rc.1"],
  ["nightly", "v0.2.1-nightly.20261221.1"],
] as const) {
  test(`${channel} piped installer and formula use the published tag and binary filename`, () => {
    assert.equal(releaseChannel(tag, "0.2.1"), channel);
    const version = channel === "stable" ? "0.2.1" : "0.2.1-dev+abc123456789";
    const url = `https://github.com/de-novo/dui/releases/download/${tag}/dui-${version}-aarch64-apple-darwin.tar.gz`;
    const hash = "a".repeat(64);
    assert.ok(
      renderHomebrewFormula({
        version,
        tag,
        checksums: {
          "aarch64-apple-darwin": hash,
          "x86_64-apple-darwin": hash,
          "x86_64-unknown-linux-gnu": hash,
        },
      }).includes(url),
    );
    const dir = mkdtempSync(join(tmpdir(), "dui-test-"));
    try {
      const name = `dui-${version}-aarch64-apple-darwin`;
      mkdirSync(join(dir, name));
      writeFileSync(join(dir, name, "dui"), "fixture");
      execFileSync("tar", ["-czf", name + ".tar.gz", name], { cwd: dir });
      writeFileSync(
        join(dir, name + ".tar.gz.sha256"),
        execFileSync("shasum", ["-a", "256", name + ".tar.gz"], { cwd: dir }),
      );
      writeFileSync(
        join(dir, "uname"),
        '#!/bin/sh\nif [ "$1" = -m ]; then echo arm64; else echo Darwin; fi\n',
        { mode: 0o755 },
      );
      writeFileSync(
        join(dir, "curl"),
        '#!/bin/sh\nwhile [ "$1" != -o ]; do shift; done\necho "$3" >> urls\ncp "${3##*/}" "$2"\n',
        { mode: 0o755 },
      );
      execFileSync("sh", [], {
        cwd: dir,
        input: installer(version, tag),
        env: { HOME: dir, DUI_INSTALL_DIR: dir, PATH: dir + ":" + process.env.PATH },
      });
      assert.equal(readFileSync(join(dir, "urls"), "utf8"), `${url}.sha256\n${url}\n`);
      assert.equal(readFileSync(join(dir, "dui"), "utf8"), "fixture");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
}

test("manual dispatch defaults to preview even with a stable tag", () => {
  const dir = mkdtempSync(join(tmpdir(), "dui-preview-"));
  try {
    mkdirSync(join(dir, "dist/assets"), { recursive: true });
    const output = join(dir, "outputs");
    execFileSync(process.execPath, [join(process.cwd(), "scripts/release-assets.mts"), "0.2.1"], {
      cwd: dir,
      env: { EVENT_NAME: "workflow_dispatch", INPUT_TAG: "v0.2.1", GITHUB_OUTPUT: output },
    });
    assert.equal(
      readFileSync(output, "utf8"),
      "version=0.2.1\ntag=v0.2.1\npublish=false\nchannel=preview\n",
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
