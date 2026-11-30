import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const spec = JSON.parse(readFileSync(join(root, "cases.json"), "utf8"));
for (const item of spec.cases) {
  const dir = join(root, "fixtures", item.id);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "App.tsx"), spec.tsx);
  writeFileSync(join(dir, "built.css"), item.css);
}
console.log(`wrote ${spec.cases.length} fixtures`);
