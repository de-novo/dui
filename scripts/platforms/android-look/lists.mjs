import { android } from "../../../adapters/native-map/rust.mts";
// Rows, their dividers, bars and tabs.
const { centred, look, rule, text } = android.views;

export function divider(facts) {
  const { height } = facts.size("divider");
  return look({ name: "line", style: { height, width: "fill", background: "$divider" }, when: [rule(["variant:vertical"], { width: height, height: "fill" })] });
}

export function list(facts) {
  const [first, second] = [0, 1].map((at) => facts.view("list", "TextView", at));
  const line = second.y - first.y - first.height;
  return look({
    name: "list",
    style: { direction: "column", width: "fill" },
    parts: [
      {
        name: "row",
        style: { direction: "column" },
        repeat: "slot:content",
        parts: [
          { name: "item", style: { direction: "column" }, slot: "item" },
          { name: "line", only: ["!last"], style: { height: line, background: "$divider" } },
        ],
      },
    ],
  });
}

export function listRow(facts) {
  const [plain, double] = [facts.size("list-row"), facts.size("list-row-two-lines")];
  const side = facts.label("list-row").frame.x;
  const color = facts.textColor("list-row", "$textPrimary");
  // A row with one choice of a dialog, whose mark stands where a radio button has it.
  const [choice, words] = [facts.size("list-row.choice"), facts.label("list-row.choice").frame];
  const mark = facts.size("radio-button").height;
  const inset = (words.x - mark) / 2;
  const isChoice = (style) => rule(["variant:choice"], style);
  return look({
    name: "row",
    style: { alignItems: "center", minHeight: plain.height, width: "fill", paddingX: side, gap: 16, color },
    when: [rule(["variant:multiple-choice|checked-text"], { paddingX: 0, gap: 7, minHeight: 0 }), rule(["slot:supporting-text"], { minHeight: double.height }), rule(["selected"], { background: "$highlight" }), rule(["disabled"], { color: "$disabled" }), isChoice({ minHeight: choice.height, paddingStart: inset, gap: inset, color: facts.textColor("list-row.choice", "$choice") })],
    parts: [
      { name: "choice", only: ["variant:choice"], style: { square: mark }, parts: [{ name: "radio", use: { kind: "radio-button", inherit: ["checked", "disabled"] } }] },
      { name: "icon", style: { square: 24, color: "$control" }, slot: "icon" },
      { name: "leading", slot: "leading" },
      {
        name: "texts",
        style: { direction: "column", grow: 1, shrink: 1 },
        // Two lines begin below the top of the row, whatever is left under them.
        when: [rule(["slot:supporting-text"], { alignSelf: "start", marginTop: facts.label("list-row-two-lines").frame.y })],
        parts: [...["title", "content"].map((name) => ({ ...text(name, "subhead"), when: [isChoice({ fontSize: 18 }), rule(["variant:multiple-choice|checked-text"], { fontSize: 14 })] })), text("supporting-text", "body1", { color: facts.textColor("list-row-two-lines", "$textPrimary", 1) })],
      },
      { name: "trailing", slot: "trailing" },
      { name: "mark", only: ["checked", "!slot:trailing", "!variant:choice|multiple-choice|checked-text"], style: { square: 18, color: "$accent" }, glyph: "check" },
      // A CheckedTextView with the multiple-choice indicator reserves a 32dp target.
      { name: "checked-box", only: ["variant:multiple-choice", "checked"], style: { square: 18, marginEnd: 7, color: "$accent" }, glyph: "checkedBox" },
      { name: "empty-box", only: ["variant:multiple-choice", "!checked"], style: { square: 18, marginEnd: 7, borderRadius: 2, border: 2, borderColor: "$control" } },
    ],
  });
}

export function tabStrip() {
  return look({
    name: "strip",
    style: { width: "fill" },
    parts: [{ name: "tab", style: { grow: 1, shrink: 1, flexBasis: 0, minWidth: 80, direction: "column" }, repeat: "slot:content", slot: "item" }],
  });
}

export function tab(facts) {
  const line = facts.run("tab-strip", "column", "$accent");
  // The name of a tab is a view of its own, whose line starts at its edge.
  const words = (name) => text(name, undefined, { maxWidth: 180, textAlign: "start" });
  return look({
    name: "tab",
    type: "button",
    style: { ...centred, height: facts.size("tab-strip").height, width: "fill", paddingX: 16, color: facts.textColor("tab-strip", "$textSecondary", 1) },
    when: [rule(["selected"], { color: facts.textColor("tab-strip", "$textPrimary") })],
    parts: [
      { name: "icon", style: { square: 24 }, slot: "icon" },
      words("label"),
      words("content"),
      { name: "line", only: ["selected"], style: { position: "absolute", left: 0, right: 0, bottom: 0, height: line.length, background: "$accent" } },
    ],
  });
}

export function textLabel(facts) {
  // The text stands in the view itself, whose width breaks its lines and whose limits hold for it.
  const words = (name) => text(name, undefined, { display: "contents" });
  // `TextView` cuts its ink at the sides of the place of its text, and lets a shadow out.
  const cut = { overflowX: "clip", overflowClipBox: "content-box" };
  return look({ name: "text", type: "body1", style: { display: "block", ...cut, color: facts.textColor("text-label", "$textTertiary") }, when: [rule(["variant:primary"], { color: facts.textColor("text-label.primary", "$textPrimary") }), rule(["given:textShadow"], { overflowX: "visible" })], parts: [words("content"), words("text")] });
}

export function tooltip(facts) {
  const [box, label] = [facts.view("tooltip", "TextView"), facts.label("tooltip").frame];
  const [x, y] = [label.x - box.x, label.y - box.y];
  return look({
    name: "tooltip",
    style: { maxWidth: 256, padding: [y, x, y, x], margin: box.x, borderRadius: facts.corner("tooltip"), background: "$tooltip", color: "$onTooltip" },
    parts: [text("text", "caption"), text("content", "caption")],
  });
}
