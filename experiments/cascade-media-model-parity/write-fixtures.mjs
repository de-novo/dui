// Write one fixture directory per case. JSX bytes and the two declarations match
// across cases. Only the authored @media prelude changes. Both extractor arms
// read these files; this script does not run an extractor.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const spec = JSON.parse(readFileSync(join(root, "cases.json"), "utf8"));
const jsx = spec.jsx;
if (!jsx.endsWith("\n") || jsx.includes("\r")) {
  throw new Error("JSX must be LF and end with a newline");
}

for (const item of spec.cases) {
  if (item.query.includes("\n") || item.query.includes("{") || item.query.includes("}")) {
    throw new Error(`query is not a single prelude: ${item.id}`);
  }
  const css = `${spec.baseRule}\n@media ${item.query} {\n  ${spec.mediaRule}\n}\n`;
  if (!css.includes(spec.baseRule) || !css.includes(spec.mediaRule)) {
    throw new Error(`declarations missing from ${item.id}`);
  }
  const dir = join(root, "fixtures", item.id);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "App.tsx"), jsx);
  writeFileSync(join(dir, "built.css"), css);
}

process.stdout.write(`wrote ${spec.cases.length} fixtures\n`);
