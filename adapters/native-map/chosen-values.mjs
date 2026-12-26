// Named values that are one of several, by what stands around the element: a color for light
// and dark, a shade of a swatch, a color of the system. The caller gives them as
// `{ api, args }`, as every named value of an SDK.
import { resolve } from "./style-resolution.mjs";
import { androidChoices } from "./android-choices.mjs";
import { appleChoices } from "./apple-styles.mjs";
import { composeChoices } from "./compose-choices.mjs";
import { flutterChoices } from "./flutter-choices.mjs";
import { changeRules } from "./content.mts";
import { Missing } from "./missing-fact.mjs";
import { stoppedValue } from "./stopped-animations.mjs";

const isNode = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const valueOf = (item) => (isNode(item) && "value" in item ? item.value : item);

const CHOICES = {
  ...androidChoices,
  ...appleChoices,
  ...composeChoices,
  ...flutterChoices,

  /** A color with members for dark, for more contrast and for a raised surface. A member that
   * the value leaves out is the one without its last condition. */
  byAppearance({ rule, args, around }) {
    const values = Array.from({ length: 8 }, (_, i) => valueOf(args[rule.members[i.toString(2).padStart(3, "0")]]));
    const table = resolve("appearance", values.map((x) => JSON.stringify(x)));
    if (!table) throw new Missing("The color has no member for the light appearance");
    const [dark, strong, raised] = table.depends;
    const isDark = dark && around(rule.brightness, "whether the app is light or dark") === "dark";
    const isStrong = strong && around(rule.contrast, "whether the user asks for more contrast") === true;
    const isRaised = raised && around(rule.level, "whether the element lies on a raised surface") === "elevated";
    return values[table.members[4 * isDark + 2 * isStrong + Number(isRaised)]];
  },

  /** One shade of the swatch that the app gives. */
  byShade({ name, args }) {
    const shade = name.match(/\d+$/)[0];
    const found = valueOf(valueOf(args.swatch)?.[shade]);
    if (found === undefined) throw new Missing(`The swatch has no shade ${shade}`);
    return found;
  },

  /** What an object of the animation library is worth at the moment on show. */
  byAnimation: ({ api, args }) => stoppedValue(changeRules("flutter").animations, { api, args }),

  /** A color that the system of the user gives. */
  bySystem: ({ api, around }) => around(api, "the colors of the system"),
};

/** A length with its unit and nothing else. */
const isLength = (value) => isNode(value) && Object.keys(value).join() === "value,unit";

/** The facts with every value that `values` describes replaced by the member in use. */
export function withChosen(facts, valuesOf, readerOf) {
  const pick = (node, fact) => {
    const { platform } = fact;
    if (Array.isArray(node)) return node.map((item) => pick(item, fact));
    if (!isNode(node)) return node;
    const [group, name] = typeof node.api === "string" ? [node.api.slice(0, node.api.lastIndexOf(".")), node.api.split(".").at(-1)] : [];
    const rule = valuesOf(platform)?.[node.api] ?? valuesOf(platform)?.[group];
    // `only` names the members of a type that the rule is for.
    if (rule && (!rule.only || Object.hasOwn(rule.only, name))) return pick(CHOICES[rule.by]({ rule, name, api: node.api, args: node.args ?? {}, path: fact.path, fact, around: readerOf(platform) }), fact);
    const picked = Object.fromEntries(Object.entries(node).map(([key, item]) => [key, pick(item, fact)]));
    // A length that a name stood for takes the place of the name.
    return typeof node.value?.api === "string" && isLength(picked.value) ? picked.value : picked;
  };
  return facts.map((fact) => {
    if (!isNode(fact.value) && !Array.isArray(fact.value)) return fact;
    try {
      const value = pick(fact.value, fact);
      return { ...fact, ...(isLength(value) ? value : { value }) };
    } catch (error) {
      if (!(error instanceof Missing)) throw error;
      return { ...fact, value: undefined, problem: error.message };
    }
  });
}
