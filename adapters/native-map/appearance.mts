import { project } from "./rust.mts";
import { Missing } from "./missing-fact.mts";
import { observe, resolve } from "./observations.mts";

type Fields = Record<string, any>;
type Context = {
  rule: Fields;
  read: Fields[];
  like: (...args: any[]) => unknown;
  near: (key: string) => any;
  around: ((key: string, reason: string) => any) & { ifGiven: (key: string) => any };
  given: (key: string) => any;
  take: (key: string) => void;
};
const request = (action: string, data: Fields = {}) =>
  observe({ op: "appearance", request: { action, ...data } });
export const appearance = (family: string, value: unknown) => resolve({ family }, value);

// Replay only observations already requested. A read may throw or consume
// another fact, so each callback runs once, in the order of the requests.
export function plan(family: string, input: Fields, context: Context) {
  const { rule, around, near, given } = context;
  const answers: Fields = {};
  for (;;) {
    const result = appearance(family, { ...input, rule, answers });
    if (result.error) throw new Missing(result.error);
    if (!result.slot) return result;
    const { slot, op, reason } = result;
    const key = project("lookup_key", rule, result);
    const value =
      op === "near"
        ? near(key)
        : op === "take"
          ? (context.take(key), undefined)
          : op === "given"
            ? given(key)
            : around(key, reason);
    answers[slot] = { value };
  }
}

function writes(rows: unknown[][], like: Context["like"]) {
  return { gives: rows.map((args) => like(...args)) };
}

export const view =
  (action: string, index = -1) =>
  (context: Context) => {
    const { rule, read, take, like } = context;
    const input = project("view_input", action, read.at(index));
    const out = plan("view", input, context);
    if (out.take) take(rule[out.take]);
    const rows = project("project_view", out, rule, input.value);
    return rows === undefined ? {} : writes(rows, like);
  };

// The registry selects which fact each measured rule reads. The host binds
// functions so that callers can supply live context and provenance.
const rules = request("rules");
const readers = (names: string[], index: number) =>
  Object.fromEntries(names.map((name) => [name, view(name, index)]));
export const appleFilterRules = readers(rules.filters, rules.latest);
export const appleImageRules = readers(rules.images, rules.latest);
export const appleSizeRules = {
  ...readers(rules.sizes, rules.first),
  returnedEffects({ rule, read: [fact], like }: Context) {
    const result = project("effects", fact.value?.result);
    if (!Array.isArray(result)) throw new Missing(request("absent", { path: String(fact.path) }));
    return {
      gives: result.map(({ name, value }) =>
        like(request("effect", { owner: String(rule.type), name: String(name) }), value),
      ),
    };
  },
};
export const appleViewRules = {
  ...readers(rules.views, rules.latest),
  screenEdges({ rule, read, around, like }: Context) {
    const keyboard = around.ifGiven(rule.keyboard)?.height ?? 0;
    const height = Number(keyboard?.value ?? keyboard);
    const out = request("keyboard", { height, positive_infinity: height === Infinity });
    if (out.error) throw new Missing(out.error);
    return {
      gives: [like(rule.gives, project("project_edges", out.regions, read.at(-1)!.value))],
    };
  },
  hiddenInStack({ rule, read, around, like }: Context) {
    const hidden = read.at(-1)!.value === true;
    const out = request("stack", {
      hidden,
      keeps: hidden && around.ifGiven(rule.leaves) === false,
    });
    return out ? { gives: [like("model", undefined, out)] } : { gives: read };
  },
};
const bolder = view("bolderText", rules.first);
export const appleWeightRules = {
  bolderText(context: Context) {
    return bolder({ ...context, rule: project("project_weight", context.rule) });
  },
};
const FOREGROUND = project("current_color");

// Keep the original shape, paint and SDK argument handles on the host.
const stroke = (action: string) => (context: Context) => {
  const { rule, read, near, take, like } = context;
  const source = read[0].value;
  const call = project("stroke_arguments", source);
  let fill: Fields | undefined;
  const out = plan(
    "view",
    { action, value: call },
    {
      ...context,
      near: (key) => {
        fill = near(key);
        return fill && { style: !!fill.style };
      },
    },
  );
  if (out.take) take(rule.fill);
  return writes(project("stroke_writes", out, rule, source, call, fill, FOREGROUND), like);
};

export const appleStrokeRules = Object.fromEntries(
  rules.strokes.map((name: string) => [name, stroke(name)]),
);
const apiOf = (value: any): string => (typeof value?.api === "string" ? value.api : String(value));
export const appleChoices = {
  shapeStyle({ rule, name, args, around, fact }: Fields) {
    const handles: any[] = [];
    const describe = (style: any) => ({
      index: handles.push(style) - 1,
      api: style?.api,
      nested: !!style?.args?.self,
    });
    const receiver = project("receiver", args.self);
    const input: Fields = {
      rule,
      name,
      path: fact.path,
      receiver: receiver ? describe(receiver) : undefined,
    };
    for (;;) {
      const out = appearance("role", input);
      if (out.error) throw new Missing(out.error);
      if (out.ask === "foreground") {
        const source = around(rule.foreground, out.reason);
        input.foreground = project("foreground", source)?.map(describe) ?? null;
      } else if (out.ask === "replacement") {
        const source = around(rule.only[out.name].around, out.reason);
        input.replacement = source === null ? null : describe(source);
      } else if (out.ask === "prominence") {
        input.prominence = request("role", {
          api: apiOf(
            out.optional ? around.ifGiven(rule.prominence) : around(rule.prominence, out.reason),
          ),
        });
      } else {
        return project("project_style", out, handles);
      }
    }
  },

  /** `Color.primary` and `Color.secondary`, which only a prominent background changes. */
  labelOnGround: ({ rule, around }: Fields) =>
    project(
      "project_label",
      rule,
      request("label", { api: apiOf(around.ifGiven(rule.prominence)) }),
    ),

  /** The same names in another type or framework. */
  sameStyle: ({ rule, name, args }: Fields) =>
    project(
      "project_named_style",
      request("style", { owner: String(rule.of), name: String(name) }),
      args,
    ),
};
