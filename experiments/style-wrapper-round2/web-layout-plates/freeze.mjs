// Read the recorded losses pages and the run39 models. Write the checksums
// this capture is allowed to use. Does not write the losses or controls trees.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readKept, registryDrop } from "../web-layout-losses/variant.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const repo = join(root, "../../..");
const losses = join(root, "../web-layout-losses/evidence");
const modelsDir = join(repo, "experiments/run39-rule-fixtures/evidence/models");
const plans = JSON.parse(readFileSync(join(losses, "plans.json"), "utf8"));
const expect = JSON.parse(readFileSync(join(losses, "expect.json"), "utf8"));
const meanings = JSON.parse(readFileSync(join(repo, "experiments/platform-style-rules/meanings.json"), "utf8"));

function sha(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function same(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}

const drop = registryDrop();
if (!same(drop, plans.registryDrop)) throw Error("registry drop drifted from the recorded plans");

const files = {};
const modelHashes = {};
const pageHashes = {};
const provenance = {};
for (const [meaning, spec] of Object.entries(plans.meanings)) {
  const file = spec.model.replace(/-390\.json$/, "");
  files[meaning] = file;
  for (const width of [390, 1440]) {
    const name = `${file}-${width}.json`;
    const bytes = readFileSync(join(modelsDir, name));
    const digest = sha(bytes);
    if (digest !== spec.modelSha256) throw Error(`${name} checksum ${digest} != frozen ${spec.modelSha256}`);
    modelHashes[name] = digest;
    if (width === 390) {
      const kept = spec.group === "loss" ? readKept(JSON.parse(bytes.toString("utf8"))) : null;
      if (kept && !same(kept, spec.kept)) throw Error(meaning + " kept-field reader drifted from the recorded plan");
      provenance[meaning] = declarations(kept);
    }
  }
  for (const [role, digest] of Object.entries(spec.pageSha256)) {
    const name = `${role}-${file}.html`;
    const got = sha(readFileSync(join(losses, "pages", name)));
    if (got !== digest) throw Error(`${name} checksum drifted`);
    pageHashes[name] = got;
  }
  if (!same(expect[meaning].roles, spec.group === "loss"
    ? ["reference-a", "reference-b", "neutral", "negative", "margins", "flex", "overflow", "combined", "inverse"]
    : ["reference-a", "reference-b", "neutral", "negative"])) {
    throw Error(meaning + " recorded roles drifted");
  }
}

function declarations(kept) {
  if (!kept) return [];
  const out = [];
  for (const box of kept.margins.boxes) {
    for (const edge of [box.blockStart, box.blockEnd]) {
      if (!edge) continue;
      out.push({
        kind: "margin",
        id: box.id,
        side: edge.side,
        property: edge.property,
        css: edge.css,
        text: edge.provenance?.text || null,
        file: edge.provenance?.file || null,
        line: edge.provenance?.line || null,
        column: edge.provenance?.column || null,
      });
    }
  }
  for (const container of kept.flex.containers) {
    if (container.alignItems) {
      out.push({
        kind: "flex",
        id: container.id,
        property: "align-items",
        css: container.alignItems.css,
        text: container.alignItems.provenance?.text || null,
        file: container.alignItems.provenance?.file || null,
        line: container.alignItems.provenance?.line || null,
        column: container.alignItems.provenance?.column || null,
      });
    }
    for (const item of container.items) {
      for (const key of ["grow", "shrink", "basis"]) {
        if (!item[key]) continue;
        out.push({
          kind: "flex",
          id: item.id,
          property: key === "basis" ? "flex-basis" : `flex-${key}`,
          css: item[key].css,
          text: item[key].provenance?.text || null,
          file: item[key].provenance?.file || null,
          line: item[key].provenance?.line || null,
          column: item[key].provenance?.column || null,
        });
      }
    }
  }
  for (const port of kept.overflow.ports) {
    for (const axis of port.axes) {
      out.push({
        kind: "overflow",
        id: port.id,
        axis: axis.axis,
        policy: axis.policy,
        text: axis.provenance?.text || null,
        sourceKind: axis.provenance?.kind || null,
        file: axis.provenance?.file || null,
        line: axis.provenance?.line || null,
        column: axis.provenance?.column || null,
      });
    }
  }
  return out;
}

const frozen = {
  source: "web-layout-losses recorded pages and plans; run39 models",
  modelHashes,
  pageHashes,
  meanings: Object.fromEntries(Object.entries(plans.meanings).map(([id, spec]) => [id, {
    file: files[id],
    group: spec.group,
    modelSha256: spec.modelSha256,
    roles: expect[id].roles,
    colors: expect[id].colors,
  }])),
  table: meanings.map((row) => ({ id: row.id, fields: row.fields })),
  registryDrop: drop,
  provenance,
  invalidControls: [
    {
      id: "fixed-crop-360",
      reason: "The 360×300 crop starts at x=0. It cannot see x=366. A zero crop mismatch on layout.axis at 390 is not evidence about the icon.",
    },
    {
      id: "noop-arms",
      reason: "Flex or overflow on the block, margins or overflow on the flex row, and flex on the scrollports add none of the dropped fields. Matching the table draw does not show those fields are unused.",
    },
    {
      id: "dom-attributes",
      reason: "data-provenance, data-declared, and data-arm are annotations this candidate writes. They are not the source. Provenance is the model location of the declaration.",
    },
    {
      id: "class-tokens",
      reason: "Class tokens stay in unresolvedStyle. They are counted and ignored. They are not a control for the dropped fields.",
    },
  ],
};

writeFileSync(join(root, "frozen-input.json"), JSON.stringify(frozen, null, 2) + "\n");
console.log(JSON.stringify({
  models: Object.keys(modelHashes).length,
  pages: Object.keys(pageHashes).length,
  meanings: meanings.length,
  provenance: Object.fromEntries(Object.entries(provenance).map(([id, rows]) => [id, rows.length])),
}, null, 2));
