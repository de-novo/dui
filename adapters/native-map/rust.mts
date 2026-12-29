// Synchronous calls for the Node proof tools. The shipped CLI does not load this module.
import { isDeepStrictEqual } from "node:util";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";

const target = process.env.CARGO_TARGET_DIR ?? resolve(import.meta.dirname, "../../target");
const file = resolve(target, "wasm32-unknown-unknown/release/examples/native_map_tools.wasm");
function load() {
  try {
    const module = new WebAssembly.Module(new Uint8Array(readFileSync(file)));
    // Use the same scalar math as the host that records the platform animations.
    return new WebAssembly.Instance(module, {
      objects: {
        fresh: () => hold({}),
        define: (a: number, k: number, v: number) =>
          Object.defineProperty(handles[a], handles[k], {
            value: handles[v],
            enumerable: true,
            writable: true,
            configurable: true,
          }),
        resize: (a: number, n: number) => {
          handles[a].length = n;
        },
        array: () => hold([]),
        append: (a: number, v: number) => handles[a].push(handles[v]),
        keys: (a: number) => hold(Object.keys(handles[a])),
        length: (a: number) => handles[a].length,
        at: (a: number, i: number) => hold(handles[a][i]),
        strict_get: (a: number, k: number) => hold(handles[a][handles[k]]),
        get: (a: number, k: number) => hold(handles[a]?.[handles[k]]),
        set: (a: number, k: number, v: number) => {
          handles[a][handles[k]] = handles[v];
        },
        own: (a: number, k: number) => Object.hasOwn(handles[a], handles[k]),
        has: (a: number, k: number) =>
          handles[a] !== null && typeof handles[a] === "object" && handles[k] in handles[a],
        equal: (a: number, b: number) => handles[a] === handles[b],
        truth: (a: number) => !!handles[a],
        null: (a: number) => handles[a] === null,
        finite: (a: number) => Number.isFinite(handles[a]),
        integer: (a: number) => Number.isInteger(handles[a]),
        negative_zero: (a: number) => Object.is(handles[a], -0),
        is_object: (a: number) => handles[a] !== null && typeof handles[a] === "object",
        apply_three: (f: number, a: number, b: number, c: number) =>
          hold((0, handles[f])(handles[a], handles[b], handles[c])),
        apply_pair: (f: number, a: number, b: number) =>
          hold((0, handles[f])(handles[a], handles[b])),
        flat_one: (v: number) => hold(handles[v].flat()),
        includes: (a: number, b: number) => {
          const expanded = handles[a];
          return expanded.includes(handles[b]);
        },
        parse_float: (a: number) => hold(Number.parseFloat(handles[a])),
        fixed: (a: number, b: number) => hold(handles[a].toFixed(handles[b])),
        js_string: (a: number) => hold(String(handles[a])),
        url_host: (a: number) => hold(URL.canParse(handles[a]) ? new URL(handles[a]).host : ""),
        apply_one: (a: number, b: number) => hold((0, handles[a])(handles[b])),
        is_number: (a: number) => typeof handles[a] === "number",
        invoke: (f: number, args: number) => {
          try {
            const callback = handles[f];
            return hold({ value: callback(...handles[args]) });
          } catch (error) {
            return hold({ failed: true, error });
          }
        },
        is_array: (a: number) => Array.isArray(handles[a]),
        boolean: (a: number) => hold(!!a),
        numeric: hold,
        add: (a: number, b: number) => hold(handles[a] + handles[b]),
        deep_equal: (a: number, b: number) => isDeepStrictEqual(handles[a], handles[b]),
        array_length: (a: number) => {
          // Let the JS array length setter enforce the host's RangeError boundary.
          const probe: unknown[] = [];
          probe.length = Math.max(0, Math.trunc(Number(handles[a])) || 0);
          return probe.length;
        },
        is_string: (a: number) => typeof handles[a] === "string",
        as_number: (a: number) => +handles[a],
        clone_value: (a: number) => hold(structuredClone(handles[a])),
        extend: (a: number, b: number) => handles[a].push(...handles[b]),
        assign: (a: number, b: number) => Object.assign(handles[a], handles[b]),
        slice: (a: number, start: number, end: number) => hold(handles[a].slice(start, end)),
        byte_length: (a: number) => Buffer.byteLength(String(handles[a])),
        read_bytes: (a: number, ptr: number, len: number) =>
          Buffer.from(wasm.memory.buffer).write(String(handles[a]), ptr, len, "utf8"),

        copy: (a: number) => hold({ ...handles[a] }),
        spread: (a: number, b: number) => hold({ ...handles[a], ...handles[b] }),
        string: (start: number, len: number) =>
          hold(decoder.decode(new Uint8Array(wasm.memory.buffer, start, len))),
      },
      groups: {
        list: (value: number) => hold([handles[value] ?? []].flat()),
        count: (list: number) => handles[list].length,
        item: (list: number, index: number) => hold(handles[list][index]),
        type_of: (entry: number) => hold(handles[entry]?.type),
        arguments_of: (entry: number) => hold(handles[entry].arguments),
        own: (value: number, key: number) =>
          hold(
            handles[value] && Object.hasOwn(handles[value], handles[key])
              ? handles[value][handles[key]]
              : undefined,
          ),
        truthy: (value: number) => Boolean(handles[value]),
        enter: (entry: number) => {
          if (handles[4].has(handles[entry]))
            throw new RangeError("Maximum call stack size exceeded");
          handles[4].add(handles[entry]);
        },
        leave: (entry: number) => handles[4].delete(handles[entry]),
        emit: (entry: number) => handles[2].push(handles[entry]),
      },
      math: {
        platform_sin: Math.sin,
        platform_cos: Math.cos,
        platform_exp: Math.exp,
        platform_log: Math.log,
        platform_pow: Math.pow,
      },
    });
  } catch (cause) {
    throw new Error("Build the converter first with npm run build:native-map", { cause });
  }
}
type Projection =
  | "case_popovers"
  | "case_matrix"
  | "case_dp"
  | "case_rect"
  | "case_view"
  | "content_item"
  | "inner_modifiers"
  | "outer_modifiers"
  | "painted_facts"
  | "mask_facts"
  | "gtk_context"
  | "visual_context"
  | "visual_edit"
  | "visual_gray"
  | "android_context"
  | "compose_choice"
  | "shortcut_label"
  | "shortcut_action"
  | "dialog_action"
  | "sdk_constructor"
  | "named_values"
  | "window_content"
  | "widget_content"
  | "platform_verdict"
  | "android_look"
  | "look_palette_query"
  | "tree_inputs"
  | "content_proofs"
  | "offline_styles"
  | "control_screen"
  | "speaker"
  | "inherited_theme"
  | "style_records"
  | "view_geometry"
  | "rich_content"
  | "android_change"
  | "surrounding_index"
  | "surrounding_round"
  | "surrounding_like"
  | "surrounding_named"
  | "surrounding_read"
  | "surrounding_rules"
  | "surrounding_group"
  | "surrounding_problem"
  | "surrounding_apply"
  | "surrounding_finish"
  | "state_blocks"
  | "surrounding_pick"
  | "device_center"
  | "device_parts"
  | "device_route"
  | "device_bar"
  | "device_composed"
  | "navigation"
  | "navigation_indicators"
  | "case_layer"
  | "case_colors"
  | "value_inputs"
  | "measured_view"
  | "measured_drop"
  | "measured_row"
  | "parent_child"
  | "parent_view"
  | "compose_view"
  | "change_parent"
  | "viewport_pages"
  | "viewport_number"
  | "viewport_action"
  | "theme_source"
  | "theme_result"
  | "theme_unread"
  | "tint_observations"
  | "tint_result"
  | "project_view"
  | "project_edges"
  | "project_weight"
  | "stroke_arguments"
  | "stroke_writes"
  | "project_style"
  | "project_label"
  | "lookup_key"
  | "view_input"
  | "receiver"
  | "effects"
  | "foreground"
  | "current_color"
  | "project_named_style"
  | "frame_sources"
  | "frame_observations"
  | "collection_columns"
  | "grid_observations"
  | "collection_items"
  | "layout_args"
  | "grid_layout"
  | "apply_layout"
  | "ordered_views"
  | "cell_rows";
const wasm = load().exports as Record<Projection, () => number> & {
  memory: WebAssembly.Memory;
  expand_groups(): void;
  exceptional_dimension(value: number): boolean;
  reserve(length: number): number;
  convert_value(): number;
  result(): number;
  radians(angle: number, degrees: boolean): number;
  six_decimals(n: number): number;
  window_time(time: number, delay: number, duration: number): number;
  marquee_clock(
    content: number,
    spacing: number,
    speed: number,
    pause: number,
    first: number,
    whole: boolean,
    rtl: boolean,
    before: boolean,
  ): number;
  transition_offset(start: number, end: number, at: number): number;
  window_edge(from: number, to: number, share: number): number;
  motion_legs(count: number, additional: boolean, cycles: boolean, alternate: boolean): number;
  glyph_delay(index: number, count: number, apart: number, most: number): number;
  glyph_time(delay: number, duration: number, iterations: number): number;
  glyph_origin(ink: number, extent: number, origin: number): number;
  running_curve(
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    share: number,
    back: boolean,
  ): number;
  zoom_duration(from: number, to: number, least: number, each: number, most: number): number;
  running_delay(from: number, whole: number, reversed: boolean): number;
  running_whole(seconds: number, factor: number, rest: number): number;
  edge_speed(x1: number, y1: number, x2: number, y2: number, end: boolean): number;
  joint_speed(from: number, to: number, before: number, after: number): number;
  layer_offset(index: number, count: number, discrete: boolean): number;
  layer_delay(begin: number, offset: number, speed: number): number;
  layer_count(duration: number, repeat: number, count: number, alternate: boolean): number;
  removal_time(end: number, delay: number): number;
  removal_cut(left: number, duration: number, iterations: number, infinite: boolean): boolean;
  bar_flight(
    rtl: number,
    label: number,
    arrives: number,
    below: number,
    above: number,
    x: number,
    width: number,
    to: number,
    target: number,
    top: number,
    high: number,
    end: number,
    low: number,
  ): number;
  bar_middle(rtl: number, bar: number, x: number, width: number): number;
  symbol_wave(
    index: number,
    count: number,
    fade: number,
    spread: number,
    cumulative: number,
    reversing: number,
    trail: number,
    span: number,
    low: number,
    paused: number,
    rest: number,
    rounds: number,
    ending: number,
  ): number;
  ink_round(value: number): number;
  ink_curve(a: number, b: number, c: number, d: number): number;
  ink_radius(
    radius: number,
    beyond: number,
    start: number,
    at: number,
    free: number,
    automatic: number,
  ): number;
  symbol_offset(
    order: number,
    at: number,
    end: number,
    last: number,
    finalPoint: number,
    index: number,
    count: number,
    step: number,
  ): number;
  symbol_time(frame: number, speed: number): number;
  picture_offsets(): number;
  body_drag(
    x: number,
    y: number,
    spin: number,
    resistance: number,
    angular: number,
    turns: number,
    step: number,
  ): number;
  body_push(
    x: number,
    y: number,
    h: number,
    v: number,
    seconds: number,
    mass: number,
    inertia: number,
  ): number;
  body_mass(anchored: number, turns: number, density: number, area: number, spread: number): number;
  body_line(x: number, y: number, a: number, b: number, c: number, d: number): number;
  joint_spring(
    ease: number,
    length: number,
    rest: number,
    frequency: number,
    damping: number,
    seconds: number,
  ): number;
  joint_pull(
    x: number,
    y: number,
    lever: number,
    vx: number,
    vy: number,
    spin: number,
    ox: number,
    oy: number,
    other: number,
    back: number,
    soft: number,
    pulled: number,
    ease: number,
  ): number;
  impact_push(
    side: number,
    impulse: number,
    x: number,
    y: number,
    u: number,
    v: number,
    mass: number,
    inertia: number,
  ): number;
  impact_speed(
    x: number,
    y: number,
    u: number,
    v: number,
    vx: number,
    vy: number,
    spin: number,
  ): number;
  impact_ease(
    total: number,
    x: number,
    y: number,
    u: number,
    v: number,
    mass: number,
    inertia: number,
  ): number;
  phase_step(
    place: number,
    speed: number,
    seconds: number,
    ms: number,
    stiffness: number,
    damping: number,
    mass: number,
  ): number;
  phase_length(
    delay: number,
    duration: number,
    count: number,
    spring: number,
    mass: number,
    stiffness: number,
  ): number;
  page_motion(
    from: number,
    to: number,
    visible: number,
    jump: number,
    size: number,
    fraction: number,
  ): number;
  stopped(at: number, delay: number, duration: number): number;
  seek_time(share: number, duration: number): number;
  seek_value(from: number, to: number, share: number): number;
  group_seconds(ms: number): number;
  group_offset(parent: number, child: number): number;
  group_path(delay: number, repeated: number, same: number): number;
  body_outline(count: number): number;
  stretch_reference(distance: number, speed: number, length: number): number;
  stretch_index(time: number): number;
  play_cubic(x1: number, y1: number, x2: number, y2: number, share: number): number;
  play_path(
    x0: number,
    y0: number,
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    x: number,
    y: number,
    share: number,
  ): number;
  play_mix(a: number, b: number, t: number): number;
  play_fraction(t: number, start: number, end: number): number;
  play_interval(t: number, start: number, end: number): number;
  play_split(t: number, at: number, first: boolean): number;
  play_flip(t: number): number;
  play_cosine(t: number): number;
  play_power(t: number, exponent: number): number;
  play_teeth(t: number, count: number): number;
  play_cycle(t: number, count: number): number;
  play_elastic(t: number, period: number): number;
  play_spring(
    mass: number,
    stiffness: number,
    damping: number,
    velocity: number,
    time: number,
  ): number;
  play_share(time: number, duration: number): number;
  play_progress(
    time: number,
    delay: number,
    duration: number,
    paused: boolean,
    back: boolean,
  ): number;
  play_repeat(time: number, duration: number): number;
  play_run(
    time: number,
    delay: number,
    duration: number,
    count: number,
    infinite: boolean,
    alternate: boolean,
    reverse: boolean,
    paused: boolean,
  ): number;
  play_symbol(time: number, delay: number, duration: number, rounds: number, hold: boolean): number;
  play_difference(one: number, other: number, angle: boolean): number;
  play_tween(a: number, b: number, t: number): number;
  play_mean(a: number, b: number): number;
  play_delay(share: number, duration: number): number;
  play_seconds(seconds: number): number;
  play_length(value: number, size: number, percent: boolean): number;
  play_blend(a: number, b: number, from: boolean, to: boolean, t: number): number;
  play_scale(
    px: number,
    py: number,
    pz: number,
    w: number,
    x: number,
    y: number,
    u: number,
    v: number,
    t: number,
  ): number;
  play_translate(
    px: number,
    py: number,
    pz: number,
    w: number,
    x: number,
    y: number,
    z: number,
  ): number;
  play_rotate(px: number, py: number, pz: number, w: number, degrees: number): number;
  play_axis(
    px: number,
    py: number,
    pz: number,
    w: number,
    degrees: number,
    x: number,
    y: number,
    z: number,
    length: number,
  ): number;
  play_depth(
    px: number,
    py: number,
    pz: number,
    w: number,
    distance: number,
    longer: number,
    width: number,
    height: number,
  ): number;
  play_project(px: number, py: number, w: number): number;
  pace_reserve(length: number): number;
  pace_offsets(width: number): number;
  window_map(...values: number[]): number;
};
const encoder = new TextEncoder();
const decoder = new TextDecoder();

// Small identical requests recur across elements (especially rule constants).
// Cache wire text only. Decode against this call's reference table even on
// a hit. Keep short batches separate so they do not evict the constants.
const constants = new Map<string, string>();
const batches = new Map<string, string>();
const maxWireLength = 512;
function remember(cache: Map<string, string>, key: string, reply: string) {
  if (reply.length > maxWireLength) return;
  if (cache.size >= 4096) cache.clear();
  cache.set(key, reply);
}

type Transfer = (key: string, value: unknown) => unknown;
export function call(input: object, encode?: Transfer, decode?: Transfer) {
  const request = JSON.stringify(input, encode);
  const replies = encode ? batches : constants;
  const cacheable = request.length <= maxWireLength;
  const hit = cacheable ? replies.get(request) : undefined;
  if (hit !== undefined) return JSON.parse(hit, decode);
  const bytes = encoder.encode(request);
  const start = wasm.reserve(bytes.byteLength);
  new Uint8Array(wasm.memory.buffer, start, bytes.length).set(bytes);
  const length = wasm.convert_value();
  if (!length) throw new Error("Invalid native-map tool request");
  const reply = decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.result(), length));
  if (cacheable) remember(replies, request, reply);
  return JSON.parse(reply, decode);
}

// A later SDK constructor can change a record. Reuse an answer only
// when the final request has exactly the same wire representation.
export function prefetch(inputs: object[]) {
  const pending = new Map<string, object>();
  for (const input of inputs) {
    const key = JSON.stringify(input);
    if (key.length <= maxWireLength && !constants.has(key)) pending.set(key, input);
  }
  if (pending.size < 2) return;
  const replies = call([...pending.values()]);
  let i = 0;
  for (const key of pending.keys()) remember(constants, key, JSON.stringify(replies[i++]));
}

const kinds = new Set<string>(call({ kind: "$names" }));
export const registeredValue = (kind: string) => kinds.has(kind);
const colorRequest = (value: unknown) => ({ kind: "$color", value });
export const color = (value: unknown): string | undefined =>
  geometry(colorRequest(value)) ?? undefined;

// false delegates to the remaining JS converter, undefined means an unresolved value.
export function rustValue(
  kind: string,
  value: unknown,
  unit: unknown,
  values: unknown,
  options: Record<string, unknown> = {},
) {
  if (!kinds.has(kind) && !values) return false;
  const { units, signed, factor, add, plus, range, then: keyword, constant } = options;
  return (
    call({
      kind,
      value,
      unit,
      values,
      units,
      signed,
      factor,
      add,
      plus,
      range,
      keyword,
      constant,
      space: options.space,
      aspect: options.aspect,
      yAxis: options.yAxis,
      coordinates: options.coordinates,
    }) ?? undefined
  );
}

export const sixDecimals = wasm.six_decimals;
export const plainFields = (value: unknown) =>
  value === undefined ? undefined : call({ kind: "$fields", value });

export const imageSource = (picture: unknown, options: unknown) =>
  call({ kind: "$particle", value: [picture, options] }) ?? undefined;
export const composeMesh = (value: unknown) => call({ kind: "$mesh", value }) ?? undefined;
export const parsePathData = (value: string) => call({ kind: "$parse", value });
export const pathDataSegments = (value: unknown) => call({ kind: "$segments", value });

type Angles = { angles?: string };
export const TURN = 2 * Math.PI;
export const rad = (angle: number, rule: Angles) => wasm.radians(angle, rule.angles === "degrees");
const arcRequest = (value: unknown, start: number, sweep: number) => ({
  value,
  shape: { arc: [start, sweep] },
});
const rectRequest = (value: unknown) => ({ value, shape: "rect" });
const roundRequest = (roundBox: Arguments) => ({ value: roundBox.rect, shape: { roundBox } });
export const ellipseArc = (value: unknown, start: number, sweep: number) =>
  geometry(arcRequest(value, start, sweep));
export const rectSegments = (value: unknown) => geometry(rectRequest(value));
export const roundBox = (value: Arguments) => geometry(roundRequest(value));
export const cornerRadii = (value: unknown, corners: unknown) =>
  call({ value, shape: { corners } });
export const roundRectSegments = (value: unknown, rounded: unknown) =>
  call({ value, shape: { rounded } });
export const superellipseSegments = (value: unknown, superellipse: unknown) =>
  call({ value, shape: { superellipse } });
const pathRequest = (value: unknown, rule: Angles) => ({
  value,
  shape: { path: rule?.angles === "degrees" },
});
export const pathOf = (value: unknown, rule: Angles) => geometry(pathRequest(value, rule));

// Group independent requests into one call. A nested drawing gets its own
// results. Shapes created later by a script-side effect are read on demand.
type Geometry = { value: unknown; shape: unknown } | ReturnType<typeof colorRequest>;
type Rule = Angles & { op: string };
type VectorGroup = {
  clip?: unknown;
  children?: { group?: VectorGroup; path?: { path: unknown; fill?: object; stroke?: object } }[];
};
type Arguments = { paint?: object; path?: unknown; root?: VectorGroup; rect?: unknown };
let prepared: Map<string, unknown> | undefined;

function geometry(request: Geometry) {
  if (prepared) {
    const key = JSON.stringify(request);
    if (prepared.has(key)) return prepared.get(key);
  }
  return call(request);
}

function collectPaths(path: unknown, add: (value: unknown) => void) {
  if (!path || typeof path !== "object") return;
  if ("segments" in path || "data" in path || Array.isArray(path)) {
    add(path);
    return;
  }
  for (const child of Object.values(path)) collectPaths(child, add);
}

function vector(group: VectorGroup, add: (value: unknown) => void, paint: (p?: object) => void) {
  const pending = [group];
  const seen = new Set<VectorGroup>();
  for (const item of pending) {
    if (seen.has(item)) continue;
    seen.add(item);
    if (item.clip) add(item.clip);
    for (const child of item.children ?? []) {
      if (child.group) pending.push(child.group);
      else if (child.path) {
        add(child.path.path);
        if (child.path.fill) paint(child.path.fill);
        if (child.path.stroke) paint(child.path.stroke);
      }
    }
  }
}

export function withGeometry<T>(
  entries: [Rule | undefined, Arguments][],
  solidColor: (paint?: object) => unknown,
  run: () => T,
): T {
  const requests = new Map<string, Geometry>();
  function put(request: Geometry) {
    requests.set(JSON.stringify(request), request);
  }
  function paint(p?: object) {
    const ink = solidColor(p);
    if (ink !== undefined) put(colorRequest(ink));
  }
  for (const [rule, v] of entries) {
    if (!rule || !v) continue;
    if (
      v.paint ||
      ["path", "strokePath", "rect", "oval", "roundRect", "rectFrame"].includes(rule.op)
    )
      paint(v.paint);
    const path = (value: unknown) => put(pathRequest(value, rule));
    switch (rule.op) {
      case "path":
      case "strokePath":
      case "clipPath":
        collectPaths(v.path, path);
        break;
      case "vectorImage":
        if (v.root) vector(v.root, path, paint);
        break;
      case "rect":
      case "clipRect":
      case "rectFrame":
        put(rectRequest(v.rect));
        break;
      case "oval":
        put(arcRequest(v.rect, 0, TURN));
        break;
      case "roundRect":
        put(roundRequest(v));
        break;
    }
  }
  const saved = prepared;
  const results = requests.size ? call([...requests.values()]) : [];
  prepared = new Map([...requests.keys()].map((key, i) => [key, results[i]]));
  try {
    return run();
  } finally {
    prepared = saved;
  }
}

// The next projection reuses the same six Wasm doubles. Copy the coefficients
// before invoking another sampler, including one that might grow the memory.
export const windowTime = wasm.window_time;
export const windowEdge = wasm.window_edge;
let projection: Float64Array | undefined;
export function windowMap(width: number, height: number, corners: number[][], previous: number[]) {
  const [[x0, y0], [x1, y1], , [x3, y3]] = corners;
  const address = wasm.window_map(
    width,
    height,
    x0,
    y0,
    x1,
    y1,
    x3,
    y3,
    previous[0],
    previous[1],
    previous[2],
    previous[3],
    previous[4],
    previous[5],
  );
  if (!projection || projection.buffer !== wasm.memory.buffer || projection.byteOffset !== address)
    projection = new Float64Array(wasm.memory.buffer, address, 6);
  for (let i = 0; i < 6; i++) previous[i] = projection[i];
}

// Capture numeric components before invoking Wasm. Copy offsets before a
// frame getter can start another calculation and reuse the scratch space.
export function pacedOffsets(points: number[][]) {
  const width = points[0].length;
  if (!width) return undefined;
  if (points.length * width > 0xffffffff / Float64Array.BYTES_PER_ELEMENT)
    throw new RangeError("Invalid array length");
  const address = wasm.pace_reserve(points.length * width);
  if (!address) throw new RangeError("Invalid array length");
  const values = new Float64Array(wasm.memory.buffer, address, points.length * width);
  let index = 0;
  for (const point of points) {
    if (point.length !== width) return undefined;
    for (let j = 0; j < width; j++) {
      const n = point[j];
      if (!Number.isFinite(n) && j in point) return undefined;
      values[index++] = n;
    }
  }
  return wasm.pace_offsets(width) ? values.slice(0, points.length) : null;
}

export const clock = {
  motion_legs: wasm.motion_legs,
  glyph_delay: wasm.glyph_delay,
  glyph_time: wasm.glyph_time,
  glyph_origin: wasm.glyph_origin,
  running_curve: wasm.running_curve,
  running_delay: wasm.running_delay,
  running_whole: wasm.running_whole,
  zoom_duration: wasm.zoom_duration,
  edge_speed: wasm.edge_speed,
  joint_speed: wasm.joint_speed,
  layer_offset: wasm.layer_offset,
  layer_delay: wasm.layer_delay,
  layer_count: wasm.layer_count,
  removal_time: wasm.removal_time,
  removal_cut: wasm.removal_cut,
};

export const transitionOffset = wasm.transition_offset;

export function marqueeClock(...args: Parameters<typeof wasm.marquee_clock>) {
  const ptr = wasm.marquee_clock(...args);
  // Destructure synchronously before any other host call can reuse this slot.
  return new Float64Array(wasm.memory.buffer, ptr, 4);
}

export const paint = {
  ink_round: wasm.ink_round,
  ink_radius: wasm.ink_radius,
  symbol_offset: wasm.symbol_offset,
  symbol_time: wasm.symbol_time,
  bar_middle: wasm.bar_middle,
  flight(...args: Parameters<typeof wasm.bar_flight>) {
    const address = wasm.bar_flight(...args);
    return new Float64Array(wasm.memory.buffer, address, 9);
  },
  wave(...args: Parameters<typeof wasm.symbol_wave>) {
    const address = wasm.symbol_wave(...args);
    const size = new Float64Array(wasm.memory.buffer, address, 1)[0];
    return new Float64Array(wasm.memory.buffer, address, size);
  },
  split(a: number, b: number, c: number, d: number) {
    const address = wasm.ink_curve(a, b, c, d);
    return Array.from(new Float64Array(wasm.memory.buffer, address, 9));
  },
  pictures(lengths: number[]) {
    const address = wasm.pace_reserve(lengths.length);
    if (!address) throw new RangeError("Cannot allocate picture times");
    const times = new Float64Array(wasm.memory.buffer, address, lengths.length);
    times.set(lengths);
    const durationMs = wasm.picture_offsets();
    return { durationMs, starts: times.slice() };
  },
};

export const physics = {
  group_seconds: wasm.group_seconds,
  group_offset: wasm.group_offset,
  group_path: wasm.group_path,
  body_drag(...args: Parameters<typeof wasm.body_drag>) {
    const ptr = wasm.body_drag(...args);
    return new Float64Array(wasm.memory.buffer, ptr, 4);
  },
  body_push(...args: Parameters<typeof wasm.body_push>) {
    const ptr = wasm.body_push(...args);
    return new Float64Array(wasm.memory.buffer, ptr, 4);
  },
  body_mass(...args: Parameters<typeof wasm.body_mass>) {
    const ptr = wasm.body_mass(...args);
    return new Float64Array(wasm.memory.buffer, ptr, 4);
  },
  body_line(...args: Parameters<typeof wasm.body_line>) {
    const ptr = wasm.body_line(...args);
    return new Float64Array(wasm.memory.buffer, ptr, 4);
  },
  joint_spring(...args: Parameters<typeof wasm.joint_spring>) {
    const ptr = wasm.joint_spring(...args);
    return new Float64Array(wasm.memory.buffer, ptr, 4);
  },
  joint_pull: wasm.joint_pull,
  impact_push(...args: Parameters<typeof wasm.impact_push>) {
    const ptr = wasm.impact_push(...args);
    return new Float64Array(wasm.memory.buffer, ptr, 4);
  },
  impact_speed: wasm.impact_speed,
  impact_ease: wasm.impact_ease,
  phase_step(...args: Parameters<typeof wasm.phase_step>) {
    const ptr = wasm.phase_step(...args);
    if (!ptr) return null;
    return new Float64Array(wasm.memory.buffer, ptr, 2);
  },
  phase_length: wasm.phase_length,
  page_motion(...args: Parameters<typeof wasm.page_motion>) {
    const ptr = wasm.page_motion(...args);
    return new Float64Array(wasm.memory.buffer, ptr, 2);
  },
  stopped: wasm.stopped,
  seek_time: wasm.seek_time,
  seek_value: wasm.seek_value,
  outline(points: number[][]) {
    const size = Math.max(4, points.length * 2);
    const ptr = wasm.pace_reserve(size);
    if (!ptr) throw new RangeError("Cannot allocate outline");
    const data = new Float64Array(wasm.memory.buffer, ptr, size);
    for (const [i, [x, y]] of points.entries()) {
      data[2 * i] = x;
      data[2 * i + 1] = y;
    }
    if (!wasm.body_outline(points.length)) throw new RangeError("Invalid outline");
    return data.slice(0, 4);
  },
};

// Copy the transformed point before another operation reuses its Wasm slot.
export const play = {
  cubic: wasm.play_cubic,
  path: wasm.play_path,
  mix: wasm.play_mix,
  fraction: wasm.play_fraction,
  interval: wasm.play_interval,
  split: wasm.play_split,
  flip: wasm.play_flip,
  cosine: wasm.play_cosine,
  power: wasm.play_power,
  teeth: wasm.play_teeth,
  cycle: wasm.play_cycle,
  elastic: wasm.play_elastic,
  spring: wasm.play_spring,
  share: wasm.play_share,
  progress: wasm.play_progress,
  repeat: wasm.play_repeat,
  run: wasm.play_run,
  symbol: wasm.play_symbol,
  difference: wasm.play_difference,
  tween: wasm.play_tween,
  mean: wasm.play_mean,
  delay: wasm.play_delay,
  seconds: wasm.play_seconds,
  length: wasm.play_length,
  blend: wasm.play_blend,
  scale(...args: Parameters<typeof wasm.play_scale>) {
    const ptr = wasm.play_scale(...args);
    return Array.from(new Float64Array(wasm.memory.buffer, ptr, 4));
  },
  translate(...args: Parameters<typeof wasm.play_translate>) {
    const ptr = wasm.play_translate(...args);
    return Array.from(new Float64Array(wasm.memory.buffer, ptr, 4));
  },
  rotate(...args: Parameters<typeof wasm.play_rotate>) {
    const ptr = wasm.play_rotate(...args);
    return Array.from(new Float64Array(wasm.memory.buffer, ptr, 4));
  },
  axis(...args: Parameters<typeof wasm.play_axis>) {
    const ptr = wasm.play_axis(...args);
    return Array.from(new Float64Array(wasm.memory.buffer, ptr, 4));
  },
  depth(...args: Parameters<typeof wasm.play_depth>) {
    const ptr = wasm.play_depth(...args);
    return Array.from(new Float64Array(wasm.memory.buffer, ptr, 4));
  },
  project(...args: Parameters<typeof wasm.play_project>) {
    const ptr = wasm.play_project(...args);
    return Array.from(new Float64Array(wasm.memory.buffer, ptr, 2));
  },
};

// Each comparison holds its own independent reference across all samples.
export function stretchReference(distance: number, speed: number, length: number) {
  const address = wasm.stretch_reference(distance, speed, length);
  const samples = new Float64Array(wasm.memory.buffer, address, 20_000).slice();
  return (time: number) => samples[wasm.stretch_index(time)];
}

export const exceptionalDimension = (value: number) => wasm.exceptional_dimension(value);

// Group members may contain functions or circular references. Reserve handle 0
// for undefined. Save the prior table in case an SDK getter reenters the reader.
let handles: any[] = [];
function hold(value: unknown) {
  return value === undefined ? 0 : handles.push(value) - 1;
}
export function expandGroups(entries: unknown, groups: object) {
  const prior = handles;
  const result: unknown[] = [];
  handles = [undefined, groups, result, entries, new Set()];
  try {
    wasm.expand_groups();
    return result;
  } finally {
    handles = prior;
  }
}

// Callback results and nested SDK arguments can be cyclic or shared. Rust
// assembles output records through call-local references, without JSON.
export function project(operation: Projection, ...args: unknown[]) {
  const prior = handles;
  handles = [undefined, ...args];
  try {
    return handles[wasm[operation]()];
  } finally {
    handles = prior;
  }
}

// Return from Wasm before rethrowing a callback failure so Rust can restore its stack.
export function checkedProject(
  operation:
    | "shortcut_label"
    | "shortcut_action"
    | "dialog_action"
    | "sdk_constructor"
    | "named_values"
    | "window_content"
    | "widget_content"
    | "platform_verdict"
    | "android_look"
    | "look_palette_query"
    | "tree_inputs"
    | "content_proofs"
    | "offline_styles"
    | "control_screen"
    | "speaker"
    | "inherited_theme"
    | "style_records"
    | "view_geometry"
    | "rich_content"
    | "compose_choice"
    | "gtk_context"
    | "android_context"
    | "android_change",
  ...args: unknown[]
) {
  const reply = project(operation, ...args);
  if (reply.failed) throw reply.error;
  return reply.value;
}

// Rust supplies the bindings and retains registration order. These ports only
// cross into live ESM modules, native receivers, exceptions and Node IO.
type Method = (...args: any[]) => any;
type NativeClass = new (...args: any[]) => object;
const androidPorts = {
  load: createRequire(import.meta.url),
  parse: JSON.parse,
  serialize: JSON.stringify,
  parseInt: Number.parseInt,
  hex: (value: number) => value.toString(16),
  at: (values: unknown[], index: number) => values.at(index),
  paintOf: ([, , paint]: unknown[]) => paint,
  suffix: (source: { probe: Method }, id: string, name: string, index: number) =>
    function (this: typeof source) {
      return this.probe(id, name).slice(index);
    }.call(source),
  derive: (base: NativeClass) => class extends base {},
  construct: (type: NativeClass, ...args: unknown[]) => Reflect.construct(type, args),
  install: (object: object, key: string, value: Method) =>
    Object.defineProperty(object, key, { value, writable: true, configurable: true }),
  bind:
    (op: string) =>
    (...args: unknown[]) =>
      androidLook(op, ...args),
  receiver: (op: string) =>
    function (this: object, ...args: unknown[]) {
      return androidLook(op, this, ...args);
    },
  withCase: (fn: Method, name: string) => (facts: object) => fn(facts, name),
  method: (source: Record<string, Method>, key: string, ...args: unknown[]) => source[key](...args),
  error: (message: string) => ({ failed: true, error: new Error(message) }),
  typeError: (message: string) => ({ failed: true, error: new TypeError(message) }),
  remove: (target: Record<string, unknown>, name: string) => delete target[name],
  readFile: (path: string) => readFileSync(new URL(path, import.meta.url), "utf8"),
  writeFile: (path: string, body: string) => writeFileSync(new URL(path, import.meta.url), body),
  log: console.log,
  exitCode: (code: number) => {
    process.exitCode = code;
  },
};
export const android = checkedProject(
  "android_look",
  "helpers",
  [],
  undefined,
  undefined,
  androidPorts,
);
export function androidLook(op: string, ...args: unknown[]): any {
  return checkedProject("android_look", op, args, android, undefined, androidPorts);
}
