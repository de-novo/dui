// Slides whose length is that of the container, not only of the node that moves. They are
// shares of both, so one model is right at every size of the screen. A distance that the
// platform itself counts in pixels takes the sizes of the fact.
import { gap, isRecord, prepare } from "./motion-table.mjs";

const AXES = { x: "width", y: "height" };

/** The size of the content or its box along one axis. */
export const extentOf = (sizes, name, axis) => {
  const length = sizes?.[name]?.[AXES[axis]];
  return Number.isFinite(length) ? length : gap("containerSize", name);
};

export function throughContainer({ towards, align, share }, values, phase, { rtl, sizes, alignment }) {
  const point = values[align] ?? alignment ?? "TopStart";
  return prepare("slide", {
    side: String(values[towards]), rtl: !!rtl, key: share, share: values[share], enter: phase === "enter",
    alignment: isRecord(point) || Array.isArray(point) ? point : String(point),
    sizes: { containerBefore: sizes?.containerBefore, container: sizes?.container },
  });
}

export function toContainerEdge({ edge }, values, { rtl }) {
  return prepare("slide", { side: String(values[edge]), rtl: !!rtl });
}
