// Pictures of icon sets, as elements of the page: a symbol is as tall as its font size and
// centered in its box. `replacedContentFit: contain` scales it to the box.
import type { Json } from "./cells.js";

// The page gets the source of each function, so none of them uses anything outside itself.

/** The elements that draw a symbol, or undefined when this renderer has no picture of it. */
export function symbolNode(node: Json, from: Json): Json | undefined {
  const { drawing, glyph } = node.symbol;
  const literal = (value: unknown): Json => ({ kind: "literal", value });
  const style = (values: Record<string, Json>) =>
    Object.entries(values).map(([property, value]) => ({ property, value, from }));
  const keyword = (value: string) => ({ kind: "keyword", value });
  const length = (value: number, unit: string) => ({ kind: "length", value, unit });
  const scaled = (node.style ?? []).some(
    (item: Json) => item.property === "replacedContentFit" && item.value?.value === "contain",
  );
  const part = (kind: string, rest: Json): Json => ({
    kind,
    id: `${node.id}/symbol`,
    location: node.location,
    ...rest,
  });
  let wide = 1;
  let content: Json;
  if (drawing) {
    wide = drawing.width / drawing.height;
    content = part("element", {
      tag: "svg",
      props: { viewBox: literal(`0 0 ${drawing.width} ${drawing.height}`) },
      style: style({
        display: keyword("block"),
        width: scaled ? length(100, "percent") : length(wide, "em"),
        height: scaled ? length(100, "percent") : length(1, "em"),
      }),
      children: drawing.paths.map((path: Json, index: number) => ({
        ...part("element", {
          tag: "path",
          props: {
            d: literal(path.data),
            fill: literal("currentColor"),
            "fill-rule": literal(path.evenOdd ? "evenodd" : "nonzero"),
            opacity: literal(String(path.opacity ?? 1)),
          },
        }),
        id: `${node.id}/symbol/${index}`,
      })),
    });
  } else if (glyph?.asset && !scaled) {
    content = part("text", { parts: [literal(glyph.character)] });
  } else return undefined;
  return {
    ...node,
    symbol: undefined,
    tag: "span",
    style: [
      ...style({
        display: keyword("inline-flex"),
        justifyContent: keyword("center"),
        alignItems: keyword("center"),
        width: length(wide, "em"),
        height: length(1, "em"),
        ...(glyph
          ? {
              fontFamily: keyword(`dui-symbol-${glyph.asset.split(".")[0]}`),
              lineHeight: { kind: "number", value: 1 },
              whiteSpace: keyword("nowrap"),
            }
          : {}),
      }),
      ...(node.style ?? []).filter((item: Json) => item.property !== "replacedContentFit"),
    ],
    children: [content],
  };
}

/** Installs the icon fonts that come with the model. */
export function installSymbolFonts(model: Json, assetBaseUrl: string): Promise<unknown> {
  const assets = new Set<string>();
  const collect = (value: unknown): void => {
    if (!value || typeof value !== "object") return;
    const asset = (value as Json).symbol?.glyph?.asset;
    if (typeof asset === "string") assets.add(asset);
    for (const child of Object.values(value)) collect(child);
  };
  collect(model.components);
  return Promise.all(
    [...assets].map((asset) => {
      // The weight is an axis of the font or nothing; it is never synthesized.
      const font = new FontFace(
        `dui-symbol-${asset.split(".")[0]}`,
        `url("${new URL(asset, assetBaseUrl).href}")`,
        {
          weight: "1 1000",
        },
      );
      document.fonts.add(font);
      return font.load().catch(() => undefined);
    }),
  );
}
