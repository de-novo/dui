// The baselines that a horizontal LinearLayout aligns when its layout says nothing about them.
//
// `baselineAligned` is true unless the layout says otherwise. It moves only children that have a
// baseline: text, an image with an explicit baseline, or a layout naming a child. Every
// other child stays at the top, so the children say it and not the row.
// https://developer.android.com/reference/android/widget/LinearLayout#attr_android:baselineAligned
const ROWS = new Set(["LinearLayout"]);
/// Views that are a TextView, whose baseline is that of their first line.
const TEXTS = new Set(["TextView", "Button", "EditText", "CheckBox", "RadioButton", "Switch", "ToggleButton", "CheckedTextView", "AutoCompleteTextView"]);
const AT_TOP = /^(?:top|start|left)(?:\|(?:top|start|left))*$/;

const isRow = ({ tag, literals }) =>
  ROWS.has(tag) &&
  (literals.orientation ?? "horizontal") === "horizontal" &&
  literals.baselineAligned === undefined &&
  AT_TOP.test(literals.gravity ?? "top");

const hasBaseline = ({ tag, literals }) =>
  TEXTS.has(tag) ||
  literals.baselineAlignedChildIndex !== undefined ||
  (tag === "ImageView" && literals.baseline !== undefined);

/// Whether the row around an element lines its baseline up with those of its neighbours.
export const onRowBaseline = (element, parent) =>
  Boolean(parent) &&
  isRow(parent) &&
  hasBaseline(element) &&
  element.literals.layout_gravity === undefined &&
  !["match_parent", "fill_parent"].includes(element.literals.layout_height);
