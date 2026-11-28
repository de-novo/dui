// Build research pages. Reference HTML is the authored fixture.
// Neutral and negative pages come from the previous control reader, unchanged.
// Addition pages only append declared model CSS onto that neutral draw.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { rows, page } from "../../run39-rule-fixtures/fixtures.mjs";
import { readModel, sourceRemoval, withField, withoutField } from "../web-layout-controls/read.mjs";
import { drawAddition, drawNeutral, readKept, registryDrop } from "./variant.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const repo = join(root, "../../..");
const models = join(repo, "experiments/run39-rule-fixtures/evidence/models");
const meanings = ["flow.block", "flow.inline", "layout.axis", "scroll.axis", "paint.order"];
const losses = ["flow.block", "layout.axis", "scroll.axis"];
const controls = ["flow.inline", "paint.order"];
const files = {
  "flow.block": "flow-block",
  "flow.inline": "flow-inline",
  "layout.axis": "layout-axis",
  "scroll.axis": "scroll-axis",
  "paint.order": "paint-order",
};
const arms = ["margins", "flex", "overflow", "combined", "inverse"];

function sha(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function load(name) {
  const bytes = readFileSync(join(models, name));
  return { bytes, model: JSON.parse(bytes.toString("utf8")), sha256: sha(bytes) };
}
function paintFields(meaning, facts) {
  return facts.map((fact) => {
    if (meaning === "layout.axis") return { axis: fact.fields.axis || "horizontal", spacing: fact.fields.spacing ?? null };
    if (meaning === "flow.block") return { spacing: fact.fields.spacing ?? 0 };
    if (meaning === "scroll.axis") return { axis: fact.fields.axis || null, content: fact.fields.content || null };
    if (meaning === "paint.order") return { depth: fact.fields.depth || {} };
    if (meaning === "flow.inline") return { runs: (fact.fields.runs || []).map((run) => run.kind === "mark" ? "mark" : run.text) };
    return fact.fields;
  });
}
function equivalent(meaning, left, right) {
  return JSON.stringify(paintFields(meaning, left)) === JSON.stringify(paintFields(meaning, right));
}
function publicFact(fact) {
  return { operation: fact.operation, draw: fact.draw, fields: fact.fields, losses: fact.losses, location: fact.location };
}

const out = join(root, "evidence");
const pages = join(out, "pages");
mkdirSync(pages, { recursive: true });
const plans = {};
const expect = {};

for (const meaning of meanings) {
  const narrow = load(`${files[meaning]}-390.json`);
  const wide = load(`${files[meaning]}-1440.json`);
  if (narrow.sha256 !== wide.sha256) throw Error(meaning + " viewport models differ");
  const positive = readModel(narrow.model, meaning);
  if (!positive.length || positive.some((fact) => !fact.draw)) throw Error(meaning + " did not lower");
  const removed = readModel(sourceRemoval(narrow.model, meaning), meaning);
  let negative = removed;
  let alternate = "remove-source-declaration";
  if (!negative.length || equivalent(meaning, positive, negative)) {
    if (meaning === "layout.axis") {
      negative = positive.map((fact) => withField(fact, "axis", "vertical"));
      alternate = "plan-field-axis-vertical";
    } else if (meaning === "flow.block") {
      negative = positive.map((fact) => withField(fact, "spacing", 48));
      alternate = "declared-spacing-48";
    } else if (meaning === "paint.order") {
      negative = positive.map((fact) => withoutField(fact, "depth"));
      alternate = "remove-plan-field-depth";
    } else if (meaning === "scroll.axis") {
      negative = positive.map((fact) => withoutField(fact, "axis"));
      alternate = "remove-plan-field-axis";
    } else throw Error("inline source removal did not change the runs");
  }
  const row = rows.find((item) => item.id === meaning);
  const reference = page(row, false);
  const neutral = drawNeutral(meaning, positive);
  const negativeHtml = drawNeutral(meaning, negative);
  writeFileSync(join(pages, `reference-${files[meaning]}.html`), reference);
  writeFileSync(join(pages, `neutral-${files[meaning]}.html`), neutral);
  writeFileSync(join(pages, `negative-${files[meaning]}.html`), negativeHtml);
  const kept = losses.includes(meaning) ? readKept(narrow.model) : null;
  const additions = {};
  if (kept) {
    for (const arm of arms) {
      const html = drawAddition(meaning, positive, kept, arm);
      if (html.includes("class=")) throw Error(arm + " baked a class attribute into " + meaning);
      additions[arm] = html;
      writeFileSync(join(pages, `${arm}-${files[meaning]}.html`), html);
    }
  }
  plans[meaning] = {
    model: `${files[meaning]}-390.json`,
    modelSha256: narrow.sha256,
    sameAt1440: true,
    group: controls.includes(meaning) ? "regression-control" : "loss",
    previousAlternate: alternate,
    neutral: positive.map(publicFact),
    negative: negative.map(publicFact),
    kept,
    pageSha256: {
      reference: sha(reference),
      neutral: sha(neutral),
      negative: sha(negativeHtml),
      ...Object.fromEntries(Object.entries(additions).map(([arm, html]) => [arm, sha(html)])),
    },
  };
  expect[meaning] = {
    file: files[meaning],
    group: plans[meaning].group,
    roles: kept ? ["reference-a", "reference-b", "neutral", "negative", ...arms] : ["reference-a", "reference-b", "neutral", "negative"],
    colors: meaning === "flow.block" || meaning === "scroll.axis" || meaning === "paint.order" ? ["#921c36", "#16745c"] : ["#921c36"],
    probeIds: kept?.flex.containers[0]?.items.map((item) => item.id)
      || kept?.overflow.ports.map((port) => port.id)
      || kept?.margins.boxes.map((box) => box.id)
      || [],
  };
}

const drop = registryDrop();
writeFileSync(join(out, "plans.json"), JSON.stringify({ registryDrop: drop, meanings: plans }, null, 2));
writeFileSync(join(out, "expect.json"), JSON.stringify(expect, null, 2));
console.log(JSON.stringify({
  registryDrop: drop,
  pages: Object.fromEntries(meanings.map((id) => [id, Object.keys(plans[id].pageSha256)])),
}, null, 2));
