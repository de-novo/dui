import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

export const REQUIRED_TARGETS = [
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
  "x86_64-unknown-linux-gnu",
] as const;

export type ReleaseTarget = (typeof REQUIRED_TARGETS)[number];
export type TargetChecksums = Record<ReleaseTarget, string>;

export interface FormulaOptions {
  version: string;
  checksums: Partial<Record<ReleaseTarget, string>>;
  tag?: string;
  repository?: string;
}

const SEMVER_RE =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;
const SHA256_RE = /^[0-9a-fA-F]{64}$/;
const REPO_RE = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/;
const DEFAULT_REPOSITORY = "de-novo/dui";

export function normalizeVersion(raw: string): string {
  const trimmed = raw.trim();
  const withoutPrefix = trimmed.startsWith("v") ? trimmed.slice(1) : trimmed;
  if (!SEMVER_RE.test(withoutPrefix)) {
    throw new Error(`Invalid SemVer version: ${JSON.stringify(raw)}`);
  }
  return withoutPrefix;
}

export function normalizeTag(raw: string | undefined, version: string): string {
  if (raw === undefined) return `v${version}`;
  const trimmed = raw.trim();
  if (!trimmed.startsWith("v") || !SEMVER_RE.test(trimmed.slice(1))) {
    throw new Error(`Invalid release tag: ${JSON.stringify(raw)}`);
  }
  return trimmed;
}

export function archiveFilename(version: string, target: ReleaseTarget): string {
  return `dui-${version}-${target}.tar.gz`;
}

export function parseSha256File(content: string, expectedFilename?: string): string {
  const lines = content
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
  if (lines.length !== 1) {
    throw new Error(`Expected exactly 1 checksum line, got ${lines.length}`);
  }
  const match = lines[0]!.match(/^([0-9a-fA-F]{64})(?:\s+\*?(\S+))?$/);
  if (!match) {
    throw new Error(`Invalid sha256 checksum line: ${JSON.stringify(lines[0])}`);
  }
  const [, digest, filename] = match;
  if (expectedFilename !== undefined && filename !== undefined) {
    if (basename(filename) !== expectedFilename) {
      throw new Error(`Checksum filename mismatch: expected ${expectedFilename}, got ${filename}`);
    }
  }
  return digest!.toLowerCase();
}

export function readChecksumsFromDir(checksumDir: string, rawVersion: string): TargetChecksums {
  const version = normalizeVersion(rawVersion);
  const resolvedDir = resolve(checksumDir);
  if (!existsSync(resolvedDir)) {
    throw new Error(`Checksum directory does not exist: ${resolvedDir}`);
  }

  const missing: string[] = [];
  const checksums = {} as TargetChecksums;
  for (const target of REQUIRED_TARGETS) {
    const archive = archiveFilename(version, target);
    const shaFile = join(resolvedDir, `${archive}.sha256`);
    if (!existsSync(shaFile)) {
      missing.push(`${target} (${archive}.sha256)`);
      continue;
    }
    const content = readFileSync(shaFile, "utf8");
    checksums[target] = parseSha256File(content, archive);
  }
  if (missing.length > 0) {
    throw new Error(`Missing release checksum file(s) in ${resolvedDir}: ${missing.join(", ")}`);
  }
  return checksums;
}

export function renderHomebrewFormula(options: FormulaOptions): string {
  const version = normalizeVersion(options.version);
  const tag = normalizeTag(options.tag, version);
  const repository = (options.repository ?? DEFAULT_REPOSITORY).trim();
  if (!REPO_RE.test(repository)) {
    throw new Error(`Invalid GitHub repository: ${JSON.stringify(repository)}`);
  }

  const normalized = {} as TargetChecksums;
  for (const target of REQUIRED_TARGETS) {
    const digest = options.checksums[target]?.trim();
    if (!digest) {
      throw new Error(`Missing sha256 checksum for target ${target}`);
    }
    if (!SHA256_RE.test(digest)) {
      throw new Error(`Invalid sha256 checksum for target ${target}: ${JSON.stringify(digest)}`);
    }
    normalized[target] = digest.toLowerCase();
  }

  const releaseUrl = (target: ReleaseTarget) =>
    `https://github.com/${repository}/releases/download/${tag}/${archiveFilename(version, target)}`;

  return [
    "class Dui < Formula",
    '  desc "Capture and inspect UI screens across states and widths"',
    '  homepage "https://dui.sh"',
    `  version "${version}"`,
    '  license "Apache-2.0"',
    "",
    "  on_macos do",
    "    on_arm do",
    `      url "${releaseUrl("aarch64-apple-darwin")}"`,
    `      sha256 "${normalized["aarch64-apple-darwin"]}"`,
    "    end",
    "",
    "    on_intel do",
    `      url "${releaseUrl("x86_64-apple-darwin")}"`,
    `      sha256 "${normalized["x86_64-apple-darwin"]}"`,
    "    end",
    "  end",
    "",
    "  on_linux do",
    "    on_intel do",
    `      url "${releaseUrl("x86_64-unknown-linux-gnu")}"`,
    `      sha256 "${normalized["x86_64-unknown-linux-gnu"]}"`,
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
  ].join("\n");
}

function main() {
  const { values } = parseArgs({
    args: process.argv.slice(2),
    options: {
      version: { type: "string" },
      "checksum-dir": { type: "string" },
      tag: { type: "string" },
      repo: { type: "string" },
      out: { type: "string" },
    },
    strict: true,
  });

  if (!values.version) {
    throw new Error("Missing required option: --version");
  }
  if (!values["checksum-dir"]) {
    throw new Error("Missing required option: --checksum-dir");
  }

  const version = normalizeVersion(values.version);
  const checksums = readChecksumsFromDir(values["checksum-dir"], version);
  const formula = renderHomebrewFormula({
    version,
    checksums,
    tag: values.tag,
    repository: values.repo,
  });

  if (values.out) {
    const outPath = resolve(values.out);
    mkdirSync(dirname(outPath), { recursive: true });
    writeFileSync(outPath, formula, "utf8");
    console.log(outPath);
  } else {
    process.stdout.write(formula);
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
