// Proof-tool transport. Intl supplies the week data and plural categories.
// Only labels actually used by the calendar affect the screen's language.
import { call } from "./rust.mts";

type Data = Record<string, unknown>;
type Rules = {
  holders?: Record<string, object>;
  libraries?: string[];
  slots?: Record<string, object>;
  arguments?: Record<string, object>;
  digits?: { zero: object };
  dates?: Record<
    string,
    { weeks?: boolean; errors?: Record<string, string>; timer?: Record<string, string> }
  >;
};
type Node = { type: string; arguments?: Data; environment?: Data };
type State = { locale?: string; words?: Data; targetPlatform?: string; isGlobal?: boolean };
type Screen = { language?: { language: string; source: string } };
const own = <T,>(data: Record<string, T> | undefined, key: string) =>
  data && Object.hasOwn(data, key) ? data[key] : undefined;

export function withLanguage(node: Node, outer: State = {}, rules: Rules = {}) {
  const rule = own(rules.holders, node.type);
  if (!rule) return node;
  const patch = call({
    reader: { op: "language" },
    value: { rule, args: node.arguments, words: outer.words, libraries: rules.libraries },
  });
  if (!patch) return node;
  const args = { ...node.arguments };
  for (const key of patch.take) delete args[key];
  return { ...node, arguments: args, environment: { ...node.environment, ...patch.environment } };
}

function firstDay(name: string) {
  const locale = new Intl.Locale(name) as Intl.Locale & {
    getWeekInfo?: () => { firstDay: number };
    weekInfo?: { firstDay: number };
  };
  return (locale.getWeekInfo?.() ?? locale.weekInfo)?.firstDay;
}

export function speakerAt(
  { locale, words, isGlobal, targetPlatform }: State = {},
  screen: Screen = {},
  rules: Rules = {},
) {
  const state = { locale, words, isGlobal };
  const tag = locale?.replaceAll("_", "-");
  function run(action: string, fields: Data, record = true) {
    // A single label needs only its own override, even when the app
    // supplies an entire dictionary. Keep the other requests intact.
    const label = fields.label;
    const context =
      action === "say" && typeof label === "string"
        ? { locale, words: { [label]: own(words, label) } }
        : state;
    const { language, result } = call({
      reader: { op: "localize" },
      value: { action, state: context, ...fields },
    });
    if (record && language && screen.language?.source !== "default") screen.language = language;
    return result;
  }
  const say = (label: string, values?: Data) => run("say", { label, values }).word;
  const isKnown = (label: string) => run("say", { label }, false).known;
  function dates(names: string[]) {
    const rule = own(rules.dates, names.join("/"));
    if (!rule) return {};
    const week =
      rule.weeks && tag ? { firstDay: firstDay(tag), englishFirstDay: firstDay("en") } : {};
    const out = run("dates", { rule, zeros: rules.digits?.zero, ...week });
    if (rule.errors)
      out.words.errors = Object.fromEntries(
        Object.entries(rule.errors).map(([key, label]) => [key, () => say(label)]),
      );
    if (rule.timer) {
      const plurals = new Intl.PluralRules(tag ?? "en");
      for (const [key, label] of Object.entries(rule.timer))
        out.words.timer[key] = (count: number) =>
          run("count", { label, form: plurals.select(count) });
    }
    return out;
  }
  function complete(node: Node, library?: string) {
    if (!own(rules.arguments, node?.type)) return node;
    const args = run("complete", {
      rules: rules.arguments,
      node: { type: node.type, arguments: node.arguments },
      library,
    });
    return { ...node, arguments: args };
  }
  return { say, isKnown, dates, complete, targetPlatform, run };
}

export function withWords(
  slots: Record<string, unknown[]>,
  control: { look: string; kind: string; variant: string },
  speaker: ReturnType<typeof speakerAt>,
  rules: Rules = {},
) {
  const name = control.look + "/" + control.kind;
  const groups = [own(rules.slots, name), own(rules.slots, name + ":" + control.variant)].filter(
    Boolean,
  );
  if (!groups.length) return slots;
  const filled = Object.keys(slots).filter((key) => slots[key]?.length);
  return { ...slots, ...speaker.run("slots", { groups, filled }) };
}
