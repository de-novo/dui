// Values that a view hands down to every view in it.
import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const tree = (platform, widget) => controlTree({ platform, location, ...widget }, () => ({ style: [], unresolvedStyle: [] }));
const node = (type, args = {}, ...modifiers) => ({ type, arguments: args, modifiers: modifiers.map(([name, given]) => ({ name, arguments: given })) });
const text = (words) => node("SwiftUICore.Text", { _: words });
const disabled = (value) => ["disabled", { _: value }];
const environment = (key, value) => ["environment", { _: `\\.${key}`, value }];
const open = (element) => [...(element.unresolvedStyle ?? []).map(({ reason }) => reason), ...(element.children ?? []).flatMap(open)];
const words = (element) => (element.kind === "text" ? [element.parts[0].value] : (element.children ?? []).flatMap(words));
const states = (element, kind) => [...(element.control?.kind === kind ? [element.control.state ?? []] : []), ...(element.children ?? []).flatMap((child) => states(child, kind))];

test("a disabled view disables the controls in it, however deep, and no text", () => {
  const button = node("SwiftUI.Button", { _: "Go" });
  const box = tree("ios", node("SwiftUI.VStack", { content: [text("Mail"), node("SwiftUI.HStack", { content: [button] })] }, disabled(true)));
  assert.deepEqual(states(box, "button"), [["disabled"]]);
  assert.deepEqual(open(box), []);
  const rows = tree("ios", node("SwiftUI.List", { content: [button] }, disabled(true)));
  assert.deepEqual([states(rows, "button"), states(rows, "list-row")], [[["disabled"]], [[]]]);
});

test("disabled(false) undoes nothing, and only the environment enables a control again", () => {
  const button = (...modifiers) => states(tree("ios", node("SwiftUI.VStack", { content: [node("SwiftUI.Button", { _: "Go" }, ...modifiers)] }, disabled(true))), "button");
  assert.deepEqual(button(disabled(false)), [["disabled"]]);
  assert.deepEqual(button(environment("isEnabled", true)), [[]]);
  assert.deepEqual(button(environment("isEnabled", true), disabled(true)), [[]]);
});

test("a value that is not known stays open where it is said", () => {
  const box = (...modifier) => open(tree("ios", node("SwiftUI.VStack", { content: [text("Mail")] }, modifier)));
  assert.match(box(...environment("myTheme", "blue"))[0], /What environment does to SwiftUI.VStack/);
  assert.match(box(...disabled("isBusy"))[0], /What disabled does/);
  const traits = tree("ios", node("UIKit.UIView", { traitCollection: node("UIKit.UITraitCollection", { displayGamut: "P3", activeAppearance: "someday" }) }));
  assert.deepEqual(open(traits).map((reason) => reason.match(/What (\S+)/)[1]), ["traitCollection.displayGamut", "traitCollection.activeAppearance"]);
});

test("a view of UIKit hands its traits down beside its own states", () => {
  const cell = node("UIKit.UITableViewCell", { text: "Sound", configurationState: node("UIKit.UICellConfigurationState", { isDisabled: true, traitCollection: node("UIKit.UITraitCollection", { activeAppearance: ".inactive" }) }) });
  const row = tree("ios", node("UIKit.UITableView", { subviews: [cell] }));
  assert.deepEqual(states(row, "list-row"), [["disabled", "inactive"]]);
  assert.deepEqual(open(row), []);
});

test("a narrow split view shows one column, and stays open when nobody says which", () => {
  const split = (more, inner) => tree("ios", node("SwiftUI.NavigationSplitView", { sidebar: text("Folders"), detail: text("Mail"), ...more }, environment("horizontalSizeClass", inner ?? ".compact")));
  assert.deepEqual(words(split({ preferredCompactColumn: "NavigationSplitViewColumn.detail" })), ["Mail"]);
  assert.deepEqual(words(split({}, ".regular")).sort(), ["Folders", "Mail"]);
  assert.match(open(split({}))[0], /horizontalSizeClass/);
});

test("at compact width a split view does not hide its sidebar beside the one column", () => {
  const split = (width) => tree("ios", node("SwiftUI.NavigationSplitView", { sidebar: text("Folders"), detail: text("Mail"), preferredCompactColumn: "detail", columnVisibility: "detailOnly" }, environment("horizontalSizeClass", width)));
  assert.equal(split(".regular").control.numbers?.hiddenSidebar, 1);
  assert.equal(split(".compact").control?.numbers?.hiddenSidebar, undefined);
});

test("at compact height a bar button has its other picture, in any order of the arguments", () => {
  const symbol = (systemName) => node("UIKit.UIImage", { systemName });
  const [normal, short] = [{ image: symbol("star") }, { landscapeImagePhone: symbol("star.fill") }];
  const symbols = (element) => [element.symbol, ...(element.children ?? []).flatMap(symbols)].filter(Boolean);
  for (const args of [{ ...normal, ...short }, { ...short, ...normal }]) {
    const bar = (verticalSizeClass) => symbols(tree("ios", node("UIKit.UIView", { subviews: [node("UIKit.UIBarButtonItem", args)], traitCollection: node("UIKit.UITraitCollection", { verticalSizeClass }) })));
    assert.deepEqual(bar(".compact").map(({ name }) => name ?? ""), symbols(tree("ios", symbol("star.fill"))).map(({ name }) => name ?? ""));
    assert.equal(bar(".regular").length, 1);
  }
});

test("the bars of a stack go at compact height only when it says so", () => {
  const stack = (hides) => tree("ios", node("UIKit.UINavigationController", { viewControllers: [node("UIKit.UIViewController", { title: "Mail", view: node("UIKit.UILabel", { text: "Hi" }) })], hidesBarsWhenVerticallyCompact: hides, traitCollection: node("UIKit.UITraitCollection", { verticalSizeClass: ".compact" }) }));
  assert.deepEqual(words(stack(true)), ["Hi"]);
  assert.ok(words(stack(false)).includes("Mail"));
  assert.match(open(stack(false))[0], /verticalSizeClass/);
});
