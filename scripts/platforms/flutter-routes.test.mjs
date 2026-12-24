import assert from "node:assert/strict";
import { test } from "node:test";

import { controlTree } from "../../adapters/native-map/controls.mjs";

const location = { file: "main.dart", line: 1, column: 1, start: 0, end: 1 };
const widget = (type, given = {}) => ({ type, arguments: given });
const BARS = ["material.AppBar", "material.SliverAppBar", "cupertino.CupertinoNavigationBar", "cupertino.CupertinoNavigationBar.large", "cupertino.CupertinoSliverNavigationBar"];
const [APP_BAR, , CUPERTINO, LARGE, SLIVER] = BARS;

const wordsIn = (node) => (node.kind === "text" ? node.parts[0].value : (node.children ?? []).map(wordsIn).join(""));
const everyNode = (node) => [node, ...(node.children ?? []).flatMap(everyNode)];

/** What stands in each slot of the bar in a tree, as `class or kind: words`, and what is open. */
function bar(root) {
  const nodes = everyNode(controlTree({ platform: "flutter", location, ...root }, () => ({})));
  const found = nodes.find(({ tag }) => BARS.includes(tag));
  const said = (id) => {
    const node = nodes.find((one) => one.id === id);
    return [node.tag, wordsIn(node)].filter(Boolean).join(": ");
  };
  const slots = Object.entries(found.control.slots ?? {}).map(([slot, ids]) => [slot, ids.map(said)]);
  return { ...Object.fromEntries(slots), ...(found.unresolvedStyle && { open: found.unresolvedStyle.map(({ reason }) => reason) }) };
}
const on = (type, route, kind = APP_BAR, given = {}) => bar(widget(type, { ...route, builder: { result: widget(kind, given) } }));

test("a bar shows the way back of its route", () => {
  for (const kind of BARS.slice(0, 2)) {
    assert.deepEqual(on("material.MaterialPageRoute", { canPop: true }, kind), { leading: ["material.BackButton"] });
    assert.deepEqual(on("material.MaterialPageRoute", { isFirst: false, fullscreenDialog: true }, kind), { leading: ["material.CloseButton"] });
    assert.deepEqual(on("material.MaterialPageRoute", { isFirst: true, fullscreenDialog: true }, kind), {});
  }
});

test("the app's own part and the argument that turns it off are stronger than the route", () => {
  assert.deepEqual(on("material.MaterialPageRoute", { canPop: true }, APP_BAR, { automaticallyImplyLeading: false }), {});
  assert.deepEqual(on("material.MaterialPageRoute", { canPop: true }, APP_BAR, { leading: "Own", automaticallyImplyLeading: true }), { leading: ["Own"] });
  assert.deepEqual(on("cupertino.CupertinoPageRoute", { canPop: true, previousTitle: "Inbox" }, CUPERTINO, { leading: "Own" }), { leading: ["Own"] });
  assert.deepEqual(bar(widget(CUPERTINO, { leading: "Own", previousPageTitle: "Inbox" })), { leading: ["Own"] });
  assert.deepEqual(bar(widget(CUPERTINO, { automaticallyImplyLeading: false, previousPageTitle: "Inbox" })), {});
});

test("without the pages below, the way back stays open", () => {
  const open = (kind) => [`${kind} shows a way back when a page lies below it, and the facts do not include that`];
  assert.deepEqual(on("material.MaterialPageRoute", {}), { open: open(APP_BAR) });
  assert.deepEqual(bar(widget(APP_BAR, { automaticallyImplyLeading: true })), { open: open(APP_BAR) });
  assert.deepEqual(on("cupertino.CupertinoPageRoute", {}, CUPERTINO), { open: open(CUPERTINO) });
  assert.deepEqual(bar(widget(APP_BAR)), {});
  assert.deepEqual(on("cupertino.CupertinoPageRoute", { canPop: true }, CUPERTINO), {
    leading: ["cupertino.CupertinoNavigationBarBackButton"],
    open: [`${CUPERTINO} shows the title of the page below it, and the facts do not include that`],
  });
});

test("the bars of Cupertino take the titles of their pages", () => {
  const route = { canPop: true, title: "Mail", previousTitle: "Inbox" };
  for (const kind of [CUPERTINO, LARGE, SLIVER]) assert.deepEqual(on("cupertino.CupertinoPageRoute", route, kind), { leading: ["back-button: Inbox"], title: ["Mail"] });
  assert.deepEqual(on("cupertino.CupertinoPageRoute", { ...route, previousTitle: "A very long title" }, CUPERTINO).leading, ["back-button: Back"]);
  assert.deepEqual(on("cupertino.CupertinoPageRoute", { ...route, previousTitle: null }, CUPERTINO).leading, ["cupertino.CupertinoNavigationBarBackButton"]);
  assert.deepEqual(on("cupertino.CupertinoPageRoute", { isFirst: true, title: "Mail" }, CUPERTINO, { automaticallyImplyMiddle: false }), {});
  assert.deepEqual(on("cupertino.CupertinoPageRoute", { isFirst: true, title: "Mail" }, SLIVER, { largeTitle: "Own", automaticallyImplyTitle: true }), { title: ["Own"] });
  // Only a route of Cupertino has a title.
  assert.deepEqual(on("material.MaterialPageRoute", route, CUPERTINO), { leading: ["cupertino.CupertinoNavigationBarBackButton"] });
  assert.deepEqual(bar(widget(CUPERTINO, { automaticallyImplyMiddle: true })), { open: [`${CUPERTINO} shows the title of its route, and the facts do not include that`] });
});

test("a full-screen dialog has a cancel button in the bars of Cupertino, in the language of the app", () => {
  const route = { canPop: true, fullscreenDialog: true };
  assert.deepEqual(on("cupertino.CupertinoPageRoute", route, CUPERTINO, { previousPageTitle: "Inbox" }), { leading: ["cupertino.CupertinoButton: Cancel"] });
  const german = bar({ environment: { locale: "de" }, ...widget("cupertino.CupertinoPageRoute", { ...route, builder: { result: widget(CUPERTINO) } }) });
  assert.deepEqual(german, { leading: ["cupertino.CupertinoButton: Abbrechen"] });
  assert.deepEqual(on("cupertino.CupertinoSheetRoute", { canPop: true }, CUPERTINO), {});
  // A dialog that is no page has the arrow there, and the close button of Material.
  const dialog = (kind) => bar(widget("widgets.RawDialogRoute", { ...route, pageBuilder: { result: widget(kind) } }));
  assert.deepEqual(dialog(CUPERTINO), { leading: ["cupertino.CupertinoNavigationBarBackButton"] });
  assert.deepEqual(dialog(APP_BAR), { leading: ["material.CloseButton"] });
});

test("the drawers of a page put their buttons into its bar", () => {
  const page = (given, own = {}) => widget("material.Scaffold", { appBar: widget(APP_BAR, own), ...given });
  const drawer = widget("material.Drawer");
  assert.deepEqual(bar(page({ drawer, endDrawer: drawer })), { actions: ["material.EndDrawerButton"], leading: ["material.DrawerButton"] });
  assert.deepEqual(bar(page({ drawer, endDrawer: drawer }, { automaticallyImplyLeading: false, automaticallyImplyActions: false })), {});
  assert.deepEqual(bar(page({ endDrawer: drawer }, { actions: ["Own"], automaticallyImplyActions: true })), { actions: ["Own"] });
  assert.deepEqual(bar(widget("material.MaterialPageRoute", { canPop: true, builder: { result: page({ drawer }) } })), { leading: ["material.DrawerButton"] });
});

test("the page on top of a navigator knows the one below", () => {
  const page = (title) => widget("cupertino.CupertinoPage", { title, child: widget(CUPERTINO) });
  assert.deepEqual(bar(widget("widgets.Navigator", { pages: [page("Inbox"), page("Mail")] })), { leading: ["back-button: Inbox"], title: ["Mail"] });
  assert.deepEqual(bar(widget("widgets.Navigator", { pages: [page("Mail")] })), { title: ["Mail"] });
  assert.deepEqual(bar(widget("widgets.Navigator", { pages: [widget("material.MaterialPage", { child: "Home" }), page("Mail")] })).leading, ["cupertino.CupertinoNavigationBarBackButton"]);
});

test("a bar of Cupertino on a page that rests has no background of its own", () => {
  const numbers = (root) => everyNode(controlTree({ platform: "flutter", location, ...root }, () => ({}))).find(({ tag }) => BARS.includes(tag)).control.numbers;
  const page = (given) => widget("cupertino.CupertinoPageScaffold", { navigationBar: widget(CUPERTINO, given) });
  assert.deepEqual(numbers(page({})), { resting: 1 });
  assert.equal(numbers(page({ automaticBackgroundVisibility: false })), undefined);
  assert.equal(numbers(widget(CUPERTINO)), undefined);
  // The arrow has its own room at the start.
  assert.deepEqual(numbers(page({ previousPageTitle: "Inbox" })), { "implied-back": 1, resting: 1 });
  assert.deepEqual(numbers(widget(CUPERTINO, { previousPageTitle: "Inbox", leading: "Own" })), undefined);
});

test("a large bar stays small in landscape, with its title in the middle", () => {
  const at = (orientation, given) => {
    const root = controlTree({ platform: "flutter", location, environment: { orientation }, ...widget(SLIVER, given) }, () => ({}));
    const { control, children } = root;
    return [control.variant, control.slots.title.map((id) => wordsIn(children.find((one) => one.id === id)))];
  };
  const given = { largeTitle: widget("widgets.Text", { data: "Mail" }) };
  assert.deepEqual(at("portrait", given), ["large", ["Mail"]]);
  assert.deepEqual(at("Orientation.landscape", given), [undefined, ["Mail"]]);
  assert.deepEqual(at("landscape", { ...given, middle: widget("widgets.Text", { data: "Inbox" }) }), [undefined, ["Inbox"]]);
});
