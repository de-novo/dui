// The typed tree of Swift sources, as the project's own Swift compiler writes it
// (`-dump-ast-format json`), and what a value in it is. The compiler has already found the
// symbol of each name, so everything here is known by its USR and nothing by its spelling.
//
// A value is known when it is a literal, a constant of the app, or built from those. Anything
// else depends on the state of the app: it is a `Gap`, whose `at` is the key under which the
// caller can give the value (`values`): the USR of the property, or `FILE@START-END` of
// the expression, in bytes.
import { execFileSync, spawnSync } from "node:child_process";
import { basename } from "node:path";

export class Gap extends Error {
  constructor(reason, at) {
    super(reason);
    this.at = at;
  }
}

export const SHADER_TYPE = "$s7SwiftUI6ShaderVD";
const SDKS = { macOS: ["macosx", "arm64-apple-macosx15.0"], iOS: ["iphoneos", "arm64-apple-ios18.0"] };

// What the trees say beyond the calls, the symbols and the values, which is most of them.
const LEFT_OUT = new Set(["filename", "compiler_version", "conformances", "captures", "inherits", "substitutions", "type_usr", "builtin_initializer", "function_ref", "decl_context", "init_context", "isolation_crossing", "interface_type", "implicit", "nothrow", "default_args_owner", "implicit_self_decl", "access"]);
function needed(key, value) {
  if (LEFT_OUT.has(key)) return undefined;
  // What the compiler adds to a stored property.
  if (key === "accessors" && this.readImpl !== "getter") return undefined;
  return key === "type" && value !== SHADER_TYPE ? undefined : value;
}

/** The typed trees of `sources`, files of one module. `flags` are those of the app's build. */
export function typedTrees({ sources, platform, module = "App", target, flags = [] }) {
  const [sdk, own] = SDKS[platform];
  const path = execFileSync("xcrun", ["--sdk", sdk, "--show-sdk-path"], { encoding: "utf8" }).trim();
  const common = ["-dump-ast", "-dump-ast-format", "json", "-sdk", path, "-target", target ?? own, "-module-name", module];
  return sources.map((source) => {
    const others = sources.filter((other) => other !== source);
    const args = ["swiftc", "-frontend", ...common, ...flags, "-primary-file", source, ...others];
    const { status, stdout, stderr } = spawnSync("xcrun", args, { encoding: "utf8", maxBuffer: 1 << 29 });
    if (status !== 0) throw new Error(`the Swift compiler does not accept ${source}: ${stderr.match(/error: .*/)?.[0] ?? "no tree"}`);
    return { file: basename(source), tree: JSON.parse(stdout, needed) };
  });
}

const isNode = (value) => value !== null && typeof value === "object";
export const usrOf = (node) => node?.decl?.decl_usr;
const nameOf = (declaration) => declaration?.name?.base_name?.name;

/** The expression inside conversions that keep the value. */
export function bare(node) {
  while (node?.sub_expr && node._kind !== "optional_try_expr") node = node.sub_expr;
  return node;
}

/**
 * Puts the value of an `any` type where the compiler stands a placeholder for it, so that a
 * member of such a value reads like one of any other.
 */
function opened(node) {
  const { opaque_value: { identity }, existential_value: value } = node;
  const put = (at) => {
    for (const [key, one] of Object.entries(at)) {
      if (one?._kind === "opaque_value_expr" && one.identity === identity) at[key] = value;
      else if (isNode(one)) put(one);
    }
  };
  put(node.sub_expr);
  delete node.opaque_value;
  delete node.existential_value;
}

/** A call as the symbol it runs, the value it runs on and its arguments. */
export function callOf(node) {
  const call = bare(node);
  if (call?._kind !== "call_expr") return undefined;
  const target = bare(call.fn);
  const bound = target?.args && target.fn;
  return {
    node: call,
    usr: usrOf(bound ? bare(target.fn) : target),
    on: bound ? target.args.args?.[0]?.expr : undefined,
    args: (call.args?.args ?? []).map(({ label = "", expr }) => ({ label, expr })),
  };
}

// The types whose values are read by their members. The name of the type and of the module
// that declares the initializer are parts of the symbol; the labels are those of the call.
const NUMBER = /^s:(S[dfi]|14CoreFoundation7CGFloatV).*fc$/;
const FROM_SDK = String.raw`(12CoreGraphicsE)?`;
const structure = (type) => new RegExp(`^s:So${type}V${FROM_SDK}\\d.*fc$`);
const ZERO = new RegExp(`^s:So(7CGPoint|6CGSize|8CGVector|6CGRect)V${FROM_SDK}4zero.*vpZ$`);
const STRUCTURES = [structure("7CGPoint"), structure("6CGSize"), structure("8CGVector"), structure("6CGRect")];
const COLOR = /^s:7SwiftUI5ColorV(?!.*E\d)/;
const COLOR_SPACE = /^s:7SwiftUI5ColorV13RGBColorSpaceO/;
const MEMBERS = { x: ["x"], y: ["y"], dx: ["dx"], dy: ["dy"], width: ["width"], height: ["height"], origin: ["x", "y"], size: ["width", "height"] };

function structureOf(args, value) {
  const all = args.map(({ label, expr }) => {
    if (!MEMBERS[label]) throw new Gap(`the argument ${label} of a structure is not read`);
    const given = value(expr);
    return MEMBERS[label].length === 1 ? [[label, given]] : MEMBERS[label].map((name) => [name, given[name] ?? 0]);
  });
  return Object.fromEntries(all.flat());
}

/**
 * The declarations of the trees and the values of their expressions. `fields` names, for the
 * symbol of a property, the member of a value that an assignment to it sets.
 *
 * An object, unlike a structure, can also be changed by whoever else has it. `objects` says how
 * to follow one: `is(value)`, the symbols of its `reads`, and `setters`, a function that gives
 * the member and the expression that a call sets.
 */
export class Program {
  constructor(trees, { platform, environment = {}, values = {}, fields = new Map(), objects = { is: () => false } } = {}) {
    Object.assign(this, { platform, environment, values, fields, objects, parents: new Map(), files: new Map(), declared: new Map() });
    for (const { file, tree } of trees) this.#index(tree, undefined, file);
  }

  #index(node, parent, file) {
    if (Array.isArray(node)) return node.forEach((one) => this.#index(one, parent, file));
    if (!isNode(node)) return;
    if (node._kind === "open_existential_expr" && node.existential_value) opened(node);
    this.parents.set(node, parent);
    if (!parent) this.files.set(node, file);
    if (node._kind === "var_decl" && node.usr) this.declared.set(node.usr, node);
    for (const [key, one] of Object.entries(node)) if (isNode(one) && key !== "range") this.#index(one, node, file);
  }

  *nodes(kind) {
    const seen = new Set();
    for (const node of this.parents.keys()) {
      if (node._kind !== kind) continue;
      // A result builder writes an expression twice, once as it was and once as it became.
      const key = `${this.place(node)} ${callOf(node)?.usr}`;
      if (!seen.has(key)) yield node;
      seen.add(key);
    }
  }

  place(node) {
    let top = node;
    while (this.parents.get(top)) top = this.parents.get(top);
    return `${this.files.get(top)}@${node.range?.start}-${node.range?.end}`;
  }

  /** The value of an expression. `known` reads what only its caller knows, such as shaders. */
  value(expression, known = () => undefined) {
    const node = bare(expression);
    const place = this.place(node);
    for (const key of [place, usrOf(node)]) if (key && Object.hasOwn(this.values, key)) return this.values[key];
    const own = known(node);
    if (own !== undefined) return own;
    const read = (one) => this.value(one, known);
    switch (node?._kind) {
      case "integer_literal_expr":
      case "float_literal_expr":
        return (node.negative ? -1 : 1) * Number(node.value);
      case "boolean_literal_expr":
        return node.value === true || node.value === "true";
      case "string_literal_expr":
        return node.value;
      case "array_expr":
        return (node.elements ?? []).map(read);
      case "call_expr":
        return this.#call(node, read, place);
      // A case of an enum, which is a function of its type.
      case "dot_syntax_call_expr":
        return this.#reference(bare(node.fn), known, place);
      case "member_ref_expr":
      case "declref_expr":
        return this.#reference(node, known, place);
      default:
        throw new Gap(`the value at ${place} is computed when the app runs`, place);
    }
  }

  #call(node, read, place) {
    const { usr = "", on, args } = callOf(node);
    if (NUMBER.test(usr) && args.length === 1) {
      const given = read(args[0].expr);
      if (typeof given === "number") return usr.startsWith("s:Sf") ? Math.fround(given) : given;
    }
    if (STRUCTURES.some((one) => one.test(usr))) return structureOf(args, read);
    if (COLOR.test(usr)) return this.#color(node, on, args, read);
    throw new Gap(`the value at ${place} is computed when the app runs`, place);
  }

  /** A color as the SDK value of its symbol, with the argument names of the declaration. */
  #color(node, on, args, read) {
    const callee = bare(bare(node.fn).fn);
    const name = callee.decl.base_name;
    const labels = args.map(({ label }) => (label || "_") + ":").join("");
    const api = `SwiftUICore.Color.${name}(${labels})`;
    const first = name === "init" ? "colorSpace" : name;
    const given = args
      .filter(({ expr }) => expr._kind !== "default_argument_expr")
      .map(({ label, expr }) => [label || first, { value: read(expr) }]);
    const receiver = name === "init" ? [] : [["self", { value: read(on) }]];
    return { api, args: Object.fromEntries([...receiver, ...given]) };
  }

  #reference(node, known, place) {
    const usr = usrOf(node);
    if (usr === "") return this.#local(node, known, place);
    if (ZERO.test(usr)) return { x: 0, y: 0, dx: 0, dy: 0, width: 0, height: 0 };
    if (COLOR_SPACE.test(usr)) return { api: `SwiftUICore.Color.RGBColorSpace.${node.decl.base_name}` };
    if (COLOR.test(usr) && usr.endsWith("vpZ")) return { api: `SwiftUICore.Color.${node.decl.base_name}` };
    const variable = this.declared.get(usr);
    if (!variable) throw new Gap(`the value at ${place} is one of the running app`, place);
    const constant = variable.let && !variable.attrs?.some(({ _kind }) => _kind === "property_wrapper_attr");
    const initial = constant ? this.#initial(variable) : this.#getter(variable);
    if (!initial) throw new Gap(`${nameOf(variable)} is state of the app`, usr);
    const value = this.value(initial, known);
    if (this.objects.is(value) && this.#isShared(usr)) throw new Gap(`${nameOf(variable)} is an object that the app keeps and changes`, usr);
    return value;
  }

  /** Whether anything but a read of it is done with the object that the property `usr` holds. */
  #isShared(usr) {
    for (const node of this.parents.keys())
      if (/_ref_expr$|^declref_expr$/.test(node._kind) && usrOf(node) === usr && !this.#isRead(node)) return true;
    return false;
  }

  #isRead(node) {
    let at = this.parents.get(node);
    while (at?.sub_expr && this.parents.get(at)) at = this.parents.get(at);
    return at?._kind === "member_ref_expr" && this.objects.reads.has(usrOf(at));
  }

  #initial(variable) {
    const around = this.parents.get(variable);
    const list = [around?.members, around?.items, around?.elements].find((one) => one?.includes(variable)) ?? [];
    // In a file of top-level code each statement stands in a block of its own.
    const statements = list.flatMap((one) => (one._kind === "top_level_code_decl" ? (one.body?.elements ?? []) : one));
    return bindingOf(statements, nameOf(variable))?.init;
  }

  /** What a property without storage returns, when it only returns a value. */
  #getter({ readImpl, accessors = [] }) {
    const { body } = (readImpl === "getter" && accessors.find(({ get }) => get)) || {};
    const [only, ...more] = body?.elements ?? [];
    if (!only || more.length) return undefined;
    // What the compiler writes for a wrapped property has no place in the source.
    const result = only._kind === "return_stmt" ? only.result : only;
    return bare(result)?.range ? result : undefined;
  }

  /** The block that declares the local `name` for `node`, its binding and its place there. */
  scopeOf(node, name) {
    for (let at = this.parents.get(node), inner = node; at; inner = at, at = this.parents.get(at)) {
      const parameters = [at.params, at.params?.params].find(Array.isArray) ?? [];
      if (parameters.some((one) => nameOf(one) === name)) return undefined;
      if (at._kind === "if_stmt" && at.then_stmt === inner) {
        const binding = conditionOf(at, name);
        if (binding) return { ...binding, block: inner };
      }
      if (at._kind !== "brace_stmt") continue;
      const before = (at.elements ?? []).filter((one) => one !== inner && !(one.range?.start >= node.range?.start));
      const binding = bindingOf(before, name);
      if (binding) return { ...binding, block: at };
    }
    return undefined;
  }

  #local(node, known, place) {
    const name = node.decl.base_name;
    const scope = this.scopeOf(node, name);
    if (!scope?.init) throw new Gap(`${name} at ${place} is given when the app runs`, place);
    const start = this.value(scope.init, known);
    const changes = this.#changes(scope, name, this.objects.is(start) ? known : undefined);
    return changes.reduce((value, { field, src, at }) => {
      if (!field || !(at < node.range.start) || !isNode(value))
        throw new Gap(`${name} at ${place} changes while the app runs`, place);
      return { ...value, [field]: this.value(src, known) };
    }, start);
  }

  /**
   * The fields of a local that its block sets one after another; other changes have none. With
   * `known` it is an object, which a call can change and which can be handed on.
   */
  #changes({ block, statement }, name, known) {
    const isRoot = (node) => {
      let at = bare(node);
      while (at?._kind === "member_ref_expr") at = bare(at.base);
      return at?._kind === "declref_expr" && usrOf(at) === "" && at.decl.base_name === name;
    };
    const found = [];
    const look = (node, top) => {
      if (Array.isArray(node)) return node.forEach((one) => look(one, top));
      if (!isNode(node)) return;
      const target = node._kind === "assign_expr" ? node.dest : node._kind === "inout_expr" ? node.sub_expr : undefined;
      if (target && isRoot(target)) {
        const direct = top && node._kind === "assign_expr" && bare(target)._kind === "member_ref_expr" && bare(bare(target).base)._kind === "declref_expr";
        found.push({ at: bare(target).range?.start ?? node.range?.start, field: direct ? this.fields.get(usrOf(bare(target))) : undefined, src: node.src });
      }
      if (known && isRoot(node) && node._kind === "declref_expr" && !this.#isRead(node)) found.push(this.#use(node, block, known));
      for (const [key, one] of Object.entries(node)) if (key !== "range" && isNode(one)) look(one, false);
    };
    for (const element of block.elements ?? []) if (element !== statement) look(known ? bare(element) : element, true);
    return found.filter(Boolean);
  }

  /** What a use of an object that does not read it changes: a member, or anything. */
  #use(node, block, known) {
    let at = node;
    for (let up = this.parents.get(at); up && up !== block; up = this.parents.get(up)) {
      if (up._kind === "assign_expr" && bare(up.dest)?._kind === "member_ref_expr" && bare(bare(up.dest).base) === node) return undefined;
      const call = up._kind === "call_expr" && callOf(up);
      if (call && bare(call.on) === node) {
        const set = block.elements.some((one) => bare(one) === up) && this.objects.setters(call, (one) => this.value(one, known));
        return { at: node.range?.start, field: set?.field, src: set?.src };
      }
      at = up;
    }
    return { at: node.range?.start };
  }
}

/** The binding of `name` in the conditions of an `if let` or a `guard let`. */
function conditionOf(statement, name) {
  const given = (statement.conditions ?? []).find(({ pattern }) => {
    let named = pattern;
    while (named?.sub_pattern) named = named.sub_pattern;
    return named?._kind === "pattern_named" && nameOf(named) === name;
  });
  return given && { init: given.initializer, statement };
}

function bindingOf(list, name) {
  for (const statement of list) {
    const condition = statement._kind === "guard_stmt" && conditionOf(statement, name);
    if (condition) return condition;
    if (statement._kind !== "pattern_binding_decl") continue;
    for (const { pattern, original_init: init } of statement.pattern_entries ?? []) {
      const named = pattern?.sub_pattern ?? pattern;
      if (named?._kind === "pattern_named" && nameOf(named) === name) return { init: processed(statement, pattern) ?? init, statement };
    }
  }
  return undefined;
}
const processed = ({ pattern_entries: entries }, pattern) => entries.find((entry) => entry.pattern === pattern)?.processed_init;
