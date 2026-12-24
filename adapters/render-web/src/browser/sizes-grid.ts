import { Json, keywordCss, lengthCss, RenderInput, scalarCss } from "./values.js";

export function sizeCss(value: Json | undefined, input: Required<RenderInput>): string | undefined {
  const keyword = keywordCss(value);
  if (keyword === "auto") return "auto";
  if (keyword === "fill") return "100%";
  if (keyword === "fit") return "fit-content";
  if (keyword === "none") return "none";
  return scalarCss(value, input);
}

export function flexBasisCss(
  value: Json | undefined,
  input: Required<RenderInput>,
): string | undefined {
  const keyword = keywordCss(value);
  if (keyword) return keyword;
  return scalarCss(value, input);
}

export function gridAreasCss(value: Json | undefined): string | null {
  if (!value) return null;
  if (value.kind === "keyword" && value.value === "none") return "none";
  if (value.kind !== "gridAreas" || !Array.isArray(value.rows) || !value.rows.length) return null;
  return (value.rows as (string | null)[][])
    .map((row) => `"${row.map((cell) => cell ?? ".").join(" ")}"`)
    .join(" ");
}

export function gridLineCss(value: Json | undefined): string | null {
  if (!value) return null;
  if (value.kind === "number") return String(value.value);
  if (value.kind !== "gridLine" || typeof value.name !== "string") return null;
  const index = typeof value.index === "number" ? value.index : undefined;
  if (value.span) return index !== undefined ? `span ${index} ${value.name}` : `span ${value.name}`;
  return index !== undefined ? `${index} ${value.name}` : value.name;
}

export function isDefiniteGridLine(value: Json | undefined): boolean {
  return value?.kind === "number" || (value?.kind === "gridLine" && !value.span);
}

export function trackCss(track: Json | string, input: Required<RenderInput>): string {
  if (typeof track === "string") return track;
  if (track.fr !== undefined) return `${track.fr}fr`;
  if (track.min !== undefined)
    return `minmax(${trackCss(track.min, input)}, ${trackCss(track.max, input)})`;
  return lengthCss(track, input);
}
