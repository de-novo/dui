// The words that a platform's own controls write in the language of the app, such as the buttons
// of a date dialog. `words` of rules/input/content says which widgets name the language and which
// word goes into which slot; rules/input/flutter-words.v1.json has the words of every language.
// Without a language the words are the platform's usual ones, and the screen says so.
import { readFileSync } from "node:fs";
import { weekStartOf } from "./calendar-weeks.mjs";

const { languages } = JSON.parse(readFileSync(new URL("../../rules/input/flutter-words.v1.json", import.meta.url), "utf8"));
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const USUAL = "en";

/** The parts of a locale, written as `zh_Hant_TW` or `zh-TW`, or as the object of the platform. */
function localeParts(value) {
  const given = isNode(value) ? value.arguments : undefined;
  if (given) return isText(given.languageCode) ? { language: given.languageCode, script: given.scriptCode ?? undefined, region: given.countryCode ?? undefined } : undefined;
  const [, language, script, region] = /^([A-Za-z]{2,3})(?:[-_]([A-Za-z]{4}))?(?:[-_]([A-Za-z]{2}|\d{3}))?$/.exec(isText(value) ? value : "") ?? [];
  return language && { language: language.toLowerCase(), script, region: region?.toUpperCase() };
}
const nameOf = ({ language, script, region }) => [language, script, region].filter(Boolean).join("_");

/** The one of the locales that an app supports which Flutter takes for the one it is given: the
 * nearest one, or else the first.
 * https://api.flutter.dev/flutter/widgets/basicLocaleListResolution.html */
function resolved(wanted, supported) {
  const same = (...names) => supported.find((one) => names.every((name) => one[name] === wanted[name]));
  return (
    same("language", "script", "region") ?? (wanted.script && same("language", "script")) ?? (wanted.region && same("language", "region")) ?? same("language") ?? supported[0]
  );
}

// Traditional Chinese has its words under the region that they were written for.
const ALIASES = { zh_Hant: "zh_TW", zh_Hant_TW: "zh_TW", zh_Hant_HK: "zh_HK" };

/** The names under which the table has a locale, the nearest one first. */
function namesOf(locale) {
  const parts = localeParts(locale) ?? { language: USUAL };
  const { language, script, region } = parts;
  const names = [parts, { language, region }, { language, script }].map((one) => ALIASES[nameOf(one)] ?? nameOf(one));
  return [...new Set([...names, language])].filter((name) => own(languages, name));
}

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
  const { language, region } = localeParts(locale) ?? {};
  return own(zeros, nameOf({ language, region })) ?? own(zeros, language);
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
  const wanted = localeParts(own(args, names.locale));
  const supported = names.supported && [own(args, names.supported) ?? names.usual].flat().map(localeParts);
  if (wanted && (!supported || supported.every(Boolean))) {
    take(names.locale);
    here.locale = nameOf(supported ? resolved(wanted, supported) : wanted);
  }
  if (supported?.every(Boolean)) take(names.supported);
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
  const isTranslated = locale !== undefined && (isGlobal || localeParts(locale).language !== USUAL);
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

const longest = (texts) => texts.reduce((most, text) => (text.length > most.length ? text : most), "");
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
    const format = own(CLOCKS, lastName(say(rule.clock))) ?? say(rule.clock);
    found.is24Hour = format.startsWith("H");
    found.words.clock = { separator: /[.h](?=[ ']*mm)/.exec(format)?.[0] ?? ":", isPeriodFirst: format.startsWith("a") };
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
    found.words.timer.widest = Object.fromEntries(columns.map(([column, label]) => [column, longest(formsOf(label, named, words))]));
  }
  return found;
}

// The formats of a time as the code of an app names them: members of `TimeOfDayFormat`.
const CLOCKS = { HH_colon_mm: "HH:mm", HH_dot_mm: "HH.mm", H_colon_mm: "H:mm", h_colon_mm_space_a: "h:mm a", a_space_h_colon_mm: "a h:mm", frenchCanadian: "HH 'h' mm" };

const lastName = (value) => (isText(value) ? value.split(".").at(-1) : value);

/** The word of a rule: of one label, or of the one that another argument chooses (`by`, `of`).
 * A label without a library is one of the `library` around it. `with` names the arguments whose
 * values stand in the word. */
function chosenWord({ word, by, of = {}, upper = [], with: values = [] }, args, { say, library }) {
  const sort = lastName(own(args, by));
  const label = word ?? own(of, sort);
  if (!label || !values.every((name) => isText(own(args, name)))) return;
  const text = say(label.includes(".") ? label : `${library}.${label}`, args);
  return upper.includes(sort) ? text.toUpperCase() : text;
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
    if ([name, ...(rule.unless ?? [])].some((one) => own(args, one) !== undefined && own(args, one) !== null)) continue;
    const text = chosenWord(rule, args, { say, library });
    if (text !== undefined) args[name] = text;
  }
  return { ...node, arguments: args };
}

/** The words of the platform in the slots of a control that the app left empty. The look has the
 * usual ones, so only those of a known language are written. */
export function withWords(slots, control, speaker, { slots: rules = {} } = {}) {
  const names = [`${control.look}/${control.kind}`, `${control.look}/${control.kind}:${control.variant}`];
  const output = { ...slots };
  for (const [slot, label] of Object.entries(Object.assign({}, ...names.map((name) => own(rules, name))))) {
    if (output[slot]?.length || label === null) continue;
    if (speaker.isKnown(label)) output[slot] = [speaker.say(label)];
    else speaker.say(label);
  }
  return output;
}
