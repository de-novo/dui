// The words that a platform's own controls write in the language of the app, such as the buttons
// of a date dialog. `words` of rules/input/content says which widgets name the language and which
// word goes into which slot; rules/input/flutter-words.v1.json has the words of every language.
// Without a language the words are the platform's usual ones, and the screen says so.
import { readFileSync } from "node:fs";
import { prepareValue } from "./prepare-value.mjs";
import { weekStartOf } from "./calendar-interop.mts";

const { languages } = JSON.parse(readFileSync(new URL("../../rules/input/flutter-words.v1.json", import.meta.url), "utf8"));
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const USUAL = "en";

// Resolve once per locale string. Keep the ICU services and dictionary on the host.
const cache = new Map();
function localeNames(locale) {
  if (cache.has(locale)) return cache.get(locale);
  const result = prepareValue("localeNames", locale);
  if (isText(locale) && cache.size < 256) cache.set(locale, result);
  return result;
}
const namesOf = (locale) => localeNames(locale).names.filter((name) => own(languages, name));

/** How a language writes the parts of a date. One whose dates the package does not have gets those
 * of English. */
const datesIn = (locale) => namesOf(locale).map((name) => languages[name].dates).find(Boolean);
const datesFor = (locale) => datesIn(locale) ?? languages[USUAL].dates;

// The numbering systems of Unicode by their digit zero.
const DIGITS = { "٠": "arab", "۰": "arabext", "০": "beng", "०": "deva", "၀": "mymr" };
/** The language as `Intl` takes it: Flutter counts in the Gregorian calendar everywhere, and its
 * table says which digits a language has. */
const tagOf = (locale) => `${locale.replaceAll("_", "-")}-u-ca-gregory-nu-${DIGITS[datesFor(locale).zero] ?? "latn"}`;

/** The first digit of the numbers of a language, when it is not that of Latin: `zeros` by locale.
 * It can differ from that of the dates, as in Arabic outside Egypt. */
function zeroOf(locale, zeros) {
  if (locale === undefined) return;
  const { language, regional } = localeNames(locale);
  return own(zeros, regional) ?? own(zeros, language);
}

const languageHas = (name, label) => {
  const [library, word] = label.split(".");
  return own(languages[name][library], word) !== undefined;
};

function wordIn(locale, label) {
  const [library, name] = label.split(".");
  if (!own(languages[USUAL][library], name)) return;
  return [...namesOf(locale), USUAL].map((language) => own(languages[language][library], name)).find(isText);
}

const isWords = ({ type }) => type.endsWith("Localizations");
const libraryOf = ({ type }, libraries) => libraries.find((library) => type.toLowerCase().includes(library));

/** The words that the app's own localizations have, by library and label. */
function ownWords(delegates, libraries) {
  const words = {};
  for (const one of delegates) for (const [name, word] of Object.entries(one.arguments ?? {})) words[`${libraryOf(one, libraries)}.${name}`] = word;
  return words;
}

/** The widget without the arguments that name the language of what is in it, which its
 * `environment` has instead. An argument that names no language stays. */
export function withLanguage(node, outer = {}, { holders = {}, libraries = [] } = {}) {
  const names = own(holders, node.type);
  if (!names) return node;
  const args = { ...node.arguments };
  const here = {};
  const take = (name) => {
    const value = own(args, name);
    if (value !== undefined && value !== null) delete args[name];
    return value ?? undefined;
  };
  const supported = names.supported && [own(args, names.supported) ?? names.usual].flat();
  const selection = prepareValue("language", { wanted: own(args, names.locale), supported });
  if (selection?.locale !== undefined) {
    take(names.locale);
    here.locale = selection.locale;
  }
  if (supported && selection?.valid) take(names.supported);
  const delegates = [own(args, names.delegates) ?? []].flat();
  const given = delegates.filter((one) => isNode(one) && isWords(one) && libraryOf(one, libraries));
  if (given.length) here.words = { ...outer.words, ...ownWords(given, libraries) };
  // The delegates of the package flutter_localizations have the words of the table.
  if (delegates.some((one) => isText(one) && one.includes("Global"))) here.isGlobal = true;
  if (delegates.length && delegates.every((one) => given.includes(one) || isText(one))) take(names.delegates);
  return Object.keys(here).length || Object.keys(args).length !== Object.keys(node.arguments ?? {}).length ? { ...node, arguments: args, environment: { ...node.environment, ...here } } : node;
}

const filled = (text, values) => text.replaceAll(/\$(\w+)/g, (all, name) => own(values, name) ?? all);

/** Who writes the words at a place: `say` gives the word of a label, `isKnown` whether the app
 * names the language there or the word itself. What it says is noted in `screen`. */
export function speakerAt({ locale, words, isGlobal, targetPlatform } = {}, screen = {}, rules = {}) {
  // The usual delegates have English words of their own; those of the package have every language.
  const isTranslated = locale !== undefined && (isGlobal || localeNames(locale).language !== USUAL);
  const note = () => {
    if (screen.language?.source !== "default") screen.language = locale ? { language: locale.replaceAll("_", "-"), source: "state" } : { language: USUAL, source: "default" };
  };
  const say = (label, values = {}) => {
    const word = own(words, label) ?? wordIn(locale, label);
    if (word !== own(words, label)) note();
    return word === undefined ? "" : filled(word, values);
  };
  const isKnown = (label) => locale !== undefined || own(words, label) !== undefined;
  return { say, isKnown, targetPlatform, dates: (names) => datesOf(own(rules.dates, names.join("/")), { locale, isTranslated, words, say, isKnown, zeros: rules.digits?.zero }), complete: (node, library) => completed(node, rules.arguments, { say, library }) };
}

const COUNTS = { zero: "Zero", one: "One", two: "Two", few: "Few", many: "Many", other: "Other" };

/** The form of a word that goes with a count in the language, such as `hours` for 2. */
function counted(label, locale, { words, say }) {
  const rules = new Intl.PluralRules((locale ?? USUAL).replaceAll("_", "-"));
  return (count) => {
    if (isText(own(words, label))) return words[label];
    const form = `${label}${COUNTS[rules.select(count)]}`;
    return say(namesOf(locale).some((name) => languageHas(name, form)) ? form : `${label}Other`);
  };
}

/** All forms of a word that goes with a count: those of the app (`timerPickerHourLabels`), or of its language. */
const formsOf = (label, locale, words) =>
  own(words, `${label}s`) ??
  Object.values(COUNTS)
    .map((form) => `${label}${form}`)
    .filter((form) => namesOf(locale).some((name) => languageHas(name, form)))
    .map((form) => wordIn(locale, form));

/** What the language of the app says about the dates of a control. */
function datesOf(rule, { locale: named, isTranslated, words = {}, say, isKnown, zeros }) {
  if (!rule) return {};
  const locale = named && !datesIn(named) ? USUAL : named;
  const found = { words: { isTranslated } };
  if (locale) found.locale = tagOf(locale);
  const start = own(words, "material.firstDayOfWeekIndex");
  if (rule.weeks && (locale || start !== undefined)) found.weekStart = (start ?? weekStartOf(locale.replaceAll("_", "-"))) + 1;
  const letters = own(words, "material.narrowWeekdays") ?? (locale && datesFor(locale).weekdays);
  if (rule.weeks && letters) found.words.weekdays = letters;
  if (rule.clock && isKnown(rule.clock)) {
    const { is24Hour, clock } = prepareValue("clockFormat", say(rule.clock));
    found.is24Hour = is24Hour;
    found.words.clock = clock;
  }
  if (rule.wheels && isTranslated) found.words.wheels = datesFor(locale);
  if (rule.weeks && isTranslated) found.words.dates = datesFor(locale);
  const zero = isTranslated && zeroOf(named, zeros);
  if (zero && (rule.weeks || rule.clock)) found.words.zero = zero;
  if (rule.periods) found.words.periods = rule.periods.map((label) => say(label));
  if (rule.unset) found.words.unset = Object.fromEntries(Object.entries(rule.unset).map(([name, labels]) => [name, labels.map((label) => say(label))]));
  if (rule.errors) found.words.errors = Object.fromEntries(Object.entries(rule.errors).map(([name, label]) => [name, () => say(label)]));
  if (rule.today) found.words.today = say(rule.today);
  if (rule.timer) {
    const columns = Object.entries(rule.timer);
    found.words.timer = Object.fromEntries(columns.map(([column, label]) => [column, counted(label, named, { words, say })]));
    found.words.timer.widest = Object.fromEntries(columns.map(([column, label]) => [column, [...new Set(formsOf(label, named, words))].join("\n")]));
  }
  return found;
}

/** The widget with the words that its class writes for the arguments that the app left out. */
function completed(node, rules = {}, { say, library }) {
  const found = own(rules, node?.type);
  if (!found) return node;
  const args = { ...node.arguments };
  for (const [name, rule] of Object.entries(found)) {
    // An object of the app that has the words of the widget.
    if (rule.inside) {
      if (isNode(args[name])) args[name] = completed(args[name], rules, { say, library: rule.inside });
      continue;
    }
    const keys = [rule.by, ...(rule.unless ?? []), ...(rule.with ?? [])];
    const observed = Object.fromEntries(keys.map((key) => [key, own(args, key)]));
    const plan = prepareValue("word", { rule, args: observed, current: args[name], library });
    if (!plan) continue;
    const text = say(plan.label, args);
    args[name] = plan.upper ? text.toUpperCase() : text;
  }
  return { ...node, arguments: args };
}

/** The words of the platform in the slots of a control that the app left empty. The look has the
 * usual ones, so only those of a known language are written. */
export function withWords(slots, control, speaker, { slots: rules = {} } = {}) {
  const names = [`${control.look}/${control.kind}`, `${control.look}/${control.kind}:${control.variant}`];
  const output = { ...slots };
  const filled = Object.keys(slots).filter((name) => slots[name]?.length);
  const plan = prepareValue("wordSlots", { usual: own(rules, names[0]), variant: own(rules, names[1]), filled });
  for (const [slot, label] of Object.entries(plan)) {
    if (speaker.isKnown(label)) output[slot] = [speaker.say(label)];
    else speaker.say(label);
  }
  return output;
}
