import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { shadeOf, tintAt } from "./app-tint.mjs";
import { controlTree } from "./controls.mjs";
import { colorIn } from "./look-colors.mjs";

const read = (path) => JSON.parse(readFileSync(new URL(`../../${path}`, import.meta.url), "utf8"));
const location = { file: "app", line: 1, column: 1 };
const view = (name, given = {}, tint) => ({ type: `SwiftUI.${name}`, arguments: given, ...(tint === undefined ? {} : { modifiers: [{ name: "tint", arguments: { _: tint } }] }) });
const GREEN = "#2e7d32";
const both = (value) => ({ light: value, dark: value });

/** The controls of an iOS view, by kind. */
function controlsOf(root) {
  const found = {};
  const visit = (node) => {
    if (node.control) (found[node.control.kind] ??= []).push(node.control);
    (node.children ?? []).forEach(visit);
  };
  visit(controlTree({ platform: "ios", ...root, location }, () => ({})));
  return found;
}

test("the tint of a view reaches the controls inside it, and the nearest one wins", () => {
  const slider = view("Slider", { value: 0.3 });
  const { slider: sliders } = controlsOf(view("VStack", { content: [slider, view("VStack", { content: [slider] }, "#ff0000"), view("VStack", { content: [slider] }, null)] }, GREEN));
  assert.deepEqual(sliders.map(({ colors }) => colors?.tint), [both(GREEN), both("#ff0000"), undefined]);
});

test("a tint around an accent color wins over it, and one inside it does too", () => {
  const accent = (content, value) => ({ ...view("VStack", { content }), modifiers: [{ name: "accentColor", arguments: { _: value } }] });
  const slider = view("Slider", { value: 0.3 });
  const { slider: sliders } = controlsOf(view("VStack", { content: [view("VStack", { content: [accent([slider], "#ff0000")] }, GREEN), accent([view("VStack", { content: [slider] }, GREEN)], "#ff0000"), accent([slider], "#ff0000")] }));
  assert.deepEqual(sliders.map(({ colors }) => colors?.tint), [both(GREEN), both(GREEN), both("#ff0000")]);
});

test("a control has only the colors that its look draws it with", () => {
  const { switch: [toggle] } = controlsOf(view("VStack", { content: [view("Toggle", { isOn: true, label: ["Label"] })] }, GREEN));
  assert.deepEqual(toggle.colors, { switchTrackOn: both(GREEN), switchTrackOnInactive: both(GREEN) });
});

test("a tint of UIKit leaves a switch and a ring alone", () => {
  const { colors: uikit } = tintAt("ios", { arguments: { tintColor: GREEN } });
  const { colors: swiftui } = tintAt("ios", { arguments: { tint: GREEN } });
  assert.deepEqual(Object.keys(swiftui).filter((name) => !uikit[name]).sort(), ["borderedAccentFill", "destructiveFill", "gaugeMark", "ringTick", "switchTrackOn", "switchTrackOnInactive"]);
});

test("the shades of a tint are those that UIKit draws, to 3 of 255", () => {
  const { says, shades: always } = read("rules/input/app-tint.v1.json").platforms.ios;
  const shades = [...always, ...says.flatMap((one) => one.shades ?? [])];
  const { cases } = read("rules/controls/measured/uikit-tints.v1.json");
  const bytes = (value) => value.slice(1).match(/../g).map((part) => parseInt(part, 16));
  let compared = 0;
  for (const [tint, seen] of Object.entries(cases))
    for (const { tokens, ...of } of shades)
      for (const token of tokens.filter((name) => seen[name]))
        for (const scheme of ["light", "dark"]) {
          const [made, drawn] = [shadeOf(of[scheme], tint), seen[token][scheme]].map(bytes);
          assert.equal(made.length, drawn.length, `${token} of ${tint}`);
          assert.ok(made.every((value, at) => Math.abs(value - drawn[at]) <= 3), `${token} of ${tint} in ${scheme}: ${made} for ${drawn}`);
          compared += 1;
        }
  assert.ok(compared > 200);
});

test("every color of the rules is one of the look", () => {
  const { says, tokens, shades } = read("rules/input/app-tint.v1.json").platforms.ios;
  for (const name of [...tokens, ...says.flatMap((one) => one.tokens ?? []), ...[...shades, ...says.flatMap((one) => one.shades ?? [])].flatMap((one) => one.tokens)]) assert.ok(colorIn("uikit", name, "light"), name);
});
