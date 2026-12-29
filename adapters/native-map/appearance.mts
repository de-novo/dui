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
    const { key, slot, op, reason } = result;
    const value =
      op === "near"
        ? near(key === "near" ? rule.scaling.near : rule[key])
        : op === "take"
          ? (context.take(rule[key]), undefined)
          : op === "given"
            ? given(key)
            : around(key === "around" ? rule.scaling.around : rule[key], reason);
    answers[slot] = { value };
  }
}

export const view =
  (action: string, index = -1) =>
  (context: Context) => {
    const { rule, read, take, like } = context;
    const { value, path, yAxis, size } = read.at(index)!;
    // An explicit undefined top inset still selects the direct inset record.
    const hasTop =
      action === "capInsets" && value !== null && typeof value === "object" && "top" in value;
    const out = plan("view", { action, value, path, yAxis, size, hasTop }, context);
    if (out.tiles) out.model.value.repeat = rule.tiles;
    if (out.take) take(rule[out.take]);
    const projection = request("projection", {
      empty: !!out.empty,
      model: !!out.model,
      content: !!out.content,
      value: Object.hasOwn(out, "value"),
      plain: !!out.plain,
    });
    if (projection === "empty") return { gives: [] };
    if (out.model?.property === "maskBorder") {
      for (const [edge, n] of Object.entries(out.model.value.slice))
        if (n === null) out.model.value.slice[edge] = NaN;
    }
    if (projection === "model") return { gives: [like("model", undefined, { model: out.model })] };
    if (projection === "content")
      return {
        gives: Object.entries(out.content).map(([property, item]) =>
          like("model", undefined, { on: "content", model: { property, value: item } }),
        ),
      };
    if (projection === null) return {};
    if (out.align) {
      const { alignment } = value;
      out.value.alignment = {
        value:
          alignment && typeof alignment === "object" && "value" in alignment
            ? alignment.value
            : alignment,
      };
    }
    // A non-finite computed length (for example from an absent parent
    // dimension) serializes as null. Keep it unresolved for the converter.
    for (const item of Object.values(out.value as Fields))
      if (item?.unit === "dp" && item.value === null) item.value = NaN;
    return {
      gives: [like(rule[projection], out.value, ...(out.yAxis ? [{ yAxis: out.yAxis }] : []))],
    };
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
    const arg = fact.value?.result;
    const result = arg && typeof arg === "object" && "value" in arg ? arg.value : arg;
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
      gives: [like(rule.gives, { regions: out.regions, edges: { value: read.at(-1)!.value } })],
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
    const { weight } = context.rule;
    return bolder({ ...context, rule: { weight, gives: weight, ...request("buttonWeight") } });
  },
};
const FOREGROUND = { value: "currentcolor" };

// Keep the original shape, paint and SDK argument handles on the host.
const stroke = (action: string) => (context: Context) => {
  const { rule, read, near, take, like } = context;
  const { self, content = FOREGROUND, style, lineWidth, antialiased } = read[0].value ?? {};
  const call = Object.fromEntries(
    Object.entries({ style, lineWidth, antialiased }).filter(([, arg]) => arg !== undefined),
  );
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
  const mode = request("stroke", { paint: !!out.paint, width: !!out.width });
  if (mode === "paint")
    return { gives: [like(rule.gives, { ...call, content: fill?.content ?? FOREGROUND })] };
  if (mode === "width")
    return { gives: [like(rule.plain, { self, lineWidth: out.width, content })] };
  const inner = { api: rule.inset, args: { self, amount: out.amount } };
  return {
    gives: [
      like(rule.path, { self: { value: inner }, rect: out.rect }),
      like(rule.gives, { ...call, content }),
    ],
  };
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
    const self = args.self;
    const receiver =
      self && typeof self === "object" && !Array.isArray(self) && "value" in self
        ? self.value
        : self;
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
        const styles = Array.isArray(source) && !source.every(Number.isFinite) ? source : [source];
        input.foreground = source === null ? null : styles.map(describe);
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
        const style = out.index === undefined ? out.style : handles[out.index];
        return out.thin
          ? {
              api: "SwiftUICore.ShapeStyle.opacity(_:)",
              args: { self: { value: style }, opacity: { value: out.share } },
            }
          : style;
      }
    }
  },

  /** `Color.primary` and `Color.secondary`, which only a prominent background changes. */
  labelOnGround: ({ rule, around }: Fields) =>
    request("label", { api: apiOf(around.ifGiven(rule.prominence)) })
      ? rule.prominent
      : { api: rule.usual },

  /** The same names in another type or framework. */
  sameStyle: ({ rule, name, args }: Fields) => ({
    api: request("style", { owner: String(rule.of), name: String(name) }),
    args,
  }),
};
