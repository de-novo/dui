import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  archiveFilename,
  normalizeVersion,
  parseSha256File,
  readChecksumsFromDir,
  renderHomebrewFormula,
  REQUIRED_TARGETS,
  type TargetChecksums,
} from "./generate-homebrew-formula.mts";

const SAMPLE_CHECKSUMS: TargetChecksums = {
  "aarch64-apple-darwin": "a".repeat(64),
  "x86_64-apple-darwin": "b".repeat(64),
  "x86_64-unknown-linux-gnu": "c".repeat(64),
};

const GENERATOR_SCRIPT = fileURLToPath(new URL("./generate-homebrew-formula.mts", import.meta.url));

function withTempDir(run: (dir: string) => void) {
  const dir = mkdtempSync(join(tmpdir(), "dui-homebrew-test-"));
  try {
    run(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("renderHomebrewFormula produces deterministic, expected Homebrew Ruby output", () => {
  const first = renderHomebrewFormula({
    version: "0.2.1",
    checksums: {
      "x86_64-unknown-linux-gnu": SAMPLE_CHECKSUMS["x86_64-unknown-linux-gnu"].toUpperCase(),
      "aarch64-apple-darwin": SAMPLE_CHECKSUMS["aarch64-apple-darwin"],
      "x86_64-apple-darwin": SAMPLE_CHECKSUMS["x86_64-apple-darwin"],
    },
  });
  const second = renderHomebrewFormula({
    version: "v0.2.1",
    checksums: SAMPLE_CHECKSUMS,
  });

  assert.equal(first, second);
  assert.equal(
    first,
    [
      "class Dui < Formula",
      '  desc "Capture and inspect UI screens across states and widths"',
      '  homepage "https://dui.sh"',
      '  version "0.2.1"',
      '  license "Apache-2.0"',
      "",
      "  on_macos do",
      "    on_arm do",
      '      url "https://github.com/de-novo/dui/releases/download/v0.2.1/dui-0.2.1-aarch64-apple-darwin.tar.gz"',
      `      sha256 "${"a".repeat(64)}"`,
      "    end",
      "",
      "    on_intel do",
      '      url "https://github.com/de-novo/dui/releases/download/v0.2.1/dui-0.2.1-x86_64-apple-darwin.tar.gz"',
      `      sha256 "${"b".repeat(64)}"`,
      "    end",
      "  end",
      "",
      "  on_linux do",
      "    on_intel do",
      '      url "https://github.com/de-novo/dui/releases/download/v0.2.1/dui-0.2.1-x86_64-unknown-linux-gnu.tar.gz"',
      `      sha256 "${"c".repeat(64)}"`,
      "    end",
      "  end",
      "",
      "  def install",
      '    bin.install "dui"',
      '    bin.install "dui-desktop" if OS.mac? && File.exist?("dui-desktop")',
      '    prefix.install "THIRD_PARTY_NOTICES" if File.exist?("THIRD_PARTY_NOTICES")',
      '    prefix.install "licenses" if Dir.exist?("licenses")',
      "  end",
      "",
      "  test do",
      '    assert_match version.to_s, shell_output("#{bin}/dui --version")',
      "  end",
      "end",
      "",
    ].join("\n"),
  );
});

test("readChecksumsFromDir rejects missing target checksum files", () => {
  withTempDir((dir) => {
    for (const target of REQUIRED_TARGETS.slice(0, 2)) {
      const archive = archiveFilename("0.2.1", target);
      writeFileSync(join(dir, `${archive}.sha256`), `${SAMPLE_CHECKSUMS[target]}  ${archive}\n`);
    }
    assert.throws(
      () => readChecksumsFromDir(dir, "0.2.1"),
      /Missing release checksum file\(s\).*x86_64-unknown-linux-gnu/,
    );
  });
});

test("renderHomebrewFormula rejects missing target checksum entries", () => {
  assert.throws(
    () =>
      renderHomebrewFormula({
        version: "0.2.1",
        checksums: {
          "aarch64-apple-darwin": SAMPLE_CHECKSUMS["aarch64-apple-darwin"],
          "x86_64-apple-darwin": SAMPLE_CHECKSUMS["x86_64-apple-darwin"],
        },
      }),
    /Missing sha256 checksum for target x86_64-unknown-linux-gnu/,
  );
});

test("parseSha256File and renderHomebrewFormula reject invalid sha256 digests and mismatched filenames", () => {
  assert.throws(() => parseSha256File(""), /Expected exactly 1 checksum line/);
  assert.throws(
    () => parseSha256File(`${"a".repeat(63)}  dui-0.2.1-aarch64-apple-darwin.tar.gz\n`),
    /Invalid sha256 checksum line/,
  );
  assert.throws(
    () => parseSha256File(`${"g".repeat(64)}  dui-0.2.1-aarch64-apple-darwin.tar.gz\n`),
    /Invalid sha256 checksum line/,
  );
  assert.throws(
    () =>
      parseSha256File(
        `${"a".repeat(64)}  dui-0.2.1-x86_64-apple-darwin.tar.gz\n`,
        "dui-0.2.1-aarch64-apple-darwin.tar.gz",
      ),
    /Checksum filename mismatch/,
  );
  assert.throws(
    () =>
      renderHomebrewFormula({
        version: "0.2.1",
        checksums: {
          ...SAMPLE_CHECKSUMS,
          "x86_64-apple-darwin": "not-a-sha256",
        },
      }),
    /Invalid sha256 checksum for target x86_64-apple-darwin/,
  );
});

test("normalizeVersion accepts SemVer with optional v prefix and rejects malformed versions", () => {
  assert.equal(normalizeVersion("0.2.1"), "0.2.1");
  assert.equal(normalizeVersion("v0.2.1"), "0.2.1");
  assert.equal(normalizeVersion("0.2.1-rc.1"), "0.2.1-rc.1");
  assert.equal(normalizeVersion("0.2.1-dev+925607a969f4"), "0.2.1-dev+925607a969f4");
  assert.throws(() => normalizeVersion(""), /Invalid SemVer version/);
  assert.throws(() => normalizeVersion("vv0.2.1"), /Invalid SemVer version/);
  assert.throws(() => normalizeVersion("0.2"), /Invalid SemVer version/);
  assert.throws(() => normalizeVersion('0.2.1"; puts "pwn'), /Invalid SemVer version/);
});

test("CLI writes Formula/dui.rb from checksum directory and passes ruby -c when ruby is installed", () => {
  withTempDir((dir) => {
    for (const target of REQUIRED_TARGETS) {
      const archive = archiveFilename("0.2.1", target);
      writeFileSync(join(dir, `${archive}.sha256`), `${SAMPLE_CHECKSUMS[target]}  ${archive}\n`);
    }
    const outPath = join(dir, "Formula", "dui.rb");
    execFileSync(
      process.execPath,
      [GENERATOR_SCRIPT, "--version", "v0.2.1", "--checksum-dir", dir, "--out", outPath],
      { encoding: "utf8" },
    );

    const rendered = readFileSync(outPath, "utf8");
    assert.equal(
      rendered,
      renderHomebrewFormula({ version: "0.2.1", checksums: SAMPLE_CHECKSUMS }),
    );

    const rubyProbe = spawnSync("ruby", ["--version"], { encoding: "utf8" });
    if (rubyProbe.status === 0) {
      const syntax = spawnSync("ruby", ["-wc", outPath], { encoding: "utf8" });
      assert.equal(
        syntax.status,
        0,
        `ruby -wc failed:\nstdout: ${syntax.stdout}\nstderr: ${syntax.stderr}`,
      );
      assert.match(syntax.stdout, /Syntax OK/);
    }
  });
});
