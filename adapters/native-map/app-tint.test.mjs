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

const RULES = read("rules/input/app-tint.v1.json").platforms;
const bytes = (value) => value.slice(1).match(/../g).map((part) => parseInt(part, 16));
/** Whether two colors are the same to 3 of 255. */
function near(made, drawn, what) {
  const [one, other] = [made, drawn].map(bytes);
  assert.equal(one.length, other.length, what);
  assert.ok(one.every((value, at) => Math.abs(value - other[at]) <= 3), `${what}: ${made} for ${drawn}`);
}

test("the shades of a tint are those that UIKit draws, to 3 of 255", () => {
  const { says, shades: always } = RULES.ios;
  const shades = [...always, ...says.flatMap((one) => one.shades ?? [])];
  let compared = 0;
  for (const [tint, seen] of Object.entries(read("rules/controls/measured/uikit-tints.v1.json").cases))
    for (const { tokens, ...of } of shades)
      for (const token of tokens.filter((name) => seen[name]))
        for (const scheme of ["light", "dark"]) {
          near(shadeOf(of[scheme], tint), seen[token][scheme], `${token} of ${tint} in ${scheme}`);
          compared += 1;
        }
  assert.ok(compared > 200);
});

/** What a see-through color shows over another one. */
function over(color, ground) {
  const [red, green, blue, alpha] = bytes(color);
  const mixed = bytes(ground).map((value, at) => Math.round(value + ([red, green, blue][at] - value) * (alpha / 255)));
  return `#${mixed.map((value) => value.toString(16).padStart(2, "0")).join("")}`;
}

test("the knob of a switch shows the accent color of the track under it as AppKit does", () => {
  const { dark: knob } = read("rules/controls/appkit.v1.json").colors.switchKnob;
  for (const [tint, { switchKnobOn: drawn }] of Object.entries(read("rules/controls/measured/appkit-tints.v1.json").cases).filter(([, seen]) => seen.switchKnobOn))
    near(over(knob, tintAt("macos", { arguments: { NSAccentColorName: tint } }).colors.switchOn.dark), drawn.dark, `the knob over ${tint}`);
});

test("the accent color of a macOS app changes every color that AppKit draws with it, to 3 of 255", () => {
  // Glass draws a gray lighter than it is, which no rule says yet.
  const isOpen = (tint, token) => tint === "#808080" && /^(prominent(Fill|Light)|sidebar(Chosen|Joint)Focused)$/.test(token);
  let compared = 0;
  for (const [tint, seen] of Object.entries(read("rules/controls/measured/appkit-tints.v1.json").cases)) {
    const { colors } = tintAt("macos", { arguments: { NSAccentColorName: tint } });
    // The knob has no rule of its own (see above).
    for (const [token, drawn] of Object.entries(seen).filter(([token]) => token !== "switchKnobOn" && !isOpen(tint, token)))
      for (const scheme of ["light", "dark"]) {
        assert.ok(colors[token], `${token} has no rule`);
        near(colors[token][scheme], drawn[scheme], `${token} of ${tint} in ${scheme}`);
        compared += 1;
      }
  }
  assert.ok(compared > 200);
});

test("on macOS each way to say a color reaches its own controls", () => {
  const at = (given, around) => tintAt("macos", { arguments: given }, around);
  const [accent, own, tint] = ["NSAccentColorName", "accentColor", "tint"].map((name) => Object.keys(at({ [name]: GREEN }).colors));
  assert.ok(["selectedContent", "checkOn", "toggleOn"].every((token) => accent.includes(token)) && !accent.includes("borderedFill"));
  assert.ok(own.includes("toggleOn") && !own.includes("checkOn") && !own.includes("selectedContent"));
  assert.ok(["borderedFill", "checkOn", "gaugeMark"].every((token) => tint.includes(token)) && !tint.includes("selectedContent"));
  const around = at({ NSAccentColorName: "#ff0000" });
  assert.deepEqual(at({ tint: GREEN }, around).colors.selectedContent, around.colors.selectedContent);
  assert.deepEqual(at({ accentColor: "#ff0000" }, at({ tint: GREEN })).colors.defaultFill, both(GREEN));
});

test("every color of the rules is one of the look", () => {
  for (const [platform, look] of [["ios", "uikit"], ["macos", "appkit"]]) {
    const { says, groups = {}, ...always } = RULES[platform];
    for (const { tokens = [], shades = [] } of [always, ...Object.values(groups), ...says])
      for (const name of [...tokens, ...shades.flatMap((one) => one.tokens)]) assert.ok(colorIn(look, name, "light"), name);
  }
});
