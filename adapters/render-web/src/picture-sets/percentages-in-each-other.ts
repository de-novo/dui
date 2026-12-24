// Pictures of a box whose size takes a share of a box that has a calculated size, margin or
// padding itself. The share is one of the size that the outer box ends up with.
import type { Json } from "../cells.js";
import { div, picture } from "./kit.js";

type Style = Record<string, Json | string | number>;

/** calc(`share`% + `px`px) */
const sum = (share: number, px: number): Json => ({
  kind: "lengthExpression",
  expression: {
    kind: "sum",
    terms: [
      { kind: "dimension", value: share, unit: "percent" },
      { kind: "dimension", value: px, unit: "px" },
    ],
  },
});

const holder = { width: "200px", height: "120px", background: "#dddddd" };
const wide = { height: "50px", background: "#2255cc" };

/** The property the outer box calculates, the name of the picture, and the outer box. */
const outers: [property: string, name: string, style: Style][] = [
  ["width", "width", { ...wide, width: sum(100, -64) }],
  ["marginEnd", "margin-end", { ...wide, marginEnd: sum(20, 24) }],
  ["marginStart", "margin-start", { ...wide, marginStart: sum(20, 24) }],
  ["paddingStart", "padding", { ...wide, paddingStart: sum(20, 24) }],
  ["height", "height", { width: "150px", background: "#2255cc", height: sum(100, -44) }],
  [
    "paddingTop",
    "padding-top",
    {
      width: "150px",
      height: "100px",
      background: "#2255cc",
      paddingTop: sum(10, 12),
    },
  ],
];

const holders: [name: string, style: Style][] = [
  ["block", { display: "block" }],
  ["column", { display: "flex", direction: "column" }],
];

/** What takes its share: half of the outer box, said plainly and as a calculation. */
const halves: [name: string, half: Json | string][] = [
  ["plain", "50%"],
  ["calculated", sum(50, -4)],
];

export function percentagesInEachOther(): void {
  for (const [property, name, style] of outers)
    for (const [holds, display] of holders)
      for (const [said, half] of halves) {
        const inner = div({ width: half, height: half, background: "#ffcc00" });
        picture(property, `share-in-calculated-${name}-${holds}-${said}`, [
          div({ ...holder, ...display }, [div({ boxSizing: "border-box", ...style }, [inner])]),
        ]);
      }
  itemsOfAFlexBox();
}

/** An item of a column or row shrinks or grows, and its own content takes a share of it. */
function itemsOfAFlexBox(): void {
  const axes: [direction: string, along: string, across: string, least: string][] = [
    ["column", "height", "width", "minHeight"],
    ["row", "width", "height", "minWidth"],
  ];
  for (const [direction, along, across, least] of axes) {
    const items: [name: string, style: Style][] = [
      ["shrunk", { [along]: "280px" }],
      ["shrunk-freely", { [along]: "280px", [least]: "0px" }],
      ["grown", { [along]: "40px", grow: 1 }],
    ];
    const shares: [name: string, size: Json][] = [
      ["half", sum(50, -4)],
      ["less", sum(100, -10)],
      ["more", sum(100, 10)],
    ];
    for (const [name, style] of items)
      for (const [said, size] of shares)
        picture(along, `share-in-${name}-item-of-a-${direction}-${said}`, [
          div({ ...holder, display: "flex", direction }, [
            div({ ...style, [across]: "90px", background: "#2255cc" }, [
              div({ [across]: "50px", [along]: size, background: "#ffcc00" }),
            ]),
          ]),
        ]);
  }
}
