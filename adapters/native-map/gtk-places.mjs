// Properties of GTK and Qt Quick whose meaning is a place or a part: the rectangle a popover
// points to, the parts that a setting swaps, the indent of a tree row, scroll bars beside or
// over the content, and the part of an item in its layer.
//
// Facts: https://docs.gtk.org/gtk4/property.Popover.pointing-to.html,
// property.ScrolledWindow.overlay-scrolling.html, class.TreeExpander.html,
// class.Notebook.html, class.Settings.html;
// https://doc.qt.io/qt-6/qml-qtquick-item.html.
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
const sum = (list) => list.reduce((total, item) => total + item, 0);
const length = (value) => ({ kind: "length", value, ...dp });
const word = (value) => ({ kind: "keyword", value });
/** Facts that are values of the model already. */
const models = (like, on, values) => Object.entries(values).map(([property, value]) => like("model", undefined, { ...(on ? { on } : {}), model: { property, value } }));

export const gtkPlaceRules = {
  /** The box in the parent that a popover stands beside. */
  pointedBox({ rule, given, like }) {
    const { x, y, width, height } = given("pointing-to") ?? {};
    const [left, top, wide, high] = [x, y, width, height].map((value) => length(numberOf(value, "pointing-to")));
    return { gives: models(like, rule.on, { position: word("absolute"), left, top, width: wide, height: high }) };
  },

  /** One of two parts that a setting swaps for each other. */
  partChosen({ rule, read, like }) {
    const hidden = rule.hides[String(read.at(-1).value?.value ?? read.at(-1).value)];
    if (!hidden) throw new Missing(`${read[0].path} is not true or false`);
    return { gives: [like(rule.gives, false, { on: hidden })] };
  },

  /** The arrows of a notebook whose tabs do not all fit. */
  tabArrows({ rule, given, around, like }) {
    const tabs = around(rule.tabs, "the widths of the tabs");
    if (!Array.isArray(tabs)) throw new Missing(`${rule.tabs} is not a list of widths`);
    const isShown = given("scrollable") === true && sum(tabs) > numberOf(around(rule.room, "the width of the notebook"), rule.room);
    return { gives: [like(rule.gives, isShown, { on: "arrow" })] };
  },

  /** Scroll bars over the content while no mouse is there, or beside it in room of their own. */
  scrollIndicators({ rule, read, around, like }) {
    const isOver = read.every(({ value }) => (value?.value ?? value) === true) && around(rule.mouse, "whether a mouse is present") !== true;
    if (isOver) return { gives: models(like, undefined, { scrollbarGutter: word("auto"), scrollbarWidth: word("thin") }) };
    const isNeeded = around(rule.overflows, "whether the content is larger than the window") === true;
    return { gives: models(like, undefined, { scrollbarGutter: word(isNeeded ? "stable" : "auto"), scrollbarWidth: word("auto") }) };
  },

  /** The room before the child of a tree row: a step for each level, and an expander's. */
  expanderIndent({ rule, given, around, like }) {
    const steps = given("indent-for-depth") === false ? 0 : numberOf(around(rule.depth, "the depth of the row in the tree"), rule.depth);
    const step = steps && numberOf(around(rule.step, "the width of one level"), rule.step);
    const isLeaf = given("indent-for-icon") !== undefined && around(rule.expandable, "whether the row can open") !== true;
    const icon = isLeaf && given("indent-for-icon") === true ? numberOf(around(rule.icon, "the width of the expander"), rule.icon) : 0;
    return { gives: models(like, "child", { paddingStart: length(steps * step + icon) }) };
  },

  /** A rectangle of the item that its layer stretches over the whole item. */
  layerSource({ rule, given, around, like }) {
    const { x, y, width, height } = given("layer.sourceRect") ?? {};
    const [left, top, wide, high] = [x, y, width, height].map((value) => numberOf(value, "layer.sourceRect"));
    const size = around(rule.size, "the size of the item");
    const [right, bottom] = [numberOf(size?.width, "width") - left - wide, numberOf(size?.height, "height") - top - high];
    // Each step works on the result of the one before it.
    const operations = [{ translate: { x: { value: 0 - left, ...dp }, y: { value: 0 - top, ...dp } } }, { scale: { x: size.width / wide, y: size.height / high } }];
    const inset = Object.fromEntries(Object.entries({ top, right, bottom, left }).map(([side, value]) => [side, { value, ...dp }]));
    return {
      gives: models(like, undefined, {
        transform: { kind: "transforms", operations },
        transformOriginX: length(0),
        transformOriginY: length(0),
        clipShape: { kind: "clipShape", clips: [{ shape: { inset } }] },
      }),
    };
  },
};
