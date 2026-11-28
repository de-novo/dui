import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  CARD_AUTHOR_STYLE,
  chooseNegative,
  influenceFields,
  mutateFact,
  parseAuthoredCss,
  primaryField,
  readContext,
  sha256,
  unseenSource,
} from "./read.mjs";
import { serializeLength } from "./replay.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../../..");
const fixtures = join(repo, "experiments/run39-rule-fixtures");
const readerSource = readFileSync(join(here, "read.mjs"), "utf8");
const replaySource = readFileSync(join(here, "replay.mjs"), "utf8");

function load(file) {
  const cssPath = `src/${file}.css`;
  const css = readFileSync(join(fixtures, "source/pkg", cssPath), "utf8");
  const model = JSON.parse(readFileSync(join(fixtures, "evidence/models", `${file}-390.json`), "utf8"));
  const wide = readFileSync(join(fixtures, "evidence/models", `${file}-1440.json`), "utf8");
  const narrow = readFileSync(join(fixtures, "evidence/models", `${file}-390.json`), "utf8");
  return { cssPath, css, model, sameWidths: wide === narrow, plan: readContext(model, css, cssPath) };
}

const rows = {
  text: load("text-run"),
  list: load("list-items"),
  overlay: load("layout-overlay"),
  style: load("style-default"),
  length: load("length-resolve"),
};

test("the library parser preserves the captured drawing instructions and source declarations", () => {
  const captured = JSON.parse(readFileSync(join(here, "evidence/plan.json"), "utf8"));
  // The earlier parser located a declaration at its preceding whitespace.
  // The library reports the column of the property itself.
  const comparable = ({ source, ...rest }) => {
    const { column, ...declaration } = source;
    assert.ok(Number.isInteger(column) && column >= 1);
    return { ...rest, source: declaration };
  };
  for (const row of captured.rows) {
    const { plan } = load(row.file);
    assert.deepEqual(plan.facts.map(comparable), row.facts.map(comparable), row.file);
    assert.deepEqual(plan.visuals, row.visuals, row.file);
  }
});

test("reader does not name sample classes, fixture files, or observed pixels", () => {
  const banned = ["stage", "badge", "Alpha", "Gamma", "10vw", "#921c36", "text-run", "list-items", "layout-overlay", "style-default", "length-resolve", "margin: revert", "p {", "ul {"];
  for (const token of banned) {
    assert.equal(readerSource.includes(token), false, token);
    assert.equal(replaySource.includes(token), false, token);
  }
});

test("card author style is the product drawModel stylesheet", () => {
  const source = readFileSync(join(repo, "apps/canvas/src/features/model/modelDocument.ts"), "utf8");
  assert.equal(source.includes(CARD_AUTHOR_STYLE), true);
});

test("authored css is refused when the model hash does not match", () => {
  const plan = readContext(rows.text.model, rows.text.css + " ", rows.text.cssPath);
  assert.equal(plan.facts.length, 0);
  assert.equal(plan.diagnostics.some((item) => item.code === "css-identity"), true);
});

test("text.run keeps the literal and the px font, and reverts the card margin", () => {
  const { plan } = rows.text;
  assert.equal(plan.diagnostics.some((item) => item.code === "css-identity"), false);
  const text = plan.facts.find((fact) => fact.meaning === "text.run");
  assert.equal(text.fields.text, "Wrap boundary for glyph ink.");
  assert.deepEqual(text.fields.font.size, { value: 16, unit: "px" });
  assert.deepEqual(text.fields.font.lineHeight, { value: 24, unit: "px" });
  assert.equal(text.operation, "shape-text");
  const margin = plan.facts.find((fact) => fact.origin === "card-author" && fact.fields.property === "margin");
  assert.equal(margin.fields.policy, "revert");
  assert.equal(margin.operation, "resolve-default");
  assert.equal(plan.visuals.some((item) => item.property === "width" && item.value === "90px"), true);
  assert.equal(plan.visuals.some((item) => item.property === "color"), true);
});

test("list.items keeps literal keys separate from opaque insertion lists", () => {
  const { plan } = rows.list;
  const list = plan.facts.find((fact) => fact.meaning === "list.items");
  assert.deepEqual(list.fields.keys, ["a", "c"]);
  assert.deepEqual(list.fields.items, ["Alpha", "Gamma"]);
  assert.equal(list.operation, "list-boxes");
  assert.equal(plan.facts.some((fact) => fact.meaning === "text.run"), false);
  assert.equal(plan.diagnostics.filter((item) => item.code === "opaque-list").length, 2);
  assert.equal(plan.facts.some((fact) => fact.origin === "card-author" && fact.fields.property === "margin"), true);
});

test("overlay offsets are the child box, not the parent margin", () => {
  const { plan } = rows.overlay;
  const overlay = plan.facts.find((fact) => fact.meaning === "layout.overlay");
  assert.equal(overlay.operation, "positioned-box");
  assert.deepEqual(overlay.fields.offsets, { x: 24, y: 16 });
  assert.equal(overlay.fields.offsets.x === 28, false);
  assert.equal(JSON.stringify(overlay.fields).includes("28"), false);
  const margin = plan.visuals.find((item) => item.property === "margin-left");
  assert.equal(margin.value, "28px");
  assert.equal(plan.diagnostics.some((item) => item.code === "ambiguous-model-binding" && item.property === "margin-left"), true);
  assert.equal(plan.facts.some((fact) => fact.meaning === "length.resolve" && fact.fields.value === 28), false);
});

test("style.default preserves each css-wide policy and the inherited color", () => {
  const { plan } = rows.style;
  const policies = plan.facts.filter((fact) => fact.meaning === "style.default" && fact.origin === "authored");
  const byPolicy = Object.fromEntries(policies.map((fact) => [fact.fields.property + ":" + fact.fields.policy, fact]));
  assert.equal(byPolicy["display:initial"].operation, "resolve-default");
  assert.equal(byPolicy["display:revert"].fields.policy, "revert");
  assert.equal(byPolicy["color:inherit"].fields.inheritedValue, "#921c36");
  assert.equal(byPolicy["color:unset"].fields.inheritedValue, "#921c36");
  assert.equal(plan.facts.some((fact) => fact.origin === "card-author"), false);
});

test("length.resolve keeps percent, em, rem, vw and the root font", () => {
  const { plan } = rows.length;
  const lengths = plan.facts.filter((fact) => fact.meaning === "length.resolve");
  const relative = lengths.filter((fact) => fact.binding?.role !== "establish-root");
  const units = Object.fromEntries(relative.map((fact) => [fact.fields.unit, fact.fields]));
  assert.deepEqual(units["%"], { value: 50, unit: "%", reference: "containing" });
  assert.deepEqual(units.em, { value: 8, unit: "em", reference: "containing" });
  assert.deepEqual(units.rem, { value: 4, unit: "rem", reference: "root" });
  assert.deepEqual(units.vw, { value: 10, unit: "vw", reference: "viewport" });
  const root = lengths.find((fact) => fact.binding?.role === "establish-root");
  assert.deepEqual(root.fields, { value: 20, unit: "px", reference: "root" });
  assert.equal(serializeLength(units.vw), "10vw");
  assert.equal(serializeLength({ value: 10, unit: "vw", reference: "containing" }), null);
  assert.equal(plan.facts.some((fact) => fact.fields.value === 39 || fact.fields.value === 144 || fact.fields.value === 64), false);
});

test("unsupported and ambiguous declarations are diagnostics", () => {
  const css = ".zeta { color: red } div.zeta { width: 10px } .zeta { width: 4px } .zeta { width: 9px }";
  const model = {
    files: [{ path: "src/x.css", language: "css", sha256: sha256(css) }],
    screens: [{ component: "c" }],
    components: [{
      id: "c",
      root: {
        kind: "element",
        id: "n",
        tag: "div",
        unresolvedStyle: [{ syntax: "class", text: "zeta" }],
        children: [{ kind: "text", parts: [{ kind: "literal", value: "Zeta" }] }],
      },
    }],
  };
  const plan = readContext(model, css, "src/x.css");
  assert.equal(plan.diagnostics.some((item) => item.code === "unsupported-declaration" && item.detail.includes("red")), true);
  assert.equal(plan.diagnostics.some((item) => item.code === "unsupported-declaration" && item.detail.includes("div.zeta")), true);
  assert.equal(plan.diagnostics.some((item) => item.code === "ambiguous-declaration"), true);
  assert.equal(plan.visuals.some((item) => item.property === "width"), false);
  const parsed = parseAuthoredCss("@media all { .zeta { color: #112233 } }");
  assert.equal(parsed.diagnostics.some((item) => item.code === "unsupported-declaration"), true);
  assert.equal(parsed.rules.length, 0);
});

test("negative mutations are absent from the authored corpus and widths agree", () => {
  for (const row of Object.values(rows)) {
    assert.equal(row.sameWidths, true);
    const fact = chooseNegative(row.plan.facts);
    const field = primaryField(fact);
    const gen = unseenSource(row.plan.corpus);
    const mutated = mutateFact(fact, field, gen);
    assert.notDeepEqual(fact.fields, mutated.fields);
    const before = field.split(".").reduce((value, key) => value?.[key], fact.fields);
    const after = field.split(".").reduce((value, key) => value?.[key], mutated.fields);
    const changed = Array.isArray(after) ? after.find((item, index) => item !== before[index]) : after;
    const closed = new Set(["initial", "inherit", "unset", "revert", "%", "em", "rem", "vw", "px", "containing", "root", "viewport", "absolute", "ltr", "rtl"]);
    if (typeof changed === "number") assert.equal(row.plan.corpus.numbers.includes(changed), false, row.cssPath + " " + field);
    if (typeof changed === "string" && !closed.has(changed)) assert.equal(row.plan.corpus.strings.includes(changed), false, row.cssPath + " " + field + " " + changed);
    for (const fieldName of influenceFields(fact)) mutateFact(fact, fieldName, unseenSource(row.plan.corpus));
  }
});

test("each row's negative is the dropped or offset fact, not the card margin", () => {
  assert.equal(chooseNegative(rows.text.plan.facts).meaning, "text.run");
  assert.equal(chooseNegative(rows.list.plan.facts).meaning, "list.items");
  assert.equal(chooseNegative(rows.overlay.plan.facts).fields.offsets.x, 24);
  assert.equal(chooseNegative(rows.style.plan.facts).fields.policy, "initial");
  assert.equal(chooseNegative(rows.length.plan.facts).fields.unit, "vw");
});

test("CSS source locations and string delimiters survive library parsing", () => {
  const css = '/* comment */\n.sample { content: "};";\n  color: #112233 }';
  const parsed = parseAuthoredCss(css);
  assert.deepEqual(parsed.diagnostics, []);
  assert.deepEqual(parsed.rules.map(rule => rule.rawValue), ['"};"', '#112233']);
  assert.equal(parsed.rules[1].line, 3);
  assert.equal(parsed.rules[1].column, 3);
  assert.equal(parseAuthoredCss('.sample {').diagnostics[0].code, 'unsupported-declaration');
});
