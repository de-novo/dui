import { readFileSync } from "node:fs";
import {
  boxScene,
  sceneHtml,
  color,
  decl,
  length,
  baseModel,
  VIEWS,
  TARGET_STAGE,
  REFERENCE_STAGE,
  BASELINE_STAGE,
} from "./fixturelib.js";
import assert from "node:assert/strict";
import { test } from "node:test";
import { fixedContrast, type Json } from "./cells.js";
import { buildStyleCell } from "./generate/style-cell.js";

test("a scene can change its own contrast without changing the next scene", () => {
  const tracks = fixedContrast("tracks");
  assert.ok(tracks);
  tracks.tracks[0].value = 0;
  assert.deepEqual(fixedContrast("tracks")?.tracks, [
    { value: 18, unit: "px" },
    { value: 22, unit: "px" },
  ]);
  assert.equal(fixedContrast("number"), undefined);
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

// The Rust node group and picture sets share the fixture envelope and stage geometry.
test("nested layer fixtures use the picture model and capture stages", () => {
  const read = (dir: string) =>
    JSON.parse(
      readFileSync(new URL(`../fixtures/${dir}/node.layer.json`, import.meta.url), "utf8"),
    );
  const model = read("cells");
  const expected = baseModel({ id: "unused", tag: "div" });
  expected.components[0].root = model.components[0].root;
  assert.deepEqual(model, expected);
  const { views } = read("specs");
  assert.equal(views.length, VIEWS.length);
  for (const [i, view] of views.entries()) {
    assert.deepEqual({ width: view.width, height: view.height }, VIEWS[i]);
    assert.deepEqual(view.targetStage, TARGET_STAGE);
    assert.deepEqual(view.referenceStage, REFERENCE_STAGE);
    assert.deepEqual(view.baselineStage, BASELINE_STAGE);
  }
});

test("motion fixtures share the picture box and its HTML reference", () => {
  const box = boxScene({
    targetText: "",
    child: false,
    targetStyle: [
      decl("width", length(20)),
      decl("height", length(30)),
      decl("background", color("#0000ff")),
    ],
  });
  const read = (dir: string) =>
    JSON.parse(
      readFileSync(
        new URL(`../fixtures/${dir}/motion.easing.linear.json`, import.meta.url),
        "utf8",
      ),
    );
  assert.deepEqual(read("cells").components, baseModel(box).components);
  const target = box.children![0]!;
  const baseline = sceneHtml(box, [], VIEWS[0]);
  target.style = target.style!.filter((item) => item.property !== "width");
  target.style.push(decl("width", length(60)));
  for (const view of read("specs").views) {
    assert.equal(view.baselineHtml, baseline);
    assert.equal(view.referenceHtml, sceneHtml(box, [], view));
  }
});
