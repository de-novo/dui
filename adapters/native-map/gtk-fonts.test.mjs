import assert from "node:assert/strict";
import { test } from "node:test";
import { fontOf, gtkFontsActions } from "./gtk-fonts.mjs";

const shown = (text, fonts) => {
  const found = { slots: {}, numbers: {}, children: [] };
  const answer = gtkFontsActions.pickedFont(found, text, { rule: { pickedFont: "fonts" }, given: { fonts } });
  return answer === false ? false : found;
};

test("a font is its families, the words for its style and its size", () => {
  assert.deepEqual(fontOf("Adwaita Sans 11"), { family: "Adwaita Sans", style: "", size: 11 });
  assert.deepEqual(fontOf("Adwaita Sans Semi-Bold Italic 10.5"), { family: "Adwaita Sans", style: "Semi-Bold Italic", size: 10.5 });
  assert.deepEqual(fontOf("Black"), { family: "Black", style: "", size: undefined });
  assert.equal(fontOf("Sans 12px"), undefined);
});

test("the list begins at the chosen font", () => {
  const fonts = ["Adwaita Mono Bold", "Adwaita Sans Regular", "Adwaita Sans SemiBold"];
  assert.deepEqual(shown("Adwaita Sans 11", fonts), { slots: { size: ["11"] }, numbers: { chosen: 0, "every-font": 1, size: 11 }, children: fonts.slice(1) });
  assert.deepEqual(shown("Adwaita Sans Semi-Bold", fonts), { slots: {}, numbers: { chosen: 0, "every-font": 1 }, children: fonts.slice(2) });
});

test("without the fonts of the machine only the size is known", () => {
  assert.deepEqual(shown("Adwaita Sans 11"), { slots: { size: ["11"] }, numbers: { size: 11 }, children: [] });
  assert.equal(shown("Cantarell 11", ["Adwaita Sans Regular"]), false);
});
