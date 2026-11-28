import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { conflictingDestination, externalDestination, identicalCaptions, missingHref, sharedButtons } from "./cases.mjs";
import { actionTable, buildPlan, destinationTable, flipEnabled, swapDestinations } from "./read.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const models = join(here, "../../run39-rule-fixtures/evidence/models");

function load(stem, width) {
  const text = readFileSync(join(models, `${stem}-${width}.json`), "utf8");
  return { text, model: JSON.parse(text) };
}

function literalText(node) {
  let text = "";
  for (const child of node.children || []) {
    if (child.kind !== "text") continue;
    for (const part of child.parts || []) if (part.kind === "literal") text += String(part.value);
  }
  return text;
}

function findTag(node, tag) {
  if (node?.kind === "element" && node.tag === tag) return node;
  for (const child of node?.children || []) {
    const found = findTag(child, tag);
    if (found) return found;
  }
  return null;
}

test("the live table keys are the web button and link operations", () => {
  assert.equal(actionTable.meaning, "control.action");
  assert.deepEqual([...actionTable.fields], ["label", "enabled", "action"]);
  assert.equal(actionTable.read, "button");
  assert.equal(actionTable.draw, "button");
  assert.equal(actionTable.loss, "ua-appearance");
  assert.equal(destinationTable.meaning, "navigation.destination");
  assert.deepEqual([...destinationTable.fields], ["destination", "arguments"]);
  assert.equal(destinationTable.read, "a[href]");
  assert.equal(destinationTable.draw, "link");
  assert.equal(destinationTable.loss, "history");
});

test("the frozen button lowers enabled from the disabled literal and leaves the model untouched", () => {
  for (const width of [390, 1440]) {
    const { model } = load("control-action", width);
    const before = structuredClone(model);
    const componentId = model.screens[0].component;
    const plan = buildPlan(model, componentId);
    assert.deepEqual(model, before);
    assert.equal(plan.nodes.length, 1);
    const node = plan.nodes[0];
    const button = findTag(model.components[0].root, "button");
    assert.equal(node.supported, true);
    assert.equal(node.operation, "button");
    assert.equal(node.meaning, "control.action");
    assert.equal(node.fields.label, literalText(button));
    assert.equal(node.fields.enabled, false);
    assert.equal(Object.hasOwn(node.fields, "action"), false);
    assert.equal(node.loss, "ua-appearance");
    assert.ok(node.diagnostics.some((item) => item.code === "action-not-authored"));
    assert.equal(node.source.operation, "button");
    assert.equal(node.source.location.file, button.location.file);
    const flipped = flipEnabled(plan, node.id);
    assert.equal(plan.nodes[0].fields.enabled, false);
    assert.equal(flipped.nodes[0].fields.enabled, true);
    assert.equal(flipped.nodes[0].fields.label, node.fields.label);
    assert.deepEqual(flipped.nodes[0].source, node.source);
    assert.deepEqual(flipped.nodes[0].edits, [{ field: "enabled", value: true }]);
    assert.deepEqual(model, before);
  }
});

test("the frozen links lower both destinations and a plan-only swap keeps captions and source", () => {
  for (const width of [390, 1440]) {
    const { model } = load("navigation-destination", width);
    const before = structuredClone(model);
    const componentId = model.screens[0].component;
    const plan = buildPlan(model, componentId);
    assert.deepEqual(model, before);
    assert.equal(plan.nodes.length, 2);
    const anchors = [];
    function walk(node) {
      if (node?.tag === "a") anchors.push(node);
      for (const child of node?.children || []) walk(child);
    }
    walk(model.components[0].root);
    assert.deepEqual(plan.nodes.map((node) => node.fields.destination), anchors.map((node) => node.props.href.value));
    for (const node of plan.nodes) {
      assert.equal(node.supported, true);
      assert.equal(node.operation, "link");
      assert.equal(node.meaning, "navigation.destination");
      assert.equal(node.loss, "history");
      assert.equal(Object.hasOwn(node.fields, "arguments"), false);
      assert.equal(node.caption, literalText(anchors.find((item) => item.id === node.id)));
      assert.ok(node.diagnostics.some((item) => item.code === "physical-margin-unresolved" && item.claimed === false));
      assert.ok(node.diagnostics.some((item) => item.code === "arguments-not-authored"));
      assert.equal(JSON.stringify(node.fields).includes("margin"), false);
    }
    const swapped = swapDestinations(plan);
    assert.deepEqual(swapped.nodes.map((node) => node.fields.destination), [plan.nodes[1].fields.destination, plan.nodes[0].fields.destination]);
    assert.deepEqual(swapped.nodes.map((node) => node.caption), plan.nodes.map((node) => node.caption));
    assert.deepEqual(swapped.nodes.map((node) => node.source), plan.nodes.map((node) => node.source));
    assert.deepEqual(plan.nodes.map((node) => node.fields.destination), anchors.map((node) => node.props.href.value));
    assert.deepEqual(model, before);
  }
});

test("identical captions survive a destination swap and do not enter the lowered fields", () => {
  const sample = identicalCaptions();
  const before = structuredClone(sample.model);
  const plan = buildPlan(sample.model, sample.componentId);
  const swapped = swapDestinations(plan);
  assert.deepEqual(sample.model, before);
  assert.deepEqual(plan.nodes.map((node) => node.caption), [sample.caption, sample.caption]);
  assert.deepEqual(swapped.nodes.map((node) => node.caption), [sample.caption, sample.caption]);
  assert.deepEqual(swapped.nodes.map((node) => node.fields.destination), ["/south", "/north"]);
  assert.notEqual(swapped.nodes[0].fields.destination, swapped.nodes[1].fields.destination);
  for (const node of swapped.nodes) assert.equal(Object.hasOwn(node.fields, "caption"), false);
});

test("a missing href is not filled from the edge, and conflict or external destinations do not lower", () => {
  const missing = missingHref();
  const node = buildPlan(missing.model, missing.componentId).nodes[0];
  assert.equal(node.supported, false);
  assert.equal(node.operation, null);
  assert.deepEqual(node.fields, {});
  assert.ok(node.diagnostics.some((item) => item.code === "missing-href"));
  assert.ok(node.diagnostics.some((item) => item.code === "unsupported-source-operation" && item.key === "web/a"));
  assert.equal(JSON.stringify(node.fields).includes(missing.route), false);
  assert.equal(JSON.stringify(node.source?.residual || {}).includes(missing.route), false);

  const conflict = buildPlan(conflictingDestination().model, conflictingDestination().componentId).nodes[0];
  assert.equal(conflict.supported, false);
  assert.deepEqual(conflict.fields, {});
  assert.ok(conflict.diagnostics.some((item) => item.code === "destination-conflict"));

  const external = buildPlan(externalDestination().model, externalDestination().componentId).nodes[0];
  assert.equal(external.supported, false);
  assert.ok(external.diagnostics.some((item) => item.code === "destination-external"));
});

test("plans for two components that share a node id stay independent", () => {
  const sample = sharedButtons();
  const first = buildPlan(sample.model, sample.first);
  const second = buildPlan(sample.model, sample.second);
  assert.equal(first.nodes.length, 1);
  assert.equal(second.nodes.length, 1);
  assert.equal(first.nodes[0].id, second.nodes[0].id);
  assert.equal(first.componentId === second.componentId, false);
  const flipped = flipEnabled(first, sample.nodeId);
  assert.equal(flipped.nodes[0].fields.enabled, true);
  assert.equal(second.nodes[0].fields.enabled, false);
});

test("the finished pilot does not import the platform style registry", () => {
  const pilot = join(here, "../web-action-link");
  const files = readdirSync(pilot).filter((name) => name.endsWith(".mjs"));
  assert.ok(files.length > 0);
  for (const name of files) {
    const text = readFileSync(join(pilot, name), "utf8");
    assert.equal(text.includes("platform-style-rules"), false, name);
  }
});
