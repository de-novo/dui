// The lines of a text field, the places in a `Stepper` and the builders that replace arguments.
import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const convert = () => ({ style: [], unresolvedStyle: [] });
const tree = (type, args) => controlTree({ platform: "flutter", type, arguments: args, location }, convert);
const open = (node) => [...(node.unresolvedStyle ?? []).map(({ reason }) => reason), ...(node.children ?? []).flatMap(open)];
const linesOf = (args) => tree("material.TextField", args).control.numbers ?? {};

test("a text field is one line tall, unless the app says more or lets it grow", () => {
  assert.deepEqual(linesOf({}), {});
  assert.deepEqual(linesOf({ maxLines: 1 }), {});
  assert.deepEqual(linesOf({ maxLines: 3 }), { lines: 3, "most-lines": 3, "hint-lines": 3 });
  assert.deepEqual(linesOf({ minLines: 2, maxLines: 4 }), { lines: 2, "most-lines": 4, "hint-lines": 4 });
  // `null` is the app's word for "as many as the text needs", which is not the same as no word.
  assert.deepEqual(linesOf({ maxLines: null }), { "most-lines": 0, "hint-lines": 0 });
  assert.match(open(tree("material.TextField", { maxLines: "many" }))[0], /maxLines/);
});

test("a field with an empty text shows its placeholder, and its label rests in it", () => {
  const slots = (text) => Object.keys(tree("material.TextField", { controller: { type: "widgets.TextEditingController", arguments: { text } }, decoration: { type: "material.InputDecoration", arguments: { hintText: "Hint" } } }).control.slots);
  assert.deepEqual(slots(""), ["placeholder"]);
  assert.deepEqual(slots(" "), ["placeholder", "text"]);
});

const step = (title, more = {}) => ({ type: "material.Step", arguments: { title, content: `${title} content`, ...more } });
const stepper = (args) => tree("material.Stepper", { steps: [step("A", { isActive: true }), step("B"), step("C")], ...args });
const stepsOf = (node) => node.children.filter(({ control }) => control?.kind === "step").map(({ control }) => control.numbers);

test("a step learns its place from the list, and only the current one is open", () => {
  assert.deepEqual(stepsOf(stepper({ currentStep: 1, onStepContinue: true })), [
    { "first-step": 1 },
    { "after-active": 1, open: 1, "can-continue": 1 },
    { "last-step": 1 },
  ]);
  assert.deepEqual(stepsOf(stepper({})).map((numbers) => numbers.open), [1, undefined, undefined]);
});

test("the current step is not active for being current", () => {
  const states = stepper({ currentStep: 1 }).children.map(({ control }) => control?.state ?? []);
  assert.deepEqual(states.slice(0, 2), [["selected"], []]);
});

test("in a stepper that lies, the open content belongs to the list", () => {
  const lying = stepper({ type: "StepperType.horizontal", currentStep: 2 });
  assert.equal(lying.control.numbers.lying, 1);
  assert.ok(stepsOf(lying).every((numbers) => numbers.lying === 1 && !numbers.open));
  assert.match(JSON.stringify(lying), /C content/);
  assert.doesNotMatch(JSON.stringify(lying), /A content/);
});

test("steps that are not known stay open", () => {
  assert.match(open(tree("material.Stepper", { steps: "stepsOfTheApp()" }))[0], /steps/);
  assert.match(open(tree("material.Stepper", { steps: [step("A")], currentStep: "_index" }))[0], /steps/);
});

test("a builder's own result replaces the arguments that it makes useless", () => {
  const decorated = { type: "material.InputDecoration", arguments: { labelText: "Built" } };
  const text = (args) => JSON.stringify(tree("material.DropdownMenu", { label: "Usual", ...args }));
  assert.match(text({}), /Usual/);
  assert.match(text({ decorationBuilder: decorated }), /Built/);
  assert.doesNotMatch(text({ decorationBuilder: decorated }), /Usual/);
  // Without its result the builder is reported, and nothing is dropped for it.
  const unknown = tree("material.DropdownMenu", { label: "Usual", decorationBuilder: "_decorate" });
  assert.match(open(unknown)[0], /decorationBuilder/);
  assert.match(JSON.stringify(unknown), /Usual/);
});
