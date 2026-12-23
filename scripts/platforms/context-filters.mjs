// The filters and layer clips a SwiftUI `GraphicsContext` keeps in its state
// (`addFilter(_:options:)`, `clipToLayer(opacity:options:content:)`). The model filters
// layers, so each later operation is drawn in layers of its own. Measured on macOS 26
// (docs/en/source-model.md, Drawings):
//   - a filter works on every later drawing operation alone, a whole `drawLayer` as one;
//   - the filter added last works first, and a clip made after a filter cuts what goes
//     into the filter, while one made before it cuts what comes out;
//   - a filter's lengths are in the space of the transform when it was added;
//   - the context's opacity and blend mode composite the filtered result;
//   - `drawLayer` starts with none of them.
// A converter writes `{ op: "contextFilter", layer }` and `{ op: "contextMask", commands,
// opacity, inverse }` where the calls stand, and `placeContext` writes the layers once the
// list is finished.
import { IDENTITY, multiply } from "./command-space.mjs";

const DRAWS = new Set([
  "fill",
  "stroke",
  "text",
  "textBox",
  "image",
  "content",
]);
const PLAIN = { opacity: 1, blend: "source-over" };

const isShade = (entry) =>
  entry.kind === "filter" && !!entry.layer.localFilters?.[0].inverted;

/** The operation without its opacity and blend, and those two. */
function split(command) {
  if (command.op === "content") return [command, PLAIN];
  if (command.paint) {
    const { opacity, blend } = command.paint;
    return [
      { ...command, paint: { ...command.paint, ...PLAIN } },
      { opacity, blend },
    ];
  }
  const { opacity, blend } = command;
  return [
    { ...command, ...PLAIN },
    { opacity, blend },
  ];
}

/** The commands before and after an operation that put one entry of the state around it. */
function around(entry, look) {
  const space = { op: "setTransform", matrix: entry.matrix };
  if (entry.kind === "clip") return [[space, entry.clip], []];
  if (entry.kind === "filter")
    return [
      [space, { op: "beginLayer", ...look, ...entry.layer }],
      [{ op: "endLayer" }],
    ];
  return [
    [{ op: "beginLayer", ...look }],
    [
      space,
      {
        op: "beginLayer",
        opacity: entry.opacity,
        blend: entry.inverse ? "destination-out" : "destination-in",
      },
      ...entry.commands,
      { op: "endLayer" },
      { op: "endLayer" },
    ],
  ];
}

/** `body` drawn at `matrix` through the entries, the first of them outermost. */
function through(entries, look, matrix, body) {
  const [open, close] = [[{ op: "save" }], [{ op: "restore" }]];
  let rest = look;
  for (const entry of entries) {
    const [before, after] = around(entry, rest);
    if (entry.kind !== "clip") rest = PLAIN;
    open.push(...before);
    close.unshift(...after);
  }
  return { open: [...open, { op: "setTransform", matrix }], body, close };
}

const joined = ({ open, body, close }) => [...open, ...body, ...close];

/**
 * The shadow of what a shape leaves empty has the alpha of the shape's color, not the
 * alpha the color leaves over: the shadow of the solid shape in the color times that alpha,
 * and the shape itself over or under it.
 */
function shaded(entries, look, matrix, command) {
  const at = entries.findLastIndex((entry) => entry.kind === "filter");
  if (at < 0 || !isShade(entries[at])) return undefined;
  const { source } = command.paint ?? {};
  if (source?.kind !== "color" || source.color.endsWith("ff")) return undefined;
  const [filter] = entries[at].layer.localFilters;
  const alpha = parseInt(source.color.slice(7), 16) / 255;
  const ink = Math.round(parseInt(filter.color.slice(7), 16) * alpha);
  const shade = {
    ...entries[at],
    layer: {
      ...entries[at].layer,
      localFilters: [
        {
          ...filter,
          only: true,
          color: filter.color.slice(0, 7) + ink.toString(16).padStart(2, "0"),
        },
      ],
    },
  };
  const solid = {
    ...command,
    paint: {
      ...command.paint,
      source: { kind: "color", color: source.color.slice(0, 7) + "ff" },
    },
  };
  const inner = entries.slice(at + 1);
  const shadow = joined(through([shade, ...inner], PLAIN, matrix, [solid]));
  const shape = joined(through(inner, PLAIN, matrix, [command]));
  const both = filter.only
    ? shadow
    : filter.above
      ? [...shape, ...shadow]
      : [...shadow, ...shape];
  const outer = through(entries.slice(0, at), look, matrix, [
    { op: "beginLayer", ...(at > 0 ? PLAIN : look) },
    ...both,
    { op: "endLayer" },
  ]);
  return joined(outer);
}

/** The commands with the state's filters and layer clips written as layers. */
export function placeContext(commands) {
  if (!commands.some(({ op }) => op.startsWith("context"))) return commands;
  let state = { entries: [], matrix: IDENTITY };
  const saved = [];
  const layers = [];
  const deferred = () => state.entries.length > 0;
  const add = (entry) => {
    const entries = [...state.entries, { ...entry, matrix: state.matrix }];
    state = { ...state, entries };
  };
  const visit = (command) => {
    switch (command.op) {
      case "save":
        saved.push(state);
        return [command];
      case "restore":
        state = saved.pop() ?? state;
        return [command];
      case "transform":
        state = { ...state, matrix: multiply(state.matrix, command.matrix) };
        return [command];
      case "setTransform":
        state = { ...state, matrix: command.matrix };
        return [command];
      case "clip":
        if (!deferred()) return [command];
        add({ kind: "clip", clip: command });
        return [];
      case "contextFilter":
        add({ kind: "filter", layer: command.layer });
        return [];
      case "contextMask": {
        const { opacity, inverse } = command;
        const mask = placeContext(command.commands);
        add({ kind: "mask", commands: mask, opacity, inverse });
        return [];
      }
      case "beginLayer": {
        const [layer, look] = split(command);
        const wrap = deferred()
          ? through(state.entries, look, state.matrix, [])
          : { open: [], close: [] };
        layers.push({ state, close: wrap.close });
        const own = deferred() ? layer : command;
        state = { ...state, entries: [] };
        return [...wrap.open, own];
      }
      case "endLayer": {
        const layer = layers.pop();
        state = layer?.state ?? state;
        return [command, ...(layer?.close ?? [])];
      }
      default: {
        if (!deferred() || !DRAWS.has(command.op)) return [command];
        const [plain, look] = split(command);
        return (
          shaded(state.entries, look, state.matrix, plain) ??
          joined(through(state.entries, look, state.matrix, [plain]))
        );
      }
    }
  };
  return commands.flatMap(visit);
}
