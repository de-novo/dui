// The scene types of the pictures and the browser tests, and short forms of their values.
import type { Json } from "../cells.js";

export type SceneDecl = {
  property: string;
  value: Json;
  when?: Json;
  source?: string;
  /** The declaration is one of the browser's own style sheet. */
  userAgent?: true;
};

export type SceneNode = {
  id: string;
  tag?: string;
  role?: string;
  text?: string;
  props?: Record<string, unknown>;
  drawing?: Json;
  style?: SceneDecl[];
  children?: SceneNode[];
  /** `before`, `after`, `firstLetter` or `firstLine` boxes, as extraction writes them. */
  generatedBoxes?: Record<string, SceneNode>;
  symbol?: Json;
  /** On the root: the test fonts of fixtures/cell-fonts the scene draws with. */
  fonts?: CellFont[];
};

/** A test font of the cells, with its bytes (src/cell-fonts.ts). */
export type CellFont = {
  family: string;
  path: string;
  sha256: string;
  bytes: number;
  base64: string;
};

export const length = (value: number, unit = "px"): Json => ({
  kind: "length",
  value,
  unit,
});
export const keyword = (value: string): Json => ({ kind: "keyword", value });
export const decl = (property: string, value: Json, when?: Json): SceneDecl => ({
  property,
  value,
  when,
});
