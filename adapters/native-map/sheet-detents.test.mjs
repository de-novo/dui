import assert from "node:assert/strict";
import test from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";
import { sheetNumbers } from "./sheet-detents.mjs";

const fractions = { large: 1, medium: 0.56 };
const detent = (name, amount) => ({ type: `SwiftUI.PresentationDetent.${name}(_:)`, arguments: { _: amount } });
const numbers = (detents, given) => sheetNumbers(detents, { fractions, ...given });

test("a sheet opens at its smallest detent, or at the chosen one", () => {
  assert.deepEqual(numbers(["large", "SwiftUI.PresentationDetent.medium"]), { fraction: 0.56 });
  assert.deepEqual(numbers([detent("height", 300), detent("height", 200), "large"]), { height: 200 });
  assert.deepEqual(numbers(["medium", "large"], { chosen: "large" }), {});
  assert.deepEqual(numbers([{ type: "UIKit.UISheetPresentationController.Detent.medium()" }]), { fraction: 0.56 });
});

test("detents that need the screen or the app stay unread", () => {
  assert.equal(numbers([detent("height", 300), "medium"]), undefined);
  assert.equal(numbers([{ type: "SwiftUI.PresentationDetent.custom(_:)", arguments: { _: "Bar" } }]), undefined);
  assert.equal(numbers([]), undefined);
});

test("the page behind stays bright up to the detent that the app names", () => {
  const through = (one) => ({ type: "SwiftUI.PresentationBackgroundInteraction.enabled(upThrough:)", arguments: { upThrough: one } });
  assert.deepEqual(numbers(["medium"], { bright: "enabled" }), { fraction: 0.56, undimmed: 1 });
  assert.deepEqual(numbers(["medium"], { bright: through("medium") }), { fraction: 0.56, undimmed: 1 });
  assert.deepEqual(numbers(["large"], { bright: "medium" }), {});
  assert.deepEqual(numbers(["medium"], { bright: "disabled" }), { fraction: 0.56 });
});

const said = (name, args) => ({ name, arguments: args });
const sheetOf = (...modifiers) => {
  const content = { type: "SwiftUICore.Text", arguments: { _: "In" }, modifiers };
  const page = { type: "SwiftUICore.Text", arguments: { _: "Page" }, modifiers: [said("sheet", { isPresented: true, content })] };
  return convertWidget("ios", page).content.at(-1).content[0];
};

test("what the content of a sheet says about it reaches the sheet", () => {
  assert.equal(sheetOf().control.numbers, undefined);
  const sheet = sheetOf(
    said("presentationDetents", { _: ["medium", "large"] }),
    said("presentationDragIndicator", { _: "visible" }),
    said("presentationCornerRadius", { _: 20 }),
    said("presentationBackgroundInteraction", { _: "enabled" }),
    said("presentationBackground", { _: "#0000ff" }),
  );
  assert.deepEqual(sheet.control.numbers, { fraction: 0.56, undimmed: 1, grabber: 1, corner: 20 });
  assert.equal(sheet.slots.background[0].style.background, "#0000ff");
  assert.equal(sheet.open, undefined);
});

test("the page of a UIKit sheet covers it", () => {
  const { control } = convertWidget("ios", { type: "UIKit.UISheetPresentationController", arguments: { detents: ["medium"], prefersGrabberVisible: true, preferredCornerRadius: 10 } });
  assert.deepEqual(control.numbers, { full: 1, fraction: 0.56, grabber: 1, corner: 10 });
});
