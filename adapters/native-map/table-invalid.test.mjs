// Exercise the public tree, including slot expansion and source diagnostics.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { controlScreen } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1, start: 0, end: 1 };
const screen = (platform, type, given) => controlScreen({ platform, type, arguments: given, location }, convertElement).node;
const diagnostic = (type, reason) => [{ syntax: "inline", text: type, location, reason }];

test("missing data rows are unresolved, with valid and deliberately empty rows left in order", () => {
  const table = (rows) => screen("flutter", "material.DataTable", { rows });
  const expected = diagnostic("material.DataTable", "The argument rows of material.DataTable is not a known part of the control");
  const row = (args) => ({ type: "material.DataRow", arguments: args });
  const good = row({ cells: ["Ada"], selected: true });
  for (const prefix of [[], [good], [good, row({}), row({ cells: [] })]]) {
    const valid = table(prefix);
    assert.equal(valid.unresolvedStyle, undefined);
    assert.equal(valid.children?.length ?? 0, prefix.length);
    for (const missing of [null, undefined, false, row({ cells: [false] })]) {
      const partial = table([...prefix, missing]);
      assert.deepEqual(partial.children, valid.children);
      assert.deepEqual(partial.unresolvedStyle, expected);
    }
  }
});

test("absent grouped subviews neither take a section position nor hide the following cell", () => {
  const table = (subviews) => screen("ios", "UIKit.UITableView", { style: "grouped", subviews });
  const cell = { type: "UIKit.UITableViewCell", arguments: { text: "A" } };
  for (const subviews of [[null, cell], [cell, null]]) {
    const result = table(subviews);
    assert.deepEqual(result.children, table([cell]).children);
    assert.deepEqual(result.unresolvedStyle, diagnostic("UIKit.UITableView", "What subviews does to UIKit.UITableView is not converted"));
  }
});

test("a list reports absent views and disclosure labels without constructing a row from them", () => {
  const list = (key, items) => screen("ios", "SwiftUI.List", { [key]: items });
  for (const key of ["content", "rowContent"]) {
    for (const bad of [null, { type: "SwiftUI.DisclosureGroup", arguments: { label: null, isExpanded: true } }]) {
      const result = list(key, ["A", bad, "B"]);
      assert.deepEqual(result.children, list(key, ["A", "B"]).children);
      assert.deepEqual(result.unresolvedStyle, diagnostic("SwiftUI.List", "What " + key + " does to SwiftUI.List is not converted"));
    }
  }
});

test("a null separator configuration is distinct from the default list configuration", () => {
  const collection = (options) => screen("ios", "UIKit.UICollectionView", {
    collectionViewLayout: {
      type: "UIKit.UICollectionViewCompositionalLayout.list",
      arguments: { using: { type: "Configuration", arguments: { appearance: "plain", ...options } } },
    },
    subviews: [{ type: "UIKit.UICollectionViewListCell", arguments: { text: "A" } }],
  });
  assert.equal(collection({}).unresolvedStyle, undefined);
  const malformed = collection({ separatorConfiguration: null });
  assert.equal(malformed.children.length, 1);
  assert.deepEqual(malformed.unresolvedStyle, diagnostic("UIKit.UITableView", "What separatorConfiguration does to UIKit.UITableView is not converted"));
});
