// A window of the application, the tooltip over it and the lists that a field or a combo box opens.
import { look } from "./shared.mjs";
import { FRAME, framed } from "./window-frame.mjs";

const PLAIN = "window-plain";
const SOLID = "has:solid";

/// The window fills its place, and only one that no compositor draws has a frame. `bare` says that
/// the inner lines have the color of the window while it has the focus and no edge to pull.
export function appWindow(facts, { line, inside, bare = false }) {
  const above = facts.node(PLAIN, "headerbar");
  const { when, parts } = framed(facts, PLAIN, { above, line, inside });
  const hidden = ["has:maximized", "has:fullscreen"].map((state) => ({ if: [state, "!inactive"], style: { borderColor: "$window" } }));
  const edges = bare ? parts.map((part) => (part.name === "edge" ? part : { ...part, when: hidden })) : parts;
  const { paddingX, paddingTop, paddingBottom } = when[0].style;
  const entry = look(
    {
      name: "window",
      style: { direction: "column", width: "fill", height: "fill", background: "$window", color: "$text" },
      when: [
        { if: [SOLID], style: { paddingX, paddingTop, paddingBottom } },
        { if: [SOLID, "has:fullscreen"], style: { paddingTop: FRAME } },
      ],
      parts: [
        ...edges,
        { name: "title-bar", only: ["!has:fullscreen"], style: { direction: "column", position: "relative" }, slot: "title-bar" },
        { name: "content", type: "body", style: { direction: "column", grow: 1 }, when: [{ if: [SOLID], style: { paddingX: FRAME - paddingX } }], slot: "content" },
      ],
    },
    [{ if: ["!has:solid", "!has:maximized", "!has:fullscreen"], what: "The round corners and the shadow of a window on a desktop that composes" }],
  );
  return { ...entry, hands: ["number:solid"] };
}

const EDGE = 1;
/// Black or the color of a text, most of it, below a light line.
export function tooltip(facts, fill) {
  const [first, wide] = [facts.label("tooltip").frame, facts.size("tooltip-long")];
  return look(
    {
      name: "tooltip",
      type: "body",
      style: {
        maxWidth: wide.width,
        paddingX: first.x - EDGE,
        paddingY: first.y - EDGE,
        border: EDGE,
        borderColor: facts.paint("tooltip", "edge", "#ffffff/0.1"),
        borderRadius: facts.radius("tooltip"),
        fillLayers: { kind: "fillLayers", layers: [{ paint: { kind: "solid", color: facts.paint("tooltip", "fill", fill) }, clip: "paddingBox" }] },
        color: facts.ink("tooltip", "label", "#ffffff"),
      },
      parts: ["text", "content"].map((name) => ({ name, style: { shrink: 1, minWidth: 0 }, slot: name })),
    },
    ["How long a line may be: the longest that was measured is taken"],
  );
}
