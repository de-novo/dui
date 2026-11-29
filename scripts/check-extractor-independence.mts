// Guard against library-specific style/icon/class-name parsers and app identities
// in extractor and model-renderer sources (#530). Tests that prove absence may name them.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join, relative, resolve } from "node:path";

interface IdentityRule {
  id: string;
  pattern: RegExp;
}

interface Violation {
  file: string;
  line: number;
  identity: string;
  snippet: string;
}

const BANNED_IDENTITIES: IdentityRule[] = [
  { id: "tailwind", pattern: /tailwind/i },
  { id: "twMerge", pattern: /twMerge/i },
  { id: "tailwind-merge", pattern: /tailwind-merge/i },
  { id: "lucide", pattern: /lucide/i },
  {
    id: "cva",
    pattern: /(?<![a-zA-Z0-9])cva(?=[A-Z]|[^a-zA-Z0-9]|$)|(?<![a-zA-Z0-9])CVA(?![a-zA-Z0-9])/,
  },
  { id: "class-variance-authority", pattern: /class-variance-authority/i },
  { id: "clsx", pattern: /(?<![a-zA-Z0-9])clsx(?![a-zA-Z0-9])/i },
  { id: "classnames", pattern: /(?<![a-zA-Z0-9])classnames(?![a-zA-Z0-9])/i },
  { id: "shadcn", pattern: /shadcn/i },
  { id: "@apply", pattern: /@apply(?![a-zA-Z0-9-])/i },
  { id: "@theme", pattern: /@theme(?![a-zA-Z0-9-])/i },
  { id: "@utility", pattern: /@utility(?![a-zA-Z0-9-])/i },
  { id: "obora", pattern: /(?<![a-zA-Z0-9])obora(?![a-zA-Z0-9])/i },
  { id: "Cal.com", pattern: /cal\.com/i },
  { id: "dui.sh", pattern: /dui\.sh/i },
];

const SOURCE_EXTENSIONS = new Set([
  ".rs",
  ".ts",
  ".tsx",
  ".mts",
  ".cts",
  ".mjs",
  ".js",
  ".cjs",
  ".swift",
  ".dart",
  ".kt",
  ".kts",
  ".css",
]);

const SKIP_DIRS = new Set(["node_modules", "target", "dist", "build", ".build", ".dart_tool"]);

// Extractor and approximate model-renderer source roots. Integration tests live in
// crates/*/tests, apps/canvas/tests, and scripts/ and may name banned identities to
// prove their absence.
const SCAN_TARGETS = [
  "crates/dui-lang-typescript/src",
  "crates/dui-lang-html/src",
  "crates/dui-core/src",
  "crates/dui-ports/src",
  "crates/dui-app/src",
  "crates/dui/src",
  "apps/canvas/src/features/model",
  "adapters/typescript",
  "adapters/vue",
  "adapters/vite/astro-model.mts",
  "adapters/native-map",
];

function isTestPath(relPath: string): boolean {
  const normalized = relPath.replaceAll("\\", "/");
  return (
    normalized.includes("/tests/") ||
    normalized.includes("/test/") ||
    normalized.endsWith("/tests.rs") ||
    /\.test\.[^/]+$/.test(normalized) ||
    /_test\.[^/]+$/.test(normalized)
  );
}

function collectFiles(root: string, target: string, out: string[]): void {
  const full = join(root, target);
  assert.ok(existsSync(full), `missing guard target: ${target}`);
  const stat = statSync(full);
  if (stat.isFile()) {
    const rel = relative(root, full).replaceAll("\\", "/");
    if (!isTestPath(rel) && SOURCE_EXTENSIONS.has(extname(full))) {
      out.push(rel);
    }
    return;
  }
  const entries = readdirSync(full, { withFileTypes: true }).sort((a, b) =>
    a.name.localeCompare(b.name),
  );
  for (const entry of entries) {
    if (SKIP_DIRS.has(entry.name)) continue;
    const child = join(target, entry.name);
    if (entry.isDirectory()) {
      collectFiles(root, child, out);
    } else if (entry.isFile()) {
      const rel = child.replaceAll("\\", "/");
      if (!isTestPath(rel) && SOURCE_EXTENSIONS.has(extname(entry.name))) {
        out.push(rel);
      }
    }
  }
}

function scanEntry(relPath: string, content: string): Violation[] {
  const violations: Violation[] = [];
  for (const rule of BANNED_IDENTITIES) {
    if (rule.pattern.test(relPath)) {
      violations.push({
        file: relPath,
        line: 0,
        identity: rule.id,
        snippet: relPath,
      });
    }
  }
  const lines = content.split(/\r?\n/);
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    for (const rule of BANNED_IDENTITIES) {
      if (rule.pattern.test(line)) {
        violations.push({
          file: relPath,
          line: i + 1,
          identity: rule.id,
          snippet: line.trim().slice(0, 140),
        });
      }
    }
  }
  return violations;
}

function verifySelfCheck(): void {
  const injected = [
    'const mode = "tailwind";',
    "const merged = twMerge(a, b);",
    'import { twMerge } from "tailwind-merge";',
    'import { Check } from "lucide-react";',
    'import { cva } from "class-variance-authority";',
    "const styles = cva_config(file, name);",
    'import clsx from "clsx";',
    'import cn from "classnames";',
    "// shadcn card",
    "/* @apply flex; @theme { --a: 1; } @utility foo {} */",
    "// obora Cal.com dui.sh",
  ].join("\n");
  const hits = scanEntry("crates/dui-lang-typescript/src/injected.rs", injected);
  const found = new Set(hits.map((hit) => hit.identity));
  for (const rule of BANNED_IDENTITIES) {
    assert.ok(found.has(rule.id), `guard self-check failed to reject identity: ${rule.id}`);
  }
  const pathHit = scanEntry("crates/dui-lang-typescript/src/tailwind_helper.rs", "");
  assert.ok(
    pathHit.some((hit) => hit.identity === "tailwind" && hit.line === 0),
    "guard self-check failed to reject identity in filename",
  );
  const neutral = 'const corroborated = StaticValue::Unknown; const tag = b"cvar";';
  assert.deepEqual(
    scanEntry("crates/dui-lang-typescript/src/neutral.rs", neutral),
    [],
    "guard self-check produced a false positive on neutral identifiers",
  );
}

const root = resolve(import.meta.dirname, "..");
verifySelfCheck();

const files: string[] = [];
for (const target of SCAN_TARGETS) {
  collectFiles(root, target, files);
}
assert.ok(files.length > 0, "no extractor or renderer source files scanned");

const violations: Violation[] = [];
for (const relPath of files) {
  const content = readFileSync(join(root, relPath), "utf8");
  violations.push(...scanEntry(relPath, content));
}

if (violations.length > 0) {
  for (const v of violations) {
    const at = v.line > 0 ? `${v.file}:${v.line}` : v.file;
    console.error(`[independence-guard] ${v.identity} in ${at}: ${v.snippet}`);
  }
  process.exit(1);
}

console.log(
  JSON.stringify({
    status: "ok",
    scannedFiles: files.length,
    identities: BANNED_IDENTITIES.map((rule) => rule.id),
    selfCheck: "ok",
  }),
);
