// The words that Flutter's own controls write in each language, from the translation files and
// the date symbols of its SDK (BSD-3-Clause), as rules/input/flutter-words.v1.json. What only a
// screen reader says is left out: it is in no picture.
//
//   node scripts/platforms/flutter-words.mjs <the folder of the SDK> [--write]
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

export const TABLE = fileURLToPath(new URL("../../rules/input/flutter-words.v1.json", import.meta.url));
const SOURCE = "packages/flutter_localizations/lib/src/l10n";
const DATES = "generated_date_localizations.dart";
// Each names what it holds at its end or its start.
const SPOKEN = [
  /Hint$/,
  /Announcement$/,
  /Semantic/i,
  /^(alertDialog|bottomSheet|clearButton|currentDate|dialog|drawer|menuBarMenu|menuDismiss|modalBarrierDismiss|popupMenu|scrim|selectedDate|signedIn|tab)Label$/,
  /^(show|hide)AccountsLabel$/,
  /^(reorderItem|remainingTextFieldCharacterCount)/,
  /^radioButton/,
  /^(dateSeparator|unspecifiedDate|scriptCategory)$/,
];
const isSeen = (label) => !label.startsWith("@") && !SPOKEN.some((one) => one.test(label));
const byName = ([a], [b]) => (a < b ? -1 : 1);

/** The texts of a list of Dart, such as `['S', 'M']`. */
const textsOf = (list) =>
  [...list.matchAll(/'((?:[^'\\]|\\.)*)'/g)].map(([, text]) =>
    text.replace(/\\u\{?([0-9a-fA-F]+)\}?/g, (_, code) => String.fromCodePoint(Number.parseInt(code, 16))).replace(/\\(.)/g, "$1"),
  );

/** How each language writes the parts of a date: the letters of the weekdays from Sunday on, the
 * months in a date and by themselves, the digit zero, and what stands around the number of a day
 * and a year (`{}`, or `{2}` with two digits). */
function datesIn(text) {
  const symbols = text.matchAll(/^ {2}'(\w+)': intl\.DateSymbols\(([\s\S]*?)^ {2}\),/gm);
  const patterns = Object.fromEntries([...text.matchAll(/^ {2}'(\w+)': <String, String>\{([\s\S]*?)^ {2}\},/gm)].map(([, language, body]) => [language, body]));
  // `d일` as `{}일`, `y 'г'.` as `{} г.` and `dd` as `{2}`, and only where there is more than the number.
  const around = (language, field) => {
    const [, inner] = new RegExp(`^ {4}'${field}': (.+),$`, "m").exec(patterns[language] ?? "") ?? [];
    const pattern = inner && textsOf(inner.replace(/^"(.*)"$/, (_, one) => `'${one.replaceAll("'", "\\'")}'`))[0];
    return pattern && pattern !== field ? pattern.replace(new RegExp(`${field}+`), (all) => (all.length > 1 ? "{2}" : "{}")).replaceAll("'", "") : undefined;
  };
  return Object.fromEntries(
    [...symbols].map(([, language, body]) => {
      const listOf = (name) => textsOf(new RegExp(`\\b${name}: const <String>\\[([\\s\\S]*?)\\]`).exec(body)[1]);
      const [weekdays, months, alone] = ["NARROWWEEKDAYS", "MONTHS", "STANDALONEMONTHS"].map(listOf);
      const zero = /\bZERODIGIT: '(.+?)'/.exec(body)?.[1];
      const facts = { weekdays, months, monthsAlone: alone.join() === months.join() ? undefined : alone, zero: zero && textsOf(`'${zero}'`)[0], day: around(language, "d"), year: around(language, "y") };
      return [language, Object.fromEntries(Object.entries(facts).filter(([, value]) => value !== undefined))];
    }),
  );
}

/** The words of every language: by the library that has them, and then by the name of the label. */
export function wordsIn(files) {
  const languages = {};
  for (const [name, text] of files) {
    const [, library, language] = /^(material|cupertino|widgets)_(\w+)\.arb$/.exec(name) ?? [];
    if (!library) continue;
    const seen = Object.entries(JSON.parse(text)).filter(([label]) => isSeen(label));
    if (seen.length) (languages[language] ??= {})[library] = Object.fromEntries(seen.sort(byName));
  }
  const dates = datesIn(files.find(([name]) => name === DATES)[1]);
  for (const [language, facts] of Object.entries(dates)) if (languages[language]) languages[language].dates = facts;
  return Object.fromEntries(Object.entries(languages).sort(byName));
}

// A word that goes with a count: a language says which forms it has.
const COUNTED = /(Zero|One|Two|Few|Many|Other)$/;
const LIBRARIES = ["cupertino", "material", "widgets"];
/** The same without the words that a region shares with its language, and a language with English. */
export function sparse(languages) {
  const all = (name) => {
    const [language] = name.split("_");
    const base = name === "en" ? {} : all(language === name ? "en" : language);
    return Object.fromEntries(LIBRARIES.map((library) => [library, { ...base[library], ...languages[name]?.[library] }]));
  };
  const differing = (name, { dates, ...libraries }) => {
    if (name === "en") return { ...libraries, dates };
    const [language] = name.split("_");
    const base = all(language === name ? "en" : language);
    const own = Object.entries(libraries)
      .map(([library, words]) => [library, Object.fromEntries(Object.entries(words).filter(([label, word]) => COUNTED.test(label) || base[library][label] !== word))])
      .filter(([, words]) => Object.keys(words).length);
    return { ...Object.fromEntries(own), ...(dates ? { dates } : {}) };
  };
  return Object.fromEntries(Object.entries(languages).map(([name, words]) => [name, differing(name, words)]));
}

// The usual localizations of an app, which have English words of their own.
const USUAL = { material: "material/material_localizations.dart", cupertino: "cupertino/localizations.dart", widgets: "widgets/localizations.dart" };

/** The words of a `Default…Localizations` that a picture can show and that differ from those of English in the package. */
export function differingDefaults(library, text, english) {
  const [, body] = new RegExp(`^class Default\\w+Localizations implements ([\\s\\S]*?)^\\}`, "m").exec(text) ?? [];
  const words = [...(body ?? "").matchAll(/String get (\w+) =>\s*('(?:[^'\\]|\\.)*');/g)].map(([, label, word]) => [label, textsOf(word)[0]]);
  if (!words.length) throw new Error(`No words of the usual localizations of ${library}`);
  return words.filter(([label, word]) => isSeen(label) && english[label] !== word).map(([label]) => `${library}.${label}`);
}

function tableFrom(sdk) {
  const folder = join(sdk, SOURCE);
  const files = readdirSync(folder)
    .filter((name) => name.endsWith(".arb") || name === DATES)
    .sort()
    .map((name) => [name, readFileSync(join(folder, name), "utf8")]);
  const digest = createHash("sha256");
  for (const [name, text] of files) digest.update(`${name}\n${text}`);
  const { frameworkRevision, flutterVersion } = JSON.parse(readFileSync(join(sdk, "bin/cache/flutter.version.json"), "utf8"));
  const languages = sparse(wordsIn(files));
  const differing = Object.entries(USUAL).flatMap(([library, name]) => differingDefaults(library, readFileSync(join(sdk, "packages/flutter/lib/src", name), "utf8"), languages.en[library]));
  if (differing.length) throw new Error(`The usual localizations have other words than the table: ${differing.join(", ")}`);
  return {
    schemaVersion: 1,
    description:
      "The words that Flutter's own controls write, by language and by the library that has them (`material`, `cupertino`, `widgets`), and how it writes the parts of a date (`dates`): the letters of the weekdays from Sunday on, the months in a date and by themselves, the digit zero, and what stands around the number of a day and a year. A region has only the words that differ from those of its language, and a language only those that differ from English. Written by scripts/platforms/flutter-words.mjs.",
    source: {
      url: `https://github.com/flutter/flutter/tree/${frameworkRevision}/${SOURCE}`,
      version: flutterVersion,
      license: "BSD-3-Clause",
      files: files.length,
      sha256: digest.digest("hex"),
    },
    languages,
  };
}

/** One language to a line, so that a change of the SDK reads as a change of languages. */
function written({ languages, ...head }) {
  const lines = Object.entries(languages).map(([name, words]) => `    ${JSON.stringify(name)}: ${JSON.stringify(words)}`);
  return `${JSON.stringify(head, null, 2).slice(0, -2)},\n  "languages": {\n${lines.join(",\n")}\n  }\n}\n`;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [sdk, mode] = process.argv.slice(2);
  const text = written(tableFrom(sdk));
  if (mode === "--write") writeFileSync(TABLE, text);
  else if (readFileSync(TABLE, "utf8") !== text) {
    console.error("rules/input/flutter-words.v1.json is not what the SDK says: run with --write");
    process.exitCode = 1;
  }
}
