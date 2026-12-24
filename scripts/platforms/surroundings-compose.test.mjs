// Compose inputs whose meaning comes from the screen, the parent or the app's own code.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "./surroundings-proofs.mjs";

const compose = "androidx.compose.";
const convert = (facts, around = []) => convertCase({ platform: "Compose", facts, around });
const styleOf = (results, on) => Object.fromEntries(results.find((result) => result.on === on)?.style ?? []);
const reason = (results) => results.flatMap(({ open = [] }) => open)[0];
const dp = (value) => ({ value, unit: "dp" });
const layout = `${compose}ui.layout.LayoutCoordinates.size`;

test("the cells of a lazy grid follow the room that its padding leaves", () => {
  const cells = (api, args, width) =>
    styleOf(
      convert(
        [[`${compose}foundation.lazy.grid.LazyGridDslKt.LazyVerticalGrid`, { columns: { value: { api: `${compose}foundation.lazy.grid.GridCells.${api}`, args } }, "contentPadding.start": dp(20), "horizontalArrangement.space": dp(10) }]],
        [[`${compose}ui.unit.Constraints.maxWidth`, width]],
      ),
    ).gridTemplateColumns?.tracks;
  assert.equal(cells("Adaptive", { minSize: dp(100) }, 340).length, 3);
  assert.equal(cells("Adaptive", { minSize: dp(100) }, 339).length, 2);
  assert.equal(cells("Adaptive", { minSize: dp(100) }, 60).length, 1);
  // One cell of a fixed size that does not fit is as wide as the room.
  assert.deepEqual(cells("FixedSize", { size: dp(100) }, 80), [dp(60)]);
});

test("the insets of a component keep only its edges, and the start follows the text", () => {
  const rail = (direction) =>
    styleOf(
      convert(
        [[`${compose}foundation.layout.WindowInsetsPaddingKt.windowInsetsPadding`, { api: `${compose}material3.NavigationRailDefaults.windowInsets` }, { direction }]],
        [
          [`${compose}foundation.layout.WindowInsets.Companion.systemBars`, { top: dp(24), bottom: dp(48) }],
          [`${compose}foundation.layout.WindowInsets.Companion.displayCutout`, { left: dp(30), right: dp(12), top: dp(32) }],
          [`${compose}ui.platform.CompositionLocalsKt.LocalLayoutDirection`, direction],
        ],
      ),
    );
  assert.deepEqual([rail("ltr").paddingStart?.value, rail("rtl").paddingStart?.value], [30, 12]);
  assert.deepEqual([rail("ltr").paddingTop.value, rail("ltr").paddingBottom.value, rail("ltr").paddingEnd], [32, 48, undefined]);
});

test("a popup outside the screen moves back onto it, unless the app allows it to leave", () => {
  const place = [`${compose}ui.window.PopupPositionProvider.calculatePosition`, { result: { x: 300, y: -20 } }];
  const around = [[`${compose}ui.platform.WindowInfo.containerSize`, { width: 400, height: 800 }], [layout, { width: 160, height: 120 }, { on: "popup" }]];
  const moved = (results) => Object.values(styleOf(results).transform.operations[0].translate).map(({ value }) => value);
  assert.deepEqual(moved(convert([place], around)), [240, 0]);
  assert.deepEqual(moved(convert([place, [`${compose}ui.window.PopupProperties.clippingEnabled`, false]])), [300, -20]);
  assert.match(reason(convert([place])), /containerSize/);
  assert.match(reason(convert([[place[0], { class: "Mine" }]])), /is code of the app/);
});

test("a device without blur behind windows draws none", () => {
  const blur = (isOn) => convert([[`${compose}ui.window.DialogProperties.backgroundBlurRadius`, 20, { unit: "dp" }]], [["android.view.WindowManager.isCrossWindowBlurEnabled", isOn]]);
  assert.equal(styleOf(blur(true), "window").backdropBlur.value, 11.547);
  assert.deepEqual(blur(false), []);
});

test("a relative bias turns with the text and an absolute one does not", () => {
  const x = (api, direction) => {
    const facts = [[`${compose}ui.${api}.align`, { horizontalBias: { value: -1 }, verticalBias: { value: 0 } }, { direction }]];
    const around = [[layout, { width: 300, height: 200 }, { on: "space" }], [layout, { width: 100, height: 40 }, { on: "content" }]];
    return styleOf(convert(facts, around), "content").transform?.operations[0].translate.x.value;
  };
  assert.deepEqual([x("BiasAlignment", "ltr"), x("BiasAlignment", "rtl"), x("BiasAbsoluteAlignment", "rtl")], [0, 200, 0]);
});
