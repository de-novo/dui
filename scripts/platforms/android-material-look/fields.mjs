// Text fields and the search bar.
import { agrees, clone, extend, part, rule } from "./shared.mjs";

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

/// Where the text stands in a filled field, whose label stands over it or is left out: the box
/// of the texts is in the middle of the field, so it gets what the text is off that middle.
function placed(texts, facts) {
  const [height, text] = [
    facts.size("text-field-text").height,
    facts.label("text-field-text").frame,
  ];
  const label = facts.label("text-field-label-error", 1).frame.height;
  const [above, below] = [text.y, height - text.y - text.height];
  const over = agrees(7.5, above - label, "the room over a small label");
  texts.when = [
    rule(["!variant:outlined", "!slot:label"], { paddingTop: above - below }),
    ...[
      ["slot:text"],
      ["!slot:text", "focused"],
      ["!slot:text", "!focused", "is:label-minimized=1"],
    ].map((state) =>
      rule(["!variant:outlined", "slot:label", ...state], {
        paddingBottom: below - over,
      }),
    ),
  ];
}

export function textField({ compose, facts }) {
  const entry = clone(compose["text-field"]);
  const { root } = entry;
  const line = facts.label("text-field-text").frame.height;
  const height = facts.size("text-field-text").height;
  const top = facts.size("text-field.outlined-label").height - height;
  walk(root, (one) => {
    // A disabled outline is as faint as the text.
    for (const change of one.when ?? [])
      if (
        change.if.includes("disabled") &&
        change.style.borderColor === "$onSurface/0.12"
      )
        change.style.borderColor = "$onSurface/0.38";
    if (one.name === "caret-place") return false;
    if (one.name === "line") one.style = { ...one.style, height: line };
    // Half of the small text stands over the line it interrupts.
    if (one.name === "outline-label")
      one.style = {
        ...one.style,
        height: 2 * top,
        lineHeight: 2 * top,
        marginTop: -top,
        fontExtentPadding: "none",
      };
    return true;
  });
  if (!FLOATING.every((name) => part(root, name)))
    throw new Error("a field without a small label");
  root.when = [rule(["variant:outlined", "slot:label"], { paddingTop: top })];
  const container = part(root, "container");
  container.style = {
    ...container.style,
    minHeight: height,
    borderBottomColor:
      facts.run("text-field-label", "column", "$outline").length && "$outline",
  };
  container.when.push(rule(["error", "!disabled"], { paddingEnd: 12 }));
  container.parts.push(errorMark);
  placed(part(root, "texts"), facts);
  entry.open = [
    ...(entry.open ?? []),
    {
      if: ["focused"],
      what: "The blinking line where the text goes on is motion",
    },
  ];
  return entry;
}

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
