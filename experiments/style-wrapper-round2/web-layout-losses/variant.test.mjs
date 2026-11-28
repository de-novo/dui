import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { drawAddition, drawNeutral, inverseKept, project, readKept, registryDrop } from "./variant.mjs";
import { readModel } from "../web-layout-controls/read.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const repo = join(root, "../../..");
const models = join(repo, "experiments/run39-rule-fixtures/evidence/models");

function load(name) {
  return JSON.parse(readFileSync(join(models, name), "utf8"));
}
function neutral(meaning, file) {
  return drawNeutral(meaning, readModel(load(file), meaning));
}

test("the live table keeps scalar fields and drops the three inputs", () => {
  const drop = registryDrop();
  assert.deepEqual(drop.block.kept, ["children"]);
  assert.deepEqual(drop.block.dropped, ["blockEnd", "blockStart"]);
  assert.deepEqual(drop.flex.kept, ["axis", "children", "spacing"]);
  assert.deepEqual(drop.flex.dropped, ["alignItems", "basis", "grow", "shrink"]);
  assert.deepEqual(drop.scroll.kept, ["axis", "content"]);
  assert.deepEqual(drop.scroll.dropped, ["overflowX", "overflowY"]);
});

test("block margins stay separate and are not folded into spacing", () => {
  const kept = readKept(load("flow-block-390.json"));
  assert.equal(kept.margins.writingMode, "absent");
  assert.equal(kept.margins.boxes.length, 2);
  assert.equal(kept.margins.boxes[0].blockEnd.css, "24px");
  assert.equal(kept.margins.boxes[0].blockEnd.property, "margin-bottom");
  assert.equal(kept.margins.boxes[0].blockStart, null);
  assert.equal(kept.margins.boxes[1].blockStart.css, "16px");
  assert.equal(kept.margins.boxes[1].blockStart.property, "margin-top");
  assert.equal(kept.margins.adjoining.length, 1);
  assert.equal(kept.margins.adjoining[0].formattingContext, "block");
  assert.equal(JSON.stringify(kept).includes("spacing"), false);
  const previous = readModel(load("flow-block-390.json"), "flow.block")[0];
  assert.equal(previous.fields.spacing, undefined);
  assert.ok(previous.losses.some((loss) => loss.code === "margin-collapse"));
});

test("flex grow, shrink, basis and cross-axis alignment are kept per item", () => {
  const kept = readKept(load("layout-axis-390.json"));
  const container = kept.flex.containers[0];
  assert.equal(container.alignItems.css, "center");
  assert.equal(container.items[0].grow.css, "1");
  assert.equal(container.items[0].shrink.css, "1");
  assert.equal(container.items[0].basis.css, "0%");
  assert.equal(container.items[1].grow.css, "0");
  assert.equal(container.items[1].shrink.css, "0");
  assert.equal(container.items[1].basis.css, "24px");
  assert.equal(kept.margins.adjoining.length, 0);
  const previous = readModel(load("layout-axis-390.json"), "layout.axis")[0];
  assert.equal(previous.fields.axis, "horizontal");
  assert.equal(previous.fields.spacing, 8);
  assert.equal(previous.fields.alignItems, undefined);
  assert.ok(previous.losses.some((loss) => loss.code === "flex-basis-and-shrink"));
});

test("a shorthand keeps both axes and the longhand keeps one", () => {
  const kept = readKept(load("scroll-axis-390.json"));
  const wide = kept.overflow.ports.find((port) => port.axes.length === 1);
  const tall = kept.overflow.ports.find((port) => port.axes.length === 2);
  assert.equal(wide.axes[0].axis, "horizontal");
  assert.equal(wide.axes[0].policy, "hidden");
  assert.equal(wide.axes[0].provenance.kind, "longhand");
  assert.equal(wide.axes[0].provenance.text, "overflow-x: hidden;");
  assert.deepEqual(tall.axes.map((axis) => axis.axis), ["horizontal", "vertical"]);
  assert.ok(tall.axes.every((axis) => axis.policy === "auto" && axis.provenance.kind === "shorthand"));
  assert.equal(tall.axes[0].provenance.text, "overflow: auto;");
  assert.deepEqual(tall.axes[0].provenance.modelProperties, ["overflowX"]);
  assert.equal(tall.axes[0].provenance, tall.axes[1].provenance);
  const margin = kept.margins.boxes.find((box) => box.blockStart);
  assert.equal(margin.blockStart.css, "8px");
  assert.equal(margin.blockStart.property, "margin-top");
});

test("addition pages emit declared CSS and no fixture class or collapsed gap", () => {
  const blockModel = load("flow-block-390.json");
  const blockFacts = readModel(blockModel, "flow.block");
  const blockKept = readKept(blockModel);
  const blockNeutral = drawNeutral("flow.block", blockFacts);
  const margins = drawAddition("flow.block", blockFacts, blockKept, "margins");
  const flexOnly = drawAddition("flow.block", blockFacts, blockKept, "flex");
  const overflowOnly = drawAddition("flow.block", blockFacts, blockKept, "overflow");
  assert.equal(flexOnly.replace('data-arm="flex" ', ""), blockNeutral);
  assert.equal(overflowOnly.replace('data-arm="overflow" ', ""), blockNeutral);
  assert.match(margins, /margin-bottom:24px/);
  assert.match(margins, /margin-top:16px/);
  assert.doesNotMatch(margins, /margin-top:24px/);
  assert.doesNotMatch(margins, /class=/);
  assert.equal(margins.includes("xport") || margins.includes("label") || margins.includes(".a"), false);

  const flexModel = load("layout-axis-390.json");
  const flexFacts = readModel(flexModel, "layout.axis");
  const flexKept = readKept(flexModel);
  const flexHtml = drawAddition("layout.axis", flexFacts, flexKept, "flex");
  const flexNeutral = neutral("layout.axis", "layout-axis-390.json");
  const sameRoles = (html) => html.replace(/data-arm="[^"]*" /, "").replaceAll('data-role="item"', 'data-role="text"').replaceAll('data-role="label"', 'data-role="text"').replaceAll('data-role="icon"', 'data-role="text"');
  assert.equal(sameRoles(drawAddition("layout.axis", flexFacts, flexKept, "margins")), sameRoles(flexNeutral));
  assert.match(flexHtml, /align-items:center/);
  assert.match(flexHtml, /flex-grow:1/);
  assert.match(flexHtml, /flex-shrink:0/);
  assert.match(flexHtml, /flex-basis:24px/);
  assert.match(flexHtml, /flex-basis:0%/);
  assert.doesNotMatch(flexHtml, /class=|data-role="label"|data-role="icon"/);
  assert.doesNotMatch(flexNeutral, /flex-grow|align-items/);

  const scrollModel = load("scroll-axis-390.json");
  const scrollFacts = readModel(scrollModel, "scroll.axis");
  const scrollKept = readKept(scrollModel);
  const overflow = drawAddition("scroll.axis", scrollFacts, scrollKept, "overflow");
  const scrollMargins = drawAddition("scroll.axis", scrollFacts, scrollKept, "margins");
  assert.match(overflow, /overflow-x:hidden/);
  assert.match(overflow, /data-provenance="longhand"/);
  assert.match(overflow, /data-provenance="shorthand"/);
  assert.match(overflow, /data-declared="overflow: auto;"/);
  assert.match(overflow, /overflow-x:auto;overflow-y:auto/);
  assert.doesNotMatch(overflow, /margin-top:8px/);
  assert.match(scrollMargins, /margin-top:8px/);
  assert.match(scrollMargins, /overflow:visible/);
  assert.doesNotMatch(overflow, /class=/);
  assert.doesNotMatch(overflow, /xport|yport|wide|tall/);
});

test("plan-only inverses edit the kept fields and do not reread fixture classes", () => {
  const block = inverseKept(readKept(load("flow-block-390.json")), "flow.block");
  assert.equal(block.margins.boxes[0].blockEnd.css, "0");
  assert.equal(block.margins.boxes[0].blockEnd.mutated, "plan");
  assert.equal(block.margins.boxes[1].blockStart.css, "16px");
  assert.equal(block.flex.containers.length, 0);
  const flex = inverseKept(readKept(load("layout-axis-390.json")), "layout.axis");
  assert.equal(flex.flex.containers[0].alignItems.css, "flex-start");
  assert.equal(flex.flex.containers[0].alignItems.mutated, "plan");
  assert.ok(flex.flex.containers[0].items.every((item) => item.shrink.css === "1" && item.basis.css === "auto" && item.basis.mutated === "plan"));
  assert.equal(flex.flex.containers[0].items[0].grow.css, "1");
  const scroll = inverseKept(readKept(load("scroll-axis-390.json")), "scroll.axis");
  assert.ok(scroll.overflow.ports.every((port) => port.axes.every((axis) => axis.policy === "visible" && axis.mutated === "plan")));
  assert.equal(scroll.margins.boxes.find((box) => box.blockStart).blockStart.css, "8px");
  assert.equal(scroll.overflow.ports.find((port) => port.axes.length === 2).axes[0].provenance.kind, "shorthand");
  const html = drawAddition("layout.axis", readModel(load("layout-axis-390.json"), "layout.axis"), readKept(load("layout-axis-390.json")), "inverse");
  assert.match(html, /align-items:flex-start/);
  assert.match(html, /flex-basis:auto/);
  assert.doesNotMatch(html, /class=/);
  assert.equal(project(readKept(load("flow-block-390.json")), "flow.block", "combined").margins.boxes[0].blockEnd.css, "24px");
});

test("the variant source does not read oracle pixels or fixture class names", () => {
  const source = readFileSync(join(root, "variant.mjs"), "utf8");
  assert.doesNotMatch(source, /observations\.json|results\.json|getBoundingClientRect|className/);
  assert.doesNotMatch(source, /371|466|2629|3200|4320/);
});
