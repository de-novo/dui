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
  question_runs(input: number) {
    const runs = values[input];
    const [, stem, dot] = runs.map((run: { start: number; end: number }) => ({
      start: run.start,
      end: run.end,
    }));
    return handle([undefined, stem, dot]);
  },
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
  | "gtk_font_picker"
  | "gtk_about_dialog"
  | "gtk_about_credit"
  | "gtk_grid"
  | "gtk_grid_cell"
  | "gtk_section_title"
  | "gtk_tree_expander"
  | "gtk_text_part"
  | "gtk_icon_part"
  | "gtk_mark_part"
  | "gtk_ring_inside"
  | "gtk_ring_outside"
  | "gtk_look"
  | "gtk_selected"
  | "gtk_app_picker"
  | "gtk_app_row"
  | "gtk_cell_bar"
  | "gtk_cell_wheel"
  | "gtk_shortcut_label"
  | "gtk_shortcuts_group"
  | "gtk_shortcuts_column"
  | "gtk_shortcuts_row"
  | "gtk_shortcuts_section"
  | "gtk_shortcuts_window"
  | "gtk_window"
  | "gtk_tooltip"
  | "gtk_faded"
  | "gtk_resolve"
  | "gtk_fill_of"
  | "gtk_flat"
  | "gtk_graded"
  | "gtk_box_style"
  | "gtk_ring"
  | "gtk_inner_ring"
  | "gtk_with_lock"
  | "gtk_marks"
  | "gtk_title_bar"
  | "gtk_window_parts"
  | "gtk_window_controls"
  | "gtk_toolbar"
  | "gtk_list"
  | "gtk_list_row"
  | "gtk_tree"
  | "gtk_tree_item"
  | "gtk_table"
  | "gtk_table_row"
  | "gtk_menu"
  | "gtk_menu_bar"
  | "gtk_menu_item"
  | "gtk_menu_separator"
  | "gtk_popover"
  | "gtk_menu_bar_item"
  | "gtk_alert_dialog"
  | "gtk_dialog_action"
  | "gtk_toggle"
  | "gtk_checkbox"
  | "gtk_radio"
  | "gtk_segments"
  | "gtk_segment"
  | "gtk_text_field"
  | "gtk_number_field"
  | "gtk_password_field"
  | "gtk_search_field"
  | "gtk_text_area"
  | "gtk_button"
  | "gtk_color_button"
  | "gtk_drop_down_list"
  | "gtk_link"
  | "gtk_menu_button"
  | "gtk_volume_button"
  | "gtk_pane"
  | "gtk_range"
  | "gtk_palette"
  | "gtk_calendar"
  | "gtk_chooser"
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
  | "size_delta"
  | "mark_box"
  | "mark_position"
  | "size_only"
  | "mark_note"
  | "mac_reason_for"
  | "case_sources"
  | "phone_scenes"
  | "build_control"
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
  values = [undefined, null, true, false, receiver, a, b, c, d, e, f];
  try {
    const result = instance()[method]();
    if (failure !== undefined) throw new Error(failure);
    return values[result];
  } finally {
    failure = undefined;
    values.length = 0;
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

export const gtkCalendar = (facts: GtkFacts, gtk: boolean) => call("gtk_calendar", facts, gtk);
export const gtkChooser = (facts: GtkFacts, gtk: boolean) => call("gtk_chooser", facts, gtk);
export const gtkTitleBar = (facts: GtkFacts, gtk: boolean) => call("gtk_title_bar", facts, gtk);
export const gtkWindowParts = (facts: GtkFacts, gtk: boolean) =>
  call("gtk_window_parts", facts, gtk);
export const gtkWindowControls = (facts: GtkFacts, gtk: boolean) =>
  call("gtk_window_controls", facts, gtk);
export const gtkToolbar = (facts: GtkFacts, gtk: boolean) => call("gtk_toolbar", facts, gtk);
export const gtkList = (facts: GtkFacts, gtk: boolean) => call("gtk_list", facts, gtk);
export const gtkListRow = (facts: GtkFacts, gtk: boolean) => call("gtk_list_row", facts, gtk);
export const gtkTree = (facts: GtkFacts, gtk: boolean) => call("gtk_tree", facts, gtk);
export const gtkTreeItem = (facts: GtkFacts, gtk: boolean) => call("gtk_tree_item", facts, gtk);
export const gtkTable = (facts: GtkFacts, gtk: boolean) => call("gtk_table", facts, gtk);
export const gtkTableRow = (facts: GtkFacts, gtk: boolean) => call("gtk_table_row", facts, gtk);
export const gtkMenu = (facts: GtkFacts, gtk: boolean) => call("gtk_menu", facts, gtk);
export const gtkMenuBar = (facts: GtkFacts, gtk: boolean) => call("gtk_menu_bar", facts, gtk);
export const gtkMenuItem = (facts: GtkFacts, gtk: boolean) => call("gtk_menu_item", facts, gtk);
export const gtkMenuSeparator = (facts: GtkFacts, gtk: boolean) =>
  call("gtk_menu_separator", facts, gtk);
export const gtkPopover = (facts: GtkFacts, gtk: boolean) => call("gtk_popover", facts, gtk);
export const gtkMenuBarItem = (facts: GtkFacts) => call("gtk_menu_bar_item", facts);
export const gtkAlertDialog = (facts: GtkFacts) => call("gtk_alert_dialog", facts);
export const gtkDialogAction = (facts: GtkFacts, gtk: boolean) => call("gtk_dialog_action", facts, gtk);
export const gtkFontPicker = (facts: GtkFacts, gtk: boolean) => call("gtk_font_picker", facts, gtk);
export const aboutDialog = (facts: GtkFacts, spec: object) => call("gtk_about_dialog", facts, spec);
export const aboutCredit = (facts: GtkFacts, link: string) => call("gtk_about_credit", facts, link);
export const grid = (facts: GtkFacts, gtk: boolean) => call("gtk_grid", facts, gtk);
export const gridCell = (facts: GtkFacts, gtk: boolean) => call("gtk_grid_cell", facts, gtk);
export const sectionTitle = (facts: GtkFacts, spec?: object) =>
  call("gtk_section_title", facts, spec);
export const treeExpander = (facts: GtkFacts, ink = "$text") =>
  call("gtk_tree_expander", facts, ink);
export const gtkLook = (root: object, open?: unknown[]) => call("gtk_look", root, open);
export const gtkText = (name: string, slot = name) => call("gtk_text_part", name, slot);
export const gtkIcon = (name: string, slot = name) => call("gtk_icon_part", name, slot);
export const gtkMark = (name: string, glyph: string, more?: object) =>
  call("gtk_mark_part", name, glyph, more);
export const gtkSelected = (only: string[], under?: boolean) => call("gtk_selected", only, under);
export const gtkRingInside = (color: string) => call("gtk_ring_inside", color);
export const gtkRingOutside = (color: string, radius: number, only?: string[]) =>
  call("gtk_ring_outside", color, radius, only);
export const gtkAppPicker = (facts: GtkFacts, gtk: boolean) => call("gtk_app_picker", facts, gtk);
export const gtkAppRow = (facts: GtkFacts, gtk: boolean) => call("gtk_app_row", facts, gtk);
export const gtkCellBar = (facts: GtkFacts) => call("gtk_cell_bar", facts);
export const gtkCellWheel = (facts: GtkFacts) => call("gtk_cell_wheel", facts);
export const shortcutLabel = (facts: GtkFacts, gtk: boolean) =>
  call("gtk_shortcut_label", facts, gtk);
export const shortcutsGroup = (facts: GtkFacts) => call("gtk_shortcuts_group", facts);
export const shortcutsColumn = (facts: GtkFacts) => call("gtk_shortcuts_column", facts);
export const shortcutsRow = (facts: GtkFacts, gtk: boolean) =>
  call("gtk_shortcuts_row", facts, gtk);
export const shortcutsSection = (facts: GtkFacts) => call("gtk_shortcuts_section", facts);
export const shortcutsWindow = (facts: GtkFacts, gtk: boolean) => call("gtk_shortcuts_window", facts, gtk);
export const gtkPane = (facts: GtkFacts, gtk: boolean, kind: string) => call("gtk_pane", facts, gtk, kind);
export const gtkRange = (facts: GtkFacts, gtk: boolean, kind: string) => call("gtk_range", facts, gtk, kind);
export const gtkPalette = (facts: GtkFacts, gtk: boolean) => call("gtk_palette", facts, gtk);
export const gtkWindow = (facts: GtkFacts, spec: object) => call("gtk_window", facts, spec);
export const gtkTooltip = (facts: GtkFacts, fill: string) =>
  call("gtk_tooltip", facts, fill, facts.radiusScale);
export const gtkWithLock = (facts: GtkFacts, entry: object, id = "button-lock-held") =>
  call("gtk_with_lock", facts, entry, id);
export const gtkFillOf = (facts: GtkFacts, color: string) => call("gtk_fill_of", facts, color);
export const gtkFlat = (color: string) => call("gtk_flat", color);
export const gtkGraded = (name: string) => call("gtk_graded", name);
export const gtkBox = (facts: GtkFacts, id: string, spec: object) =>
  call("gtk_box_style", facts, id, spec);
export const gtkRing = (color: string, radius: number, conditions?: string[], more?: object) =>
  call("gtk_ring", color, radius, conditions, more);
export const gtkInnerRing = (facts: GtkFacts, id = "button-flat-focused") =>
  call("gtk_inner_ring", facts, id);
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
export function controlRegistry(bindings: Record<string, Builder>): [string, Builder][] {
  const rows: [string, string][] = call("control_registry", null);
  return rows.map(([kind, name]) => [kind, name ? bindings[name] : controlBuilder(kind)]);
}

export const phoneScenes = (phone: object, mac?: object) => call("phone_scenes", null, phone, mac);

// Node keeps the original source objects and callbacks, including nested look
// calls. Invoke callbacks outside the lifetime of the Wasm handle table.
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
  facts.add(token, {
    light: brightest(edge.light, fill.light),
    dark: brightest(edge.dark, fill.dark),
    source: "measured",
  });
  return call("edge_light", token);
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
  const regular = style("regular");
  const entries = [];
  for (const size of SIZES.filter((one) => one !== "regular")) {
    const changed = call("size_delta", regular, style(size));
    if (Object.keys(changed).length) entries.push({ if: [only(size)], style: changed });
  }
  return { regular, entries };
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
  const { style, viewBox } = call("mark_position", mark, from, end, true);
  facts.glyph(name, { ...drawn, viewBox });
  return style;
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
function measuredSizes(facts: Facts, id: Part["id"], probe: string) {
  const cases = facts.cases as Record<
    string,
    { scenes: { light: { measured?: Record<string, unknown> } } }
  >;
  return SIZES.filter((size) => cases[id(size)]?.scenes.light.measured?.[probe]);
}
export function boxParts(facts: Facts, { name, id, probe, style, atEnd = false, when = [] }: Part) {
  return measuredSizes(facts, id, probe).map((size) => {
    const box = facts.probe(id(size), probe);
    const key = id(size);
    const position = call("mark_box", box, atEnd ? facts.frame(key).width : undefined);
    return { name, source: "measured", only: [only(size)], style: { ...position, ...style }, when };
  });
}
export function markParts(
  facts: Facts,
  {
    name,
    id,
    probe,
    draw,
    origin = () => ({ x: 0, y: 0 }),
    style,
    atEnd = false,
    conditions = [],
    when = [],
  }: MarkPart,
) {
  return measuredSizes(facts, id, probe).map((size) => {
    const mark = facts.probe(id(size), probe);
    const glyph = `${name}-${sizeName(size)}`;
    const box = placed(
      facts,
      glyph,
      mark,
      draw(mark, size),
      origin(size),
      atEnd ? facts.frame(id(size)).width : undefined,
    );
    return {
      name,
      source: "measured",
      only: [...conditions, only(size)],
      glyph,
      style: { ...box, ...style },
      when,
    };
  });
}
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
export const gtkToggle = (facts: GtkFacts, gtk: boolean) => call("gtk_toggle", facts, gtk);
export const gtkCheckbox = (facts: GtkFacts, gtk: boolean) => call("gtk_checkbox", facts, gtk);
export const gtkRadio = (facts: GtkFacts, gtk: boolean) => call("gtk_radio", facts, gtk);
export const gtkSegments = (facts: GtkFacts, gtk: boolean) => call("gtk_segments", facts, gtk);
export const gtkSegment = (facts: GtkFacts, gtk: boolean) => call("gtk_segment", facts, gtk);
export const gtkTextField = (facts: GtkFacts, gtk: boolean) => call("gtk_text_field", facts, gtk);
export const gtkNumberField = (facts: GtkFacts, gtk: boolean) => call("gtk_number_field", facts, gtk);
export const gtkPasswordField = (facts: GtkFacts, gtk: boolean) => call("gtk_password_field", facts, gtk);
export const gtkSearchField = (facts: GtkFacts, gtk: boolean) => call("gtk_search_field", facts, gtk);
export const gtkTextArea = (facts: GtkFacts, gtk: boolean) => call("gtk_text_area", facts, gtk);
export const gtkButton = (facts: GtkFacts, gtk: boolean) => call("gtk_button", facts, gtk);
export const gtkColorButton = (facts: GtkFacts, gtk: boolean) => call("gtk_color_button", facts, gtk);
export const gtkDropDownList = (facts: GtkFacts, gtk: boolean) => call("gtk_drop_down_list", facts, gtk);
export const gtkLink = (facts: GtkFacts, gtk: boolean) => call("gtk_link", facts, gtk);
export const gtkMenuButton = (facts: GtkFacts, gtk: boolean) => call("gtk_menu_button", facts, gtk);
export const gtkVolumeButton = (facts: GtkFacts, gtk: boolean) => call("gtk_volume_button", facts, gtk);
