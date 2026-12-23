// Enforce library and product independence in product code of dui-lang-typescript and dui-expand.
// Rules live in .github/independence-policy.json. Unit-test blocks (#[cfg(test)]) and tests/
// directories are excluded; allowlisted legacy entries are exact ratchets that may only shrink.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";

interface PatternSpec {
  id: string;
  regex: string;
  flags?: string;
  reason: string;
}

interface AllowlistEntry {
  issue: string;
  reason: string;
  maxLines: Record<string, number>;
}

interface Policy {
  roots: string[];
  patterns: PatternSpec[];
  allowlist: Record<string, AllowlistEntry>;
}

interface CompiledPattern {
  id: string;
  regex: RegExp;
  reason: string;
}

interface Hit {
  file: string;
  line: number;
  pattern: string;
  text: string;
}

function rustSources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true })
    .flatMap((entry) => {
      const full = join(dir, entry.name);
      if (entry.isDirectory()) return rustSources(full);
      return entry.name.endsWith(".rs") ? [full] : [];
    })
    .sort();
}

export function stripTestCode(source: string): Array<{ line: number; text: string }> {
  const out: Array<{ line: number; text: string }> = [];
  const lines = source.split("\n");
  let inTest = false;
  let braceDepth = 0;
  let testStartDepth = 0;
  let seenBrace = false;

  for (let index = 0; index < lines.length; index += 1) {
    const text = lines[index] ?? "";
    if (!inTest && /^\s*#\[cfg\(test\)\]/.test(text)) {
      inTest = true;
      testStartDepth = braceDepth;
      seenBrace = false;
    }
    let opens = 0;
    let closes = 0;
    for (const ch of text) {
      if (ch === "{") opens += 1;
      else if (ch === "}") closes += 1;
    }
    if (inTest) {
      if (opens > 0) seenBrace = true;
      braceDepth += opens - closes;
      const itemWithoutBlock = !seenBrace && /;\s*(?:\/\/.*)?$/.test(text);
      if (itemWithoutBlock || (seenBrace && braceDepth <= testStartDepth)) {
        inTest = false;
      }
      continue;
    }
    braceDepth += opens - closes;
    out.push({ line: index + 1, text });
  }
  return out;
}

export function scanProductSource(
  file: string,
  source: string,
  patterns: CompiledPattern[],
): Hit[] {
  const hits: Hit[] = [];
  for (const entry of stripTestCode(source)) {
    for (const pattern of patterns) {
      if (pattern.regex.test(entry.text)) {
        hits.push({
          file,
          line: entry.line,
          pattern: pattern.id,
          text: entry.text.trim(),
        });
      }
    }
  }
  return hits;
}

export function checkIndependence(
  files: Array<{ path: string; source: string }>,
  patterns: CompiledPattern[],
  allowlist: Record<string, AllowlistEntry>,
): { errors: string[]; allowlistedHits: number } {
  const errors: string[] = [];
  let allowlistedHits = 0;
  const seenFiles = new Set<string>();

  for (const { path, source } of files) {
    seenFiles.add(path);
    const hits = scanProductSource(path, source, patterns);
    const counts = new Map<string, Hit[]>();
    for (const hit of hits) {
      const list = counts.get(hit.pattern) ?? [];
      list.push(hit);
      counts.set(hit.pattern, list);
    }

    const allowed = allowlist[path]?.maxLines ?? {};
    for (const [patternId, list] of counts.entries()) {
      const cap = allowed[patternId] ?? 0;
      if (list.length > cap) {
        const sample = list
          .slice(0, 5)
          .map((item) => `  ${item.file}:${item.line}: ${item.text}`)
          .join("\n");
        errors.push(
          `${path}: pattern '${patternId}' matched ${list.length} product line(s) (allowed: ${cap})\n${sample}`,
        );
      } else {
        allowlistedHits += list.length;
      }
    }

    for (const [patternId, cap] of Object.entries(allowed)) {
      const actual = counts.get(patternId)?.length ?? 0;
      if (actual < cap) {
        errors.push(
          `${path}: stale allowlist cap for '${patternId}' (${cap} configured, ${actual} actual) — lower or remove it in .github/independence-policy.json`,
        );
      }
    }
  }

  for (const path of Object.keys(allowlist)) {
    if (!seenFiles.has(path)) {
      errors.push(`${path}: allowlist entry refers to a file outside scanned roots`);
    }
  }

  return { errors, allowlistedHits };
}

// Self-test the scanner and ratchet logic without naming any real library.
{
  const syntheticPatterns: CompiledPattern[] = [
    { id: "vendor-x", regex: /acme_widget/i, reason: "test" },
  ];
  const sample = [
    "fn prod() { let _ = acme_widget(); }",
    "#[cfg(test)]",
    "mod tests {",
    "    fn ok() { let _ = acme_widget(); }",
    "}",
    "fn after_test() { let _ = acme_widget(); }",
  ].join("\n");
  const hits = scanProductSource("src/example.rs", sample, syntheticPatterns);
  assert.deepEqual(
    hits.map((item) => item.line),
    [1, 6],
    "scanner must flag product lines before and after #[cfg(test)] while skipping test code",
  );
  const declared = [
    "#[cfg(test)]",
    "mod tests;",
    "fn after_declaration() { let _ = acme_widget(); }",
    "#[cfg(test)]",
    "use acme_widget::{",
    "    One,",
    "};",
    "fn after_import() { let _ = acme_widget(); }",
  ].join("\n");
  assert.deepEqual(
    scanProductSource("src/example.rs", declared, syntheticPatterns).map((item) => item.line),
    [3, 8],
    "scanner must resume after a #[cfg(test)] item that ends with a semicolon",
  );
  const blocked = checkIndependence(
    [{ path: "src/example.rs", source: sample }],
    syntheticPatterns,
    {},
  );
  assert.equal(blocked.errors.length, 1);
  const stale = checkIndependence(
    [{ path: "src/example.rs", source: "fn clean() {}" }],
    syntheticPatterns,
    { "src/example.rs": { issue: "#0", reason: "test", maxLines: { "vendor-x": 1 } } },
  );
  assert.equal(stale.errors.length, 1);
}

const root = resolve(import.meta.dirname, "..");
const policy = JSON.parse(
  readFileSync(join(root, ".github/independence-policy.json"), "utf8"),
) as Policy;
const compiled: CompiledPattern[] = policy.patterns.map((spec) => ({
  id: spec.id,
  regex: new RegExp(spec.regex, spec.flags ?? ""),
  reason: spec.reason,
}));

const files = policy.roots.flatMap((dir) =>
  rustSources(join(root, dir)).map((full) => ({
    path: relative(root, full).replaceAll("\\", "/"),
    source: readFileSync(full, "utf8"),
  })),
);

const result = checkIndependence(files, compiled, policy.allowlist);
assert.deepEqual(result.errors, [], `independence check failed:\n${result.errors.join("\n")}`);

console.log(
  JSON.stringify({
    status: "ok",
    scannedFiles: files.length,
    patterns: compiled.length,
    allowlistedFiles: Object.keys(policy.allowlist).length,
    allowlistedHits: result.allowlistedHits,
  }),
);
