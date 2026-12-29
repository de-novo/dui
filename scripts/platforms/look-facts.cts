// Node owns the live objects shared by the table builders. Handles last for one
// synchronous call. The scalar round export needs neither handles nor a copy.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const target = process.env.CARGO_TARGET_DIR ?? resolve(__dirname, "../../target");
const file = resolve(target, "wasm32-unknown-unknown/release/examples/look_tools.wasm");

let values: any[] = [];
let failure: string | undefined;
let view: Buffer | undefined;
function memory() {
  const buffer = instance().memory.buffer;
  if (!view || view.buffer !== buffer) view = Buffer.from(buffer);
  return view;
}

function handle(value: unknown) {
  return value === undefined ? 0 : value === null ? 1 : values.push(value) - 1;
}

// Only Rust string literals have stable addresses across calls.
const literals = new Map<number, string>();
const objects = {
  required: (object: number, key: number) => handle(values[object][values[key]]),
  invoke: (fn: number, args: number) => handle(Reflect.apply(values[fn], undefined, values[args])),
  look_hypot: Math.hypot,
  look_cos: Math.cos,
  look_sin: Math.sin,
  look_atan2: Math.atan2,
  parse_channel: (hex: number, start: number) => parseInt(values[hex].slice(start, start + 2), 16),
  stringify: (value: number) => handle(JSON.stringify(values[value])),
  parse: (value: number) => handle(JSON.parse(values[value])),
  equal: (a: number, b: number) => values[a] === values[b],
  literal(ptr: number, len: number) {
    const key = len * 4294967296 + ptr;
    let value = literals.get(key);
    if (value === undefined) {
      value = memory().toString("utf8", ptr, ptr + len);
      literals.set(key, value);
    }
    return handle(value);
  },
  get: (value: number, key: number) => handle(values[value]?.[values[key]]),
  put(value: number, key: number, item: number) {
    values[value][values[key]] = values[item];
  },
  remove(value: number, key: number) {
    delete values[value][values[key]];
  },
  keys: (value: number) => handle(Object.keys(values[value])),
  object: () => handle({}),
  array: () => handle([]),
  number: handle,
  numeric: (value: number) => Number(values[value]),
  truth: (value: number) => Boolean(values[value]),
  kind(value: number) {
    const v = values[value];
    if (typeof v === "number") return 1;
    return v && typeof v === "object" && !Array.isArray(v) ? 2 : 0;
  },
  string: (ptr: number, len: number): number => handle(memory().toString("utf8", ptr, ptr + len)),
  length(value: number) {
    return Buffer.byteLength(String(values[value]));
  },
  copy_bytes(value: number, ptr: number, len: number) {
    memory().write(String(values[value]), ptr, len, "utf8");
  },
  type_error(message: number) {
    throw new TypeError(values[message]);
  },
  failure(value: number) {
    failure = values[value];
  },
};

function load() {
  try {
    return new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array(readFileSync(file))), {
      objects,
    });
  } catch (cause) {
    throw new Error("Build the look tools first with npm run build:native-map", { cause });
  }
}
type Operation =
  | "gtk_faded"
  | "gtk_resolve"
  | "gtk_marks"
  | "gtk_kinds"
  | "gtk_control"
  | "gtk_alias"
  | "gtk_palette"
  | "gtk_font"
  | "gtk_node"
  | "gtk_probe"
  | "gtk_radius"
  | "gtk_shows"
  | "gtk_paint"
  | "gtk_dims"
  | "gtk_share"
  | "gtk_ink"
  | "gtk_shown"
  | "gtk_box"
  | "plain_shape"
  | "brightest"
  | "edge_light"
  | "color_byte"
  | "film_color"
  | "veil_color"
  | "opacity"
  | "corner_at"
  | "size_name"
  | "uikit_icon_room"
  | "uikit_switch_overlap"
  | "uikit_label"
  | "uikit_weight"
  | "uikit_font"
  | "uikit_ink"
  | "uikit_type"
  | "uikit_text"
  | "uikit_open"
  | "uikit_chosen"
  | "uikit_selectable"
  | "uikit_placed"
  | "uikit_seen"
  | "uikit_pair"
  | "uikit_apart"
  | "uikit_tinted"
  | "uikit_steady"
  | "uikit_glass"
  | "apple_sized"
  | "apple_boxes"
  | "apple_marks"
  | "apple_placed"
  | "mark_position"
  | "size_only"
  | "mark_note"
  | "mac_reason_for"
  | "case_sources"
  | "phone_scenes"
  | "build_control"
  | "appkit_hex_byte"
  | "appkit_hairline"
  | "appkit_rings"
  | "appkit_disc"
  | "appkit_lights"
  | "appkit_shadows"
  | "appkit_layers"
  | "appkit_cast"
  | "appkit_glass"
  | "appkit_word"
  | "appkit_through"
  | "appkit_palette"
  | "appkit_finish_palette"
  | "appkit_twins"
  | "appkit_like"
  | "appkit_bordered"
  | "appkit_swift_buttons"
  | "appkit_pale_glass"
  | "appkit_clear_glass"
  | "appkit_prominent_glass"
  | "appkit_control"
  | "apple_inactive"
  | "apple_rounded"
  | "apple_plain"
  | "apple_without"
  | "apple_text"
  | "apple_selectable"
  | "apple_label_width"
  | "apple_cell"
  | "control_registry"
  | "panel_system"
  | "panel_table"
  | "phone_bars"
  | "phone_glass"
  | "bar_ground"
  | "item_styles"
  | "shared_glass"
  | "pad_columns"
  | "pad_tabs"
  | "lookup"
  | "read_channels"
  | "is_near"
  | "composite"
  | "color"
  | "add"
  | "glyph"
  | "text"
  | "probe"
  | "system_token"
  | "changed"
  | "shades";
type LookExports = Record<Operation, () => number> & {
  memory: WebAssembly.Memory;
  look_round(n: number): number;
};

// Several generators import shared table writers without reading any probes.
let wasm: LookExports | undefined;
function instance() {
  return (wasm ??= load().exports as LookExports);
}

function call(
  method: Operation,
  receiver: unknown,
  a?: unknown,
  b?: unknown,
  c?: unknown,
  d?: unknown,
  e?: unknown,
  f?: unknown,
) {
  const outer = values;
  values = [undefined, null, true, false, receiver, a, b, c, d, e, f];
  try {
    const result = instance()[method]();
    if (failure !== undefined) throw new Error(failure);
    return values[result];
  } finally {
    failure = undefined;
    values = outer;
  }
}

export const round = (n: number) => instance().look_round(n);
export const channels = (hex: string) => call("read_channels", null, hex);
export const near = (a: string, b: string) => call("is_near", null, a, b);
export const over = (a: string, b: string) => call("composite", null, a, b);
export const changed = (usual: object, own: object, noise = 0) =>
  call("changed", null, usual, own, noise);
export const shadesOfTint = (colors: object, tints: object, options: object) =>
  call("shades", null, colors, tints, options);

type Measurements = { cases: object; colors?: object; system?: { spacing?: object } };
class Cases {
  cases: object;
  colors?: object;
  constructor(measured: Measurements, colors?: object) {
    this.cases = measured.cases;
    this.colors = colors;
  }
  case(id: string) {
    return call("lookup", this, id);
  }
}

// Node enumerates the builders and retains the current measurement objects.
export function gtkControls(gtk: boolean) {
  const kinds: string[] = call("gtk_kinds", null);
  return Object.fromEntries(
    kinds.map((kind) => [kind, (facts: GtkFacts) => call("gtk_control", facts, gtk, kind)]),
  );
}
export const gtkAlias = (kind: string) => (entry: object) => call("gtk_alias", entry, kind);
export const gtkPalette = (facts: GtkFacts, gtk: boolean) => call("gtk_palette", facts, gtk);
export const gtkMarks = () => call("gtk_marks", null);

export class GtkFacts extends Cases {
  radiusScale = 2;
  size(id: string) {
    return this.case(id).geometry.frame;
  }
  node(id: string, name: string, at = 0) {
    return call("gtk_node", this, id, name, at);
  }
  label(id: string, at = 0) {
    return this.case(id).parts.labels[at];
  }
  font(id: string, at = 0) {
    return call("gtk_font", this, id, at);
  }
  probe(id: string, name: string, scene = "light") {
    return call("gtk_probe", this, id, name, scene);
  }
  radius(id: string, name = "radius") {
    return call("gtk_radius", this, id, name, this.radiusScale);
  }
  resolve(color: string, scheme: string) {
    return call("gtk_resolve", this, color, scheme);
  }
  faded(color: string, opacity: number, scheme: string) {
    return call("gtk_faded", this, color, opacity, scheme);
  }
  shows(color: string, paint: string, scheme: string) {
    return call("gtk_shows", this, color, paint, scheme);
  }
  paint(id: string, name: string, color: string, options?: object) {
    return call("gtk_paint", this, id, name, color, options);
  }
  dims(id: string, color: string, opacity: number) {
    return call("gtk_dims", this, id, color, opacity);
  }
  share(id: string, name: string, token = "text") {
    return call("gtk_share", this, id, name, token);
  }
  ink(id: string, node: string, color: string, at = 0, inactive = false) {
    return call("gtk_ink", this, id, node, color, at, inactive);
  }
}
export class GtkBoxFacts extends GtkFacts {
  override radiusScale = 1;
  shown(id: string, places: object, options?: object) {
    return call("gtk_shown", this, id, places, options);
  }
  box(id: string, spec: object, options?: object) {
    return call("gtk_box", this, id, spec, options);
  }
}

export class Facts extends Cases {
  spacing: object;
  system?: object;
  tokens = {};
  inactive = {};
  glyphs = {};
  constructor(measured: Measurements, system?: object) {
    super(measured, measured.colors);
    this.spacing = measured.system?.spacing ?? {};
    this.system = system;
  }
  frame(id: string) {
    return this.case(id).geometry.frame;
  }
  cell(id: string) {
    return this.case(id).cell;
  }
  text(id: string) {
    return call("text", this, id);
  }
  glyph(name: string, shape: object) {
    return call("glyph", this, name, shape);
  }
  probe(id: string, name: string, scheme = "light") {
    return call("probe", this, id, name, scheme);
  }
  add(token: string, entry: object) {
    return call("add", this, token, entry);
  }
  color(token: string, id: string, name: string, field?: string, under?: object, options?: object) {
    return call("color", this, token, id, name, field, under, options);
  }
  systemToken(seen: object, under?: object) {
    return call("system_token", this, seen, under);
  }
}
export const controlBuilder = (kind: string) => (facts: Facts) =>
  call("build_control", facts, kind);

export const reasonOfMac = (one: object) => call("mac_reason_for", null, one);
export const caseSources = (mac: object, phone: object) => call("case_sources", null, mac, phone);

// Bind live module exports only after the first generator invocation.
type Builder = (facts: Facts) => unknown;
export const panelSystem = (facts: Facts) => call("panel_system", facts);
export const panelTable = (facts: Facts) => call("panel_table", facts);
export function controlRegistry(bindings: Record<string, Builder>): [string, Builder][] {
  return call("control_registry", bindings, controlBuilder);
}

export const phoneScenes = (phone: object, mac?: object) => call("phone_scenes", null, phone, mac);

// A nested call from a live module callback restores the outer handle table.
export const chevron = (mark: object, direction: string, source: unknown) =>
  call("plain_shape", "chevron", mark, source, direction);
export const sideChevron = (mark: object, direction: string, source: unknown) =>
  call("plain_shape", "sideChevron", mark, source, direction);
export const check = (mark: object, source: unknown) => call("plain_shape", "check", mark, source);
export const magnifier = (mark: object, source: unknown, thicker = 0) =>
  call("plain_shape", "magnifier", mark, source, thicker);
export const minus = (mark: object, source: unknown) => call("plain_shape", "minus", mark, source);
export const plus = (mark: object, source: unknown) => call("plain_shape", "plus", mark, source);
export const cross = (mark: object, source: unknown) => call("plain_shape", "cross", mark, source);
export const apartArrows = (mark: object, stroke: number, source: unknown) =>
  call("plain_shape", "apartArrows", mark, source, stroke);
export const question = (mark: object, runs: object[], source: unknown) =>
  call("plain_shape", "question", mark, source, runs);
export const triangle = (mark: object, direction: string, source: unknown) =>
  call("plain_shape", "triangle", mark, source, direction);
export const bubbleArrow = (mark: object, side: string, source: unknown) =>
  call("plain_shape", "bubbleArrow", mark, source, side);
export const disc = (mark: object, source: unknown) => call("plain_shape", "disc", mark, source);
export const ring = (mark: object, source: unknown) => call("plain_shape", "ring", mark, source);
export const star = (mark: object, side: number, source: unknown) =>
  call("plain_shape", "star", mark, source, side);

export const brightest = (edge: string, fill: string): string => call("brightest", edge, fill);
type Pair = { light: string; dark: string };
export function edgeLight(facts: Facts, token: string, edge: Pair, fill: Pair) {
  return call("edge_light", facts, token, edge, fill);
}
export const byte = (value: number): string => call("color_byte", value);
export const between = (grounds: string[], colors: string[]): string =>
  call("film_color", grounds, colors);
export const veilColor = (color: string): string => call("veil_color", color);
export const opacity = (color: string, seen: string, window: string): number =>
  call("opacity", color, seen, window);
export const cornerAt = (inset: number, depth: number): number => call("corner_at", inset, depth);
export const phonePosition = (mark: object, from: object) =>
  call("mark_position", mark, from, undefined, false).style;
export const SIZES = ["mini", "small", "regular", "large", "extraLarge"];
export const sizeName = (size: string): string => call("size_name", size);
export const only = (size: string): string => call("size_only", size, SIZES);
export const DRAWN = (what: string) => call("mark_note", what);
export function sized(style: (size: string) => object) {
  return call("apple_sized", style, SIZES);
}
type Origin = { x: number; y: number };
export function placed(
  facts: Facts,
  name: string,
  mark: object,
  drawn: object,
  from: Origin = { x: 0, y: 0 },
  end?: number,
) {
  return call("apple_placed", facts, name, mark, drawn, from, end);
}
type Part = {
  name: string;
  id: (size: string) => string;
  probe: string;
  style?: object;
  atEnd?: boolean;
  when?: object[];
};
type MarkPart = Part & {
  draw: (mark: object, size: string) => object;
  origin?: (size: string) => Origin;
  conditions?: string[];
};
export const boxParts = (facts: Facts, spec: Part) => call("apple_boxes", facts, spec, SIZES);
export const markParts = (facts: Facts, spec: MarkPart) => call("apple_marks", facts, spec, SIZES);
export const appkitBuilder = (kind: string) => (facts: Facts) =>
  call("appkit_control", facts, kind);

export const withInactive = (part: object, twins: object) => call("apple_inactive", part, twins);
export const rounded = (kind: string, look: object) => call("apple_rounded", kind, look);
export const plain = (entries: object[]) => call("apple_plain", entries, SIZES);
export const without = (style: object, ...keys: string[]) => call("apple_without", style, keys);
export const text = (name: string, slot: string) => call("apple_text", name, slot);
export const selectable = (part: object) => call("apple_selectable", part);
export const labelWidth = () => call("apple_label_width", null);
export const cellWidth = () => call("apple_cell", null);

export const phoneBars = (facts: Facts, controls: object) => call("phone_bars", facts, controls);
export const phoneGlass = (facts: Facts) => call("phone_glass", facts);
export const onGround = (facts: Facts, bar: object) => call("bar_ground", facts, bar);
export const withItemStyles = (facts: Facts, bar: object, item: object) =>
  call("item_styles", facts, bar, item);
export const sharedGlass = (facts: Facts) => call("shared_glass", facts);
export const wideColumns = (facts: Facts, glass: object, base: object) =>
  call("pad_columns", facts, glass, base);
export const withTopTabs = (facts: Facts, bar: object, item: object) =>
  call("pad_tabs", facts, bar, item);
export const hexByte = (alpha: number) => call("appkit_hex_byte", alpha);
export const hairline = (color: string) => call("appkit_hairline", color);
export const rings = (outer: string, inner: string) => call("appkit_rings", outer, inner);
export const lightDisc = (side: number) => call("appkit_disc", side);
export const windowLights = (facts: Facts, spec: object) => call("appkit_lights", facts, spec);
export const shadowsOf = (facts: Facts, id: string) => call("appkit_shadows", facts, id);
export const layerShadows = (facts: Facts, token: string, id: string, seen?: object) =>
  call("appkit_layers", facts, token, id, seen);
export const castShadow = (facts: Facts, id: string, rect?: object, prefix?: string) =>
  call("appkit_cast", facts, id, rect, prefix);
export const appkitGlassEdge = (
  facts: Facts,
  token: string,
  id: string,
  fill: string,
  edge: string,
) => call("appkit_glass", facts, token, id, fill, edge);
export const wordColor = (facts: Facts, token: string, id: string, suffix?: string) =>
  call("appkit_word", facts, token, id, suffix);
export const throughGray = (facts: Facts, token: string, window: object, proofs: object) =>
  call("appkit_through", facts, token, window, proofs);
export const uikitLabel = (f: Facts, id: string, words: string) =>
  call("uikit_label", f, id, words);
export const uikitWeight = (name: string) => call("uikit_weight", name);
export const uikitFont = (one: object) => call("uikit_font", one);
export const uikitInk = (f: Facts, token: string, one: object, options?: object) =>
  call("uikit_ink", f, token, one, options);
export const uikitType = (f: Facts, token: string, one: object) =>
  call("uikit_type", f, token, one);
export const uikitText = (name: string, slot: string, style?: object) =>
  call("uikit_text", name, slot, style);
export const uikitOpen = (what: string, ...flags: unknown[]) => call("uikit_open", what, flags);
export const uikitChosen = (author: string, color: unknown) => call("uikit_chosen", author, color);
export const uikitSelectable = (f: Facts, part: object) => call("uikit_selectable", f, part);
export const uikitPlaced = (f: Facts, name: string, m: object, shape: object, from?: object) =>
  call("uikit_placed", f, name, m, shape, from);
export const uikitSeen = (f: Facts, id: string, key: string, scheme?: string) =>
  call("uikit_seen", f, id, key, scheme);
export const uikitPair = (f: Facts, id: string, key: string) => call("uikit_pair", f, id, key);
export const uikitApart = (f: Facts, token: string, ...args: unknown[]) =>
  call("uikit_apart", f, token, args);
export const uikitTinted = (f: Facts, token: string, ...args: unknown[]) =>
  call("uikit_tinted", f, token, args);
export const uikitSteady = (f: Facts) => call("uikit_steady", f);
export const uikitGlass = (f: Facts, token: string, edge: object, fill: object) =>
  call("uikit_glass", f, token, edge, fill);
export const appkitPalette = (f: Facts) => call("appkit_palette", f);
export const finishPalette = (f: Facts, colors: object) => call("appkit_finish_palette", f, colors);
export const appkitTwins = (f: Facts) => call("appkit_twins", f);
export const likeSystem = (f: Facts, token: string, usual: string) =>
  call("appkit_like", f, token, usual);
export const bordered = (f: Facts) => call("appkit_bordered", f);
export const swiftUIButtons = (f: Facts) => call("appkit_swift_buttons", f);
export const paleGlass = (f: Facts) => call("appkit_pale_glass", f);
export const clearGlass = (f: Facts) => call("appkit_clear_glass", f);
export const prominentGlass = (f: Facts) => call("appkit_prominent_glass", f);

export const iconRoom = () => call("uikit_icon_room", null);
export const switchOverlap = (facts: Facts, height: number) =>
  call("uikit_switch_overlap", facts, height);
