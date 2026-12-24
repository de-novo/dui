// The blocks of a Compose `Style` that hold in one state of the element.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "./surroundings-proofs.mjs";

const style = "androidx.compose.foundation.style.";
const background = (value) => ({ path: `${style}AppearanceScope.background`, value });
const [red, green, blue] = [background([255, 0, 0, 255]), background([0, 255, 0, 255]), background([0, 0, 255, 255])];
const own = ({ path, value }) => [path, value];
const block = (name, facts, more) => [`${style}StyleStateKt.${name}`, { facts, ...more }];
const byKey = (key, more) => [`${style}StyleStateScope.state`, { key, facts: [red], ...more }];
const state = (name, value) => [`${style}StyleState.${name}`, value];
const toggle = (name) => `androidx.compose.ui.state.ToggleableState.${name}`;

/** The color that the element ends with, and the reasons of what stays open. */
function shown(facts, around = []) {
  const [{ style: found, open = [] }] = convertCase({ platform: "Compose", facts, around });
  return { color: found.findLast(([property]) => property === "background")?.[1].value, open };
}
const colorOf = (facts, around) => {
  const { color, open } = shown(facts, around);
  assert.deepEqual(open, []);
  return color;
};
const [RED, GREEN, BLUE] = [red, green, blue].map((fact) => colorOf([own(fact)]));

test("a state block counts only while its state holds", () => {
  const facts = [own(blue), block("pressed", [red])];
  assert.equal(colorOf(facts, [state("isPressed", true)]), RED);
  assert.equal(colorOf(facts, [state("isPressed", false)]), BLUE);
  // The last change of the state decides.
  assert.equal(colorOf(facts, [state("isPressed", true), state("isPressed", false)]), BLUE);
});

test("a state that nothing says is missing and not taken as off", () => {
  const { open } = shown([own(blue), block("pressed", [red])]);
  assert.match(open[0], /do not include androidx\.compose\.foundation\.style\.StyleState\.isPressed$/);
});

test("a state block stands in its place among the other properties", () => {
  const pressed = [state("isPressed", true), state("isHovered", true)];
  assert.equal(colorOf([block("pressed", [red]), own(blue)], pressed), BLUE);
  assert.equal(colorOf([block("pressed", [red]), block("hovered", [green])], pressed), GREEN);
  assert.equal(colorOf([block("hovered", [green]), block("pressed", [red])], pressed), RED);
});

test("a state block in another needs both states", () => {
  const facts = [own(blue), block("selected", [green, { path: `${style}StyleStateKt.pressed`, value: { facts: [red] } }])];
  assert.equal(colorOf(facts, [state("isSelected", true), state("isPressed", true)]), RED);
  assert.equal(colorOf(facts, [state("isSelected", true), state("isPressed", false)]), GREEN);
  // The inner block is not asked while the outer one does not hold.
  assert.equal(colorOf(facts, [state("isSelected", false)]), BLUE);
});

test("the disabled block is the opposite of the enabled state", () => {
  const facts = [own(blue), block("disabled", [red])];
  assert.equal(colorOf(facts, [state("isEnabled", false)]), RED);
  assert.equal(colorOf(facts, [state("isDisabled", true)]), RED);
  assert.equal(colorOf(facts, [state("isEnabled", true)]), BLUE);
});

test("the toggle has three states, and checked is one of them", () => {
  const facts = (name) => [own(blue), block(name, [red])];
  assert.equal(colorOf(facts("triStateToggleIndeterminate"), [state("triStateToggle", toggle("Indeterminate"))]), RED);
  assert.equal(colorOf(facts("triStateToggleOff"), [state("triStateToggle", toggle("On"))]), BLUE);
  assert.equal(colorOf(facts("checked"), [state("triStateToggle", toggle("On"))]), RED);
  assert.equal(colorOf(facts("triStateToggleOn"), [state("isChecked", true)]), RED);
  assert.equal(colorOf(facts("checked"), [state("isChecked", false)]), BLUE);
  // Not checked can be off or in between.
  assert.equal(shown(facts("triStateToggleOff"), [state("isChecked", false)]).open.length, 1);
});

test("a key of the app has the value that the app's interactions give it", () => {
  const playing = (value) => [[`${style}StyleStateKey.processInteraction`, { Playing: value }]];
  assert.equal(colorOf([own(blue), byKey("Playing")], playing(true)), RED);
  assert.equal(colorOf([own(blue), byKey("Playing")], playing(false)), BLUE);
  assert.equal(shown([own(blue), byKey("Playing")]).open.length, 1);
});

test("a block with a condition of the app's own takes the result of it", () => {
  const facts = (active) => [own(blue), byKey(`${style}StyleStateKey.Companion.Toggle`, { active: { result: active } })];
  assert.equal(colorOf(facts(true)), RED);
  assert.equal(colorOf(facts(false)), BLUE);
});

test("a block without the properties that it sets is missing them", () => {
  const { open } = shown([own(blue), [`${style}StyleStateKt.pressed`, {}]], [state("isPressed", true)]);
  assert.match(open[0], /^androidx\.compose\.foundation\.style\.StyleStateKt\.pressed is code of the app/);
});
