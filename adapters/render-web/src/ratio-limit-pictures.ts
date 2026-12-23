// Pictures of boxes with an aspect ratio and a limit on one axis, in each kind of container.
type Style = Record<string, string | number>;

const holders: Record<string, Style> = {
  flow: { display: "block" },
  row: { display: "flex", direction: "row", alignItems: "start" },
  column: { display: "flex", direction: "column", alignItems: "start" },
  grid: { display: "grid" },
};
const limited: Record<string, Style> = {
  width: { width: "200px", aspectRatio: 4, maxHeight: "30px" },
  height: { height: "40px", aspectRatio: 4, maxWidth: "90px" },
  least: {
    width: "160px",
    aspectRatio: 4,
    maxHeight: "20px",
    minHeight: "30px",
  },
};

/** Items that do not fit beside each other. */
const crowded: Record<string, Style[]> = {
  row: [
    { width: "160px", aspectRatio: 4 },
    { width: "120px", aspectRatio: 4, minHeight: "24px" },
    { height: "20px", aspectRatio: 4 },
  ],
  column: [
    { height: "90px", aspectRatio: 2 },
    { height: "80px", aspectRatio: 2, minWidth: "130px" },
    { width: "60px", aspectRatio: 2 },
  ],
};
const lines: [string, Style][] = [
  ["row", holders.row],
  ["column", holders.column],
  ["row", { ...holders.row, alignItems: "stretch" }],
];

/** Boxes with an aspect ratio and a limit on one axis, or with too little room for them:
 * `[name, holder, items, what is in each]`. */
export const ratioLimitPictures: [string, Style, Style[], Style[]][] = [
  ...Object.entries(holders).map(
    ([name, holder]): [string, Style, Style[], Style[]] => [
      `limits-${name}`,
      holder,
      Object.values(limited),
      [],
    ],
  ),
  ...lines.map(([line, holder]): [string, Style, Style[], Style[]] => [
    `crowded-${line}-${holder.alignItems}`,
    holder,
    crowded[line],
    [{ width: "14px", height: "8px", background: "#ffffff" }],
  ]),
];
