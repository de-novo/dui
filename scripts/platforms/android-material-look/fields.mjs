import { android } from "../../../adapters/native-map/rust.mts";
// Text fields and the search bar.
const { agrees, clone, extend, part, rule } = android.material;

const FLOATING = ["outline-label", "small-label"];

/// Every part of an entry with its parent.
const walk = (one, act) => {
  one.parts = one.parts?.filter((child) => act(child) !== false);
  for (const child of one.parts ?? []) walk(child, act);
};

/// An error shows a mark at the end of the field.
const errorMark = {
  name: "error-icon",
  only: ["error", "!disabled", "!slot:trailing-icon"],
  style: { square: 24, color: "$error" },
  glyph: "materialError",
};

/// The label is drawn by the field itself, on a line without the room a text view adds.
const lineOf = ({ height }) => ({
  height,
  lineHeight: height,
  fontExtentPadding: "none",
});

/// What has to follow a box in the middle of a field of `height` to bring it to its place `y`.
const under = (height, frame, y) => ({
  paddingBottom: height - frame.height - 2 * y,
});

/// Where the texts stand in a field: they are a box in its middle, and get what they are off it.
/// The library draws the `line` under a filled field over it, where our border takes its room.
function placed(texts, facts, { top, line }) {
  const [height, text] = [
    facts.size("text-field-text").height,
    facts.label("text-field-text").frame,
  ];
  const small = facts.label("text-field-label-text").frame;
  agrees(small.y + small.height, text.y, "the text begins under its small label");
  agrees(height - text.y - text.height, small.y, "a small label and its text are in the middle");
  const resting = ["slot:label", "!slot:text", "!focused", "!is:label-minimized=1"];
  const [filled, outlined] = [
    facts.label("text-field-label").frame,
    facts.label("text-field.outlined-label").frame,
  ];
  texts.when = [
    rule(["!variant:outlined"], { paddingTop: line }),
    rule(["!variant:outlined", "!slot:label"], {
      paddingTop: text.y - (height - text.y - text.height) + line,
    }),
    rule(["!variant:outlined", ...resting], {
      paddingTop: 0,
      ...under(height, filled, filled.y),
    }),
    rule(["variant:outlined", ...resting], under(height, outlined, outlined.y - top)),
  ];
  texts.parts.find((one) => one.name === "label").style = {
    ...texts.parts.find((one) => one.name === "label").style,
    ...lineOf(filled),
  };
}

export function textField({ compose, facts }) {
  const entry = clone(compose["text-field"]);
  const { root } = entry;
  const line = facts.label("text-field-text").frame.height;
  const { width, height } = facts.size("text-field-text");
  const top = facts.size("text-field.outlined-label").height - height;
  const floating = facts.label("text-field.outlined-label-text").frame;
  walk(root, (one) => {
    // A disabled outline is as faint as the text.
    for (const change of one.when ?? [])
      if (change.if.includes("disabled") && change.style.borderColor === "$onSurface/0.12")
        change.style.borderColor = "$onSurface/0.38";
    if (one.name === "caret-place") return false;
    // The library's own color of selected text is not measured.
    delete one.selection;
    // The line of the typed text begins and ends as a view of text does.
    if (one.name === "typed") one.type = "bodyLarge";
    if (one.name === "line") one.style = { ...one.style, height: line };
    if (one.name === "outline-label")
      one.style = {
        ...one.style,
        ...lineOf(floating),
        marginTop: floating.y - top,
      };
    if (one.name === "small-label") one.style = { ...one.style, ...lineOf(floating) };
    return true;
  });
  if (!FLOATING.every((name) => part(root, name))) throw new Error("a field without a small label");
  root.when = [rule(["variant:outlined", "slot:label"], { paddingTop: top })];
  const container = part(root, "container");
  container.style = {
    ...container.style,
    minHeight: height,
    borderBottomColor: facts.run("text-field-label", "column", "$outline").length && "$outline",
  };
  const [mark, raised] = ["text-field-label-error", "text-field.outlined-label-error"].map((id) =>
    facts.drawable(id, "CheckableImageButton", "image"),
  );
  // The outline is a border, which takes its width off the room at the end.
  container.when.push(
    ...[
      ["!variant:outlined", 0],
      ["variant:outlined", 1],
    ].map(([variant, border]) =>
      rule(["error", "!disabled", variant], {
        paddingEnd: width - mark.x - mark.width - border,
      }),
    ),
  );
  // Half a pixel is left out, so the mark stands a little over the middle.
  const off = height - raised.height - 2 * (raised.y - top);
  container.parts.push({
    ...errorMark,
    when: [rule(["variant:outlined", "slot:label"], { marginBottom: off })],
  });
  placed(part(root, "texts"), facts, { top, line: container.style.borderBottomWidth });
  entry.open = [
    ...(entry.open ?? []),
    {
      if: ["focused"],
      what: "The blinking line where the text goes on is motion",
    },
  ];
  return entry;
}

/// Where the arrow of a field stands that opens a menu, and its colors.
const arrow = (quiet, disabled) => ({
  name: "arrow",
  style: { square: 24, color: quiet },
  when: [
    rule(["focused"], { color: "$primary" }),
    rule(["error"], { color: "$error" }),
    rule(["disabled"], { color: disabled }),
  ],
  glyph: "dropDown",
});

/// A field whose text is chosen from a menu: `field` with an arrow at its end.
export function withArrow(field, facts, quiet, disabled) {
  const entry = clone(field);
  const without = "!slot:trailing-icon";
  walk(entry.root, (one) => {
    if (one.name === "trailing-icon" || one.only?.includes(without)) return false;
    for (const change of one.when ?? [])
      change.if = change.if.filter((condition) => condition !== "slot:trailing-icon");
    return true;
  });
  const { width } = facts.size("drop-down-list-label");
  const { x, width: length } = facts.drawable(
    "drop-down-list-label",
    "CheckableImageButton",
    "image",
  );
  agrees(12, width - x - length, "the room after the arrow");
  part(entry.root, "container").parts.push(arrow(quiet, disabled));
  delete entry.open;
  return entry;
}

export const dropDownList = (from) =>
  withArrow(textField(from), from.facts, "$onSurfaceVariant", "$onSurface/0.38");

export function searchField({ base, facts }) {
  return extend(base["search-field"], ({ root }) => {
    const { frame, font } = facts.label("search-field-placeholder");
    root.style = {
      ...root.style,
      gap: frame.x - 16 - 24,
      letterSpacing: font.letterSpacing ?? 0,
    };
    delete root.style.elevation;
    part(root, "leading-icon").style.color = "$onSurface";
    for (const name of ["text", "placeholder"])
      part(root, name).style = { ...part(root, name).style, letterSpacing: 0 };
  });
}
