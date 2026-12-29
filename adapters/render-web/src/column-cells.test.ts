import assert from "node:assert/strict";
import { test } from "node:test";
import type { Json } from "./cells.js";
import { buildStyleCell } from "./generate/style-cell.js";
import { columnCells } from "./column-cells.js";

const cells = (...ids: string[]) => ids.map((id) => ({ id }));
const ids = (list: { id: string }[]) => list.map((cell) => cell.id);

test("a committed cell that is no longer derived fails unless it is named", () => {
  const derived = cells("style.float=left");
  const committed = ["style.float=left", "style.float=right"];
  assert.throws(() => columnCells(derived, committed, []), /1 cells .*\nstyle\.float=right/s);
  assert.deepEqual(ids(columnCells(derived, committed, ["style.float=right"])), [
    "style.float=left",
  ]);
});

test("naming a cell that did not go is an error", () => {
  const derived = cells("style.float=left");
  assert.throws(
    () => columnCells(derived, ["style.float=left"], ["style.float=left"]),
    /did not go: style\.float=left/,
  );
});

test("committed cells keep their order and a new one follows the one it is derived after", () => {
  const derived = cells("style.a=1", "style.a=new", "style.a=newer", "style.a=2", "style.b=1");
  assert.deepEqual(ids(columnCells(derived, ["style.a=2", "style.a=1", "style.b=1"], [])), [
    "style.a=2",
    "style.a=1",
    "style.a=new",
    "style.a=newer",
    "style.b=1",
  ]);
});

// The reference substitutes the parent's literal. Its baseline must remove
// only the child's declaration, with no earlier declaration left behind.
const structuredCss = {
  filter: "filter: invert(1)",
  transform: "transform: translate(12px, 6px)",
  fillLayers: "background-image: linear-gradient(90deg, #15457b, #12ad92)",
  maskLayers: "mask-image: linear-gradient(90deg, #000000, #00000000)",
  gridAutoRows: "grid-auto-rows: 18px 32px",
  gridAutoColumns: "grid-auto-columns: 22px 46px",
  gridTemplateRows: "grid-template-rows: 14px 38px",
  gridTemplateColumns: "grid-template-columns: 34px 52px",
};

for (const [property, css] of Object.entries(structuredCss)) {
  test(`structured ${property} inheritance has a literal reference and an omission control`, () => {
    const built = buildStyleCell(
      { id: `style.${property}=inherit`, group: "style", property, value: { kind: "inherit" } },
      new Map(),
    );
    assert.ok(built);
    const parent = built.model.components[0].root.children[0];
    const values = (node: Json) =>
      (node.style as Json[]).filter((d) => d.property === property).map((d) => d.value);
    const parentValues = values(parent);
    assert.equal(parentValues.length, 1);
    const list = parentValues[0].tracks ?? parentValues[0].operations ?? parentValues[0].layers;
    assert.ok(Array.isArray(list) && list.length > 0);
    assert.deepEqual(values(parent.children[0]), [{ kind: "keyword", value: "inherit" }]);
    const views = built.spec.views as Json[];
    assert.deepEqual(
      views.map((v) => [v.width, v.height]),
      [
        [390, 844],
        [1440, 920],
      ],
    );
    for (const view of views) {
      assert.equal(view.referenceHtml.split(css).length, 3);
      assert.equal(view.baselineHtml.split(css).length, 2);
      assert.ok(view.assertions.some((a: Json) => a.type === "regionEqual" && a.tolerance === 2));
      assert.ok(
        view.assertions.some(
          (a: Json) => a.type === "regionsDiffer" && a.minDifferentPixels >= 256,
        ),
      );
    }
  });
}

for (const axis of ["row", "column"]) {
  for (const end of ["Start", "End"]) {
    const property = `${axis}DividerInsetCap${end}`;
    test(`${property} percentages have a crossing gap and an isolated endpoint`, () => {
      const built = buildStyleCell(
        {
          id: `style.${property}=length:percent`,
          group: "style",
          property,
          value: { kind: "length", unit: "percent" },
        },
        new Map(),
      );
      assert.ok(built);
      const grid = built.model.components[0].root.children[0];
      const positions = grid.children.map((child: Json) =>
        ["gridRowStart", "gridColumnStart"].map(
          (p) => child.style.find((d: Json) => d.property === p)?.value.value,
        ),
      );
      assert.deepEqual(
        positions,
        axis === "column"
          ? [
              [2, 1],
              [2, 2],
            ]
          : [
              [1, 2],
              [2, 2],
            ],
      );
      const css = `${axis}-rule-inset-cap-${end.toLowerCase()}: 30%; `;
      assert.equal(built.spec.views.length, 2);
      for (const view of built.spec.views as Json[]) {
        assert.ok(view.referenceHtml.includes(css));
        assert.equal(view.referenceHtml.replace(css, ""), view.baselineHtml);
        assert.ok(view.baselineHtml.includes(css.replace("30%", "60%")));
        for (const dimension of ["row", "column"]) {
          assert.ok(view.referenceHtml.includes(`${dimension}-rule-visibility-items: between`));
          assert.ok(view.referenceHtml.includes(`${dimension}-rule-break: intersection`));
        }
        assert.ok(view.assertions.some((a: Json) => a.type === "regionEqual" && a.tolerance === 0));
        assert.ok(
          view.assertions.some(
            (a: Json) =>
              a.type === "regionsDiffer" && a.minDifferentPixels === (axis === "column" ? 24 : 36),
          ),
        );
      }
    });
  }
}
