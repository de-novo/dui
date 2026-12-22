// Conversions of Android view attributes whose meaning depends on the view that owns them,
// its parent or another attribute of the same element. `owner` is the element tag and
// `container` holds the tag and orientation of the element around it. An owner that no list
// names leaves the value unresolved.
import { hex, isColor } from "./native-shapes.mjs";
import { NOTHING } from "./android-kinds.mjs";

const keyword = (value) => ({ kind: "keyword", value });
const length = (value, unit) => ({ kind: "length", value, unit });
const simple = (tag) =>
  String(tag ?? "")
    .split(".")
    .at(-1);
const ATTR = "Android/R.attr.";

// The orientation a layout starts with: horizontal for `LinearLayout`, vertical for `RadioGroup`.
const LINEAR = {
  LinearLayout: "horizontal",
  LinearLayoutCompat: "horizontal",
  TableRow: "horizontal",
  RadioGroup: "vertical",
  TableLayout: "vertical",
};
const LISTS = ["ListView", "ExpandableListView"];
const TEXTS = [
  "TextView",
  "EditText",
  "Button",
  "CheckBox",
  "RadioButton",
  "Switch",
  "ToggleButton",
  "CheckedTextView",
  "AutoCompleteTextView",
  "MultiAutoCompleteTextView",
  "Chronometer",
  "TextClock",
  "MaterialButton",
  "MaterialTextView",
  "AppCompatTextView",
  "AppCompatButton",
  "AppCompatEditText",
  "TextInputEditText",
];
const FRAMES = [
  "FrameLayout",
  "ScrollView",
  "HorizontalScrollView",
  "NestedScrollView",
  "CardView",
  "MaterialCardView",
  "ViewAnimator",
  "ViewSwitcher",
  "ViewFlipper",
  "TextSwitcher",
  "ImageSwitcher",
];

function linearAxis(tag, orientation) {
  const name = simple(tag);
  if (!Object.hasOwn(LINEAR, name)) return;
  // A table fixes its own direction.
  if (name === "TableRow" || name === "TableLayout") return LINEAR[name];
  if (orientation === undefined) return LINEAR[name];
  return ["horizontal", "vertical"].includes(orientation) ? orientation : undefined;
}
const orientationOf = (siblings) => siblings?.(ATTR + "orientation", { own: true })?.value;

const isLength = (value, unit) =>
  Number.isFinite(value) && value >= 0 && ["dp", "px", "sp"].includes(unit);

// ---- Gravity ----
//
// `android.view.Gravity` flags such as `center_vertical|end`.
const HORIZONTAL = {
  start: "start",
  end: "end",
  left: "left",
  right: "right",
  center_horizontal: "center",
  fill_horizontal: "fill",
  center: "center",
  fill: "fill",
};
const VERTICAL = {
  top: "start",
  bottom: "end",
  center_vertical: "center",
  fill_vertical: "fill",
  center: "center",
  fill: "fill",
};
const CLIPS = ["clip_vertical", "clip_horizontal"];

// The edge the flags name along one axis, `null` when they name none. The `physical` form
// keeps left and right.
function edgeOf(value, axis, direction, physical = false) {
  const flags = value.split("|").map((flag) => flag.trim());
  if (
    !flags.every(
      (flag) =>
        Object.hasOwn(HORIZONTAL, flag) || Object.hasOwn(VERTICAL, flag) || CLIPS.includes(flag),
    )
  )
    return;
  const names = axis === "horizontal" ? HORIZONTAL : VERTICAL;
  const found = new Set(
    flags.filter((flag) => Object.hasOwn(names, flag)).map((flag) => names[flag]),
  );
  if (found.size === 0) return null;
  if (found.size > 1) return;
  const [edge] = found;
  if (physical || (edge !== "left" && edge !== "right")) return edge;
  if (!["ltr", "rtl"].includes(direction)) return;
  return (edge === "left") === (direction === "ltr") ? "start" : "end";
}

// `gravity` places the content of a view: the children of a linear layout along and across
// its direction, or the lines of a text.
function viewGravity(value, unit, { target, owner, direction, siblings }) {
  if (unit !== undefined || typeof value !== "string") return;
  const text = TEXTS.includes(simple(owner));
  const main = text ? undefined : linearAxis(owner, orientationOf(siblings));
  if (!text && !main) return;
  const [along, across] = text
    ? ["textAlign", "alignContent"]
    : main === "horizontal"
      ? ["justifyContent", "alignItems"]
      : ["alignItems", "justifyContent"];
  const edges = [
    edgeOf(value, "horizontal", direction, text),
    edgeOf(value, "vertical", direction),
  ];
  if (edges.includes(undefined) || edges.includes("fill")) return;
  const edge = target === along ? edges[0] : target === across ? edges[1] : null;
  return edge === null ? NOTHING : keyword(edge);
}

// `layout_gravity` places a view in its parent: across the direction of a linear layout, and
// on both axes of a frame.
function layoutGravity(value, unit, { target, container, direction }) {
  if (unit !== undefined || typeof value !== "string" || !container) return;
  const frame = FRAMES.includes(simple(container.tag));
  const main = frame ? undefined : linearAxis(container.tag, container.orientation);
  if (!frame && !main) return;
  const edges = {
    horizontal: edgeOf(value, "horizontal", direction),
    vertical: edgeOf(value, "vertical", direction),
  };
  if (Object.values(edges).includes(undefined)) return;
  const place = (edge) => (edge === null ? NOTHING : keyword(edge === "fill" ? "stretch" : edge));
  if (frame) return place(target === "justifySelf" ? edges.horizontal : edges.vertical);
  return target === "justifySelf"
    ? NOTHING
    : place(main === "horizontal" ? edges.vertical : edges.horizontal);
}

// ---- Linear layouts and lists ----
function orientation(value, unit, { target, owner }) {
  if (
    unit !== undefined ||
    !["horizontal", "vertical"].includes(value) ||
    !Object.hasOwn(LINEAR, simple(owner))
  )
    return;
  if (simple(owner).startsWith("Table")) return NOTHING;
  return keyword(target === "display" ? "flex" : value === "horizontal" ? "row" : "column");
}

// Only a horizontal linear layout aligns the baselines of its children.
function baselineAligned(value, unit, { owner, siblings }) {
  const main = linearAxis(owner, orientationOf(siblings));
  if (unit !== undefined || typeof value !== "boolean" || !main) return;
  if (!value || main !== "horizontal") return NOTHING;
  // Children at the top align their baselines. Centered ones stay in the middle, and ones at
  // the bottom align what lies under the baseline, which no keyword expresses.
  const gravity = siblings?.(ATTR + "gravity", { own: true })?.value ?? "top";
  const edge = typeof gravity === "string" ? edgeOf(gravity, "vertical") : undefined;
  return { start: keyword("baseline"), center: NOTHING }[edge ?? "start"];
}

// The axis along which a view repeats its divider. A menu has one input for each axis.
const dividerAxis = (owner, siblings, along) =>
  along ??
  (LISTS.includes(simple(owner)) ? "vertical" : linearAxis(owner, orientationOf(siblings)));

// A divider between children takes the space of its own thickness. A plain color has no
// thickness, so a list takes it from `dividerHeight` and a linear layout draws no line.
function divider(value, unit, { axis, aspect, along, owner, siblings }) {
  const main = dividerAxis(owner, siblings, along);
  if (unit !== undefined || !main) return;
  if (main !== axis) return NOTHING;
  if (value === null)
    return aspect === "thickness" ? { kind: "length", value: 0, unit: "dp" } : NOTHING;
  const color = isColor(value) ? value : value?.drawable === "color" ? value.color : value?.solid;
  const plain = ["drawable", "color", "shape", "solid", "size"];
  if (
    !isColor(color) ||
    (!isColor(value) && !Object.keys(value).every((key) => plain.includes(key)))
  )
    return;
  if (aspect === "color") return { kind: "color", value: hex(color) };
  if (aspect === "style") return keyword("solid");
  const size = value.size?.[main === "vertical" ? "height" : "width"];
  if (size === undefined && along) return length(1, "px");
  if (size === undefined) return LISTS.includes(simple(owner)) ? NOTHING : undefined;
  return isLength(size.value, size.unit)
    ? { kind: "length", value: size.value, unit: size.unit }
    : undefined;
}

// `showDividers` flags. Only the middle dividers lie between children.
function showDividers(value, unit, { axis, owner, siblings }) {
  const main = dividerAxis(owner, siblings);
  if (unit !== undefined || !main) return;
  if (main !== axis) return NOTHING;
  return { middle: keyword("solid"), none: keyword("none") }[value];
}

// Space cut from both ends of each divider line.
function dividerPadding(value, unit, { axis, owner, siblings }) {
  const main = dividerAxis(owner, siblings);
  if (!isLength(value, unit) || !main) return;
  return main === axis ? { kind: "length", value, unit } : NOTHING;
}

// ---- Values computed from another attribute ----

// `backgroundTint` with the default `SRC_IN` mode keeps the alpha of the drawable and
// replaces its color.
function backgroundTint(value, unit, { siblings }) {
  const mode = siblings?.(ATTR + "backgroundTintMode", { own: true })?.value ?? "src_in";
  const drawable = siblings?.(ATTR + "background", { own: true })?.value;
  if (unit !== undefined || !isColor(value) || mode !== "src_in") return;
  const under = isColor(drawable)
    ? drawable
    : drawable?.drawable === "color"
      ? drawable.color
      : drawable?.solid;
  if (!isColor(under) || drawable.gradient || drawable.stroke) return;
  return {
    kind: "color",
    value: hex([...value.slice(0, 3), Math.round((value[3] * under[3]) / 255)]),
  };
}

// The visual height of a view is `elevation + translationZ`.
function raisedBy(value, unit, { siblings }) {
  const base = siblings?.(ATTR + "elevation", { own: true }) ?? { value: 0, unit };
  if (!["dp", "px"].includes(unit) || !Number.isFinite(value) || !Number.isFinite(base.value))
    return;
  if (base.value !== 0 && base.unit !== unit) return;
  return { kind: "length", value: Math.max(0, base.value + value), unit };
}

// ---- Text ----

// One line with an ellipsis at its end, unless the text can be edited and scrolls.
const EDITS = [
  "EditText",
  "AutoCompleteTextView",
  "MultiAutoCompleteTextView",
  "AppCompatEditText",
  "TextInputEditText",
];
function singleLine(value, unit, { target, owner }) {
  if (unit !== undefined || typeof value !== "boolean" || !TEXTS.includes(simple(owner))) return;
  if (!value) return NOTHING;
  if (target === "maxLines") return { kind: "number", value: 1 };
  if (target === "whiteSpace") return keyword("nowrap");
  return EDITS.includes(simple(owner)) ? NOTHING : keyword("ellipsis");
}

// Sizes in ems count line heights: `width = ems * getLineHeight()`.
const ems = (value, unit) =>
  unit === undefined && Number.isInteger(value) && value >= 0
    ? { kind: "length", value, unit: "lh" }
    : undefined;

// `inputType` flags. Three password variations hide what is typed, and text without the
// `textMultiLine` flag stays on one line.
const HIDDEN = ["textPassword", "textWebPassword", "numberPassword"];
function inputType(value, unit, { target }) {
  if (unit !== undefined || typeof value !== "string" || !/^[A-Za-z]+(\|[A-Za-z]+)*$/.test(value))
    return;
  const flags = value.split("|");
  if (target === "mask")
    return flags.some((flag) => HIDDEN.includes(flag)) ? keyword("disc") : NOTHING;
  if (value === "none" || flags.includes("textMultiLine")) return NOTHING;
  return target === "maxLines" ? { kind: "number", value: 1 } : keyword("nowrap");
}

// Flags such as `horizontal|vertical`, where any listed flag has one meaning.
function anyFlag(value, unit, { flags }) {
  if (unit !== undefined || typeof value !== "string") return;
  const names = value.split("|").map((flag) => flag.trim());
  if (!names.every((name) => Object.hasOwn(flags, name))) return;
  const found = new Set(names.map((name) => flags[name]));
  return found.size === 1 ? keyword([...found][0]) : undefined;
}

// `width` and `height` belong to the text views. Drawable elements reuse the names, but they
// arrive as members of a resolved drawable.
const ownedSize = (value, unit, { owner }) =>
  isLength(value, unit) && TEXTS.includes(simple(owner)) ? length(value, unit) : undefined;

// ---- Relative layouts and bounds ----

// `layout_alignParentTop` and its relatives. Both edges of one axis stretch the view.
function parentEdge(value, unit, { edge, other, direction, siblings }) {
  if (unit !== undefined || typeof value !== "boolean") return;
  if (!value) return NOTHING;
  if (siblings?.(other, { own: true })?.value === true) return keyword("stretch");
  if (edge !== "left" && edge !== "right") return keyword(edge);
  if (direction !== "ltr" && direction !== "rtl") return;
  return keyword((edge === "left") === (direction === "ltr") ? "start" : "end");
}

// The far bound of an indicator, measured from the same side as its near bound.
function spanFrom(value, unit, { start, siblings }) {
  const near = siblings?.(start, { own: true });
  if (
    !isLength(value, unit) ||
    !isLength(near?.value, near?.unit) ||
    near.unit !== unit ||
    near.value > value
  )
    return;
  return length(Number((value - near.value).toFixed(6)), unit);
}

// `fillViewport` stretches the content of a scroll view to at least the size of the view.
const SCROLLS = {
  ScrollView: "vertical",
  NestedScrollView: "vertical",
  HorizontalScrollView: "horizontal",
};
function fillViewport(value, unit, { axis, owner }) {
  if (unit !== undefined || typeof value !== "boolean" || !Object.hasOwn(SCROLLS, simple(owner)))
    return;
  return value && SCROLLS[simple(owner)] === axis ? length(100, "percent") : NOTHING;
}

// ---- Grids ----

// The columns of a `GridView`. `columnWidth` is the least width of a column that stretches
// (`stretchMode="columnWidth"`, the default) and the exact width of one that does not.
function gridViewTracks(value, unit, { siblings }) {
  const own = (name) => siblings?.(ATTR + name, { own: true });
  const mode = own("stretchMode")?.value ?? "columnWidth";
  const given = own("columnWidth");
  const size =
    given && isLength(given.value, given.unit)
      ? { value: given.value, unit: given.unit }
      : undefined;
  if (
    unit !== undefined ||
    !["columnWidth", "none", "spacingWidth", "spacingWidthUniform"].includes(mode)
  )
    return;
  if (given && !size) return;
  const stretched = mode === "columnWidth";
  // `auto_fit` makes as many columns as the laid-out width holds, which needs the layout.
  if (!Number.isInteger(value) || value < 1 || value > 1000 || (!stretched && !size)) return;
  const track = stretched ? { min: { value: 0, unit: "px" }, max: { fr: 1 } } : size;
  return { kind: "tracks", tracks: Array.from({ length: value }, () => structuredClone(track)) };
}
// A list without `numColumns` has one column of its full width.
function gridViewWidth(value, unit, options) {
  if (!isLength(value, unit)) return;
  const count = options.siblings?.(ATTR + "numColumns", { own: true });
  return count ? gridViewTracks(count.value, count.unit, options) : NOTHING;
}

// Tracks of a `GridLayout`, which are as wide as their content.
const contentTracks = (value, unit) =>
  unit === undefined && Number.isInteger(value) && value >= 1 && value <= 1000
    ? { kind: "tracks", tracks: Array.from({ length: value }, () => "auto") }
    : undefined;

const KINDS = {
  viewGravity,
  layoutGravity,
  orientation,
  baselineAligned,
  divider,
  showDividers,
  dividerPadding,
  backgroundTint,
  raisedBy,
  singleLine,
  ems,
  inputType,
  anyFlag,
  ownedSize,
  parentEdge,
  spanFrom,
  fillViewport,
  gridViewTracks,
  gridViewWidth,
  contentTracks,
};
export const VIEW_KINDS = new Set(Object.keys(KINDS));
export const convertView = (kind, value, unit, options) => KINDS[kind](value, unit, options);
