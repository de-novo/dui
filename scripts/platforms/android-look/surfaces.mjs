import { android } from "../../../adapters/native-map/rust.mts";
// Surfaces that hold the content of the application, and the marks the framework adds to it.
const { centred, look, rule, text } = android.views;

/// A picture as large as it is, with a turned corner at its end.
export function avatar(facts) {
  const { edge, corner } = facts.probe("avatar-empty", "corner");
  facts.paint("avatar-empty", "edge", "$badgeEdge");
  facts.paint("avatar-empty", "inner", "$badgeCorner");
  const leg = (color, glyph) => ({ name: glyph, only: ["!disabled"], style: { position: "absolute", right: 0, bottom: 0, square: 16, color }, glyph });
  if (edge > 16 || corner > edge) throw new Error("the corner of a badge is larger than its drawing");
  return look({ name: "badge", style: { overflow: "hidden" }, parts: [text("content"), leg("$badgeEdge", "badgeEdge"), leg("$badgeCorner", "badgeCorner")] });
}

/// Colors that follow each other along a side, one for each pixel of the picture.
const along = (runs, angle, from, length) => {
  const stops = runs.flatMap(([start, size, color]) => [start, start + size - 0.5].filter((at, index, all) => !index || at !== all[0]).map((at) => ({ color, start: { value: Math.round(((at + 0.25 - from) / length) * 1e4) / 100, unit: "percent" } })));
  return { kind: "fillLayers", layers: [{ paint: { kind: "linearGradient", angle, stops } }] };
};

/// The frame of a popup is a picture that Android stretches: each side has its own soft edge.
export function popover(facts) {
  const id = "popover-larger";
  const [{ x, y }, { width, height }] = [facts.view(id, "View"), facts.size(id)];
  const [box, plain] = [facts.view("popover", "View"), facts.size("popover")];
  const [right, bottom] = [plain.width - box.x - box.width, plain.height - box.y - box.height];
  const [row, column] = [facts.probe(id, "row"), facts.probe(id, "column")];
  const cut = (runs, from, to) => runs.map(([start, size, paint]) => [Math.max(start, from), Math.min(start + size, to) - Math.max(start, from), paint]).filter(([, size]) => size > 0);
  const side = (name, place, runs, angle, from, length) => ({ name, style: { position: "absolute", ...place, fillLayers: along(cut(runs, from, from + length), angle, from, length) } });
  const face = facts.probe(id, "fill");
  facts.paint(id, "fill", face);
  return look({
    name: "surface",
    style: { direction: "column", padding: [y, right, bottom, x], color: "$textPrimary" },
    parts: [
      { name: "face", style: { position: "absolute", left: x, right, top: y, bottom, background: face } },
      side("left", { left: 0, width: x, top: y, bottom }, row, 90, 0, x),
      side("right", { right: 0, width: right, top: y, bottom }, row, 90, width - right, right),
      side("top", { left: 1, right: 1, top: 0, height: y }, column, 180, 0, y),
      side("bottom", { left: 1, right: 1, bottom: 0, height: bottom }, column, 180, height - bottom, bottom),
      { name: "content", style: { direction: "column" }, when: [rule(["variant:horizontal"], { height: "fill" })], slot: "content" },
    ],
  });
}

/// The text toast of a current Android, which the system draws with the application's icon.
export function toast(facts) {
  const [plain, full] = [facts.label("toast").frame, facts.label("toast-icon").frame];
  const icon = facts.view("toast-icon", "ImageView");
  return look({
    name: "toast",
    style: { alignItems: "center", minHeight: facts.size("toast").height, paddingX: plain.x, borderRadius: facts.corner("toast"), background: facts.paint("toast", "fill", "$background"), color: facts.textColor("toast", "$textPrimary"), elevation: facts.elevation("toast"), maxWidth: 300 },
    parts: [
      { name: "icon", style: { square: icon.width, marginY: icon.y, marginEnd: full.x - icon.x - icon.width }, slot: "icon" },
      text("text", "body1", { paddingY: plain.y }),
      text("content", "body1", { paddingY: plain.y }),
    ],
  });
}

/// The view answers the color of plain text; the link takes the accent of the theme.
export function link(facts) {
  facts.textColor("link", "$textTertiary");
  return look({ name: "text", type: "body1", style: { color: "$accent", textDecorationLine: "underline" }, parts: [text("content"), text("label")] });
}

export function menuSeparator(facts) {
  const { height } = facts.size("menu-separator");
  const line = facts.view("menu-separator", "ImageView");
  return look({ name: "room", style: { height, width: "fill", paddingTop: line.y }, parts: [{ name: "line", style: { height: line.height, width: "fill", background: facts.paint("menu-separator", "line", "$divider") } }] });
}

/// The bar of a view that scrolls, at the start of the content. Without a stated `extent` the
/// box scrolls by itself, with the measured thickness unless the app sets its own.
export function scrollbar(facts) {
  const [, width] = facts.run("scrollbar", "across", "$scrollThumb").parts[0];
  const [, height] = facts.run("scrollbar.horizontal", "across", "$scrollThumb").parts[0];
  const thickness = (value) => ({ author: "scrollbarThickness", else: value });
  const automatic = ["!has:extent", "!given:scrollbarThickness", "!given:scrollbarWidth=none"];
  const thumb = (name, only, style) => ({ name, only: ["has:extent", "!given:scrollbarWidth=none", only], style: { position: "absolute", background: "$scrollThumb", ...style } });
  const extent = { times: "extent", percent: 100 };
  return look(
    {
      name: "box",
      style: { width: "fill", height: "fill", overflow: "auto", scrollbarColor: "$scrollThumb #00000000", direction: "column" },
      when: [
        rule(["has:extent"], { overflow: "hidden" }),
        rule(["!has:extent", "given:scrollbarGutter=stable", "variant:horizontal", "!given:scrollbarWidth=none"], { overflowX: "scroll", overflowY: "hidden" }),
        rule([...automatic, "!variant:horizontal"], { scrollbarThickness: width }),
        rule([...automatic, "variant:horizontal"], { scrollbarThickness: height }),
      ],
      parts: [
        { name: "content", style: { direction: "column" }, when: [rule(["variant:horizontal"], { height: "fill" })], slot: "content" },
        thumb("thumb", "!variant:horizontal", { right: 0, top: 0, width: thickness(width), height: extent }),
        thumb("lying", "variant:horizontal", { left: 0, bottom: 0, height: thickness(height), width: extent }),
      ],
    },
    [{ if: ["!given:scrollbarWidth=none"], what: "Where the thumb stands follows the scroll position; the thumb fades away when nothing scrolls" }],
  );
}

/// A row that shows the chosen item in its middle. Its neighbours lie under it.
export function carousel(facts) {
  const [first, second] = [0, 1].map((at) => facts.view("carousel", "View", at));
  const overlap = (first.x + first.width - second.x) / 2;
  const faint = Math.round(facts.opacity("carousel", "beside") * 100) / 100;
  return look(
    {
      name: "row",
      style: { ...centred, width: "fill", overflow: "hidden" },
      parts: [{ name: "item", style: { opacity: faint, marginX: -overlap }, when: [rule(["current"], { opacity: 1, zIndex: 1 })], repeat: "slot:content", slot: "item" }],
    },
    ["Where the items stand follows the scroll position"],
  );
}
