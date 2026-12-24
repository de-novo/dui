// Where a SwiftUI app runs its shaders, with which library, function and arguments
// (docs/en/source-model.md, Executed pictures). The app's own compiler says which symbol each
// call names (swift-ast.mjs) and rules/input/shaders.v1.json what that symbol does.
//
//   shaderUses(typedTrees({ sources, platform }), { platform, environment, values })
//
// Each use is
//   { at, on, target: view | canvas | style, programs: [{ effect, function, library,
//     arguments, maxSampleOffset, dithersColor }], bounds?, into?, gaps: [{ reason, at }] }
// `at` is the place of the call and `on` that of the view under it. Effects that follow each
// other on one view are one use, in the order they run. A use with gaps cannot run until the
// caller gives the values they name.
import { readFileSync } from "node:fs";
import { problemOf } from "../../adapters/native-map/value-types.mjs";
import { resolveValues } from "../../adapters/native-map/native-values.mjs";
import { color as hexColor } from "../../adapters/native-map/color-values.mjs";
import { Gap, Program, SHADER_TYPE, bare, callOf, usrOf } from "./swift-ast.mjs";

const rules = JSON.parse(readFileSync(new URL("../../rules/input/shaders.v1.json", import.meta.url), "utf8"));
const roles = new Map(rules.symbols.map((symbol) => [symbol.usr, symbol]));
const fields = new Map(rules.symbols.filter(({ role }) => role === "field").map(({ usr, field }) => [usr, field]));

const SWIFTUI = "s:7SwiftUI";
const MAIN_BUNDLE = "c:objc(cs)NSBundle(cpy)mainBundle";
const IMAGE = "s:7SwiftUI5ImageV_6bundleACSS_So8NSBundleCSgtcfc";

const isDefault = (node) => !node || node._kind === "default_argument_expr";
const pair = ({ x, y, dx, dy, width, height }) => [x ?? dx ?? width, y ?? dy ?? height];

/** The key of a bundle's library: `default` for the app's own, or the symbol of the bundle. */
function bundleKey(node) {
  const usr = usrOf(bare(node));
  if (usr === MAIN_BUNDLE) return "default";
  if (!usr) throw new Gap("the bundle of a shader library is not a constant");
  return `bundle:${usr}`;
}

function reader(program) {
  const known = (node) => {
    const call = callOf(node);
    const rule = roles.get(call?.usr ?? usrOf(node));
    if (rule && READ[rule.role]) return READ[rule.role](rule, call, node);
    if (call?.usr === IMAGE) return imageOf(call);
    return undefined;
  };
  const value = (node) => program.value(node, known);
  const color = (node) => {
    const [{ value: found }] = resolveValues([
      { platform: program.platform, value: value(node), environment: program.environment },
    ]);
    const hex = hexColor(found?.color ?? found?.value ?? found);
    if (!hex) throw new Gap(problemOf(found) ?? "the color of a shader argument is not known", program.place(bare(node)));
    return hex;
  };
  const imageOf = ({ args: [name, bundle] }) => ({ image: value(name.expr), bundle: isDefault(bundle?.expr) ? "default" : bundleKey(bundle.expr) });

  const READ = {
    library: ({ from }, call) => {
      if (from === "default") return "default";
      if (from === "bundle") return bundleKey(call.args[0].expr);
      return `${from}:${value(call.args[0].expr)}`;
    },
    function: ({ from }, call, node) => {
      if (from === "arguments") return { library: value(call.args[0].expr), name: value(call.args[1].expr) };
      const [member] = node.args.args;
      return { library: from === "default" ? "default" : value(node.base), name: value(member.expr) };
    },
    shader: ({ from }, call) => {
      const [first, second] = from === "call" ? [call.on, call.args[0].expr] : call.args.map(({ expr }) => expr);
      return { function: value(first), arguments: value(second), dithersColor: false };
    },
    argument: ({ kind }, call) => {
      if (kind === "boundingRect") return { kind };
      const [given] = call.args.map(({ expr }) => expr);
      if (kind === "color") return { kind, color: color(given) };
      if (kind === "colorArray") return { kind, colors: colorsOf(given) };
      if (kind === "image" || kind === "data") return { kind, ...namedFile(value(given), program.place(bare(given))) };
      if (kind === "floatArray") return { kind, values: value(given).map(Math.fround) };
      const values = call.args.map(({ expr }) => value(expr));
      return { kind, values: typeof values[0] === "object" ? pair(values[0]) : values };
    },
  };
  function colorsOf(node) {
    const list = bare(node);
    if (list._kind === "array_expr") return (list.elements ?? []).map(color);
    const whole = value(node);
    const [{ value: found }] = resolveValues([{ platform: program.platform, value: whole, environment: program.environment }]);
    return found.map((one) => hexColor(one?.color ?? one?.value ?? one) ?? fail("a color of a shader argument is not known"));
  }
  return value;
}

const fail = (reason) => {
  throw new Gap(reason);
};

/** The file that an image or data argument stands for: its path, or a name the caller has. */
function namedFile(value, at) {
  if (typeof value === "string") return { path: value };
  if (typeof value?.image === "string") return { name: value.image, bundle: value.bundle };
  throw new Gap("the file of a shader argument is not known", at);
}

/** Runs `read` and keeps what stays open instead of failing. */
function tried(gaps, read) {
  try {
    return read();
  } catch (error) {
    if (!(error instanceof Gap)) throw error;
    gaps.push({ reason: error.message, ...(error.at ? { at: error.at } : {}) });
    return undefined;
  }
}

function programOf(value, effect, given) {
  const gaps = [];
  const labelled = (label) => given.find((one) => one.label === label)?.expr;
  const enabled = labelled("isEnabled");
  const on = isDefault(enabled) ? true : tried(gaps, () => value(enabled));
  if (on === false) return { off: true, gaps };
  const shader = tried(gaps, () => value(given[0].expr));
  const reach = labelled("maxSampleOffset");
  const offset = reach && tried(gaps, () => pair(value(reach)));
  const program = shader && {
    effect,
    function: shader.function.name,
    library: shader.function.library,
    arguments: shader.arguments,
    ...(offset ? { maxSampleOffset: offset } : {}),
    ...(shader.dithersColor ? { dithersColor: true } : {}),
  };
  return { program, gaps };
}

const joined = (parts) => ({
  programs: parts.flatMap(({ program }) => program ?? []),
  gaps: parts.flatMap(({ gaps }) => gaps),
});

/** The effects that follow each other on one view, the innermost first, and what is under them. */
function chainOf(value, call, inner) {
  const parts = [];
  let at = call;
  for (let rule = roles.get(at?.usr); rule?.role === "effect"; rule = roles.get(at?.usr)) {
    parts.unshift(programOf(value, rule.effect, at.args));
    const under = bare(at.on);
    at = callOf(under) ?? { node: under };
    if (roles.get(at.usr)?.role === "effect") inner.add(at.node);
  }
  return { ...joined(parts), on: at.node };
}

function canvasUse(value, rule, call) {
  const use = { target: "canvas", ...joined([programOf(value, rule.effect, call.args)]) };
  const bounds = call.args.find(({ label }) => label === "bounds")?.expr;
  if (isDefault(bounds)) return use;
  const given = tried(use.gaps, () => value(bounds));
  return given ? { ...use, bounds: [given.x, given.y, given.width, given.height] } : use;
}

/** A shader given to a call that takes any style, such as `fill(_:)`. */
function styleUse(value, call) {
  const given = call.args.filter(({ expr }) => bare(expr)?.type === SHADER_TYPE);
  if (!given.length || roles.has(call.usr)) return undefined;
  const use = { target: "style", into: call.usr, ...joined([programOf(value, "paint", given.slice(0, 1))]) };
  if (!call.usr?.startsWith(SWIFTUI)) use.gaps.push({ reason: `${call.usr} is the app's own and takes the shader` });
  return use;
}

/** Every use of a shader in the trees of an app. */
export function shaderUses(trees, given) {
  const program = new Program(trees, { ...given, fields });
  const value = reader(program);
  const inner = new Set();
  const uses = [];
  for (const node of program.nodes("call_expr")) {
    if (inner.has(node)) continue;
    const call = callOf(node);
    const rule = roles.get(call.usr);
    const use =
      rule?.role === "effect"
        ? { target: "view", ...chainOf(value, call, inner) }
        : rule?.role === "filter" || rule?.role === "shading"
          ? canvasUse(value, rule, call)
          : styleUse(value, call);
    if (!use || (!use.programs.length && !use.gaps.length)) continue;
    const { on, ...rest } = use;
    const under = on ?? call.on;
    uses.push({ at: program.place(node), ...(under ? { on: program.place(under) } : {}), ...rest });
  }
  return uses;
}
