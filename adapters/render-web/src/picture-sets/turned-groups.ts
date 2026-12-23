// Pictures of boxes that a transform turns inside a faded box: the group fades as one, so where
// a turned box lies over another one only the upper one shows (CSS Color 4 §3.2).
import type { Json } from "../cells.js";
import type { SceneNode } from "../fixturelib.js";
import { div, picture } from "./kit.js";

const turn = (degrees: number): Json => ({ transform: [{ rotate: { degrees } }] });

const at = (left: number, top: number, width: number, height: number) => ({
  position: "absolute",
  left: `${left}px`,
  top: `${top}px`,
  width: `${width}px`,
  height: `${height}px`,
});

export function turnedGroupPictures(): void {
  const faded = (children: SceneNode[]) => [
    div(
      {
        position: "relative",
        opacity: 0.5,
        width: "200px",
        height: "110px",
        background: "#eeeeee",
      },
      children,
    ),
  ];
  const scenes: [string, SceneNode[]][] = [
    [
      "holds-turned-boxes",
      faded([
        div({ ...at(30, 30, 100, 6), background: "#2060d0" }),
        div({ ...at(70, 23, 20, 20), background: "#d04020", ...turn(45) }),
        div({ ...at(120, 40, 50, 30), background: "#20a040", ...turn(20) }),
      ]),
    ],
    [
      "holds-turned-text",
      faded([
        div(
          { ...at(40, 35, 110, 30), background: "#ffcc88", color: "#111111", ...turn(15) },
          "Ag Moon",
        ),
      ]),
    ],
    [
      "holds-a-skewed-box",
      faded([
        div({
          ...at(50, 30, 80, 40),
          background: "#8040c0",
          transform: [{ skew: { x: 20, y: 0 } }],
        }),
      ]),
    ],
    [
      "holds-a-turned-border",
      faded([
        div({
          ...at(50, 30, 80, 40),
          background: "#ffffff",
          borderWidth: "3px",
          borderStyle: "solid",
          borderColor: "#0044aa",
          borderRadius: "10px",
          ...turn(30),
        }),
      ]),
    ],
    [
      "holds-a-box-turned-in-depth",
      faded([
        div({
          ...at(50, 25, 90, 50),
          background: "#2060d0",
          transform: [
            { perspective: { distance: { value: 200, unit: "px" } } },
            { rotate3d: { x: 0, y: 1, z: 0, degrees: 40 } },
          ],
        }),
      ]),
    ],
  ];
  for (const [name, children] of scenes) picture("opacity", name, children);
}
