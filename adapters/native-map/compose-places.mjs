// Modifiers and windows of Compose that take their place from the rulers of the screen, from the
// tabs of a row, from the scroll position of a carousel, or from the app's own layout code.
import { place } from "./placement.mjs";
import { Missing } from "./missing-fact.mjs";
import { lengthValue, modelFact } from "./model-facts.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
const length = (value) => ({ value, ...dp });
const select = (compose, input) => place({ compose }, input);
const sizeOf = (value, what) => ({ width: numberOf(value?.width, `the width of ${what}`), height: numberOf(value?.height, `the height of ${what}`) });

function fit({ rule, around, read, like }, kind) {
  const size = sizeOf(around(rule.size, "the laid-out size of the element"), "the element");
  const { value } = read.at(-1);
  const padding = select(kind, { ...size, rulers: value?.rulers?.value ?? value });
  return { gives: [like(rule.gives.fill, { fraction: { value: 1 } }), like(rule.gives.padding, padding, { direction: "ltr" })] };
}

export const composeRules = {
  fitInside: (context) => fit(context, "inside"),
  fitOutside: (context) => fit(context, "outside"),

  alignPlace({ rule, read, around, like }) {
    const { value, path, direction } = read.at(-1);
    const input = { input: value, path, direction };
    for (;;) {
      const result = select("align", input);
      const side = result.measure;
      if (!side) return { gives: [like(rule.gives, result, { on: "content" })] };
      const measure = (name) => numberOf(around(name, "the sizes of the box and of its content")?.[side], side);
      input[side] = { room: measure(rule.room), own: measure(rule.own) };
    }
  },

  /** The pages of a pager: as wide as the pager, of one length, or as the app's code says. */
  pages({ rule, read, like }) {
    const fact = read.at(-1);
    const { pageSize, ...rest } = fact.value ?? {};
    const own = select("page", { page: pageSize });
    if (own === null) return { gives: [like(fact.path, rest), like(rule.gives.fill, { fraction: { value: 1 } }, { on: "page" })] };
    return { gives: [like(fact.path, rest), like(rule.gives.size, own, { ...dp, on: "page" }), like(rule.gives.shrink, 0, { on: "page" })] };
  },

  /** The blur behind a window, which the device may switch off for all windows. The window
   * manager takes this share of the radius as its sigma (AOSP frameworks/native,
   * libs/renderengine/skia/filters/GaussianBlurFilter.cpp). */
  windowBlur({ rule, read, given, around, like }) {
    if (rule.switch && given(rule.switch) !== true) return {};
    if (around(rule.isOn, "whether the device blurs behind windows") !== true) return {};
    const radius = read.findLast(({ path }) => path.endsWith("adius"));
    if (!radius) throw new Missing("The facts do not include the radius of the blur");
    return { gives: [modelFact(like, "backdropBlur", lengthValue(select("blur", { radius: numberOf(radius.value, radius.path) }), radius.unit), rule.on)] };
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
    const input = { x: numberOf(result.x, "x"), y: numberOf(result.y, "y") };
    if (read.findLast(({ path }) => path.endsWith(".clippingEnabled"))?.value !== false) {
      input.screen = sizeOf(around(rule.screen, "the size of the screen"), "the screen");
      input.popup = sizeOf(around(rule.popup, "the laid-out size of the popup"), "the popup");
    }
    return { gives: [like(rule.gives, select("popup", input))] };
  },

  /** The size that the app's layout code reports, and the place that it gives the content. */
  layoutResult({ rule, read, like }) {
    const { value, path } = read.at(-1);
    const { size, offset } = select("layout", { result: value?.result, path });
    const more = rule.on ? { on: rule.on } : {};
    return { gives: [like(rule.gives.size, size, more), like(rule.gives.offset, offset, more)] };
  },

  /** The mark under one tab: as wide as the tab, or as its label and in the middle of it. */
  tabPlace({ rule, read, around, like }) {
    const args = Object.fromEntries(Object.entries(read.at(-1).value ?? {}).map(([name, item]) => [name, item?.value ?? item]));
    const tab = args.currentTabPosition ?? around(`${rule.tab}@tab-${numberOf(args.selectedTabIndex, "selectedTabIndex") + 1}`, "the place of the selected tab");
    const { width, offset } = select("tab", { tab, matchContent: args.matchContentSize === true });
    return { gives: [like(rule.gives.width, width, dp), like(rule.gives.offset, offset)] };
  },

  /** An item of a carousel that is cut off at its ends and moves slower than the carousel. */
  parallax({ rule, read, around, like }) {
    const { value } = read.at(-1);
    const shape = value?.shape?.value;
    const orientation = around(rule.orientation, "the axis on which the carousel scrolls");
    const size = sizeOf(around(rule.size, "the laid-out size of the item"), "the item");
    const info = around(rule.item, "how the carousel cuts and moves the item");
    const [start, end, moved] = ["maskStart", "maskEnd", "parallax"].map((name) => numberOf(info?.[name], name));
    const { outline, offset } = select("carousel", { orientation, ...size, start, end, moved, shape });
    return { gives: [
      like(rule.gives.clip, { shape: { value: { shape: "Outline", outline } } }),
      like(rule.gives.offset, offset, { on: "content" }),
    ] };
  },

  /** Properties that win over the ones of the element, wherever the app writes them. */
  laterFacts({ rule, read, like }) {
    const { value } = read.at(-1);
    const facts = value?.facts;
    if (!Array.isArray(facts)) throw new Missing(`${read.at(-1).path} is code of the app, and the facts do not include the properties it sets`);
    return { last: facts.map(({ path, value: own, unit, state }) => like(path, own, { ...(unit ? { unit } : {}), ...(state ? { state } : {}), rule: rule.by })) };
  },
};
