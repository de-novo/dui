// Pictures of rows and grids that align their items on one baseline. The items have different
// font sizes, so standing on their bottom edges looks different.
import { type SceneNode } from "../fixturelib.js";
import { type Style, div, el, picture, px } from "./kit.js";

const small = (style: Style = {}) =>
  div({ background: "#ddddff", fontSize: "12px", ...style }, "Ag");
const large = (style: Style = {}) =>
  div({ background: "#ffdddd", fontSize: "34px", ...style }, "Bg");
const row = (style: Style, items: SceneNode[]) =>
  div({ display: "flex", background: "#eeeeee", alignItems: "baseline", ...style }, items);

export function baselineRows(): void {
  picture("alignItems", "baseline-font-sizes", [row({}, [small(), large(), small()])]);
  picture("alignItems", "baseline-own-room", [
    row({ height: "90px" }, [small({ paddingTop: "10px" }), large({ marginTop: "6px" })]),
  ]);
  picture("alignItems", "baseline-wrapped", [
    row({ wrap: "wrap", width: "90px" }, [small(), large(), large(), small()]),
  ]);
  picture("alignItems", "baseline-nested", [
    row({}, [
      large(),
      div({ background: "#ddffdd" }, [small({ paddingTop: "4px" }), large()]),
      row({ background: "#ffffdd" }, [small(), large({ fontSize: "20px" })]),
    ]),
  ]);
  picture("alignItems", "baseline-grid", [
    row({ display: "grid", gridTemplateColumns: { kind: "tracks", tracks: [px(40), px(60)] } }, [
      small(),
      large(),
      large(),
      small(),
    ]),
  ]);
  picture("alignItems", "baseline-controls", [
    row({}, [
      large(),
      el("input", { width: "60px" }, [], { type: "text", value: "Ag" }),
      el("input", {}, [], { type: "checkbox" }),
      el("button", {}, "Go"),
      div({ width: "20px", height: "12px", background: "#2255cc" }),
    ]),
  ]);
  picture("alignSelf", "baseline-font-sizes", [
    row({ alignItems: "start" }, [
      small({ alignSelf: "baseline" }),
      large({ alignSelf: "baseline" }),
      small(),
    ]),
  ]);
}
