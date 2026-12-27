import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { androidValue } from "../../adapters/native-map/android-kinds.mjs";
import { anchoredViews } from "../../adapters/native-map/anchored-views.mjs";
import { controlParts, splitFacts } from "../../adapters/native-map/parts.mts";
import { bindingFor, readControl } from "../../adapters/native-map/controls.mjs";
import { clipAtPadding, placeChildren } from "./android-placement.mts";
import { isSiblingRule, siblingConstraint, siblingFacts } from "../../adapters/native-map/relative-layout.mjs";
import { textSizing } from "./android-sizing.mts";
import { onRowBaseline } from "./android-baselines.mjs";
import { isOptical, layOutOptically } from "./android-optical.mjs";
import { besideDashes, outlined, plain } from "./android-outline.mjs";
import { convertElement } from "./convert.mjs";

const LITERALS = { true: true, false: false };

// The name of a widget style of the framework, its compatible copy or Material Components:
// `borderlessButtonStyle` for `?android:attr/borderlessButtonStyle`, `Button.Colored` for
// `@android:style/Widget.Material.Light.Button.Colored`.
const STYLE = /^(?:\?(?:[\w.]+:)?(?:attr\/)?|@(?:[\w.]+:)?style\/Widget\.(?:(?:Material|DeviceDefault|Holo|AppCompat)\.(?:Light\.)?|Material3(?:Expressive)?\.|MaterialComponents\.)?)([\w.]+)$/;
const styleName = (raw) => raw?.match(STYLE)?.[1];

const LIBRARY = "com.google.android.material.";
const FIELD = LIBRARY + "textfield.TextInputLayout";
// What a text can be typed into or chosen from inside a field.
const FIELD_TEXTS = new Set([
  LIBRARY + "textfield.TextInputEditText",
  LIBRARY + "textfield.MaterialAutoCompleteTextView",
  "AutoCompleteTextView",
  "EditText",
]);
const BUTTON = LIBRARY + "button.MaterialButton";
const SLIDER = /^com\.google\.android\.material\.slider\.(?:Range)?Slider$/;
const SEGMENTS = LIBRARY + "button.MaterialButtonToggleGroup";
const LISTS = "androidx.recyclerview.widget.RecyclerView";
const MANAGER = "http://schemas.android.com/apk/res-auto layoutManager";
const CAROUSEL = LIBRARY + "carousel.CarouselLayoutManager";
const DRAWERS = "androidx.drawerlayout.widget.DrawerLayout";
// The theme overlay of a toolbar gives the buttons in it their own styles.
const TOOLBARS = {
  [LIBRARY + "dockedtoolbar.DockedToolbarLayout"]: "DockedToolbar",
  [LIBRARY + "floatingtoolbar.FloatingToolbarLayout"]: "FloatingToolbar",
};
const TOOLBAR_BUTTONS = {
  materialIconButtonStyle: "IconButton",
  materialButtonStyle: "Button",
  borderlessButtonStyle: "TextButton",
};
// Under a theme of the library it makes its own view for a plain tag of a layout.
// https://developer.android.com/reference/com/google/android/material/theme/MaterialComponentsViewInflater
const REPLACED = {
  Button: LIBRARY + "button.MaterialButton",
  CheckBox: LIBRARY + "checkbox.MaterialCheckBox",
  RadioButton: LIBRARY + "radiobutton.MaterialRadioButton",
};
/// The designs of the library by the names of their themes and styles. The bindings hold the
/// older one, from before Material 3, as a platform of its own.
const NEWER = "android";
const OLDER = "android-material2";
const DESIGNS = [
  [/^(?:Theme|@style\/Widget)\.Material3(?:Expressive)?(?:\.|$)/, NEWER],
  [/^(?:Theme|@style\/Widget)\.MaterialComponents(?:\.|$)/, OLDER],
];
/// The design that the name of a view's own style says, or else that of the app's theme.
const designOf = (theme, style) =>
  [style, theme].map((name) => DESIGNS.find(([names]) => names.test(name ?? ""))?.[1]).find(Boolean);

/// The platform whose bindings know the class: that of its design, or else the other one, for
/// a view that only one of them has.
const boundIn = (design, type) => [design ?? NEWER, NEWER, ...(design ? [] : [OLDER])].find((one) => bindingFor(one, type));

/// The class whose look a tag has. A list that a carousel lays out is that carousel.
function typeOf({ tag, attributes }, theme) {
  if (tag === LISTS && attributes[MANAGER] === CAROUSEL) return CAROUSEL;
  return designOf(theme, attributes.style) && Object.hasOwn(REPLACED, tag) ? REPLACED[tag] : tag;
}

/// What a view of the library is because of the view that it stands in.
function placed(one, parent, found) {
  if (one.type === BUTTON) {
    if (parent?.type === SEGMENTS) return { kind: "segment" };
    const inner = TOOLBAR_BUTTONS[styleName(one.attributes.style) ?? "materialButtonStyle"];
    if (one.attributes.style && !inner) return {};
    for (let place = parent; place; place = found[place.parent])
      if (Object.hasOwn(TOOLBARS, place.type)) {
        const vibrant = /Vibrant(?:Style)?$/.test(place.attributes.style ?? "") ? ".Vibrant" : "";
        return { style: `${TOOLBARS[place.type]}.${inner}${vibrant}` };
      }
  }
  // A drawer that slides over the page has round corners; one beside it has none.
  if (one.type === LIBRARY + "navigation.NavigationView" && parent?.type === DRAWERS) return { variant: undefined };
  return {};
}

/// Whether a view starts closed, so that the page of an app does not show it: a view at a side
/// of a drawer layout, which `layout_gravity` says, and the page of a search.
/// https://developer.android.com/reference/androidx/drawerlayout/widget/DrawerLayout
const startsClosed = (tag, { layout_gravity: side = "" }, parent) =>
  tag === LIBRARY + "search.SearchView" ||
  (parent?.tag === DRAWERS && /\b(?:start|end|left|right)\b/.test(side));

/// The number of stops between the ends of a slider, from the length of a step. A slider of the
/// library goes from 0 to 1 unless the layout says otherwise.
function stops({ stepSize, valueFrom = 0, valueTo = 1 }) {
  const steps = (valueTo - valueFrom) / stepSize - 1;
  const whole = Math.round(steps);
  return stepSize > 0 && whole >= 0 && Math.abs(steps - whole) < 1e-4 ? whole : undefined;
}

/// The elements as the library reads them: a plain tag is its own view, and the text typed
/// into a field belongs to the field, whose box and label are drawn around it.
function withLibrary(elements, theme) {
  const found = elements.map((one) => ({ ...one, type: typeOf(one, theme), design: designOf(theme, one.attributes.style), literals: { ...one.literals } }));
  found.forEach((one) => {
    const parent = found[one.parent];
    if (FIELD_TEXTS.has(one.type) && parent?.type === FIELD) {
      for (const name of ["text", "enabled"]) if (Object.hasOwn(one.literals, name)) parent.literals[name] ??= one.literals[name];
      one.type = undefined;
    }
    one.place = placed(one, parent, found);
    // A floating toolbar is upright when the row of its buttons is.
    if (TOOLBARS[parent?.type] === "FloatingToolbar" && one.literals.orientation === "vertical") parent.upright = true;
  });
  return found;
}

// The attributes that a library declares, such as `app:endIconMode`, by their plain names.
const DECLARED = "http://schemas.android.com/apk/res-auto ";
const ownAttributes = (attributes) =>
  Object.fromEntries(
    Object.entries(attributes)
      .filter(([name]) => name.startsWith(DECLARED))
      .map(([name, raw]) => [name.slice(DECLARED.length), raw]),
  );

// A `<Switch android:checked="true"/>` draws a complete control. Attributes the control does
// not know, and references to resources, stay in `attributes`.
function controlOf({ type, design, place = {}, upright, attributes, literals }) {
  if (!type) return {};
  const args = {};
  for (const [name, raw] of Object.entries({ ...ownAttributes(attributes), ...literals })) {
    if (/^[@?]/.test(raw)) continue;
    const number = /^[+-]?[0-9.]+$/.test(raw) ? Number(raw) : NaN;
    args[name] = Object.hasOwn(LITERALS, raw) ? LITERALS[raw] : raw;
    if (Number.isFinite(number) && !/text|hint|title/i.test(name)) args[name] = number;
  }
  if (SLIDER.test(type) && stops(args) !== undefined) args.steps = stops(args);
  const read = readControl({ platform: boundIn(design, type), type, arguments: args, style: place.style ?? styleName(attributes.style) });
  if (!read) return {};
  const texts = Object.fromEntries(
    Object.entries(read.slots).map(([slot, content]) => [slot, content.join("")]),
  );
  const { style: _, ...changed } = place;
  const control = { ...read.control, ...changed };
  if (upright) control.variant = control.variant.replace("floating", "floating-vertical");
  if (control.variant === undefined) delete control.variant;
  return { control, ...(Object.keys(texts).length ? { controlTexts: texts } : {}) };
}

/// Gives a control what the layout says of its parts, and reports what has no place in the model.
function styleParts(control, facts, converted, convert) {
  const told = controlParts({ platform: "android", kind: control.kind, states: control.state, facts }, convert);
  if (!told) return;
  if (told.parts.length) control.parts = told.parts;
  const open = [...(converted.parts ?? []).filter(({ on }) => !on), ...told.open];
  if (open.length) converted.parts = open;
  else delete converted.parts;
}

// The text direction of an element: its own `layoutDirection`, else the one it inherits.
// Without either the locale decides, which `direction` supplies.
function directions(elements, direction) {
  const list = [];
  for (const { parent, literals } of elements) {
    const own = literals.layoutDirection;
    if (own === "ltr" || own === "rtl") list.push(own);
    else list.push(own === "locale" || parent === null ? direction : list[parent]);
  }
  return list;
}
// The parent places these with its own direction. A view reads all others with its own.
const PLACED = /^R\.attr\.layout_(gravity|align|to(Left|Right|Start|End)Of|above|below)/;

const ATTRIBUTE = "R.attr.";

/// A fact with the value of the resource that it names, and what the resource says of the view.
/// Only a parent that lays its views out by their optical bounds asks a drawable for them.
function withResource(fact, literals, parent, resources) {
  const found = "value" in fact ? undefined : resources?.(literals[fact.path.slice(ATTRIBUTE.length)]);
  if (!found) return [fact];
  const { sides, ...value } = found;
  const asked = isOptical(parent) ? Object.entries(sides ?? {}) : [];
  return [{ ...fact, ...value }, ...asked.map(([name, side]) => ({ ...fact, ...side, path: ATTRIBUTE + name }))];
}

/// A text view rounds the advance of each glyph to a pixel of the screen, and its width up to one.
/// The spacing of its letters stands only between them. What centers a text drops the half pixel
/// that is left over.
const TEXT_VIEW = [
  ["glyphAdvanceRounding", "device-pixel"],
  ["textWidthRounding", "device-pixel"],
  ["letterSpacingEdges", "trim"],
  ["pixelSnapping", "text-pixel"],
].map(([property, value]) => ({ property, value: { kind: "keyword", value } }));

// `options.theme` is the name of the app's theme, such as `Theme.Material3.DayNight`.
// `options.direction` is the text direction of the locale and `options.values` holds the
// values of the app's theme under names such as `R.attr.colorPrimary`. `options.resources`
// answers the value of a resource by its reference, such as `@drawable/card` (android-app.mjs).
// options.density gives device pixels per logical pixel when the screen is known.
export function androidLayout(file, input, { direction, values, theme, resources, density } = {}) {
  const script = fileURLToPath(
    new URL("../../adapters/native-map/android_xml.py", import.meta.url),
  );
  const elements = JSON.parse(
    execFileSync("python3", ["-I", script, "--", file], {
      input,
      encoding: "utf8",
      maxBuffer: 32 * 1024 * 1024,
      stdio: ["pipe", "pipe", "pipe"],
    }),
  );
  const bytes = Buffer.from(input);
  // Attribute spans come from the XML parser, in byte order for this element.
  const span = (sources) => {
    const { syntax, location } = sources[0];
    const end = sources.at(-1).location.end;
    return {
      syntax,
      text: bytes.subarray(location.start, end).toString("utf8"),
      location: { ...location, end },
    };
  };
  const sides = directions(elements, direction);
  const siblings = siblingFacts(elements, sides);
  const library = withLibrary(elements, theme);
  const anchored = anchoredViews(elements, sides, library.map(({ type }) => type));
  const parents = new Set(elements.map(({ parent }) => parent));
  const resolved = (index) => {
    const { literals, parent } = elements[index];
    return siblings.facts[index].flatMap((fact) => withResource(fact, literals, elements[parent], resources));
  };
  const drawable = ["shape", "inset", "layer-list", "bitmap"].includes(elements[0]?.tag)
    ? androidValue("drawableXml", {
        nodes: elements.map(({ tag, parent, opening, literals }, index) => ({
          tag, parent, opening, attributes: Object.keys(literals), facts: resolved(index),
        })),
      })
    : undefined;
  const views = elements.map((source, index) => {
    const { facts: _facts, literals, words, opening, ...element } = source;
    const parent = elements[element.parent];
    const container = parent && { tag: parent.tag, orientation: parent.literals.orientation };
    const known = (drawable ? drawable[index] : resolved(index)).map((fact) => ({
      ...fact,
      from: fact.strokeSources ? span(fact.strokeSources) : fact.from,
      container: fact.container ?? container,
      direction: PLACED.test(fact.path) && parent ? sides[element.parent] : sides[index],
    }));
    const drawn = controlOf(library[index]);
    const convert = (given) => convertElement(given, span, { unordered: true, values });
    const { rest, facts, numbers = {} } = drawn.control ? splitFacts({ platform: "android", kind: drawn.control.kind }, known) : { rest: known };
    if (Object.keys(numbers).length) drawn.control.numbers = { ...drawn.control.numbers, ...numbers };
    const converted = convert(rest);
    if (parents.has(index)) clipAtPadding(source, converted, convert);
    if (drawn.control) styleParts(drawn.control, facts, converted, convert);
    textSizing(converted.style, element.tag, literals, density, converted.unresolvedStyle, rest);
    const constraint = siblings.constraints.get(index) ?? anchored.constraints.get(index);
    if (constraint?.reason)
      converted.unresolvedStyle.push({ ...constraint.from, reason: constraint.reason });
    else if (constraint)
      converted.style.push({
        property: "edgeConstraint",
        from: constraint.from,
        value: { kind: "keyword", value: `"${constraint.text}"` },
      });
    if (startsClosed(element.tag, literals, parent))
      converted.style.push({ property: "display", from: opening, value: { kind: "keyword", value: "none" } });
    if (onRowBaseline(source, parent))
      converted.style.push({ property: "alignSelf", from: opening, value: { kind: "keyword", value: "baseline" } });
    // A control whose layout gives it no background has the outline of its look.
    outlined(element, converted, plain(element.tag) && !words && !parents.has(index));
    besideDashes(converted, !!drawable || (!words && !parents.has(index)));
    // A look rounds the text of its controls; other text says so itself.
    if (words && !drawn.control)
      converted.style.push(...TEXT_VIEW.map((one) => ({ ...one, from: words })));
    const bar = anchored.inBar.get(index);
    // The bar holds the button as its child, in the place its look has for it.
    const inside = bar === undefined ? {} : { parent: bar, slot: "floating-button" };
    return { ...element, ...inside, ...drawn, ...converted };
  });
  placeChildren(elements, views, sides, { isSiblingRule, siblingConstraint });
  layOutOptically(elements, views);
  return views;
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  console.log(JSON.stringify(androidLayout(process.argv[2], readFileSync(0))));
}
