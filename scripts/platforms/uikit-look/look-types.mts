// The shapes that the builders of a look read and give: the facts of a reference host, and the parts
// that make up a control in a table of looks.

export type Scheme = "light" | "dark";
export type Style = Record<string, unknown>;

export interface Point { x: number; y: number }
export interface Box extends Point { width: number; height: number }
/// The ink in a rect of a picture: its box, how much of it is covered, where its outermost rows and
/// columns are covered most, and its color.
export interface Mark extends Box { area: number; leftY: number; rightY: number; topX: number; bottomX: number; color: string }

export interface Glyph { viewBox: string; d: string; source: string; stroke?: number }
export interface Condition { if: string[]; style: Style }
export interface Part {
  name: string;
  source?: string;
  only?: string[];
  repeat?: string;
  glyph?: string;
  text?: string;
  slot?: string;
  style?: Style;
  when?: Condition[];
  parts?: Part[];
}
/// What a look leaves open, and when.
export interface Open { if?: string[]; what: string }
export interface Look { source: string; open?: Open[]; hands?: string[]; root: Part }

interface ColorEntry { light: string; dark: string; source: string; author?: string }
interface Label { text: string; frame: Box }
export interface Case {
  geometry: { frame: { width: number; height: number } };
  given: { background: string };
  slots: { content: { box: [number, number] }[] };
  parts: { labels: Label[]; pictures: Box[]; margins: { trailing: number }; fieldFrame: Box; textRect: Box };
  scenes: Record<Scheme, { measured: Record<string, Mark> }>;
}

/// The facts of a host (`Facts` of look-facts.mjs) as far as these builders read them.
export interface Facts {
  system: { window: Record<Scheme, string> };
  glyphs: Record<string, Glyph>;
  glyph(name: string, shape: Glyph): void;
  case(id: string): Case;
  frame(id: string): { width: number; height: number };
  probe(id: string, name: string, scheme?: Scheme): Mark;
  color(token: string, id: string, name: string, field?: string): string;
  add(token: string, entry: ColorEntry): void;
}
