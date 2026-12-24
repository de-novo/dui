// Modifiers and windows of Compose that take their place from the rulers of the screen, from the
// tabs of a row, from the scroll position of a carousel, or from the app's own layout code.
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
const length = (value) => ({ value, ...dp });
const point = (x, y) => ({ x: length(x), y: length(y) });

/** The rulers as places in the element. A ruler that is not given stands at its edge. */
function rulersIn(read, size) {
  const { value } = read.at(-1);
  const rulers = value?.rulers?.value ?? value;
  if (!rulers || typeof rulers !== "object") throw new Missing("It depends on the rulers, and the facts do not include their places");
  const at = (name, usual) => (rulers[name] === undefined ? usual : numberOf(rulers[name], name));
  const inside = (place, most) => Math.min(Math.max(place, 0), most);
  return {
    left: inside(at("left", 0), size.width),
    top: inside(at("top", 0), size.height),
    right: inside(at("right", size.width), size.width),
    bottom: inside(at("bottom", size.height), size.height),
  };
}
const sizeOf = (value, what) => ({ width: numberOf(value?.width, `the width of ${what}`), height: numberOf(value?.height, `the height of ${what}`) });

/** The element fills its parent and keeps its content in one box of that room. */
const boxIn = ({ rule, like }, box, size) => {
  const edges = { left: box.left, top: box.top, right: size.width - box.right, bottom: size.height - box.bottom };
  const padding = Object.fromEntries(Object.entries(edges).map(([edge, value]) => [edge, length(value)]));
  return { gives: [like(rule.gives.fill, { fraction: { value: 1 } }), like(rule.gives.padding, padding, { direction: "ltr" })] };
};

/** The strip outside the first ruler, in the order left, top, right, bottom, that leaves one. */
function stripOf({ left, top, right, bottom }, { width, height }) {
  if (left > 0) return { left: 0, top: 0, right: left, bottom: height };
  if (top > 0) return { left: 0, top: 0, right: width, bottom: top };
  if (right < width) return { left: right, top: 0, right: width, bottom: height };
  if (bottom < height) return { left: 0, top: bottom, right: width, bottom: height };
  return { left: 0, top: 0, right: 0, bottom: 0 };
}

export const composeRules = {
  fitInside(context) {
    const size = sizeOf(context.around(context.rule.size, "the laid-out size of the element"), "the element");
    return boxIn(context, rulersIn(context.read, size), size);
  },

  fitOutside(context) {
    const size = sizeOf(context.around(context.rule.size, "the laid-out size of the element"), "the element");
    return boxIn(context, stripOf(rulersIn(context.read, size), size), size);
  },

  /** Where an alignment puts a box of one size in another. A bias goes from -1 to 1. */
  alignPlace({ rule, read, around, like }) {
    const { value, path, direction } = read.at(-1);
    const { result } = value ?? {};
    const isAbsolute = path.includes("Absolute") || value?.absolute === true;
    const axes = path.includes(".Horizontal.") ? ["x"] : path.includes(".Vertical.") ? ["y"] : ["x", "y"];
    const at = { x: 0, y: 0 };
    for (const axis of axes) {
      const given = typeof result === "number" ? result : result?.[axis];
      if (given !== undefined) at[axis] = numberOf(given, axis);
      else {
        const bias = value?.bias ?? value?.[axis === "x" ? "horizontalBias" : "verticalBias"];
        if (bias === undefined) throw new Missing(`${path} is code of the app, and the facts do not include the place it returns`);
        const side = axis === "x" ? "width" : "height";
        const [room, own] = [rule.room, rule.own].map((name) => numberOf(around(name, "the sizes of the box and of its content")?.[side], side));
        if (axis === "x" && !isAbsolute && !["ltr", "rtl"].includes(direction)) throw new Missing("It depends on the text direction, and the facts do not include it");
        at[axis] = ((room - own) / 2) * (1 + (axis === "x" && !isAbsolute && direction === "rtl" ? -1 : 1) * numberOf(bias, "bias"));
      }
    }
    return { gives: [like(rule.gives, point(at.x, at.y), { on: "content" })] };
  },

  /** The pages of a pager: as wide as the pager, of one length, or as the app's code says. */
  pages({ rule, read, like }) {
    const fact = read.at(-1);
    const { pageSize, ...rest } = fact.value ?? {};
    const size = pageSize?.value !== null && typeof pageSize?.value === "object" ? pageSize.value : pageSize;
    if (pageSize === undefined || size === "Fill" || size?.value === "Fill") return { gives: [like(fact.path, rest), like(rule.gives.fill, { fraction: { value: 1 } }, { on: "page" })] };
    const own = size?.pageSize ?? size;
    return { gives: [like(fact.path, rest), like(rule.gives.size, numberOf(own, "pageSize"), { ...dp, on: "page" }), like(rule.gives.shrink, 0, { on: "page" })] };
  },

  /** The blur behind a window, which the device may switch off for all windows. The window
   * manager takes this share of the radius as its sigma (AOSP frameworks/native,
   * libs/renderengine/skia/filters/GaussianBlurFilter.cpp). */
  windowBlur({ rule, read, given, around, like }) {
    if (rule.switch && given(rule.switch) !== true) return {};
    if (around(rule.isOn, "whether the device blurs behind windows") !== true) return {};
    const radius = read.findLast(({ path }) => path.endsWith("adius"));
    if (!radius) throw new Missing("The facts do not include the radius of the blur");
    const sigma = { value: numberOf(radius.value, radius.path) * 0.57735, unit: radius.unit };
    return { gives: [like(rule.gives, { blurRadiusSpec: { value: { sigma } } }, { platform: "Compose", on: rule.on })] };
  },

  /** A window of its own that is as wide as the platform lets such a window be. */
  windowWidth({ rule, given, around, like }) {
    if (given("usePlatformDefaultWidth") !== true) return {};
    const widest = numberOf(around(rule.widest, "the usual width of such a window on the device"), rule.widest);
    return { gives: [like(rule.gives, { max: length(widest) }, { on: rule.on })] };
  },

  /** The place that the app's code gives a popup. The system moves a popup back onto the
   * screen, unless the app switches that off. */
  popupPlace({ rule, read, around, like }) {
    const own = read.findLast(({ path }) => !path.endsWith(".clippingEnabled"));
    const result = own?.value?.result;
    if (!result) throw new Missing("The place of the popup is code of the app, and the facts do not include the point it returns");
    let [x, y] = ["x", "y"].map((axis) => numberOf(result[axis], axis));
    if (read.findLast(({ path }) => path.endsWith(".clippingEnabled"))?.value !== false) {
      const screen = sizeOf(around(rule.screen, "the size of the screen"), "the screen");
      const popup = sizeOf(around(rule.popup, "the laid-out size of the popup"), "the popup");
      const kept = (place, most) => Math.max(0, Math.min(place, most));
      [x, y] = [kept(x, screen.width - popup.width), kept(y, screen.height - popup.height)];
    }
    return { gives: [like(rule.gives, point(x, y))] };
  },

  /** The size that the app's layout code reports, and the place that it gives the content. */
  layoutResult({ rule, read, like }) {
    const { value, path } = read.at(-1);
    const { width, height, x, y } = value?.result ?? {};
    if (![width, height, x, y].every(Number.isFinite)) throw new Missing(`${path} is code of the app, and the facts do not include the size and the place that it returns`);
    const more = rule.on ? { on: rule.on } : {};
    return { gives: [like(rule.gives.size, { width: length(width), height: length(height) }, more), like(rule.gives.offset, point(x, y), more)] };
  },

  /** The mark under one tab: as wide as the tab, or as its label and in the middle of it. */
  tabPlace({ rule, read, around, like }) {
    const args = Object.fromEntries(Object.entries(read.at(-1).value ?? {}).map(([name, item]) => [name, item?.value ?? item]));
    const tab = args.currentTabPosition ?? around(`${rule.tab}@tab-${numberOf(args.selectedTabIndex, "selectedTabIndex") + 1}`, "the place of the selected tab");
    const [left, width] = [numberOf(tab.left, "left"), numberOf(tab.width, "width")];
    const own = args.matchContentSize === true ? numberOf(tab.contentWidth, "contentWidth") : width;
    return { gives: [like(rule.gives.width, own, dp), like(rule.gives.offset, point(left + (width - own) / 2, 0))] };
  },

  /** An item of a carousel that is cut off at its ends and moves slower than the carousel. */
  parallax({ rule, read, around, like }) {
    const { value } = read.at(-1);
    const shape = value?.shape?.value;
    const orientation = around(rule.orientation, "the axis on which the carousel scrolls");
    const size = sizeOf(around(rule.size, "the laid-out size of the item"), "the item");
    const info = around(rule.item, "how the carousel cuts and moves the item");
    const [start, end, moved] = ["maskStart", "maskEnd", "parallax"].map((name) => numberOf(info?.[name], name));
    const isAcross = orientation === "Horizontal";
    const along = isAcross ? size.width : size.height;
    const [from, to] = end > start ? [start, end] : [0, along];
    const rect = isAcross ? { left: from, top: 0, right: to, bottom: size.height } : { left: 0, top: from, right: size.width, bottom: to };
    const radii = cornersOf(shape);
    return {
      gives: [
        like(rule.gives.clip, { shape: { value: { shape: "Outline", outline: radii ? { roundRect: { rect, radii } } : { rect } } } }),
        like(rule.gives.offset, isAcross ? point(moved, 0) : point(0, moved), { on: "content" }),
      ],
    };
  },

  /** Properties that win over the ones of the element, wherever the app writes them. */
  laterFacts({ rule, read, like }) {
    const { value } = read.at(-1);
    const facts = value?.facts;
    if (!Array.isArray(facts)) throw new Missing(`${read.at(-1).path} is code of the app, and the facts do not include the properties it sets`);
    return { last: facts.map(({ path, value: own, unit, state }) => like(path, own, { ...(unit ? { unit } : {}), ...(state ? { state } : {}), rule: rule.by })) };
  },
};

/** The radii of a rounded rectangle from the top left on, or nothing for one without round corners. */
function cornersOf(shape) {
  if (shape === undefined || shape === null || shape === "RectangleShape") return;
  const list = ["topStart", "topEnd", "bottomEnd", "bottomStart"].map((name) => shape.corners?.[name]);
  if (shape.shape !== "RoundedCornerShape" || !list.every((item) => item?.unit === "dp")) throw new Missing("The clip of the item takes only a rounded rectangle with corners in dp");
  return list.map(({ value }) => ({ x: value, y: value }));
}
