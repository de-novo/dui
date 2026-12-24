import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "a.swift", line: 1, column: 1 };
const picture = (width) => ({ type: "SwiftUICore.Image", arguments: { _: "mark", ...(width ? { size: { width, height: 20 } } : {}) } });
const link = (preview, given = { isPresented: true }) =>
  controlTree({ platform: "ios", location, type: "SwiftUI.ShareLink", arguments: { item: "Hello", ...given, preview: { type: "SwiftUI.SharePreview", arguments: { _: "Title", ...preview } } } }, () => ({ style: [], unresolvedStyle: [] }));
const sheetOf = (node) => node.children.find(({ tag }) => tag === "overlay")?.children[0];
const widthOf = (node) => {
  const sheet = sheetOf(node);
  const card = sheet.children.find(({ id }) => sheet.control.slots.image.includes(id));
  return card.style.find(({ property }) => property === "width").value;
};

test("an icon stands small on the card until it is as wide as the card", () => {
  assert.deepEqual([63, 64].map((width) => widthOf(link({ icon: picture(width) })).value), [32, 100]);
  assert.equal(widthOf(link({ image: picture(), icon: picture(20) })).unit, "percent");
});

test("the sheet shows only while it is open, and a card without a known picture is reported", () => {
  assert.equal(sheetOf(link({ image: picture() }, {})), undefined);
  for (const preview of [{}, { icon: picture() }]) {
    const node = link(preview);
    assert.equal(sheetOf(node), undefined);
    assert.match(node.unresolvedStyle[0].reason, /preview/);
  }
});
