// The fifteen text styles that a `Typography` of Flutter chooses for the whole theme, by its
// generation and by the script of the app's language. The app may replace each of them, and its
// colors by the brightness of the theme.
//
// Facts: the Flutter framework (BSD-3-Clause),
// https://api.flutter.dev/flutter/material/Typography-class.html
import typography from "../../rules/input/flutter-typography.v1.json" with { type: "json" };
import { plainFields } from "./fact-fields.mjs";
import { Missing } from "./missing-fact.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const USUAL = "Typography.material2021";

/** `englishLike`, `dense` or `tall`, by the language alone (`ko` of `ko_KR`). */
function scriptOf(locale) {
  const language = String(locale).split(/[-_]/)[0].toLowerCase();
  return Object.entries(typography.scripts).find(([, languages]) => languages.includes(language))?.[0] ?? "englishLike";
}

const LENGTHS = ["fontSize", "letterSpacing", "wordSpacing"];
const isWrapped = (value) => value !== null && typeof value === "object" && Object.hasOwn(value, "value");

/** The fields of a style as the native registry reads them: each with its value, a length with its unit. */
function asFields(style) {
  return Object.fromEntries(
    Object.entries(style).map(([field, value]) => {
      if (isWrapped(value)) return [field, value];
      return [field, LENGTHS.includes(field) ? { value, unit: "dp" } : { value }];
    }),
  );
}

/** One style of the table. Where it says how high a line is, the spare height is halved. */
function usualOf(row) {
  const said = typography.fields.map((field, at) => [field, row[at]]).filter(([, number]) => number !== null);
  const style = Object.fromEntries(said);
  return style.height ? { ...style, leadingDistribution: "even" } : style;
}

export const flutterTypographyRules = {
  typography({ rule, read, around, like }) {
    const { type, ...given } = plainFields(read.at(-1).value) ?? {};
    const generation = own(typography.styles, type ?? USUAL);
    if (!generation) throw new Missing(`${type} is not a typography of Flutter`);
    const replaced = (name) => plainFields(own(given, name)) ?? {};
    const isSame = !generation.dense && !["englishLike", "dense", "tall"].some((name) => own(given, name));
    const script = isSame ? "englishLike" : scriptOf(around(rule.locale, "the language of the app"));
    const hasColors = ["black", "white"].some((name) => own(given, name));
    const isDark = () => lastName(around(rule.brightness, "whether the theme is light or dark")) === "dark";
    const colors = hasColors ? replaced(isDark() ? "white" : "black") : {};
    const styles = generation[script] ?? generation.englishLike;
    return {
      gives: Object.entries(styles).map(([name, row]) =>
        like(rule.gives, asFields({ ...usualOf(row), ...colors[name], ...replaced(script)[name] }), { on: name }),
      ),
    };
  },
};
