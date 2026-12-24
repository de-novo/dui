// Says for every motion input of the platforms how it reaches the model: from the table the
// converter reads (rules/input/motion.v1.json) where that has a rule for the name, and from
// rules/input/motion-inputs.v1.json for the rest.
// Usage: motion-verdicts.mjs LIST.tsv OUT.tsv, where each line of LIST is
// `platform<TAB>path…` and of OUT `platform path verdict where note`.
// The verdicts are `converted`, `same-as`, `needs-context`, `open` and `not-visual`.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { motionTable, own, ruleOf } from "../../adapters/native-map/motion-table.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const { gaps } = read("rules/input/motion.v1.json");
const { reasons, platforms } = read("rules/input/motion-inputs.v1.json");

const WHERE = {
  curves: "`easing`",
  timings: "`timing`",
  constants: "a number of `timing`",
  transitions: "`presence` animation",
  widgets: "the animations of the widget",
  effects: "tracks of the animation",
  shared: "`geometry` with `matched`",
  paths: "the `path` of `geometry`",
  simulations: "the keyframes of `transform`",
  behaviors: "the keyframes of `transform`",
};

const pattern = (glob) => new RegExp("^" + glob.split("*").map((part) => part.replace(/[.\\+?^${}()|[\]]/g, "\\$&")).join(".*") + "$");
const listed = Object.fromEntries(
  Object.entries(platforms).map(([platform, rules]) => [platform, rules.map(({ inputs, ...rule }) => ({ ...rule, tests: inputs.map(pattern) }))]),
);

/** A path without the parts that name no input of their own: argument labels, and in Kotlin
 * the compiled forms of one function. */
function plainPath(platform, path) {
  if (platform === "Compose") return path.replace(/\$default$/, "").replace(/-[\w-]{7}$/, "");
  return path.replace(/\(.*\)$/, "");
}

/** What the table says about the last names of a path, such as `UnitCurve.easeIn`. */
function tableVerdict(platform, path) {
  const parts = plainPath(platform, path).split(".");
  const names = [parts.slice(-3), parts.slice(-2), parts.slice(-1)].map((last) => last.join("."));
  for (const name of names)
    for (const group of Object.keys(WHERE)) {
      const table = motionTable(platform)[group];
      if (!table || own(table, name) === undefined) continue;
      const rule = ruleOf(platform, group, name);
      if (typeof rule?.open === "string") return { verdict: "open", where: "", note: gaps[rule.open] };
      return { verdict: "converted", where: WHERE[group], note: "" };
    }
}

function listedVerdict(platform, path) {
  const rule = listed[platform]?.find(({ tests }) => tests.some((test) => test.test(path)));
  if (rule) return { verdict: rule.verdict, where: rule.where ?? "", note: reasons[rule.note] ?? gaps[rule.note] ?? rule.note ?? "" };
}

export function verdictOf(platform, path) {
  const plain = plainPath(platform, path);
  if (platform === "Compose" && plain !== path) return { verdict: "same-as", where: plain, note: "the same function under its compiled name" };
  return listedVerdict(platform, path) ?? tableVerdict(platform, path);
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const [, , list, out] = process.argv;
  const rows = readFileSync(list, "utf8").trimEnd().split("\n").map((line) => line.split("\t"));
  const known = new Set(rows.map(([platform, path]) => platform + path));
  const counts = {};
  const lines = rows.map(([platform, path]) => {
    const found = verdictOf(platform, path);
    if (!found) console.error(`no verdict: ${platform} ${path}`);
    const { verdict = "none", where = "", note = "" } = found ?? {};
    if (verdict === "same-as" && !where.includes(" ") && !known.has(platform + where) && platform !== "Compose") console.error(`no such row: ${platform} ${where}`);
    (counts[platform] ??= {})[verdict] = (counts[platform][verdict] ?? 0) + 1;
    return [platform, path, verdict, where, note].join("\t");
  });
  writeFileSync(out, lines.join("\n") + "\n");
  console.table(counts);
  if (lines.some((line) => line.split("\t")[2] === "none")) process.exitCode = 1;
}
