import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const location = { file: "Main.kt", line: 1, column: 1, start: 0, end: 1 };
const [RED, BLUE] = [[255, 0, 0, 255], [0, 0, 255, 255]];
const call = (type, content, facts = {}) => ({
  type,
  arguments: { content },
  facts: Object.entries(facts).map(([path, value]) => ({ platform: "Compose", path, value, from: { syntax: "inline", text: path, location } })),
});
const icon = { type: "Icon", arguments: { imageVector: "Icons.Filled.Home" } };
const text = { type: "Text", arguments: { text: "One" } };
const TEXT_STYLE = "androidx.compose.ui.text.TextStyle.color";
const CONTENT = "androidx.compose.material3.ContentColorKt.LocalContentColor";

/** The color that each icon and text of a tree has, by its class. */
function colors(root) {
  const found = {};
  const visit = ({ tag, style = [], children = [] }, around) => {
    const color = style.findLast(({ property }) => property === "color")?.value.value ?? around;
    if (tag === "Icon" || tag === "Text") found[tag] = color;
    children.forEach((child) => visit(child, color));
  };
  visit(controlTree({ platform: "compose", ...root, location }, convertElement));
  return found;
}

test("the color of a provided text style is for the texts and not for the icons", () => {
  assert.deepEqual(colors(call("ProvideTextStyle", [icon, text], { [TEXT_STYLE]: RED })), { Icon: undefined, Text: "#ff0000ff" });
  assert.deepEqual(colors(call("ProvideTextStyle", [icon, "One"], { [TEXT_STYLE]: RED })), { Icon: undefined, Text: "#ff0000ff" });
  assert.deepEqual(colors(call("ProvideTextStyle", [{ type: "Button", arguments: { content: [icon, text] } }], { [TEXT_STYLE]: RED })), { Icon: undefined, Text: "#ff0000ff" });
});

test("a provided content color is for both, and a text style inside or around it wins for the texts", () => {
  assert.deepEqual(colors(call("CompositionLocalProvider", [icon, text], { [CONTENT]: BLUE })), { Icon: "#0000ffff", Text: "#0000ffff" });
  const both = { Icon: "#0000ffff", Text: "#ff0000ff" };
  assert.deepEqual(colors(call("CompositionLocalProvider", [call("ProvideTextStyle", [icon, text], { [TEXT_STYLE]: RED })], { [CONTENT]: BLUE })), both);
  assert.deepEqual(colors(call("ProvideTextStyle", [call("CompositionLocalProvider", [icon, text], { [CONTENT]: BLUE })], { [TEXT_STYLE]: RED })), both);
});

test("a text keeps its own color, and a theme starts with a text style of its own", () => {
  const own = { ...text, facts: call("Text", [], { [TEXT_STYLE]: BLUE }).facts };
  assert.deepEqual(colors(call("ProvideTextStyle", [own], { [TEXT_STYLE]: RED })), { Text: "#0000ffff" });
  assert.deepEqual(colors(call("ProvideTextStyle", [{ type: "MaterialTheme", arguments: { content: [text] } }], { [TEXT_STYLE]: RED })), { Text: undefined });
});
