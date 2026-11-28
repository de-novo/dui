import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";
import { compile } from "../../platform-style-rules/registry.mjs";
import { applyBoxes, authoredBoxes } from "./box.mjs";
import { extraModels } from "./cases.mjs";
import { applyCard } from "./drawer.mjs";
import { buildPlan, edit, table } from "./read.mjs";

const modelText = readFileSync(new URL("./model/control-edit.json", import.meta.url), "utf8");
const model = JSON.parse(modelText);
const componentId = model.screens[0].component;
const plan = buildPlan(model, componentId);
const boxes = authoredBoxes(model, componentId);
const models = extraModels(model);

function source(name) {
  return readFileSync(new URL("./" + name, import.meta.url), "utf8");
}

function element(tag, id, text = "") {
  const node = {
    tag,
    textContent: text,
    dataset: {},
    children: [],
    style: { setProperty(name, value) { this[name] = value; } },
    parent: null,
    setAttribute() { throw Error("attribute write"); },
  };
  if (id) node.dataset.modelNode = id;
  node.replaceWith = (next) => {
    const list = node.parent.children;
    list[list.indexOf(node)] = next;
    next.parent = node.parent;
  };
  return node;
}

function mount(rootNode) {
  const section = element("section", rootNode.id);
  function fill(modelNode, parent) {
    for (const child of (modelNode.children || []).filter((item) => item.kind === "element")) {
      const mark = child.tag === "input" ? element("small", "", "[input]") : element(child.tag, child.id);
      mark.parent = parent;
      parent.children.push(mark);
      if (child.tag !== "input") fill(child, mark);
    }
  }
  fill(rootNode, section);
  const loose = element("small", "", "[input]");
  const twin = element("section", "src/other.tsx#Twin@0");
  const twinMark = element("small", "", "[input]");
  twinMark.parent = twin;
  twin.children.push(twinMark);
  const body = element("body");
  for (const child of [loose, twin, section]) {
    child.parent = body;
    body.children.push(child);
  }
  return {
    doc: { body, createElement: () => element("input") },
    loose,
    twin,
    section,
  };
}

test("the frozen model bytes are the published control.edit fixture", () => {
  assert.equal(createHash("sha256").update(modelText).digest("hex"), "7c587f4688bc17258d3fd93fe075ae45a71fac6b025f822a7178cbe59f3488ac");
});

test("the live table keys are input:text, text-input, and value hint enabled", () => {
  assert.equal(table.meaning, "control.edit");
  assert.deepEqual([...table.fields], ["value", "hint", "enabled"]);
  assert.equal(table.read, "input:text");
  assert.equal(table.draw, "text-input");
  assert.equal(table.loss, "ua-appearance-ime");
  assert.deepEqual(plan.table, {
    meaning: "control.edit",
    fields: ["value", "hint", "enabled"],
    read: "input:text",
    draw: "text-input",
    loss: "ua-appearance-ime",
  });
});

test("literal defaultValue and the empty string stay distinct from an absent value", () => {
  assert.equal(plan.nodes.length, 2);
  assert.deepEqual(plan.nodes.map((node) => node.path), [[0], [1]]);
  assert.equal(plan.nodes[0].valueFrom, "defaultValue");
  assert.equal(plan.nodes[1].valueFrom, "defaultValue");
  assert.equal(Object.hasOwn(plan.nodes[0].fields, "value"), true);
  assert.equal(plan.nodes[0].fields.value, "");
  assert.equal(plan.nodes[1].fields.value, "Ada");
  assert.equal(Object.hasOwn(plan.nodes[0].fields, "hint"), false);
  assert.equal(Object.hasOwn(plan.nodes[0].fields, "enabled"), false);
  assert.equal(plan.nodes[0].typeSource, "absent");
  assert.equal(plan.nodes[0].operation, "text-input");
  assert.equal(plan.nodes[0].meaning, "control.edit");
  assert.equal(plan.nodes[0].supported, true);
  assert.equal(plan.nodes[0].loss, "ua-appearance-ime");
  assert.equal(plan.nodes[0].source.residual.defaultValue, "");
  assert.equal(plan.nodes[1].source.residual.defaultValue, "Ada");
  assert.equal(plan.nodes[0].source.residual["aria-label"], "Name");
  assert.deepEqual(Object.keys(plan.nodes[0].fields), ["value"]);
  for (const node of plan.nodes) {
    assert.equal(node.location.file, "src/control-edit.tsx");
    assert.ok(node.diagnostics.some((item) => item.code === "platform-specific-field" && item.field === "aria-label" && item.location.file === "src/control-edit.tsx"));
    assert.ok(node.diagnostics.some((item) => item.code === "platform-specific-field" && item.field === "defaultValue"));
  }
  assert.equal(plan.nodes[0].location.line, 4);
  assert.equal(plan.nodes[1].location.line, 5);

  const empty = buildPlan(models.emptyDefault, "src/sample.tsx#Empty").nodes[0];
  assert.equal(empty.valueFrom, "defaultValue");
  assert.equal(empty.fields.value, "");
  const absent = buildPlan(models.absentValue, "src/sample.tsx#Absent").nodes[0];
  assert.equal(absent.valueFrom, "absent");
  assert.equal(absent.typeSource, "text");
  assert.equal(Object.hasOwn(absent.fields, "value"), false);
  assert.equal(absent.supported, true);
});

test("a runtime value stays unknown and is not replaced by defaultValue or an empty string", () => {
  const node = buildPlan(models.runtimeValue, "src/sample.tsx#Runtime").nodes[0];
  assert.equal(node.supported, true);
  assert.equal(node.valueFrom, "unknown");
  assert.equal(Object.hasOwn(node.fields, "value"), false);
  assert.equal(node.source.residual.defaultValue, "Kept");
  assert.equal(node.source.residual.value, undefined);
  assert.ok(node.diagnostics.some((item) => item.code === "runtime-unknown" && item.field === "value"));
  const mounted = mount(models.runtimeValue.components[0].root);
  const applied = applyCard(mounted.doc, models.runtimeValue.components[0].root, buildPlan(models.runtimeValue, "src/sample.tsx#Runtime"));
  assert.equal(applied.applied, true);
  assert.equal(Object.hasOwn(mounted.section.children[0], "value"), false);
});

test("a literal controlled value, including empty, outranks defaultValue", () => {
  const node = buildPlan(models.controlledEmpty, "src/sample.tsx#Controlled").nodes[0];
  assert.equal(node.valueFrom, "value");
  assert.equal(node.fields.value, "");
  assert.equal(node.source.residual.defaultValue, "Kept");
});

test("arbitrary and unknown input types are not lowered to text", () => {
  for (const [name, id, operation] of [
    ["checkbox", "src/sample.tsx#Check", "input:checkbox"],
    ["password", "src/sample.tsx#Secret", "input:password"],
    ["email", "src/sample.tsx#Mail", "input:email"],
  ]) {
    const node = buildPlan(models[name], id).nodes[0];
    assert.equal(node.supported, false);
    assert.equal(node.operation, operation);
    assert.equal(node.meaning, null);
    assert.deepEqual(node.fields, {});
    assert.equal(node.source.operation, operation);
    assert.ok(node.diagnostics.some((item) => item.code === "unsupported-source-operation" && item.key === "web/" + operation));
    assert.ok(node.diagnostics.some((item) => item.code === "unsupported-input-type"));
  }
  const checkbox = buildPlan(models.checkbox, "src/sample.tsx#Check").nodes[0];
  assert.equal(checkbox.source.residual.defaultValue, "no");
  assert.equal(checkbox.source.residual.value, "no");
  const password = buildPlan(models.password, "src/sample.tsx#Secret").nodes[0];
  assert.equal(password.valueFrom, "value");
  assert.equal(password.source.residual.value, "secret");
  assert.equal(Object.hasOwn(password.fields, "value"), false);
  const email = buildPlan(models.email, "src/sample.tsx#Mail").nodes[0];
  assert.equal(email.valueFrom, "absent");
  assert.deepEqual(email.source.residual, {});
  const runtimeType = buildPlan(models.runtimeType, "src/sample.tsx#Type").nodes[0];
  assert.equal(runtimeType.supported, false);
  assert.equal(runtimeType.operation, "input:unknown");
  assert.notEqual(runtimeType.operation, "input:text");
  assert.ok(runtimeType.diagnostics.some((item) => item.code === "runtime-unknown" && item.field === "type"));
  assert.equal(runtimeType.source.residual.defaultValue, "Kept");

  const check = buildPlan(models.checkbox, "src/sample.tsx#Check");
  const mounted = mount(models.checkbox.components[0].root);
  const applied = applyCard(mounted.doc, models.checkbox.components[0].root, check);
  assert.equal(applied.applied, true);
  assert.deepEqual(applied.skipped, [check.nodes[0].id]);
  assert.equal(mounted.section.children[0].tag, "small");
  assert.equal(mounted.section.children[0].textContent, "[input]");
  assert.equal(mounted.section.children[0].type, undefined);
});

test("an explicit text input lowers hint and enabled", () => {
  const node = buildPlan(models.explicitText, "src/sample.tsx#Text").nodes[0];
  assert.equal(node.typeSource, "text");
  assert.equal(node.operation, "text-input");
  assert.equal(node.fields.value, "Ok");
  assert.equal(node.fields.hint, "");
  assert.equal(node.fields.enabled, true);
  const bad = buildPlan(models.badDisabled, "src/sample.tsx#Bad").nodes[0];
  assert.equal(Object.hasOwn(bad.fields, "enabled"), false);
  assert.ok(bad.diagnostics.some((item) => item.code === "runtime-unknown" && item.field === "enabled"));
  assert.ok(bad.diagnostics.some((item) => item.code === "dropped-handler" && item.field === "onChange"));
  assert.equal(JSON.stringify(bad.fields).includes("doNotRun"), false);
});

test("the same child index in another component stays on its own card", () => {
  const editPlan = buildPlan(models.twin, componentId);
  const twinPlan = buildPlan(models.twin, "src/other.tsx#Twin");
  assert.equal(editPlan.nodes.length, 2);
  assert.equal(twinPlan.nodes.length, 1);
  assert.deepEqual(editPlan.nodes[0].path, [0]);
  assert.deepEqual(twinPlan.nodes[0].path, [0]);
  assert.equal(editPlan.nodes[0].componentId, componentId);
  assert.equal(twinPlan.nodes[0].componentId, "src/other.tsx#Twin");
  assert.notEqual(editPlan.nodes[0].id, twinPlan.nodes[0].id);
  assert.equal(twinPlan.nodes[0].fields.value, "Other");
  assert.equal(editPlan.nodes[1].fields.value, "Ada");

  const root = model.components.find((item) => item.id === componentId).root;
  const mounted = mount(root);
  const applied = applyCard(mounted.doc, root, plan);
  assert.equal(applied.applied, true);
  assert.equal(applied.count, 2);
  assert.deepEqual(applied.replaced.map((item) => item.previous), ["[input]", "[input]"]);
  assert.equal(mounted.loose.textContent, "[input]");
  assert.equal(mounted.loose.tag, "small");
  assert.equal(mounted.twin.children[0].tag, "small");
  assert.equal(mounted.twin.children[0].textContent, "[input]");
  assert.equal(mounted.section.children[0].tag, "input");
  assert.equal(mounted.section.children[0].type, "text");
  assert.equal(mounted.section.children[0].value, "");
  assert.equal(mounted.section.children[0].defaultValue, "");
  assert.equal(mounted.section.children[1].value, "Ada");
  assert.equal(mounted.section.children[0].dataset.modelNode, plan.nodes[0].id);
  assert.equal(mounted.section.children[1].dataset.modelNode, plan.nodes[1].id);
  assert.equal(mounted.section.children[0].placeholder, undefined);
  assert.equal(mounted.section.children[1].disabled, undefined);
  const boxed = applyBoxes(mounted.doc, plan.rootId, boxes);
  assert.equal(boxed.applied, true);
  assert.equal(mounted.section.children[0].style.width, "120px");
  assert.equal(mounted.section.children[0].style.display, "block");
  assert.equal(mounted.section.children[0].style.height, "28px");
  assert.equal(mounted.section.children[0].style["margin-bottom"], "8px");
  assert.equal(mounted.twin.children[0].style.width, undefined);
  assert.equal(mounted.loose.style.width, undefined);
});

test("plan edits change only the named field", () => {
  const filled = plan.nodes[1];
  const empty = plan.nodes[0];
  const changed = edit(edit(edit(plan, filled.id, "value", "Bea"), empty.id, "hint", "Hint"), filled.id, "enabled", false);
  assert.equal(plan.nodes[1].fields.value, "Ada");
  assert.equal(Object.hasOwn(plan.nodes[0].fields, "hint"), false);
  const nextFilled = changed.nodes.find((node) => node.id === filled.id);
  const nextEmpty = changed.nodes.find((node) => node.id === empty.id);
  assert.equal(nextFilled.fields.value, "Bea");
  assert.equal(nextFilled.valueFrom, "defaultValue");
  assert.equal(nextFilled.source.residual.defaultValue, "Ada");
  assert.equal(nextEmpty.fields.value, "");
  assert.equal(nextEmpty.fields.hint, "Hint");
  assert.equal(nextFilled.fields.enabled, false);
  assert.deepEqual(nextFilled.edits.map((item) => item.field), ["value", "enabled"]);
  const mounted = mount(model.components.find((item) => item.id === componentId).root);
  assert.equal(applyCard(mounted.doc, model.components.find((item) => item.id === componentId).root, changed).applied, true);
  assert.equal(mounted.section.children[0].placeholder, "Hint");
  assert.equal(mounted.section.children[0].value, "");
  assert.equal(mounted.section.children[1].value, "Bea");
  assert.equal(mounted.section.children[1].disabled, true);
  assert.equal(mounted.twin.children[0].tag, "small");
});

test("the drawer refuses fields outside value, hint, and enabled", () => {
  const root = model.components.find((item) => item.id === componentId).root;
  const extra = structuredClone(plan);
  extra.nodes[0].fields = { value: "", "aria-label": "Name" };
  const mounted = mount(root);
  const applied = applyCard(mounted.doc, root, extra);
  assert.equal(applied.applied, false);
  assert.match(applied.reason, /lowered contract/);
  assert.equal(mounted.section.children[0].tag, "small");
});

test("the registry round trip keeps the lowered fields and the residual source", () => {
  const registry = compile();
  const node = plan.nodes[1];
  const extracted = registry.extract({
    platform: "web",
    operation: plan.table.read,
    values: { value: node.fields.value, ...node.source.residual },
    location: node.location,
  });
  const lowered = registry.lower(extracted, "web");
  assert.equal(extracted.meaning, "control.edit");
  assert.equal(lowered.operation, node.operation);
  assert.deepEqual(lowered.fields, node.fields);
  assert.deepEqual(lowered.platformFields, node.source.residual);
});

test("the drawer and the box do not carry fixture or oracle constants", () => {
  const banned = ["Ada", "Bea", "Name", "Hint", "120px", "aria-label", "focus(", "composition", "Other", "Kept", "platform-style-rules"];
  for (const file of ["drawer.mjs", "box.mjs"]) {
    const text = source(file);
    for (const word of banned) assert.equal(text.includes(word), false, file + " " + word);
    assert.equal(text.includes("innerHTML"), false);
  }
  const reader = source("read.mjs");
  for (const word of ["Ada", "Bea", "Name", "Hint", "120px", "aria-label", "Other", "Kept"]) {
    assert.equal(reader.includes(word), false, word);
  }
  assert.equal(JSON.stringify(boxes).includes("Ada"), false);
  assert.deepEqual(boxes[0].style, boxes[1].style);
  assert.equal(modelText.includes('"focus"'), false);
});
