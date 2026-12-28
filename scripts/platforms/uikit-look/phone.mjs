// The cases of the UIKit host as an iPhone answers them (uikit-phone.mjs), and those of Mac
// Catalyst (uikit-controls.mjs) for the rest: a case that the runtime of the iPhone cannot draw,
// and the window of a Mac that is not the active one. Every device has its own values for the colors
// of the system, so a case of the Mac takes those of the iPhone.
import { over, round } from "../../../target/look-tools/look-facts.cjs";

const always = () => true;
/// The cases that stay those of Mac Catalyst, by the reason.
const OF_MAC = {
  "glass, which the bare runtime of an iPhone leaves out of its pictures": {
    button: ({ variant }) => ["glass", "prominent-glass", "touch"].includes(variant),
    "find-bar": always,
    "navigation-bar": always,
    "page-indicator": ({ variant }) => variant === "prominent",
    "search-field": always,
    "tab-bar": always,
    toolbar: always,
  },
  "layers that turn in space, which do not draw themselves": {
    "date-picker": ({ variant }) => variant === "wheels",
    "picker-wheel": always,
  },
  "a control of a wide window, which an iPhone shows in another form": {
    "split-view": always,
    "tab-sidebar": always,
    table: always,
  },
};
/// Why the look takes a case from Mac Catalyst, or nothing when the iPhone answers for it.
export const reasonOfMac = (one) => Object.keys(OF_MAC).find((reason) => OF_MAC[reason][one.kind]?.(one));

/// The knobs of glass that the same runtime leaves out, by the probe that reads them: their place is
/// the Mac's, and their color that of the control on the page of a started iPhone (`stands` in
/// ios-knob-places.mjs), where it is there.
const KNOBS = { slider: ["thumb"], switch: ["knob"], "segmented-control": ["selected"] };
const WITH_KNOBS = ["list.inset-grouped.form", "list.inset-grouped.form-fields", "list.inset-grouped.form-fields-plain"];
/// The weight of the chosen title on the page of a started iPhone. The ink of the bare runtime lies
/// halfway between two weights there; in the picture `knob-segments` 4 pixels differ with the lighter
/// one and 71 with the heavier.
const CHOSEN_TITLE = "medium";
/// The dots of a page on a material, which the same runtime leaves out as well.
const ON_MATERIAL = ["page.prominent"];
/// Not a slider without a thumb, nor a control with images of the application in place of its knob.
const hasOwnKnob = ({ kind, numbers = {}, slots = {} }) => kind in KNOBS && !("no-thumb" in numbers) && !["thumb", "start-track", "end-track", "segment-background"].some((slot) => slot in slots);
/// Why a picture of the iPhone does not show all of a case.
export function limitOfPhone(id, one) {
  if (hasOwnKnob(one) || WITH_KNOBS.includes(id)) return "the bare runtime of an iPhone leaves out the knobs of glass";
  if (one.kind === "refresh-indicator") return "the bare runtime of an iPhone draws every bar of the ring in full, and in black or white";
  return ON_MATERIAL.includes(id) ? "the bare runtime of an iPhone leaves out the material under the dots" : undefined;
}

/// The kinds that an iPhone gives another shape than Mac Catalyst does: nothing of the Mac's says how
/// they look.
export const SHAPED_BY_PHONE = ["color-button", "alert-dialog", "refresh-indicator", "scrollbar", "text-cursor"];
const kindsIn = ({ kind, slots = {} }) => [kind, ...Object.values(slots).flat().flatMap((piece) => (isObject(piece) ? kindsIn(piece) : []))];
/// Why a picture of Mac Catalyst does not show all of a case as an iPhone does.
export function limitOfMac(id, one) {
  const other = kindsIn(one).find((kind) => SHAPED_BY_PHONE.includes(kind));
  return other && `an iPhone gives a ${other} another shape than Mac Catalyst does`;
}

const SCHEMES = ["light", "dark"];
const isObject = (value) => Boolean(value) && typeof value === "object" && !Array.isArray(value);
const same = (one, other) => JSON.stringify(one) === JSON.stringify(other);

/// What a probe of the iPhone would show in an inactive window: its own value, in the color that
/// the Mac changes there.
function dimmed(phone, active, inactive) {
  if (active === undefined || inactive === undefined || same(active, inactive)) return phone;
  if (!isObject(phone)) return inactive;
  return inactive.color === undefined || inactive.color === active.color ? phone : { ...phone, color: inactive.color };
}

function inactiveScene(scheme, phone, mac) {
  const [own, active, inactive] = [phone.scenes[scheme], mac?.scenes[scheme], mac?.scenes[`${scheme}-inactive`]];
  if (!inactive?.measured) return own;
  const probes = Object.entries(own.measured ?? {}).map(([name, value]) => [name, dimmed(value, active.measured?.[name], inactive.measured[name])]);
  return { ...own, measured: Object.fromEntries(probes) };
}

/// How much further from the letters of a picture the best font may be before the other host tells
/// the font: both idioms set a control in the same one.
const SURE = 0.05;

/// The words of an iPhone's picture in the font that the letters of the Mac's show, where the bare
/// runtime draws them too thin to tell one: their place stays that of the iPhone.
function inSurerFont(phone, mac) {
  if (!isObject(phone) || !isObject(mac) || phone.distance === undefined || mac.distance === undefined || phone.distance - mac.distance < SURE) return phone;
  const { fontSize, weight, top, bearing, distance } = mac;
  if (fontSize === phone.fontSize && weight === phone.weight) return phone;
  return { ...phone, fontSize, weight, top, bearing, distance, lineHeight: round((phone.lineHeight / phone.fontSize) * fontSize) };
}

function withSurerFonts(phone, mac) {
  const scenes = SCHEMES.map((scheme) => {
    const [own, other] = [phone.scenes[scheme], mac?.scenes[scheme]?.measured];
    if (!own?.measured || !other) return [scheme, own];
    return [scheme, { ...own, measured: Object.fromEntries(Object.entries(own.measured).map(([name, probe]) => [name, inSurerFont(probe, other[name])])) }];
  });
  return { ...phone, scenes: Object.fromEntries(scenes) };
}

/// The color of a knob on the page of a started iPhone.
const colorOn = (page, scheme, name) => page?.scenes[scheme]?.measured[name];

function withKnobs(phone, mac, page) {
  const probes = KNOBS[phone.kind];
  // A case without probes only says where its parts stand.
  if (!probes || !SCHEMES.every((scheme) => phone.scenes[scheme]?.measured && mac?.scenes[scheme]?.measured)) return phone;
  const scenes = SCHEMES.map((scheme) => {
    const { measured, ...rest } = phone.scenes[scheme];
    const knobs = probes
      .map((name) => [name, mac.scenes[scheme].measured[name]])
      .filter(([, value]) => value !== undefined)
      .map(([name, value]) => [name, { ...value, color: colorOn(page, scheme, name) ?? value.color }]);
    const title = measured.selectedWeight && { selectedWeight: { ...measured.selectedWeight, weight: CHOSEN_TITLE } };
    return [scheme, { ...rest, measured: { ...measured, ...Object.fromEntries(knobs), ...title } }];
  });
  return { ...phone, scenes: Object.fromEntries(scenes) };
}

function merged(answered, mac, page) {
  const phone = withSurerFonts(withKnobs(answered, mac, page), mac);
  const scenes = Object.fromEntries(["light", "dark"].flatMap((scheme) => [[scheme, phone.scenes[scheme]], [`${scheme}-inactive`, inactiveScene(scheme, phone, mac)]]));
  return { ...phone, scenes };
}

/// The colors of the system that the two devices give different values, each as a pair for the light
/// and the dark: as the color itself, and as it looks over the window.
function systemPairs(mac, phone) {
  const pair = (color, window) => SCHEMES.map((scheme) => (window ? over(color[scheme], window[scheme]) : color[scheme]));
  return Object.entries(mac.colors).flatMap(([name, color]) => {
    const own = phone.colors[name];
    return [
      [pair(color), pair(own)],
      [pair(color, mac.colors.systemBackground), pair(own, phone.colors.systemBackground)],
    ];
  });
}

/// The two values with the colors of the iPhone, where both hold one system color of the Mac.
function translated(light, dark, pairs) {
  if (typeof light === "string") {
    const found = pairs.find(([[one, other]]) => one === light && other === dark);
    return found ? found[1] : [light, dark];
  }
  if (!isObject(light) || !isObject(dark)) return [light, dark];
  const [first, second] = [{ ...light }, { ...dark }];
  for (const name of Object.keys(light)) if (name in dark) [first[name], second[name]] = translated(light[name], dark[name], pairs);
  return [first, second];
}

/// A case of the Mac in the system colors of the iPhone: those of its labels, and those that its
/// pictures show over the window.
function recolored(one, pairs) {
  const scenes = { ...one.scenes };
  for (const suffix of ["", "-inactive"]) {
    const [light, dark] = SCHEMES.map((scheme) => scenes[scheme + suffix]);
    if (!light?.measured || !dark?.measured) continue;
    const [first, second] = translated(light.measured, dark.measured, pairs);
    scenes[`light${suffix}`] = { ...light, measured: first };
    scenes[`dark${suffix}`] = { ...dark, measured: second };
  }
  const labels = one.parts?.labels?.map((label) => {
    if (!label.color?.dark) return label;
    const [light, dark] = translated(label.color.light, label.color.dark, pairs);
    return { ...label, color: { light, dark } };
  });
  return { ...one, scenes, ...(labels ? { parts: { ...one.parts, labels } } : {}) };
}

/// The measured document that the look is made from. `panels` holds the controls that a started
/// iPhone showed.
export function onPhone(mac, phone, panels) {
  const pages = new Map(Object.values(panels.cases).filter(({ stands }) => stands).map((one) => [one.stands, one]));
  const pairs = systemPairs(mac, phone);
  const ofMac = Object.entries(mac.cases).map(([id, one]) => [id, recolored(one, pairs)]);
  const answered = Object.entries(phone.cases).filter(([, one]) => !reasonOfMac(one));
  const cases = Object.fromEntries(answered.map(([id, one]) => [id, merged(one, mac.cases[id], pages.get(id))]));
  return { ...mac, system: phone.system, colors: phone.colors, colorsOfMac: mac.colors, cases: { ...Object.fromEntries(ofMac), ...cases } };
}
