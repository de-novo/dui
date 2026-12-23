// Facts of Unicode CLDR 47 that the platforms follow and JavaScript no longer tells: ECMA-402 dropped
// the days a first week needs, and V8 writes a plain space where CLDR has a narrow one. With them a
// date converts the same in every version of Node.js.
// https://github.com/unicode-org/cldr/tree/release-47/common

/** The regions whose first week of the year has at least four of its days; everywhere else one day is
 * enough (`supplemental/supplementalData.xml`, `weekData/minDays`). */
const FOUR_DAY_WEEKS = new Set(
  "AD AT AX BE BG CH CZ DE DK EE ES FI FJ FO FR GB GF GG GI GP GR HU IE IM IS IT JE LI LT LU MC MQ NL NO PL PT RE RU SE SJ SK SM VA".split(
    " ",
  ),
);

/** The languages with a narrow no-break space between the time and AM or PM (`main/*.xml`,
 * `timeFormatLength[type=short]`). */
const NARROW_PERIOD = new Set(
  (
    "af agq ak asa ast az bas be bem bez blo br bs ca ceb cgg cs csw cv cy da dav de dje dsb dua dyo " +
    "ebu el en es et eu ewo fi fil fo fr fy ga gaa gl guz ha haw hr hsb hu ia id is it jmc jv kab " +
    "kam kde kea kgp ki kk kln ksb ksf ksh kxv ky lag lb lg lkt ln lt lu luo luy lv mas mer mg mgh " +
    "mi mk mn ms mt mua naq nb nd nds nmg nn no nso nus nyn oc om os pcm pl prg pt qu rm rn ro rof " +
    "ru rw rwk sah saq sbp se sk sl smn sn so sq sr st su sv sw teo tg tk tn to tok tr tt twq tzm uk " +
    "uz vi vun wae wo xh xog yav yo yrl za zu"
  ).split(" "),
);

/** The days of a year that its first week has at least, in the region of `locale`. */
export const minimalDaysOf = (locale) =>
  FOUR_DAY_WEEKS.has(new Intl.Locale(locale).maximize().region) ? 4 : 1;

/** The parts `Intl.DateTimeFormat` gives, with the space beside AM or PM as CLDR writes it. */
export function periodSpaces(parts, locale) {
  if (!NARROW_PERIOD.has(new Intl.Locale(locale).language)) return parts;
  const isSpace = (part) => part?.type === "literal" && part.value.trim() === "";
  const isPeriod = (part) => part?.type === "dayPeriod";
  const isBeside = (index) =>
    isPeriod(parts[index + 1]) || (isPeriod(parts[index - 1]) && !isSpace(parts[index - 2]));
  return parts.map((part, index) =>
    isSpace(part) && isBeside(index) ? { ...part, value: "\u202f" } : part,
  );
}
