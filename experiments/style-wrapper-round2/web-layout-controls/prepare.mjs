// Build plans and pages from the pinned source models. Reference HTML is the
// authored fixture. The candidate is drawn from the lowered plan only.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { rows, page } from "../../run39-rule-fixtures/fixtures.mjs";
import { drawFacts, paintSample } from "./draw.mjs";
import { readModel, sourceRemoval, withField, withoutField } from "./read.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const repo = join(root, "../../..");
const models = join(repo, "experiments/run39-rule-fixtures/evidence/models");
const meanings = ["flow.block", "flow.inline", "layout.axis", "scroll.axis", "paint.order"];
const files = {
  "flow.block": "flow-block",
  "flow.inline": "flow-inline",
  "layout.axis": "layout-axis",
  "scroll.axis": "scroll-axis",
  "paint.order": "paint-order",
};

function sha(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function load(name) {
  const bytes = readFileSync(join(models, name));
  return { bytes, model: JSON.parse(bytes), sha256: sha(bytes) };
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
  return {
    operation: fact.operation,
    draw: fact.draw,
    fields: fact.fields,
    losses: fact.losses,
    diagnostics: fact.diagnostics,
    location: fact.location,
  };
}
function traceLine(fact) {
  const losses = (fact.losses || []).map((loss) => loss.code).join(", ") || "none";
  const fieldText = JSON.stringify(fact.fields);
  return `${fact.location?.file || "?"}:${fact.location?.line || "?"} ${fact.operation} → ${fieldText} → ${fact.draw} (losses: ${losses})`;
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
    } else if (meaning === "flow.inline") {
      throw Error("inline source removal did not change the runs");
    }
  }
  const row = rows.find((item) => item.id === meaning);
  writeFileSync(join(pages, `reference-${files[meaning]}.html`), page(row, false));
  writeFileSync(join(pages, `candidate-${files[meaning]}.html`), drawFacts(meaning, positive));
  writeFileSync(join(pages, `negative-${files[meaning]}.html`), drawFacts(meaning, negative));
  const sample = meaning === "paint.order" ? {
    positive: paintSample(positive[0].geometry, positive[0].fields.depth || {}),
    negative: paintSample(negative[0].geometry, negative[0].fields.depth || {}),
  } : null;
  plans[meaning] = {
    model: `${files[meaning]}-390.json`,
    modelSha256: narrow.sha256,
    sameAt1440: true,
    alternate,
    sourceRemovalFacts: removed.map(publicFact),
    positive: positive.map(publicFact),
    negative: negative.map(publicFact),
    trace: {
      positive: positive.map(traceLine),
      negative: negative.map(traceLine),
      sourceRemovalEmpty: removed.length === 0,
    },
    sample,
  };
  expect[meaning] = {
    file: files[meaning],
    alternate,
    sample,
    colors: meaning === "flow.block" ? ["#921c36", "#16745c"]
      : meaning === "flow.inline" || meaning === "layout.axis" ? ["#921c36"]
      : meaning === "scroll.axis" ? ["#921c36", "#16745c"]
      : ["#16745c", "#921c36"],
  };
}

writeFileSync(join(out, "plans.json"), JSON.stringify(plans, null, 2));
writeFileSync(join(out, "expect.json"), JSON.stringify(expect, null, 2));
console.log(JSON.stringify(Object.fromEntries(meanings.map((id) => [id, {
  alternate: plans[id].alternate,
  draw: plans[id].positive.map((fact) => fact.draw),
  fields: plans[id].positive.map((fact) => fact.fields),
  losses: plans[id].positive.flatMap((fact) => fact.losses.map((loss) => loss.code)),
  sample: plans[id].sample,
}])), null, 2));
