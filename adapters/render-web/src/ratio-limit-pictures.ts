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
  least: { width: "160px", aspectRatio: 4, maxHeight: "20px", minHeight: "30px" },
};

/** Boxes with an aspect ratio and a limit on one axis: `[name, holder, items]`. */
export const ratioLimitPictures: [string, Style, Style[]][] = Object.entries(holders).map(
  ([name, holder]) => [`limits-${name}`, holder, Object.values(limited)],
);
