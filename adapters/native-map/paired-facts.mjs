// Facts that mean something only with another fact of the same element.
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

export const pairRules = {
  /** A mode that turns the clip of the same widget off or keeps it. */
  clipMode({ rule, read, facts }) {
    const mode = String(read.at(-1).value).split(".").at(-1);
    const clips = facts.filter(({ path }) => rule.clips.some((name) => path.endsWith(`.${name}`)));
    if (!clips.length && !rule.usual) throw new Missing(`It turns the clip of the widget on or off, and the facts do not include its ${rule.clips.join(" or ")}`);
    if (mode !== "none") return { gives: clips.length ? [] : [{ ...read[0], path: rule.usual, value: mode }] };
    return { change: (fact) => (clips.includes(fact) ? { ...fact, value: undefined, dropped: true } : fact) };
  },

  /** A size that grows with the text of the system. */
  textScale({ rule, given, facts, around, like, read }) {
    const name = read[0].path.split(".").at(-1);
    if (given(name) !== true) return {};
    const factor = around(rule.factor, "the text size of the system");
    if (!Number.isFinite(factor)) throw new Missing(`${rule.factor} is not one factor`);
    const sized = facts.findLast(({ path }) => path === rule.size);
    const size = sized ? (sized.value?.value ?? sized.value) : rule.usual;
    return { gives: [like(rule.size, size * factor, { unit: "dp" })], change: (fact) => (fact === sized ? { ...fact, dropped: true } : fact) };
  },

  /** The part of an image that stretches, as a share of the image: the widget names it in the
   * image's own points, of which `scale` pixels make one. A rectangle with a width is such a
   * share already. */
  imageCenter({ rule, read, given, near, around, like }) {
    const rect = given("centerSlice");
    if (rect === null) return {};
    if (Object.hasOwn(rect, "width")) return { gives: [{ ...read[0], path: rule.gives, yAxis: "down" }] };
    const scale = numberOf(near("scale") ?? 1, "scale");
    const [width, height] = [rule.width, rule.height].map((name) => numberOf(around(name, "the pixel size of the image"), name));
    const [left, top, right, bottom] = ["left", "top", "right", "bottom"].map((edge) => numberOf(rect[edge], edge) * scale);
    return { gives: [like(rule.gives, { x: left / width, y: top / height, width: (right - left) / width, height: (bottom - top) / height }, { yAxis: "down" })] };
  },

  /** An image that is read at another size stands at that size, unless the widget has its own. */
  decodedSize({ rule, given, near, around, like }) {
    const read = { width: given("width"), height: given("height") };
    const scale = numberOf(near("scale") ?? 1, "scale");
    const pixels = (side) => numberOf(around(rule.image[side], "the pixel size of the image"), rule.image[side]);
    const other = { width: "height", height: "width" };
    const size = (side) => read[side] ?? (read[other[side]] / pixels(other[side])) * pixels(side);
    const open = ["width", "height"].filter((side) => near(side) === undefined);
    return { gives: open.map((side) => like(rule.gives[side], size(side) / scale, { unit: "dp" })) };
  },

  /** A box in a line of text that hangs under the baseline is moved down by its own height. */
  boxInLine({ rule, read, near, like }) {
    const { path, value } = read[0];
    if (value !== "belowBaseline") return { gives: [like(path, value)] };
    const height = near("height") ?? near("size")?.height;
    if (height === undefined) throw new Missing("It hangs the box under the baseline, and the facts do not include the height of the box");
    return { gives: [like(path, -numberOf(height, "height"), { unit: rule.unit })] };
  },

  /** A line of so many times the thickness that the font gives its underline. A length is a
   * thickness that the caller has already resolved. */
  lineOfFont({ rule, read, near, around, like }) {
    const [{ path, value, unit }] = read;
    if (value === null || value === 1 || unit !== undefined) return { gives: read };
    const size = near("fontSize");
    if (size === undefined) throw new Missing("It multiplies the underline of the font, and the facts do not include fontSize");
    const share = numberOf(around(rule.font, "the underline thickness of the font, as a share of its size"), rule.font);
    return { gives: [like(path, numberOf(value, path) * share * numberOf(size, "fontSize"), { unit: "dp" })] };
  },

  /** A list with one decoration for each row. */
  eachRow({ rule, read, like }) {
    const [{ value }] = read;
    const members = (row) => Object.entries(row ?? {}).map(([name, item]) => [`${rule.gives}.${name}`, item]);
    return { gives: (value ?? []).flatMap((row, at) => members(row).map(([path, item]) => like(path, item?.value ?? item, { on: `row-${at + 1}` }))) };
  },
};
