import assert from "node:assert/strict";
import { test } from "node:test";
import { accessories, reserves } from "./cell-accessories.mjs";

const SIDES = { leading: ["delete", "outlineDisclosure"], trailing: ["label", "checkmark", "disclosureIndicator", "outlineDisclosure"] };
const n = (type, given = {}) => ({ type: `UIKit.UICellAccessory.${type}`, arguments: given });
const view = (id, placement) => n("customView", { id, configuration: n("CustomViewConfiguration", { placement }) });
const placed = (...items) => {
  const found = { slots: {} };
  if (accessories(found, items, { rule: { accessories: SIDES } }) === false) return undefined;
  const nameOf = (item) => item.arguments.id ?? item.type.split(".").at(-1);
  return Object.fromEntries(Object.entries(found.slots).map(([side, list]) => [side, list.map(nameOf)]));
};
const at = (label, other) => n("Placement.trailing", { at: n("Placement.position", { [label]: n(other) }) });

test("the cell sorts the accessories of the system, whatever order they are listed in", () => {
  assert.deepEqual(placed(n("disclosureIndicator"), n("label"), n("outlineDisclosure"), n("checkmark")), { trailing: ["label", "checkmark", "disclosureIndicator", "outlineDisclosure"] });
});

test("the arrow of an outline stands at the start only in the style of a cell", () => {
  const side = (options) => Object.keys(placed(n("outlineDisclosure", options)))[0];
  const styled = (style) => ({ options: n("OutlineDisclosureOptions", { style }) });
  assert.deepEqual([side({}), side(styled(".automatic")), side(styled(".header")), side(styled(".cell"))], ["trailing", "trailing", "trailing", "leading"]);
});

test("an accessory keeps the room that the application gives it", () => {
  const numbers = (value) => {
    const found = { numbers: {} };
    return reserves(found, value, { rule: { reserves: { standard: 24 } } }) === false ? undefined : found.numbers;
  };
  assert.deepEqual([".standard", ".actual", n("LayoutDimension.custom", { _: 60 }), 40].map(numbers), [{ reserved: 24 }, { "own-width": 1 }, { reserved: 60 }, { reserved: 40 }]);
  assert.deepEqual([n("LayoutDimension.custom", { _: "width" }), n("LayoutDimension.custom", { _: -1 }), ".other"].map(numbers), [undefined, undefined, undefined]);
});

test("views of the application stand beside the content in their own order", () => {
  assert.deepEqual(placed(n("checkmark"), view("a", ".trailing()"), view("b", ".trailing()"), view("c", "leading"), n("delete")), { leading: ["delete", "c"], trailing: ["a", "b", "checkmark"] });
});

test("a view can stand before or after another accessory, or at the end without it", () => {
  const system = [n("checkmark"), n("disclosureIndicator")];
  assert.deepEqual(placed(view("a", at("before", "disclosureIndicator")), ...system).trailing, ["checkmark", "a", "disclosureIndicator"]);
  assert.deepEqual(placed(view("a", at("after", "checkmark")), ...system).trailing, ["checkmark", "a", "disclosureIndicator"]);
  assert.deepEqual(placed(view("a", at("after", "label")), ...system).trailing, ["checkmark", "disclosureIndicator", "a"]);
  assert.deepEqual(placed(view("a", at("before", "label")), ...system).trailing, ["a", "checkmark", "disclosureIndicator"]);
});

test("a place that only the application's code knows stays open", () => {
  assert.equal(placed(view("a", n("Placement.trailing", { at: "closure" }))), undefined);
  assert.equal(placed(view("a", undefined)), undefined);
});
