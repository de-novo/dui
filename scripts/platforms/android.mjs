import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { bindingFor, readControl } from "../../adapters/native-map/controls.mjs";
import { siblingFacts } from "../../adapters/native-map/relative-layout.mjs";
import { outlined, plain } from "./android-outline.mjs";
import { convertElement } from "./convert.mjs";

const LITERALS = { true: true, false: false };

// The name of a widget style of the framework, its compatible copy or Material Components:
// `borderlessButtonStyle` for `?android:attr/borderlessButtonStyle`, `Button.Colored` for
// `@android:style/Widget.Material.Light.Button.Colored`.
const STYLE = /^(?:\?(?:[\w.]+:)?(?:attr\/)?|@(?:[\w.]+:)?style\/Widget\.(?:(?:Material|DeviceDefault|Holo|AppCompat)\.(?:Light\.)?|Material3\.|MaterialComponents\.)?)([\w.]+)$/;
const styleName = (raw) => raw?.match(STYLE)?.[1];

const LIBRARY = "com.google.android.material.";
const FIELD = LIBRARY + "textfield.TextInputLayout";
const FIELD_TEXT = LIBRARY + "textfield.TextInputEditText";
const SEGMENTS = LIBRARY + "button.MaterialButtonToggleGroup";
const LISTS = "androidx.recyclerview.widget.RecyclerView";
const MANAGER = "http://schemas.android.com/apk/res-auto layoutManager";
const CAROUSEL = LIBRARY + "carousel.CarouselLayoutManager";
const DRAWERS = "androidx.drawerlayout.widget.DrawerLayout";
// The theme overlay of a toolbar gives the picture buttons in it their own style.
const TOOLBARS = {
  [LIBRARY + "dockedtoolbar.DockedToolbarLayout"]: "DockedToolbar",
  [LIBRARY + "floatingtoolbar.FloatingToolbarLayout"]: "FloatingToolbar",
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
  [/^(?:Theme|@style\/Widget)\.Material3(?:\.|$)/, NEWER],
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
  if (one.type === LIBRARY + "button.MaterialButton") {
    if (parent?.type === SEGMENTS) return { kind: "segment" };
    if (styleName(one.attributes.style) !== "materialIconButtonStyle") return {};
    for (let place = parent; place; place = found[place.parent])
      if (Object.hasOwn(TOOLBARS, place.type)) return { style: `${TOOLBARS[place.type]}.IconButton` };
  }
  // A drawer that slides over the page has round corners; one beside it has none.
  if (one.type === LIBRARY + "navigation.NavigationView" && parent?.type === DRAWERS) return { variant: undefined };
  return {};
}

/// The elements as the library reads them: a plain tag is its own view, and the text typed
/// into a field belongs to the field, whose box and label are drawn around it.
function withLibrary(elements, theme) {
  const found = elements.map((one) => ({ ...one, type: typeOf(one, theme), design: designOf(theme, one.attributes.style), literals: { ...one.literals } }));
  found.forEach((one) => {
    const parent = found[one.parent];
    if (one.type === FIELD_TEXT && parent?.type === FIELD) {
      for (const name of ["text", "enabled"]) if (Object.hasOwn(one.literals, name)) parent.literals[name] ??= one.literals[name];
      one.type = undefined;
    }
    one.place = placed(one, parent, found);
    // A floating toolbar is upright when the row of its buttons is.
    if (TOOLBARS[parent?.type] === "FloatingToolbar" && one.literals.orientation === "vertical") parent.upright = true;
  });
  return found;
}

// A `<Switch android:checked="true"/>` draws a complete control. Attributes the control does
// not know, and references to resources, stay in `attributes`.
function controlOf({ type, design, place = {}, upright, attributes, literals }) {
  if (!type) return {};
  const args = {};
  for (const [name, raw] of Object.entries(literals)) {
    if (/^[@?]/.test(raw)) continue;
    const number = /^[+-]?[0-9.]+$/.test(raw) ? Number(raw) : NaN;
    args[name] = Object.hasOwn(LITERALS, raw) ? LITERALS[raw] : raw;
    if (Number.isFinite(number) && !/text|hint|title/i.test(name)) args[name] = number;
  }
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

/// A text view rounds the advance of each glyph to a pixel of the screen, and its width up to one.
const ROUNDED = ["glyphAdvanceRounding", "textWidthRounding"].map((property) => ({
  property,
  value: { kind: "keyword", value: "device-pixel" },
}));

// `options.theme` is the name of the app's theme, such as `Theme.Material3.DayNight`.
// `options.direction` is the text direction of the locale and `options.values` holds the
// values of the app's theme under names such as `R.attr.colorPrimary`.
export function androidLayout(file, input, { direction, values, theme } = {}) {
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
  const parents = new Set(elements.map(({ parent }) => parent));
  return elements.map((source, index) => {
    const { facts: _facts, literals: _literals, words, ...element } = source;
    const parent = elements[element.parent];
    const container = parent && { tag: parent.tag, orientation: parent.literals.orientation };
    const known = siblings.facts[index].map((fact) => ({
      ...fact,
      container,
      direction: PLACED.test(fact.path) && parent ? sides[element.parent] : sides[index],
    }));
    const converted = convertElement(known, span, { unordered: true, values });
    const constraint = siblings.constraints.get(index);
    if (constraint)
      converted.style.push({
        property: "edgeConstraint",
        from: constraint.from,
        value: { kind: "keyword", value: `"${constraint.text}"` },
      });
    const drawn = controlOf(library[index]);
    // A control whose layout gives it no background has the outline of its look.
    outlined(element, converted, plain(element.tag) && !words && !parents.has(index));
    // A look rounds the text of its controls; other text says so itself.
    if (words && !drawn.control)
      converted.style.push(...ROUNDED.map((one) => ({ ...one, from: words })));
    return { ...element, ...drawn, ...converted };
  });
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  console.log(JSON.stringify(androidLayout(process.argv[2], readFileSync(0))));
}
