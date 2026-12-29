import { android } from "../../../adapters/native-map/rust.mts";
// Text fields: the shape is that of the newer design, in other colors and with a lower one for
// dense forms.
import { withArrow } from "../android-material-look/fields.mjs";
const { clone, part, rule } = android.older;

/// The colors of the newer field to those of this one.
const COLORS = {
  "$onSurfaceVariant": "$onSurface/0.6",
  "$surfaceContainerHighest": "$field",
};
/// The line under a filled field and the one around an outlined field, which a disabled field
/// has fainter.
const FILLED = { "$outline": "$onSurface/0.42" };
const OUTLINED = { "$outline": "$onSurface/0.38", "$onSurface/0.38": "$onSurface/0.12" };
const LINES = ["borderColor", "borderBottomColor"];

const isOutlined = ({ if: conditions }) => conditions.includes("variant:outlined");

function recolor(style, lines) {
  for (const [name, value] of Object.entries(style)) {
    const colors = LINES.includes(name) ? { ...COLORS, ...lines } : COLORS;
    if (value in colors) style[name] = colors[value];
  }
}

/// Colors a part and all below it; `lines` are those of the line that it belongs to.
function colored(one, lines) {
  const own = one.name === "outline" ? OUTLINED : lines;
  recolor((one.style ??= {}), own);
  for (const change of one.when ?? []) recolor(change.style, isOutlined(change) ? OUTLINED : own);
  for (const child of one.parts ?? []) colored(child, own);
}

function checked(facts) {
  const line = (id, at, color) => facts.paint(id, `column.${at}.2`, color);
  line("text-field-label", 1, "$onSurface/0.42 over $field");
  line("text-field-label-disabled", 1, "$onSurface/0.38 over $fieldDisabled");
  line("text-field-label-focused", 1, "$primary");
  line("text-field.outlined-label", 1, "$onSurface/0.38");
  line("text-field.outlined-label-disabled", 1, "$onSurface/0.12");
}

/// A dense field is lower: what stands on its line moves up, and one in its middle stays there.
function dense(root, facts) {
  const [filled, outlined] = ["", ".outlined"].map(
    (variant) => facts.size(`text-field${variant}-dense-label-text`).height,
  );
  const top = facts.label("text-field-dense-label-text").frame.y;
  const last = facts.label("text-field-dense-label-text", 1).frame;
  const above = root.when.find((one) => isOutlined(one)).style.paddingTop;
  const container = part(root, "container");
  container.when.push(
    rule(["size:dense", "!variant:outlined"], { minHeight: filled }),
    rule(["size:dense", "variant:outlined"], { minHeight: outlined - above }),
  );
  // The line under the field takes its room, as in the other fields.
  const paddingTop = top - (filled - last.y - last.height) + container.style.borderBottomWidth;
  // The label stands above the line of the text as soon as there is a text or the focus.
  part(root, "texts").when.push(
    ...["slot:text", "focused"].map((raised) =>
      rule(["size:dense", "!variant:outlined", "slot:label", raised], { paddingTop }),
    ),
  );
}

export function textField({ newer, facts }) {
  checked(facts);
  const entry = clone(newer["text-field"]);
  const { root } = entry;
  colored(root, FILLED);
  const container = part(root, "container");
  container.style.color = facts.textColor("text-field-text", "$textPrimary");
  for (const change of container.when)
    if (change.if.join() === "disabled,!variant:outlined" && change.style.background)
      change.style.background = "$fieldDisabled";
  for (const change of part(root, "text").when)
    if (change.if.join() === "disabled")
      change.style.color = facts.textColor("text-field-label-text-disabled", "$textDisabled", 1);
  dense(root, facts);
  return entry;
}

export const dropDownList = (from) =>
  withArrow(textField(from), from.facts, "$onSurface/0.6", "$onSurface/0.38");
