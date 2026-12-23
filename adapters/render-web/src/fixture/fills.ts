// The reference CSS of colours, backgrounds and fill layers.
import type { Json } from "../cells.js";
import { gradientCss } from "../gradient-css.js";
import {
  type ReferenceCase,
  type View,
  lengthCss,
  push,
  pushColor,
  pushKeyword,
  pushNumber,
} from "./values.js";

function fillAxisCss(axis: Json | undefined, view: View): string {
  const alignment = Number(axis?.alignment ?? 0) * 100;
  const offset = axis?.offset ? lengthCss(axis.offset, view) : undefined;
  if (!offset) return `${alignment}%`;
  if (alignment === 0) return offset;
  if (alignment === 100 && offset.startsWith("-")) return `calc(100% - ${offset.slice(1)})`;
  return `calc(${alignment}% + ${offset})`;
}

export function fillPositionCss(position: Json | undefined, view: View): string {
  return `${fillAxisCss(position?.x, view)} ${fillAxisCss(position?.y, view)}`;
}

function fillPaintCss(paint: Json, view: View): string | undefined {
  switch (paint.kind) {
    case "solid":
      return `linear-gradient(${paint.color}, ${paint.color})`;
    case "linearGradient":
    case "radialGradient":
    case "conicGradient":
      return gradientCss(
        paint,
        (value) => lengthCss(value, view),
        (value) => fillPositionCss(value, view),
      );
    case "image": {
      const reference = paint.reference;
      if (reference?.kind === "external") return `url(${JSON.stringify(reference.url)})`;
      return undefined;
    }
    default:
      return undefined;
  }
}

function fillRepeatCss(repeat: Json | undefined): string {
  const mode = (value: string | undefined) =>
    String(value ?? "repeat").replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
  if (!repeat) return "repeat";
  return `${mode(repeat.x)} ${mode(repeat.y)}`;
}

function fillSizeCss(size: Json | undefined, view: View): string {
  if (!size) return "auto";
  switch (size.kind) {
    case "cover":
    case "contain":
      return size.kind;
    case "explicit": {
      const width = size.width ? lengthCss(size.width, view) : "auto";
      const height = size.height ? lengthCss(size.height, view) : "auto";
      return `${width} ${height}`;
    }
    default:
      return "auto";
  }
}

function fillBoxCss(box: Json | string | undefined, fallback: string): string {
  return String(box ?? fallback).replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
}

function fillLayersCss(value: Json | undefined, view: View): string[] {
  if (!value || value.kind !== "fillLayers") return [];
  const layers = [...(value.layers ?? [])].reverse();
  const images: string[] = [];
  const sizes: string[] = [];
  const positions: string[] = [];
  const repeats: string[] = [];
  const origins: string[] = [];
  const clips: string[] = [];
  for (const layer of layers) {
    const image = fillPaintCss(layer.paint, view);
    if (!image) continue;
    images.push(image);
    sizes.push(fillSizeCss(layer.size, view));
    positions.push(fillPositionCss(layer.position, view));
    repeats.push(fillRepeatCss(layer.repeat));
    origins.push(fillBoxCss(layer.origin, "padding-box"));
    clips.push(fillBoxCss(layer.clip, "border-box"));
  }
  return [
    `background-image: ${images.length ? images.join(", ") : "none"}`,
    `background-size: ${sizes.join(", ") || "auto"}`,
    `background-position: ${positions.join(", ") || "0% 0%"}`,
    `background-repeat: ${repeats.join(", ") || "repeat"}`,
    `background-origin: ${origins.join(", ") || "padding-box"}`,
    `background-clip: ${clips.join(", ") || "border-box"}`,
  ];
}

/** Colours, backgrounds, opacity and fill layers. Tells whether the property is one of them. */
export function colorPaintCss({ property, value, view, css }: ReferenceCase): boolean {
  switch (property) {
    case "color":
      pushColor(css, "color", value);
      break;
    case "backgroundClip":
      pushKeyword(css, "background-clip", value);
      break;
    case "background":
      pushColor(css, "background-color", value);
      break;
    case "borderColor":
      pushColor(css, "border-color", value);
      break;
    case "opacity":
      pushNumber(css, "opacity", value);
      break;
    case "zoom":
      if (value.kind === "number") push(css, "zoom", String(value.value));
      else pushKeyword(css, "zoom", value);
      break;
    case "fillLayers":
      css.push(...fillLayersCss(value, view));
      break;
    default:
      return false;
  }
  return true;
}
