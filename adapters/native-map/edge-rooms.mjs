// Room that a widget leaves at one of its edges, and widths that its children share, as AppKit's
// own numbers say them.
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const length = (value) => ({ kind: "length", value, unit: "px" });

export const edgeActions = {
  // How far a widget stays away from the end of the edge that another argument names, such as
  // a drawer from the top of its window.
  offsets(found, value, { rule, given }) {
    const property = rule.offsets[lastName(given[rule.by]) ?? rule.usual];
    if (!Number.isFinite(value) || !property) return false;
    if (value) found.style.push([property, length(value)]);
  },
  // All children as wide as the widest of them, or as the width that another argument asks for.
  equalWidths(found, value, { rule, given }) {
    if (typeof value !== "boolean") return false;
    if (!value) return;
    const wanted = given[rule.equalWidths];
    const track = wanted >= 0 ? { value: wanted, unit: "px" } : { fr: 1 };
    found.style.push(["display", "grid"], ["gridAutoFlow", "column"], ["gridAutoColumns", { kind: "tracks", tracks: [track] }]);
  },
};
