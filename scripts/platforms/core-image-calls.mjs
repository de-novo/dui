// The Core Image recipes of an app: which filters make the picture of each `NSCIImageRep`, with
// which inputs (docs/en/source-model.md, Executed pictures). The app's own compiler says which
// symbol each call names (swift-ast.mjs) and rules/input/core-image.v1.json what it does.
//
//   coreImageUses(typedTrees({ sources, platform }), { platform, values })
//
// Each use is { at, programs: [{ function, inputs }], gaps: [{ reason, at }] }: the filters in
// the order they run, the last one giving the picture. `at` is the place of the call. A use with
// gaps cannot run until the caller gives the values they name.
import { readFileSync } from "node:fs";
import { Gap, Program, bare, callOf, usrOf } from "./swift-ast.mjs";

const rules = JSON.parse(readFileSync(new URL("../../rules/input/core-image.v1.json", import.meta.url), "utf8"));
const symbols = new Map(rules.symbols.map((symbol) => [symbol.usr, symbol]));
const closed = new Map(rules.open.flatMap(({ reason, usrs }) => usrs.map((usr) => [usr, reason])));
const has = (table, key) => key !== undefined && Object.hasOwn(table, key);
const filterNames = new Set(rules.filters);

const MAIN_BUNDLE = "c:objc(cs)NSBundle(cpy)mainBundle";
const NO_POINT = { "s:So7CGPointV12CoreGraphicsE4zeroABvpZ": { x: 0, y: 0 }, "s:So6CGRectV12CoreGraphicsE4zeroABvpZ": { x: 0, y: 0, width: 0, height: 0 } };
const IDENTITY = [1, 0, 0, 1, 0, 0];

/** The transform that applies `first` and then `second`. */
function both([a, b, c, d, x, y], [e, f, g, h, i, j]) {
  return [a * e + b * g, a * f + b * h, c * e + d * g, c * f + d * h, x * e + y * g + i, x * f + y * h + j];
}

const isNothing = (node) => !node || node._kind === "default_argument_expr" || bare(node)._kind === "nil_literal_expr";
const isFilter = (value) => value !== null && typeof value === "object" && Object.hasOwn(value, "filter");
const isImage = (value) => isFilter(value?.output) || Object.hasOwn(value ?? {}, "file");

/** A filter as a value: its name, and its inputs by their keys. */
const filterOf = (filter, inputs = {}) => {
  if (!filterNames.has(filter)) throw new Gap(`${filter} is not a filter of the system`);
  return { filter, ...inputs };
};

class Reader {
  constructor(program) {
    this.program = program;
  }

  value = (node) => this.program.value(node, this.known);

  known = (node) => {
    const call = callOf(node);
    const usr = call?.usr ?? usrOf(node);
    if (has(rules.makers, usr)) return filterOf(rules.makers[usr]);
    if (has(rules.keys, usr)) return rules.keys[usr];
    if (has(rules.colors, usr)) return rules.colors[usr];
    if (has(NO_POINT, usr)) return NO_POINT[usr];
    if (closed.has(usr)) throw new Gap(closed.get(usr), this.program.place(node));
    const rule = symbols.get(usr);
    return rule && this[rule.role]?.(call ?? { on: node.base, args: [] }, rule);
  };

  pictureImage({ on }) {
    const call = callOf(on);
    if (symbols.get(call?.usr)?.role !== "picture") throw new Gap("the representation is made elsewhere in the app", this.program.place(bare(on)));
    return this.value(call.args[0].expr);
  }

  file({ args: [name, options] }) {
    if (!isNothing(options?.expr)) throw new Gap("the options of a picture are not read", this.program.place(bare(options.expr)));
    return { file: this.value(name.expr) };
  }

  /** The inputs that a dictionary gives a filter. */
  inputs(node) {
    if (isNothing(node)) return {};
    const list = bare(node);
    if (list._kind !== "dictionary_expr") throw new Gap("the inputs of a filter are made when the app runs", this.program.place(list));
    return Object.fromEntries((list.elements ?? []).map(({ elements: [key, value] }) => [this.value(key), this.value(value)]));
  }

  named({ args: [name, inputs] }) {
    return filterOf(this.value(name.expr), this.inputs(inputs?.expr));
  }

  applied({ on, args: [name, inputs] }) {
    return { output: filterOf(this.value(name.expr), { inputImage: this.value(on), ...this.inputs(inputs?.expr) }) };
  }

  output({ on }) {
    return { output: this.value(on) };
  }

  extent({ on }) {
    return { extent: this.value(on) };
  }

  step({ on, args }, { filter, inputs }) {
    const given = (from) => (from === "self" ? this.value(on) : typeof from === "number" ? this.value(args[from].expr) : from);
    return { output: filterOf(filter, Object.fromEntries(Object.entries(inputs).map(([key, from]) => [key, given(from)]))) };
  }

  numbers({ args }) {
    return args.flatMap(({ expr }) => listOf(this.value(expr)) ?? this.value(expr));
  }

  color({ args }) {
    const parts = args.map(({ expr }) => this.value(expr));
    return parts.length === 3 ? [...parts, 1] : parts;
  }

  number({ args }) {
    return Number(this.value(args[0].expr));
  }

  transform({ on, args }, { from, before, after }) {
    const given = args.map(({ expr }) => this.value(expr));
    const own = {
      identity: () => IDENTITY,
      members: () => given,
      given: () => given[0],
      scale: ([x, y]) => [x, 0, 0, y, 0, 0],
      translation: ([x, y]) => [1, 0, 0, 1, x, y],
      rotation: ([angle]) => [Math.cos(angle), Math.sin(angle), -Math.sin(angle), Math.cos(angle), 0, 0],
    }[from](given);
    if (before) return both(own, this.value(on));
    return after ? both(this.value(on), own) : own;
  }

  resource({ on, args: [name, type] }) {
    if (usrOf(bare(on)) !== MAIN_BUNDLE) throw new Gap("the bundle of a picture is not the app's own", this.program.place(bare(on)));
    const [file, extension] = [name, type].map(({ expr }) => (isNothing(expr) ? undefined : this.value(expr)));
    return { name: extension ? `${file}.${extension}` : file, bundle: "default" };
  }

  path({ args: [path] }) {
    return { path: this.value(path.expr) };
  }

  utf8({ on }) {
    return Buffer.from(this.value(on), "utf8");
  }

  data({ args: [bytes] }) {
    return this.value(bytes.expr);
  }

  encoded({ on, args: [encoding] }, { encodings }) {
    const name = encodings[usrOf(bare(encoding.expr))];
    const text = this.value(on);
    if (!name || (name === "latin1" && /[^\0-\xff]/.test(text))) throw new Gap("the encoding of a text is not read", this.program.place(bare(encoding.expr)));
    return Buffer.from(text, name);
  }
}

/** The numbers of a point, a size or a rectangle. */
function listOf(value) {
  if (Array.isArray(value)) return value;
  const { x, y, width, height } = value ?? {};
  const list = [x, y, width, height].filter((one) => one !== undefined);
  return list.length ? list : undefined;
}

/** The filters of an image in the order they run, each once, as programs of the record. */
class Recipe {
  programs = [];
  #places = new Map();

  image({ output, file }) {
    return file ? { kind: "image", ...file } : { kind: "result", program: this.filter(output) };
  }

  filter({ filter, ...inputs }) {
    const program = { function: filter, inputs: Object.fromEntries(Object.entries(inputs).map(([key, value]) => [key, this.input(value, key)])) };
    const own = JSON.stringify(program);
    if (!this.#places.has(own)) this.#places.set(own, this.programs.push(program) - 1);
    return this.#places.get(own);
  }

  input(value, key) {
    if (isImage(value)) return this.image(value);
    if (isImage(value?.extent)) return { kind: "extent", of: this.image(value.extent) };
    if (Buffer.isBuffer(value)) return { kind: "data", base64: value.toString("base64") };
    if (typeof value === "string") return { kind: "text", text: value };
    if (typeof value === "number" || typeof value === "boolean") return { kind: "float", values: [Number(value)] };
    const values = listOf(value);
    if (!values?.every((one) => typeof one === "number")) throw new Gap(`the value of ${key} is not one that a filter takes`);
    return { kind: "floatArray", values };
  }
}

/** AppKit draws a picture without a filter like one that is cropped to itself. */
const whole = (image) => (image.file ? { output: filterOf("CICrop", { inputImage: image, inputRectangle: { extent: image } }) } : image);

function programsOf(image) {
  if (!isImage(image)) throw new Gap("the picture of a representation is not known");
  const recipe = new Recipe();
  recipe.image(whole(image));
  return recipe.programs;
}

/** Every recipe that the trees of an app give a representation. */
export function coreImageUses(trees, given) {
  const objects = {
    is: isFilter,
    reads: new Set(rules.symbols.filter(({ role }) => role === "output").map(({ usr }) => usr)),
    setters: ({ usr, args }, value) => (symbols.get(usr)?.role === "set" ? { field: value(args[1].expr), src: args[0].expr } : undefined),
  };
  const program = new Program(trees, { ...given, fields: new Map(Object.entries(rules.inputs)), objects });
  const reader = new Reader(program);
  const uses = [];
  for (const node of program.nodes("call_expr")) {
    const call = callOf(node);
    if (symbols.get(call.usr)?.role !== "picture") continue;
    const at = program.place(node);
    try {
      uses.push({ at, programs: programsOf(reader.value(call.args[0].expr)), gaps: [] });
    } catch (error) {
      if (!(error instanceof Gap)) throw error;
      uses.push({ at, programs: [], gaps: [{ reason: error.message, ...(error.at ? { at: error.at } : {}) }] });
    }
  }
  return uses;
}
