import assert from "node:assert/strict";
import test from "node:test";
import { UIKIT_BARS, topItem } from "./uikit-bars.mjs";

const { navigationItem, navigationBar, tools, screen } = UIKIT_BARS;
const item = (values) => ({ type: "UIKit.UIBarButtonItem", arguments: values });
const picture = (name, more) => item({ image: name, ...more });
const group = (...members) => ({ type: "UIKit.UIBarButtonItemGroup", arguments: { barButtonItems: members } });
const page = (values) => ({ type: "UIKit.UINavigationItem", arguments: values });

// A bar as short text: `[a b]` shares glass, `<` goes back and `|` is a space.
const nameOf = ({ arguments: given = {} }) => given.image?.arguments?.systemName ?? given.image ?? given.title ?? given.systemItem ?? "view";
const show = (items = []) =>
  items.map((one) => {
    if (one.control?.kind === "back-button") return `<${one.slots?.label?.[0] ?? ""}`;
    if (one.control) return `[${one.content.map(nameOf).join(" ")}]`;
    if (one.type === "space") return one.children ? `+${one.declares[0][1]} ${nameOf(one.children[0])}` : "|";
    return nameOf(one);
  }).join(" ");

test("neighbors that show a picture share glass, and a text has its own", () => {
  const { slots } = navigationItem({}, { leftBarButtonItems: [picture("a"), picture("b"), item({ title: "Text" }), picture("c")] });
  assert.equal(show(slots.leading), "[a b] Text c");
});

test("an item that is prominent, bare or apart parts the glass", () => {
  for (const more of [{ style: ".prominent" }, { hidesSharedBackground: true }, { sharesBackground: false }]) {
    const { slots } = navigationItem({}, { leftBarButtonItems: [picture("a"), picture("b", more), picture("c"), picture("d")] });
    assert.equal(show(slots.leading), "a b [c d]");
  }
});

test("of the system items, those with a word, done and close stand alone", () => {
  const system = (...names) => navigationItem({}, { leftBarButtonItems: names.map((systemItem) => item({ systemItem })) }).slots.leading;
  assert.equal(show(system(".add", ".done", ".trash", ".cancel")), ".add .done [.trash .cancel]");
  assert.equal(show(system(".edit", ".add", ".close")), ".edit .add .close");
});

test("the right items count from the edge, groups from the start", () => {
  const right = (values) => show(navigationItem({}, values).slots.trailing);
  assert.equal(right({ rightBarButtonItems: [picture("a"), picture("b")] }), "[b a]");
  assert.equal(right({ trailingItemGroups: [group(picture("a")), group(picture("b"))] }), "[a b]");
  assert.equal(right({ trailingItemGroups: [group(picture("a"))], rightBarButtonItem: picture("b"), pinnedTrailingGroup: group(picture("c")) }), "[b c]");
});

test("a group of several items has glass of its own", () => {
  const { slots } = navigationItem({}, { leadingItemGroups: [group(item({ title: "A" }), picture("b")), group(picture("c"))] });
  assert.equal(show(slots.leading), "[A b] c");
});

test("the button back stands before the page, unless its own items take its place", () => {
  const stack = (values, before = {}) => show(navigationItem({}, topItem([page(before), page(values)]).arguments).slots.leading);
  assert.equal(stack({}), "<");
  assert.equal(stack({}, { backBarButtonItem: item({ title: "Mail" }) }), "<Mail");
  assert.equal(stack({ hidesBackButton: true }), "");
  assert.equal(stack({ leftBarButtonItem: picture("a") }), "a");
  assert.equal(stack({ leftBarButtonItem: picture("a"), leftItemsSupplementBackButton: true }), "< a");
  assert.equal(show(navigationItem({}, { backAction: { type: "UIKit.UIAction", arguments: { title: "Home" } } }).slots.leading), "<Home");
});

test("a large title follows the item before it and has its own texts", () => {
  const large = (...modes) => topItem(modes.map((largeTitleDisplayMode) => page({ largeTitleDisplayMode })), { prefersLargeTitles: true }).arguments.largeVariant;
  assert.deepEqual([large(".automatic"), large(".never", ".automatic"), large(".never", ".always"), large(".always", ".never")], ["large", undefined, "large", undefined]);
  assert.equal(large(".always", ".inline"), "inline-large");
  const texts = navigationItem({ title: ["T"], subtitle: ["s"] }, { largeVariant: "large", largeSubtitle: "S" });
  assert.deepEqual([texts.variant, texts.slots.title, texts.slots.subtitle], ["large", ["T"], ["S"]]);
  const { slots } = navigationBar({ content: [page({ title: "One" }), page({ title: "Two" })] }, {});
  assert.deepEqual(slots.content.map(({ arguments: given }) => given.title), ["Two"]);
});

test("a space parts the glass of a toolbar", () => {
  const space = (name, values = {}) => ({ type: `UIKit.UIBarButtonItem.${name}`, arguments: values });
  const { slots } = tools({ content: [picture("a"), picture("b"), space("flexibleSpace"), picture("c"), space("fixedSpace", { _: 8 }), picture("d")] });
  assert.equal(show(slots.content), "[a b] | c +8 d");
});

const entry = (placement, content, more) => ({ type: "SwiftUI.ToolbarItem", arguments: { ...(placement ? { placement } : {}), content, ...more } });
const button = (title, systemImage, more) => ({ type: "SwiftUI.Button", arguments: { _: title, ...(systemImage ? { systemImage } : {}), ...more } });

test("SwiftUI orders its items by placement and shares glass between texts too", () => {
  const { slots } = screen({}, { tools: [entry(".primaryAction", button("Go")), entry(".topBarTrailing", button("B", "b")), entry(undefined, button("A", "a")), entry(".cancellationAction", button("No")), entry(".secondaryAction", button("X"))], displayMode: ".inline" });
  assert.equal(show(slots.trailing), "[a b Go ellipsis]");
  assert.equal(show(slots.leading), "No");
});

test("a spacer, a prominent button and a button of a role part SwiftUI's glass", () => {
  const spacer = { type: "SwiftUI.ToolbarSpacer", arguments: { _: ".fixed" } };
  const ends = (...entries) => show(screen({}, { tools: entries, displayMode: ".inline" }).slots.trailing);
  assert.equal(ends(button("A"), spacer, button("B"), button("C")), "A [B C]");
  assert.equal(ends(button("A", "a", { buttonStyle: ".glassProminent" }), button("B"), button("C")), "a [B C]");
  assert.equal(ends(button(undefined, undefined, { role: ".close" }), button("B")), "close B");
});

test("the items for the bottom of the page fill a toolbar with the status in its middle", () => {
  const { slots } = screen({ content: ["Page"] }, { tools: [entry(".bottomBar", button("A", "a")), entry(".status", "Now"), entry(".bottomBar", button("B", "b"), {})] });
  const [, held] = slots.content[0].children;
  assert.equal(held.children[0].type, "UIKit.UIToolbar");
});

test("a principal item takes the place of an inline title, and the middle over a large one", () => {
  const words = { type: "SwiftUICore.Text", arguments: { _: "Words" } };
  const shown = (displayMode) => screen({ title: ["Title"] }, { tools: [entry(".principal", words)], displayMode }).slots;
  assert.deepEqual(shown(".inline").title, [words]);
  assert.deepEqual([shown(undefined).title, shown(undefined).center], [["Title"], [words]]);
});

test("the items at the end of the browser of documents stand on the glass of its own buttons", () => {
  const item = (title) => ({ type: "UIKit.UIBarButtonItem", arguments: { title } });
  const { slots } = UIKIT_BARS.files({ title: ["Notes"], leading: [item("First")], trailing: [item("Last")] });
  assert.deepEqual(slots.leading, [item("First")]);
  assert.equal(slots.trailing[0].arguments.toolbarRole, "shared");
  assert.deepEqual(UIKIT_BARS.files({ title: ["Notes"] }), { slots: { title: ["Notes"] } });
});
