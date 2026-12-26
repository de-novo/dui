// The shape styles of SwiftUI that name a role and not a color: `.primary` to `.quinary`,
// `.foreground`, `.tint`, `.background`, `.fill` and their like. Which color a role has follows
// from what stands around the view: the nearest `foregroundStyle`, `tint` and `backgroundStyle`,
// and whether it lies on a prominent background. The names with their usual colors are the
// `values` of rules/input/native-surroundings.v1.json (measured with ImageRenderer and
// NSHostingView, macOS 26.5, over each of these surroundings in the light and the dark scheme).
import { Missing } from "./missing-fact.mjs";
import { appearance } from "./appearance.mjs";

const lastName = (style) => (typeof style?.api === "string" ? style.api.split(".").at(-1) : undefined);
const wordOf = (value) => lastName(value) ?? String(value).split(".").at(-1);

// Describe source handles by index. The selected style can itself be an
// unconverted SDK expression, and must reach the next reader unchanged.
export const appleChoices = {
  shapeStyle({ rule, name, args, around, fact }) {
    const handles = [];
    const describe = (style) => ({ index: handles.push(style) - 1, api: style?.api, nested: !!style?.args?.self });
    const self = args.self;
    const receiver = self && typeof self === "object" && !Array.isArray(self) && "value" in self ? self.value : self;
    const input = { rule, name, path: fact.path, receiver: receiver ? describe(receiver) : undefined };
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
        input.prominence = wordOf(out.optional ? around.ifGiven(rule.prominence) : around(rule.prominence, out.reason));
      } else {
        const style = out.index === undefined ? out.style : handles[out.index];
        return out.thin ? { api: "SwiftUICore.ShapeStyle.opacity(_:)", args: { self: { value: style }, opacity: { value: out.share } } } : style;
      }
    }
  },

  /** `Color.primary` and `Color.secondary`, which only a prominent background changes. */
  labelOnGround: ({ rule, around }) => (wordOf(around.ifGiven(rule.prominence)) === "increased" ? rule.prominent : { api: rule.usual }),

  /** The same names in another type or framework. */
  sameStyle: ({ rule, name, args }) => ({ api: `${rule.of}.${name}`, args }),
};
