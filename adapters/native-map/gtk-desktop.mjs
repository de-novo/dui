// Properties of GTK that choose what applies: the style sheet of a class or a theme, the
// page of a stack, the layout manager, the icon file, and what the desktop leaves to the
// window. The caller gives the sheet, the pages, the files and the settings.
//
// Facts: https://docs.gtk.org/gtk4/css-overview.html, css-properties.html,
// class.CssProvider.html, class.Stack.html, class.PopoverMenu.html, class.Settings.html,
// class.ApplicationWindow.html, class.MenuButton.html, class.CellAreaBox.html.
import { expandBundles, nativeBundles } from "./inputs.mts";
import { place } from "./placement.mjs";
import { Missing } from "./missing-fact.mjs";
import { gtkWord } from "./gtk-sizes.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
const nameOf = ({ path }) => path.split(".").at(-1);
const classOf = (value) => String(value?.api ?? value).split(".").at(-1).replace(/^Gtk/, "");
const SYMBOLIC = "-symbolic";
const CENTER = { x: { alignment: 0.5 }, y: { alignment: 0.5 } };

// Keep the host's source, targeting information and unrecognized values.
// Only the selected GTK input paths cross the placement boundary.
let enumPaths;
// Expand concrete Pango members before applying enum names and desktop DPI.
// Leave references and opaque SDK values to the normal resolution pass.
function textMembers(facts) {
  const bundle = (fact) => fact.platform === "GTK" && !fact.problem && fact.unit === undefined &&
    nativeBundles.get("GTK/" + fact.path)?.type === "GTK/TextTag";
  if (!facts.some(bundle)) return facts;
  const defaults = [];
  const explicit = [];
  for (const fact of facts) {
    if (!bundle(fact)) {
      explicit.push(fact);
      continue;
    }
    const members = expandBundles([fact]);
    if (members.some((member) => member.path === fact.path)) {
      explicit.push(fact);
      continue;
    }
    const target = fact.path === "Settings.gtk-font-name" ? defaults : explicit;
    for (const member of members) target.push({ ...member, from: fact.from });
  }
  return [...defaults, ...explicit];
}

// Rust resolves method receivers and keeps the last write to each property.
// Sources and opaque values of unrelated facts stay with the host.
function applySetters(facts) {
  const method = (fact) => fact.platform === "GTK" && fact.path.includes(".set_") && !fact.dropped;
  if (!facts.some(method)) return facts;
  const changes = place({ gtk: "setters" }, facts.map((fact) => {
    if (fact.platform !== "GTK" || fact.dropped) return null;
    const { path, owner, on, state, styled, value, unit, problem } = fact;
    return { path, owner, on, state, styled, ...(method(fact) ? { value, unit, problem } : {}) };
  }));
  return facts.flatMap((fact, i) => changes[i].map((change) => {
    if (!change) return fact;
    const member = { ...fact, ...change };
    return member.problem ? { ...member, value: undefined } : member;
  }));
}

export function gtkValues(input) {
  const facts = textMembers(applySetters(input));
  const entries = [];
  for (const [index, fact] of facts.entries()) {
    if (fact.platform !== "GTK" || fact.problem || fact.value === undefined) continue;
    enumPaths ??= new Set(place({ gtk: "enumPaths" }, null));
    if (enumPaths.has(fact.path)) entries.push({ index, path: fact.path, value: fact.value });
  }
  if (!entries.length) return facts;
  const values = place({ gtk: "values" }, entries.map(({ path, value }) => ({ path, value })));
  const result = facts.slice();
  entries.forEach(({ index }, i) => {
    if (values[i] !== null) result[index] = { ...facts[index], value: values[i] };
  });
  return result;
}

/** How the box of each layout manager places its children. */
const MANAGERS = { BoxLayout: "flex", CellAreaBox: "flex", CenterLayout: "flex", GridLayout: "grid" };

/** The properties of an object as facts of the box that it lays out. */
function boxFacts(like, value, own) {
  const name = classOf(value);
  const display = MANAGERS[name];
  if (!display) throw new Missing(`The facts do not include how a ${name} places the children`);
  const children = Object.entries(value.args ?? {}).map(([argument, item]) => {
    const path = argument === "orientation" ? "Orientable.orientation" : `${name}.${argument}`;
    // Baseline indices and enum members are unitless, even when numeric.
    return like(path, item, argument.endsWith("spacing") && typeof item === "number" ? dp : {});
  });
  return [
    like(own, undefined, { model: { property: "display", value: { kind: "keyword", value: display } } }),
    ...gtkValues(children),
  ];
}

/** The picture in the box of an icon. A symbolic one only gives the shape for the text color. */
function pictureOf(path) {
  const layer = { paint: { kind: "image", reference: { kind: "project", path } }, position: CENTER, size: { kind: "contain" }, repeat: { x: "noRepeat", y: "noRepeat" } };
  const isShape = path.replace(/\.\w+$/, "").endsWith(SYMBOLIC);
  const layers = { property: isShape ? "maskLayers" : "fillLayers", value: { kind: "fillLayers", layers: [layer] } };
  return isShape ? [{ property: "background", value: { kind: "keyword", value: "currentcolor" } }, layers] : [layers];
}

const nodePaths = new Set(["Widget.css-name", "Widget.css-classes"]);
const raw = (fact) => fact?.value?.value ?? fact?.value;

// The two properties describe one node. Keep separate parts and states
// independent, even when several are present in one element's facts.
function nodeRules(facts, sheet, like) {
  if (!sheet || typeof sheet !== "object" || Array.isArray(sheet)) throw new Missing("CssProvider.rules is not a sheet");
  const selectors = Object.keys(sheet);
  const nodes = new Map();
  const take = [];
  for (const [index, fact] of facts.entries()) {
    if (fact.platform !== "GTK" || !nodePaths.has(fact.path) || fact.dropped) continue;
    take.push(index);
    const key = JSON.stringify([fact.on, fact.state]);
    const node = nodes.get(key) ?? {};
    node[fact.path === "Widget.css-name" ? "name" : "classes"] = fact;
    node.last = fact;
    nodes.set(key, node);
  }
  const instead = new Map();
  for (const { name, classes, last } of nodes.values()) {
    try {
      if ((name && raw(name) === undefined) || (classes && raw(classes) === undefined)) throw new Missing("Missing GTK CSS node value");
      const matches = place({ gtk: "selectors" }, { name: raw(name), classes: raw(classes), selectors });
      const declarations = matches.flatMap(({ index, byClass }) => {
        const source = (byClass ? classes : name) ?? last;
        const rows = sheet[selectors[index]];
        if (!Array.isArray(rows) || rows.some((row) => !Array.isArray(row) || typeof row[0] !== "string"))
          throw new Missing(`Invalid declarations for ${selectors[index]}`);
        return rows.map(([property, value, more]) => like(`Gtk.${property}`, value, {
          ...source, unit: undefined, on: source.on, state: source.state, ...more,
        }));
      });
      instead.set(last, declarations);
    } catch (error) {
      if (!(error instanceof Missing)) throw error;
      instead.set(last, [{ ...last, value: undefined, problem: error.message }]);
    }
  }
  return { take, instead };
}

export const gtkDesktopRules = {
  /** The declarations of the style sheet for a class, a name, a scheme or a theme. */
  cssRules({ rule, read, around, like, facts }) {
    if (nodePaths.has(read[0].path)) return nodeRules(facts, around(rule.sheet, "the declarations of the style sheets"), like);
    const value = read.at(-1).value?.value ?? read.at(-1).value;
    const words = rule.words ? [rule.words[gtkWord(value, rule.enum)]] : [value].flat();
    if (words[0] === null) return {};
    if (words.some((word) => word === undefined)) throw new Missing(`${value} is no value of ${nameOf(read[0])}`);
    const sheet = around(rule.sheet, "the declarations of the style sheets");
    const found = words.flatMap((word) => sheet[rule.selector.replace("{}", word)] ?? []);
    if (rule.required && !found.length) throw new Missing(`${rule.sheet} has no declarations for ${words.join(" and ")}`);
    return { gives: found.map(([property, item, more]) => like(`Gtk.${property}`, item, { ...(rule.on ? { on: rule.on } : {}), ...more })) };
  },

  /** A part of a control that one value of the property leaves out. */
  partShown({ rule, read, like }) {
    const value = read.at(-1).value?.value ?? read.at(-1).value;
    if (typeof value !== "boolean") throw new Missing(`${nameOf(read[0])} is not true or false`);
    return value === rule.hides ? { gives: [like(rule.gives, false, { on: rule.on })] } : {};
  },

  /** The parts of a font chooser that a level of detail leaves out. */
  fontLevel({ rule, read, like }) {
    const hidden = place({ gtk: "fontParts" }, { rule, value: read.at(-1).value });
    return { gives: hidden.map((on) => like(rule.gives, false, { on })) };
  },

  /** The page of a stack, or the menu inside a menu, that shows; the others do not. */
  shownPage({ rule, read, around, like }) {
    const shown = pageName(read.at(-1).value) ?? rule.usual;
    const pages = around(rule.pages, "the names of the pages");
    if (!Array.isArray(pages) || !pages.includes(shown)) throw new Missing(`${rule.pages} does not name the page ${shown}`);
    return { gives: pages.filter((page) => page !== shown).map((page) => like(rule.gives, false, { on: page })) };
  },

  /** The box that a layout manager or a cell area makes. */
  layoutObject({ read, like }) {
    return { gives: boxFacts(like, read.at(-1).value, read[0].path) };
  },

  /** Points of text at the resolution of the desktop, in 1024 parts of a dot. */
  textResolution({ rule, given }) {
    const resolution = numberOf(given("gtk-xft-dpi"), "gtk-xft-dpi");
    if (resolution <= 0) return {};
    const factor = resolution / 1024 / rule.usual;
    return { change: (fact) => (rule.sizes.includes(fact.path) ? { ...fact, value: numberOf(fact.value, fact.path) * factor } : fact) };
  },

  /** The menu bar of a window, unless the desktop shows it. */
  ownMenubar({ rule, given, near, around, like }) {
    const wants = given("show-menubar") ?? near("show-menubar");
    if (wants === undefined) throw new Missing("The facts do not include show-menubar of the window");
    const isOutside = given("gtk-shell-shows-menubar") ?? around(rule.shell, "whether the desktop shows the menu bar");
    return { gives: [like(rule.gives, wants === true && isOutside !== true, { on: rule.on })] };
  },

  /** The arrow of a menu button, which an icon or another child leaves out. */
  menuArrow({ rule, given, around, like }) {
    const isText = around(rule.content, "whether the button shows a label, an icon or a child") === "label";
    return { gives: [like(rule.gives, given("always-show-arrow") === true || isText, { on: "arrow" })] };
  },

  /** The label of a button that may be smaller than its text. */
  shrinkingLabel({ rule, given, around, like }) {
    if (given("can-shrink") !== true) return {};
    // An icon or a widget of the application keeps its size.
    if (around(rule.content, "whether the button shows a label, an icon or a child") !== "label") return {};
    return { gives: [like(rule.gives.end, "end", { on: "label" }), like(rule.gives.least, 0, { ...dp, on: "label" })] };
  },

  /** Cells that do not look insensitive whatever their own state is. */
  alwaysSensitive({ rule, given }) {
    if (given("draw-sensitive") !== true) return {};
    return { change: (fact) => (fact.state === rule.state ? { ...fact, dropped: true } : fact) };
  },

  /** The indentation of a row by its place in the tree. */
  treeIndent({ rule, given, around, like }) {
    const depth = numberOf(around(rule.depth, "the depth of the row in the tree"), rule.depth);
    const value = depth * numberOf(given("level-indentation"), "level-indentation");
    return { gives: [like(rule.gives, undefined, { model: { property: "paddingStart", value: { kind: "length", value, ...dp } } })] };
  },

  /** The file of the icon that a widget shows: a picture of its own or one of the theme. */
  iconFile({ rule, given, near, take, around, like }) {
    const source = given("-gtk-icon-source");
    const image = (path) => pictureOf(path).map((model) => like(rule.gives.image, undefined, { on: "icon", model }));
    if (source?.url) return { gives: image(source.url) };
    if (source === "none") return { gives: [like(rule.gives.shown, false, { on: "icon" })] };
    if (source === "builtin") return {};
    const name = source?.icon ?? near("icon-name");
    if (near("icon-name") !== undefined) take("icon-name");
    if (typeof name !== "string") throw new Missing("The facts do not include the name of the icon");
    const style = given("-gtk-icon-style") ?? "requested";
    const plain = name.endsWith(SYMBOLIC) ? name.slice(0, -SYMBOLIC.length) : name;
    const icons = around(rule.icons, "the files of the icon theme");
    const theme = given("gtk-icon-theme-name");
    const files = theme === undefined ? icons : icons[theme];
    const wanted = { symbolic: [plain + SYMBOLIC, plain], regular: [plain, plain + SYMBOLIC], requested: [name, plain] }[style];
    const found = wanted?.find((one) => files?.[one]);
    if (!found) throw new Missing(`${rule.icons} has no file for ${name}`);
    return { gives: image(files[found]) };
  },
};

/** The name of a page: a text, or the name of the widget given. */
function pageName(value) {
  const name = value?.value ?? value?.name ?? value;
  return typeof name === "string" ? name : undefined;
}
