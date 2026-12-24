// The defaults of Compose Material that calculate a size or a color.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "./surroundings-proofs.mjs";

const m3 = "androidx.compose.material3.";
const convert = (facts, around = []) => convertCase({ platform: "Compose", facts: facts.map(([path, ...rest]) => [m3 + path, ...rest]), around });
const styleOf = (results, on) => Object.fromEntries(results.find((result) => result.on === on)?.style ?? []);
const reason = (results) => results.flatMap(({ open = [] }) => open)[0];
const dp = (value) => ({ value, unit: "dp" });
const focus = ["androidx.compose.foundation.interaction.FocusInteraction.Focus", true];

test("a chip keeps less room beside an avatar or its text than beside an icon", () => {
  const ends = (given) => {
    const { paddingStart, paddingEnd } = styleOf(convert([["InputChipDefaults.contentPadding", given, { direction: "ltr" }]]));
    return [paddingStart.value, paddingEnd.value];
  };
  assert.deepEqual([ends({}), ends({ hasLeadingIcon: true }), ends({ hasAvatar: true, hasLeadingIcon: true, hasTrailingIcon: true })], [[4, 4], [8, 4], [4, 8]]);
});

test("an adaptive search bar follows the room between the buttons", () => {
  const room = "androidx.compose.foundation.layout.BoxWithConstraintsScope.maxWidth";
  const width = (given, value) => styleOf(convert([["SearchBarWidth.Companion.adaptive", given]], [[room, value, { unit: "dp" }]])).width.value;
  assert.deepEqual([200, 312, 500, 624, 900].map((value) => width({}, value)), [200, 312, 312, 312, 450]);
  assert.equal(width({ maxWidth: dp(400) }, 900), 400);
  assert.match(reason(convert([["SearchBarWidth.Companion.adaptive", {}]])), /maxWidth/);
});

test("the least size to touch is 48dp unless the app says another one", () => {
  const size = "InteractiveComponentSizeKt.";
  const least = (facts, around) => styleOf(convert([[`${size}minimumInteractiveComponentSize`, true], ...facts], around)).minInteractiveSize?.value;
  assert.equal(least([]), 48);
  assert.equal(least([], [[`${m3}${size}LocalMinimumInteractiveComponentSize`, 40, { unit: "dp" }]]), 40);
  assert.equal(least([[`${size}LocalMinimumInteractiveComponentEnforcement`, false]]), undefined);
});

test("the line under a field has the color and the thickness of its state", () => {
  const colors = Object.entries({ primary: [103, 80, 164, 255], onSurfaceVariant: [73, 69, 79, 255], onSurface: [29, 27, 32, 255], error: [179, 38, 30, 255] }).map(([role, color]) => [`${m3}ColorScheme.${role}`, color]);
  const line = (given, isFocused) => styleOf(convert([["TextFieldDefaults.indicatorLine", given]], [...colors, [focus[0], isFocused]])).boxShadow?.value;
  assert.equal(line({}, false), "inset 0px -1px 0px 0px #49454fff");
  assert.equal(line({}, true), "inset 0px -2px 0px 0px #6750a4ff");
  assert.equal(line({ isError: true, focused: dp(3) }, true), "inset 0px -3px 0px 0px #b3261eff");
  assert.equal(line({ enabled: false }, true), "inset 0px -1px 0px 0px #1d1b2061");
  assert.match(reason(convert([["TextFieldDefaults.indicatorLine", {}]], [focus])), /primary color/);
});

test("the focus is a tenth of the color of the content over the element", () => {
  const layer = (isFocused) => styleOf(convert([["RippleDefaults.ThemeConfiguration", true]], [[focus[0], isFocused], [`${m3}ContentColorKt.LocalContentColor`, [255, 255, 255, 255]]]), "stateLayer").background?.value;
  assert.deepEqual([layer(true), layer(false)], ["#ffffff1a", undefined]);
});
