import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { authoredBoxes } from "./box.mjs";
import { applyPlan, buildPlan, editDisabled, editValue } from "./fields.mjs";

const model = JSON.parse(readFileSync(new URL("./model/control-edit.json", import.meta.url), "utf8"));
const wrapper = readFileSync(new URL("./fields.mjs", import.meta.url), "utf8");

test("wrapper source reads fields only", () => {
  assert.equal(wrapper.includes("120px"), false);
  assert.equal(wrapper.includes("aria-label"), false);
  assert.equal(wrapper.includes("Bea"), false);
  assert.equal(wrapper.includes("<section>"), false);
  assert.equal(wrapper.includes("innerHTML"), false);
  assert.equal(wrapper.includes("addEventListener"), false);
});

test("frozen defaultValue becomes the plan value", () => {
  const plan = buildPlan(model);
  assert.equal(plan.nodes.length, 2);
  assert.deepEqual(plan.nodes[0].authored, { defaultValue: "" });
  assert.deepEqual(plan.nodes[1].authored, { defaultValue: "Ada" });
  assert.equal(plan.nodes[0].value, "");
  assert.equal(plan.nodes[0].valueFrom, "defaultValue");
  assert.equal(plan.nodes[1].value, "Ada");
  assert.equal(plan.nodes[1].valueFrom, "defaultValue");
  assert.equal(plan.nodes[0].type, null);
  assert.equal(plan.nodes[0].disabled, null);
  assert.equal(plan.nodes[0].placeholder, null);
  assert.deepEqual(plan.nodes[0].unsupported, [{ key: "aria-label", reason: "not a frozen field prop" }]);
  assert.deepEqual(plan.nodes[1].unsupported, [{ key: "aria-label", reason: "not a frozen field prop" }]);
  assert.deepEqual(plan.nodes[0].dropped, []);
  assert.deepEqual(plan.nodes[0].unsupportedModel, ["focus", "selection", "caret", "composition", "ime"]);
  assert.equal(JSON.stringify(model).includes('"focus"'), false);
});

test("handlers and actions are dropped and other props stay unsupported", () => {
  const plan = buildPlan({
    components: [{
      root: {
        kind: "element",
        tag: "input",
        id: "sample",
        props: {
          onChange: { kind: "literal", value: "doNotRun" },
          action: { kind: "literal", value: "submit" },
          formAction: { kind: "literal", value: "/post" },
          name: { kind: "literal", value: "q" },
          value: { kind: "expr", value: "Ada" },
          disabled: { kind: "literal", value: "yes" },
          placeholder: { kind: "literal", value: "Name" },
          type: { kind: "literal", value: "text" },
          defaultValue: { kind: "literal", value: "Ada" },
        },
      },
    }],
  });
  const node = plan.nodes[0];
  assert.deepEqual(node.authored, { placeholder: "Name", type: "text", defaultValue: "Ada" });
  assert.equal(node.value, "Ada");
  assert.equal(node.valueFrom, "defaultValue");
  assert.deepEqual(node.dropped.map((item) => item.key), ["onChange", "action", "formAction"]);
  assert.deepEqual(node.unsupported.map((item) => item.key), ["name", "value", "disabled"]);
});

test("a controlled frozen value outranks defaultValue", () => {
  const plan = buildPlan({
    components: [{
      root: {
        kind: "element",
        tag: "input",
        id: "both",
        props: {
          value: { kind: "literal", value: "Ada" },
          defaultValue: { kind: "literal", value: "" },
        },
      },
    }],
  });
  assert.equal(plan.nodes[0].value, "Ada");
  assert.equal(plan.nodes[0].valueFrom, "value");
  assert.equal(plan.nodes[0].defaultValue, "");
});

test("plan edits do not rewrite the frozen authored props", () => {
  const plan = buildPlan(model);
  const changed = editValue(plan, 1, "Bea");
  const disabled = editDisabled(changed, 1, true);
  assert.equal(plan.nodes[1].value, "Ada");
  assert.equal(changed.nodes[1].value, "Bea");
  assert.equal(changed.nodes[1].authored.defaultValue, "Ada");
  assert.equal(disabled.nodes[1].disabled, true);
  assert.equal(disabled.nodes[1].authored.disabled, undefined);
  assert.deepEqual(disabled.nodes[1].edits, [
    { field: "value", value: "Bea" },
    { field: "disabled", value: true },
  ]);
});

test("authored box is model style, separate from the field plan", () => {
  const boxes = authoredBoxes(model);
  assert.equal(boxes.length, 2);
  assert.deepEqual(boxes[0].style, {
    display: "block",
    width: "120px",
    height: "28px",
    "margin-bottom": "8px",
  });
  assert.deepEqual(boxes[0].style, boxes[1].style);
  assert.equal(buildPlan(model).nodes[0].value === "" || buildPlan(model).nodes[1].value === "Ada", true);
  assert.equal(JSON.stringify(buildPlan(model)).includes("120px"), false);
});

test("applyPlan paints the plan value onto placeholders", () => {
  const plan = buildPlan(model);
  const doc = {
    querySelectorAll() {
      return [{ textContent: "[input]" }, { textContent: "[input]" }];
    },
    createElement() {
      const input = { dataset: {} };
      return input;
    },
  };
  const marks = [{ textContent: "[input]" }, { textContent: "[input]" }];
  doc.querySelectorAll = () => marks;
  marks.forEach((mark) => {
    mark.replaceWith = (input) => {
      mark.replaced = input;
    };
  });
  const result = applyPlan(doc, editValue(plan, 1, "Bea"));
  assert.equal(result.applied, true);
  assert.equal(marks[0].replaced.value, "");
  assert.equal(marks[1].replaced.value, "Bea");
  assert.equal(marks[1].replaced.defaultValue, "Bea");
  assert.equal(marks[1].replaced.dataset.modelNode, plan.nodes[1].id);
  assert.equal(marks[0].replaced.type, undefined);
  assert.equal(marks[0].replaced.disabled, undefined);
});
