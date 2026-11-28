import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const adapter = fileURLToPath(new URL("../../adapters/vue/model.mts", import.meta.url));
const fixture = fileURLToPath(new URL(".", import.meta.url));
const model = JSON.parse(execFileSync(process.execPath, [adapter, fixture], { encoding: "utf8" }));
const root = model.components.find(
  (component) => component.location.file === "src/pages/index.vue",
).root;
const nodes = [];
JSON.stringify(root, (_, value) => {
  if (value?.kind) nodes.push(value);
  return value;
});
assert.ok(
  nodes.some(
    (n) =>
      n.kind === "index" && n.object.value.q === "Waiting for review" && n.key.path[0] === "phase",
  ),
);
assert.ok(nodes.some((n) => n.tag === "button" && n.props["aria-label"].value === "Review entry"));
