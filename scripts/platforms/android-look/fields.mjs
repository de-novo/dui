import { android } from "../../../adapters/native-map/rust.mts";
// Fields: a line under the text, thicker and in the accent color with the keyboard's focus.
const { centred, halo, look, REACH, rule, text } = android.views;

const flexible = { grow: 1, shrink: 1, minWidth: 0 };

export function textField(facts, id = "text-field") {
  const { height } = facts.size(id);
  const { frame } = facts.label(id);
  const [line, thick] = [facts.run(id, "column", "$control"), facts.run(`${id}-focused`, "column", "$accent")];
  const side = facts.run(id, "row", "$control").start;
  const below = height - line.start;
  const words = (name, only, more = {}) => ({ ...text(name, undefined, { ...flexible, ...more }), ...(only ? { only } : {}) });
  return look({
    name: "field",
    type: "medium",
    style: { alignItems: "center", padding: [frame.y, frame.x, height - frame.y - frame.height, frame.x], minHeight: height, color: facts.textColor(id, "$textPrimary") },
    parts: [
      words("text"),
      words("content"),
      words("placeholder", ["!slot:text|content"], { color: facts.textColor("text-field-hint", "$hint") }),
      words("label", ["!slot:text|content|placeholder"], { color: "$hint" }),
      { name: "empty", only: ["!slot:text|content|placeholder|label"], style: { grow: 1, minHeight: frame.height } },
      {
        name: "line",
        style: { position: "absolute", left: side, right: side, top: { kind: "lengthExpression", expression: { kind: "sum", terms: [{ kind: "dimension", value: 100, unit: "percent" }, { kind: "dimension", value: -below, unit: "dp" }] } }, height: line.length, background: "$control" },
        when: [rule(["focused"], { height: thick.length, background: "$accent" }), rule(["error"], { background: "$error" })],
      },
    ],
  });
}

export function searchField(facts) {
  const [bar, plate] = [facts.size("search-field-expanded"), facts.view("search-field-expanded", "LinearLayout", 2)];
  const [icon, label] = [facts.view("search-field-expanded", "ImageView"), facts.label("search-field-expanded").frame];
  const typed = facts.view("search-field-expanded", "SearchAutoComplete");
  const clear = facts.view("search-field-query-expanded", "ImageView", 1);
  const end = bar.width - plate.x - plate.width;
  const glyph = (name, shape, box) => ({ name, style: { ...centred, ...box, color: "$control" }, parts: [{ name: "i", style: { square: 24 }, glyph: shape }] });
  const words = (name, only, more = {}) => ({ ...text(name, "medium", { ...flexible, ...more }), only });
  return look({
    name: "bar",
    style: { alignItems: "center", minHeight: bar.height, minWidth: bar.height, color: facts.textColor("search-field-query-expanded", "$textPrimary") },
    parts: [
      { ...glyph("collapsed", "search", { square: bar.height }), only: ["!expanded", "!slot:text|placeholder"] },
      {
        name: "frame",
        only: ["slot:text|placeholder"],
        style: { alignItems: "center", grow: 1, paddingStart: icon.x, paddingEnd: end, height: bar.height },
        parts: [
          glyph("icon", "search", { width: icon.width, height: icon.height }),
          {
            name: "plate",
            style: { alignItems: "center", grow: 1, height: bar.height, paddingStart: label.x - plate.x, paddingBottom: bar.height - 2 * typed.y - typed.height },
            parts: [
              words("text", ["slot:text"]),
              words("placeholder", ["!slot:text"], { color: facts.textColor("search-field-expanded", "$hint") }),
              { ...glyph("clear", "clear", { width: clear.width, height: clear.width }), only: ["slot:text"] },
              // The background of the plate is a drawable that holds the line too.
              { name: "line", only: ["!part:surface"], style: { position: "absolute", left: 0, right: 0, bottom: 0.4, height: 0.6, background: "$control" }, when: [rule(["focused"], { background: "$accent" })] },
            ],
          },
        ],
      },
    ],
  });
}

export function dropDown(facts) {
  const [frame, label] = [facts.size("drop-down-list"), facts.label("drop-down-list").frame];
  const arrow = facts.probe("drop-down-list", "arrow");
  const middle = frame.width - arrow.x - arrow.width / 2;
  // The arrow stands in the middle of its room, which the text does not enter.
  const words = (name) => text(name, "subhead", { paddingX: label.x });
  facts.paint("drop-down-list-focused", "halo", "$highlight");
  const at = (size) => ({ right: middle - size / 2, top: (frame.height - size) / 2 });
  return look({
    name: "spinner",
    style: { alignItems: "center", minHeight: frame.height, color: facts.textColor("drop-down-list", "$textPrimary"), paddingEnd: 2 * middle },
    parts: [
      halo(2 * REACH, at(2 * REACH)),
      words("text"),
      words("content"),
      { name: "arrow", style: { position: "absolute", ...at(24), square: 24, color: "$control" }, glyph: "caret" },
    ],
  });
}
