// The controls of the `compose` look: each starts from the `material3` entry of its kind and
// adds, after that entry's own rules, the colors Compose's `…Defaults` answer in each state,
// so that they win. Kinds not listed here come from `material3` unchanged.

const clone = (value) => JSON.parse(JSON.stringify(value));

/// What the host recorded for one case, in light and dark: `pick` reads one value of the
/// recorded style.
function answer(facts, id, pick) {
  const style = (scheme) => {
    const found = facts.cases[id]?.scenes[scheme]?.measured?.style;
    if (!found) throw new Error(`no measured style of ${id} in ${scheme}`);
    return pick(found);
  };
  return { light: style("light"), dark: style("dark") };
}

/// The part called `name` anywhere in an entry.
function part(root, name) {
  const find = (one) => (one.name === name ? one : (one.parts ?? []).map(find).find(Boolean));
  const found = find(root);
  if (!found) throw new Error(`no part ${name}`);
  return found;
}

function extend(base, add) {
  const entry = clone(base);
  entry.source = "measured";
  add(entry);
  return entry;
}

const BUTTONS = { tonal: "button.tonal", elevated: "button.elevated", outlined: "button.outlined", text: "button.text" };

/// A button's fill, content and border from `ButtonDefaults`, per variant, enabled and
/// disabled. The filled button is the one without a variant.
function button(base, facts, tokens) {
  return extend(base, (entry) => {
    const variants = [[`!variant:${Object.keys(BUTTONS).join("|")}`, "button"], ...Object.entries(BUTTONS).map(([name, id]) => [`variant:${name}`, id])];
    for (const [variant, id] of variants) {
      for (const disabled of [false, true]) {
        const at = `${id}-compose${disabled ? "-disabled" : ""}`;
        const style = {
          background: tokens.of(answer(facts, at, (one) => one.background)),
          color: tokens.of(answer(facts, at, (one) => one.foreground)),
        };
        if (facts.cases[at].scenes.light.measured.style.side) {
          style.borderColor = tokens.of(answer(facts, at, (one) => one.side.color));
        }
        entry.root.when.push({ if: [variant, disabled ? "disabled" : "!disabled"], style });
      }
    }
  });
}

/// A filter chip's container, label and border from `FilterChipDefaults` in its four states.
function chip(base, facts, tokens) {
  return extend(base, (entry) => {
    for (const selected of [false, true]) {
      for (const disabled of [false, true]) {
        const at = ["chip.filter-compose", selected && "selected", disabled && "disabled"].filter(Boolean).join("-");
        const color = (name) => tokens.of(answer(facts, at, (one) => one.colors[name]));
        const label = disabled ? "disabledLabel" : selected ? "selectedLabel" : "label";
        const fill = selected ? (disabled ? "disabledSelectedContainer" : "selectedContainer") : disabled ? "disabledContainer" : "container";
        entry.root.when.push({
          if: ["variant:filter", selected ? "selected" : "!selected", disabled ? "disabled" : "!disabled"],
          style: {
            background: color(fill),
            color: color(label),
            borderColor: tokens.of(answer(facts, at, (one) => one.border.color)),
          },
        });
      }
    }
  });
}

/// A disabled, checked box keeps the color of the enabled mark: `CheckboxDefaults` names a
/// disabled mark color, but the pictures show the mark in `checkedCheckmark` (in dark,
/// #381e72 over the disabled box, not the surface).
function checkbox(base, facts, tokens) {
  return extend(base, (entry) => {
    const mark = tokens.of(answer(facts, "checkbox-compose-checked-disabled", (one) => one.colors.checkedCheckmark));
    for (const name of ["mark", "dash"]) part(entry.root, name).when.push({ if: ["disabled"], style: { color: mark } });
  });
}

/// A disabled filled field keeps its container (`TextFieldDefaults.colors`).
function textField(base, facts, tokens) {
  return extend(base, (entry) => {
    const fill = tokens.of(answer(facts, "text-field-compose-disabled", (one) => one.colors.disabledContainer));
    part(entry.root, "container").when.push({ if: ["disabled", "!variant:outlined"], style: { background: fill } });
  });
}

export const CONTROLS = { button, chip, checkbox, "text-field": textField };
