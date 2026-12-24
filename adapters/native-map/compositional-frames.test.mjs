import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { framesOf } from "./compositional-frames.mjs";

const { view, cases } = JSON.parse(readFileSync(new URL("../../fixtures/native-layouts/appkit-compositional.json", import.meta.url), "utf8"));

/** Every view of the layout as a row of the fixture. */
function rowsOf({ sections, headers }) {
  const rows = [];
  const put = (kind, section, item, { frame, z = 0 }) => rows.push([kind, section, item, frame.x, frame.y, frame.width, frame.height, z]);
  sections.forEach(({ items, headers: own }, section) => {
    items.forEach((one, item) => {
      put("item", section, item, one);
      for (const badge of one.badges) put(badge.kind, section, item, badge);
    });
    for (const one of own) put(one.kind, section, 0, one);
  });
  for (const one of headers) put(one.kind, 0, 0, one);
  return rows;
}

const sorted = (rows) => rows.map((row) => row.join(" ")).sort();

for (const [name, { layout, items, frames }] of Object.entries(cases))
  test(`the layout ${name} has the frames that AppKit gives it`, () => assert.deepEqual(sorted(rowsOf(framesOf(layout, items, view))), sorted(frames)));

test("a layout says what it lacks", () => {
  const { layout } = structuredClone(cases["h-repeat"]);
  layout.arguments.section.arguments.group.arguments.layoutSize.arguments.heightDimension.type = "AppKit.NSCollectionLayoutDimension.estimated";
  assert.throws(() => framesOf(layout, [1], view), /asks each view for its own size/);
});
