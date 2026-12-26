import assert from "node:assert/strict";
import { test } from "node:test";
import { fontOf, gtkFontsActions } from "./gtk-fonts.mjs";

const shown = (text, fonts) => {
  const found = { slots: {}, numbers: {}, children: [] };
  const answer = gtkFontsActions.pickedFont(found, text, { rule: { pickedFont: "fonts" }, given: { fonts } });
  const rows = found.children.map(({ children: [name] }) => name);
  return answer === false ? false : { ...found, children: rows };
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

test("each name of the list stands in its own font", () => {
  const found = { slots: {}, numbers: {}, children: [] };
  const fonts = ["Adwaita Sans Regular", "Adwaita Sans SemiBold", "Adwaita Sans Thin Italic", "Adwaita Sans Extra-Black"];
  gtkFontsActions.pickedFont(found, "Adwaita Sans", { rule: { pickedFont: "fonts" }, given: { fonts } });
  const styles = found.children.map(({ declares }) => declares.slice(1).map(([, value]) => value));
  assert.deepEqual(styles, [[400], [600], [100, "italic"], [1000]]);
  assert.ok(found.children.every(({ declares }) => declares[0][1] === "Adwaita Sans"));
});

test("NEL belongs to the family while a BOM or nonbreaking space separates words", () => {
  const fonts = ["Gothic Heavy"];
  const name = "Gothic\u0085Heavy\u00850";
  assert.deepEqual(fontOf(name), { family: name, style: "", size: undefined });
  assert.equal(shown(name, fonts), false);
  for (const space of ["\ufeff", "\u00a0"]) {
    const separated = ["", "Gothic", "Heavy", "0", ""].join(space);
    assert.deepEqual(fontOf(separated), { family: "Gothic", style: "Heavy", size: 0 });
    assert.deepEqual(shown(separated, fonts), { slots: { size: ["0"] }, numbers: { chosen: 0, "every-font": 1, size: 0 }, children: fonts });
  }
});
