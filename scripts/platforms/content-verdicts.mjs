// Says for every content input of the platforms how it reaches the model, from the tables
// the converter itself reads: rules/icons, rules/input/content.v1.json and
// rules/controls/bindings.v1.json. Usage: content-verdicts.mjs LIST.tsv OUT.tsv, where each
// line of LIST is `platform<TAB>path<TAB>verdict…` and of OUT `platform path verdict where note`.
// The verdicts are `converted`, `same-as`, `needs-control`, `needs-context`, `not-visual`.
// An input that LIST has as `needs-control` is converted only with a case that proves it
// (input-proofs.mjs): that a table names it is not enough.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { contentRule, contentRules } from "../../adapters/native-map/content-facts.mjs";
import { bindingFor } from "../../adapters/native-map/controls.mjs";
import { iconSymbol } from "../../adapters/native-map/icon-names.mjs";
import { provenInputs } from "./input-proofs.mjs";
import { controlOf, lookTables } from "./look-tables.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const { inputs } = read("rules/input/content.v1.json");
const tables = lookTables();
const isDrawn = ({ look, kind }) => Boolean(controlOf(tables, look, kind));
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

const pattern = (glob) => new RegExp("^" + glob.split("*").map((part) => part.replace(/[.\\+?^${}()|[\]]/g, "\\$&")).join(".*") + "$");
const listed = Object.fromEntries(
  Object.entries(inputs).map(([platform, rules]) => [
    platform,
    rules.map(({ inputs: globs, ...rule }) => ({ ...rule, test: globs.map(pattern) })),
  ]),
);

const WHERE = {
  children: "child elements",
  inline: "child elements",
  image: "image source (`props.src`, role image)",
  symbol: "`symbol`",
  glyph: "`symbol` with the glyph of the application's font",
  pick: "the one child that shows",
  particles: "`particles`",
};
function whereOf(rule) {
  const action = Object.keys(WHERE).find((name) => own(rule, name));
  if (action) return WHERE[action];
  if (rule.number || rule.keyword) return "style " + (rule.number ?? rule.keyword);
  if (rule.wrap) return "`symbol` in the icon slot";
  if (rule.spread) return "the arguments of the widget";
  if (rule.chosen) return "slot text of the chosen item";
  if (rule.rows || rule.entries) return "slot content";
  if (rule.select || rule.selectBy) return "state selected of one item";
  if (rule.slot) return "slot " + rule.slot;
  if (rule.state || rule.equals) return "state " + (rule.state ?? rule.is);
  if (rule.range) return "number " + rule.range.join("/");
  return undefined;
}

// The effect of one argument of a control, as rules/controls/bindings.v1.json has it.
function effectOf(rule, kind) {
  // A branch of `null` says that the kind does not read the argument.
  if (rule.by) rule = Object.hasOwn(rule, kind) ? rule[kind] : (rule.default ?? Object.values(rule).find((value) => typeof value === "object"));
  if (!rule) return;
  if (rule.slot) return "slot " + rule.slot;
  const state = rule.state ?? rule.present;
  if (state) return "state " + state;
  if (rule.states) return "state " + [...new Set(Object.values(rule.states))].join("/");
  const number = rule.number ?? rule.numberWhen?.[0] ?? rule.range?.join("/");
  if (number) return "number " + number;
  if (rule.variant || rule.variantWhen || rule.kindWhen || rule.kind || rule.size) return "variant";
  if (Object.hasOwn(rule, "action")) return "slot actions";
}

/** What the converter does with one argument of a class. `any` also takes the rules that hold
 * for every widget of the platform, which an input that belongs to no widget must not. */
function argumentOf(platform, type, name, any = false) {
  // A layout attribute means the same on every view that has it.
  const binding = platform === "android" ? { ...bindingFor(platform, "android.widget.TextView"), arguments: {}, kind: "text-label" } : bindingFor(platform, type);
  const found = contentRule(platform, type, name, binding?.kind);
  // `child` and `children` of a Flutter class always hold widgets.
  const holds = platform === "flutter" && /^child(ren)?$/.test(name);
  const rule = found.exact || binding || any || holds ? found.rule : undefined;
  if (rule?.only) return { verdict: "needs-context", where: "", note: `converted at ${rule.only.join(", ")}; the model has no property for other values` };
  if (rule === null) return { verdict: "not-visual", where: "", note: "decides another argument, or has no effect on the settled picture" };
  if (binding && !isDrawn(binding)) return { verdict: "needs-control", where: "control " + binding.kind, note: `the ${binding.look} look has no description of it` };
  if (rule && !rule.as) return { verdict: "converted", where: (binding && rule.slot ? `control ${binding.kind}: ` : "") + whereOf(rule) };
  const argument = rule?.as ?? name;
  if (!binding) return;
  const special = own(binding.arguments, argument);
  const bound = special !== undefined ? special : own(binding.shared, argument);
  if (bound === null) return { verdict: "not-visual", where: "", note: "without an effect on the settled picture" };
  const effect = bound && effectOf(bound, binding.kind);
  if (effect) return { verdict: "converted", where: `control ${binding.kind}: ${effect}` };
}

// Labels of an initializer that do not change the picture.
const SILENT = /^(action|role|comment|bundle|tableName|onEditingChanged|onCommit|onIncrement|onDecrement|handler|identifier|discoverabilityTitle|target|delegate|coder|id|store|userInfo|propertyList|alternates|input|modifierFlags|primaryAction|viewControllerProvider|payloadAction|onPaste|onDocumentOpen|payloadType|supportedContentTypes|contentType|value|tag|sources|prepareDocument|prepareDocumentURL|for|isPresented|onDismiss|activation|destination|columnCustomization|sortOrder|comparator|sortUsing|subject|frame|reuseIdentifier|nibName|compatibleWith|cellType|imageLiteralResourceName)$/;

const LOWER = { Flutter: "flutter", Compose: "compose", Android: "android", GTK: "gtk", WinUI: "winui", Qt: "qt", Web: "web", iOS: "ios", macOS: "macos", ReactNative: "react-native" };

/** The type and arguments a path of the list names. */
function partsOf(platform, path) {
  if (platform === "Compose") {
    const plain = path.replace(/\$default$/, "").replace(/-[\w-]{7}$/, "");
    const [, owner, name] = plain.match(/^(.*)\.([^.]+)$/) ?? [];
    if (owner?.endsWith("Kt")) return { type: name, plain };
    return { type: owner, argument: name, plain };
  }
  if (platform === "Android") return path.startsWith("R.attr.") ? { type: "*", argument: path.slice(7) } : { type: path };
  if (platform === "WinUI") return { type: path.replace(/^Controls\./, "Microsoft.UI.Xaml.Controls.") };
  if (platform === "GTK") {
    const [name, argument] = path.replace(/^Gtk\.?/, "").split(/[.:]/);
    return { type: "Gtk" + name, argument };
  }
  const swift = path.match(/^(.*?)\.([^.(]+)\(([^)]*)\)$/);
  if (swift) return { type: swift[1], call: swift[2], labels: swift[3].split(":").slice(0, -1) };
  const cut = path.lastIndexOf(".");
  const last = path.slice(cut + 1);
  const isType = bindingFor(LOWER[platform], path) || /^[A-Z]/.test(last);
  return isType ? { type: path } : { type: path.slice(0, cut), argument: last };
}

function verdictOf(platform, path) {
  const lower = LOWER[platform];
  if (platform === "Flutter" && /^(material\.(Icons|AnimatedIcons|PlatformAdaptiveIcons)|cupertino\.CupertinoIcons)\./.test(path)) {
    const icon = iconSymbol("flutter", path, { apple: false });
    if (icon) return { verdict: "converted", where: "`symbol` " + icon.symbol.set, note: [icon.mirrored && "mirrored right to left", /Adaptive/.test(path) && "another icon on iOS and macOS"].filter(Boolean).join("; ") };
  }
  const { type, argument, call, labels, plain } = partsOf(platform, path);
  const shown = argument === undefined && !call && contentRules(lower, type).exact;
  if (shown) {
    const where = [...new Set(Object.values(shown).map((rule) => rule && typeof rule === "object" && whereOf(rule)).filter(Boolean))];
    if (where.length && !where.some((place) => /^(slot|state|number)/.test(place))) return { verdict: "converted", where: where.join("; ") };
  }
  if (platform === "Compose" && plain !== path && !/^(UiMedia)/.test(path))
    return { verdict: "same-as", where: plain, note: "the same function under its compiled name" };
  if (argument !== undefined) {
    const found = argumentOf(lower, type, argument);
    if (found) return found;
  }
  if (call === "init") {
    const found = labels.map((label) => {
      const effect = argumentOf(lower, type, label, true);
      return [label, SILENT.test(label) && !effect ? null : effect];
    });
    const missing = found.filter(([, value]) => value === undefined).map(([label]) => label);
    const where = [...new Set(found.map(([, value]) => value?.verdict === "converted" && value.where).filter(Boolean))].join("; ");
    if (where && !missing.length) return { verdict: "converted", where };
    const binding = bindingFor(lower, type);
    if (binding)
      return {
        verdict: missing.length ? "needs-control" : "converted",
        where: `control ${binding.kind}`,
        note: missing.length ? `the control table does not read ${missing.join(", ")}` + (where ? `; read: ${where}` : "") : "",
      };
  }
  // A class that a look draws is converted, before the rules of what still waits for one.
  const bound = bindingFor(lower, type);
  if (bound && isDrawn(bound) && argument === undefined && !call) return { verdict: "converted", where: "control " + bound.kind };
  const rule = listed[platform]?.find(({ test }) => test.some((glob) => glob.test(path)));
  if (rule) return { verdict: rule.verdict, where: rule.where ?? "", note: rule.note ?? "" };
  if (argument !== undefined) {
    const found = argumentOf(lower, type, argument, true);
    if (found) return found;
  }
  const binding = bindingFor(lower, type);
  if (binding && !isDrawn(binding)) return { verdict: "needs-control", where: "control " + binding.kind, note: `the ${binding.look} look has no description of it` };
  if (binding && argument === undefined && !call) return { verdict: "converted", where: "control " + binding.kind };
  if (binding) return { verdict: "needs-control", where: "control " + binding.kind, note: `the control table does not read ${argument ?? call}` };
}

export function verdicts(rows, proven = provenInputs()) {
  return rows.map(([platform, path, before]) => {
    const proof = proven.get(`${platform}\t${path}`);
    if (proof?.where) return [platform, path, { verdict: "converted", where: proof.where, note: "" }];
    const found = verdictOf(platform, path);
    const waits = found?.verdict === "needs-control" || (before === "needs-control" && (!found || found.verdict === "converted"));
    if (!waits) return [platform, path, found];
    const note = proof?.reason ?? (found?.verdict === "converted" ? "a table names it, but no case proves the conversion" : found?.note);
    return [platform, path, { verdict: "needs-control", where: found?.where ?? "", note }];
  });
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const [, , list, out] = process.argv;
  const rows = readFileSync(list, "utf8").trimEnd().split("\n").map((line) => line.split("\t"));
  const found = verdicts(rows);
  const open = found.filter(([, , verdict]) => !verdict);
  for (const [platform, path] of open) console.error(`no verdict: ${platform} ${path}`);
  const lines = found.map(([platform, path, v]) => [platform, path, v?.verdict ?? "", v?.where ?? "", v?.note ?? ""].join("\t"));
  writeFileSync(out, lines.join("\n") + "\n");
  const counts = {};
  for (const [, , v] of found) counts[v?.verdict ?? "none"] = (counts[v?.verdict ?? "none"] ?? 0) + 1;
  console.log(JSON.stringify(counts));
  if (open.length) process.exitCode = 1;
}
