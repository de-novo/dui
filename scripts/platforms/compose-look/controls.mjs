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

/// The box's outer size in the checkbox pictures (checkbox-compose-light@2x, row 24: the
/// border runs from 14 to 34 in the 48 dp frame): Compose centres its 2 dp stroke
/// (`CheckboxDefaults.StrokeWidth`) on an 18 dp square, so the box is 20 dp across.
const CHECKBOX_BOX = 20;

/// Compose's check, on the 24-unit grid of the mark: the centre lines of the 2 dp stroke in
/// checkbox-compose-checked-light@2x run along y = x + 6 and y = 22 − x in the box, from
/// about (3.6, 9.6) through (8, 14) to (16.5, 5.5); the grid starts 2 dp before the box.
export const GLYPHS = {
  composeCheck: { viewBox: "0 0 24 24", d: "M5.6 11.6L10 16L18.5 7.5", stroke: 2, source: "measured" },
};

/// The box at its drawn size, and a disabled, checked box that keeps the color of the enabled
/// mark: `CheckboxDefaults` names a disabled mark color, but the pictures show the mark in
/// `checkedCheckmark` (in dark, #381e72 over the disabled box, not the surface).
function checkbox(base, facts, tokens) {
  return extend(base, (entry) => {
    const box = part(entry.root, "box");
    box.style.square = CHECKBOX_BOX;
    // The mark's 24-unit grid spans the box and 2 dp around it, as Compose draws the check
    // and the dash. The box's border is inside its edge, so the grid reaches past it.
    const border = (style) => style.border ?? 0;
    part(entry.root, "mark").glyph = "composeCheck";
    for (const name of ["mark", "dash"]) {
      const mark = part(entry.root, name);
      mark.style.inset = -2 - border(box.style);
      for (const rule of box.when.filter((one) => "border" in one.style)) {
        mark.when.push({ if: rule.if, style: { inset: -2 - border(rule.style) } });
      }
    }
    const mark = tokens.of(answer(facts, "checkbox-compose-checked-disabled", (one) => one.colors.checkedCheckmark));
    for (const name of ["mark", "dash"]) part(entry.root, name).when.push({ if: ["disabled"], style: { color: mark } });
  });
}

/// A disabled filled field keeps its container, and a field's placeholder takes its color in
/// each state (`TextFieldDefaults.colors`, `OutlinedTextFieldDefaults.colors`).
function textField(base, facts, tokens) {
  return extend(base, (entry) => {
    const fill = tokens.of(answer(facts, "text-field-compose-disabled", (one) => one.colors.disabledContainer));
    part(entry.root, "container").when.push({ if: ["disabled", "!variant:outlined"], style: { background: fill } });
    const placeholder = part(entry.root, "placeholder");
    for (const [variant, id] of [["!variant:outlined", "text-field-compose"], ["variant:outlined", "text-field.outlined-compose"]]) {
      for (const [state, name] of [["!disabled", "unfocusedPlaceholder"], ["focused", "focusedPlaceholder"], ["disabled", "disabledPlaceholder"]]) {
        const color = tokens.of(answer(facts, id, (one) => one.colors[name]));
        (placeholder.when ??= []).push({ if: [variant, state], style: { color } });
      }
    }
  });
}

/// The colors and sizes of a progress indicator from `ProgressIndicatorDefaults`.
function progress(facts, tokens, id) {
  const read = (pick) => answer(facts, id, pick).light;
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  return { read, indicator: color("indicator"), track: color("track"), gap: read((one) => one.gap) };
}

/// A linear indicator with round caps (`LinearStrokeCap`): the indicator runs from the start
/// to the value, its cap past it; a gap (`LinearIndicatorTrackGapSize`); the track to the end;
/// and a stop dot (`LinearTrackStopIndicatorSize`) at the end of the track.
function progressBar(base, facts, tokens) {
  const { read, indicator, track, gap } = progress(facts, tokens, "progress-bar-compose");
  const height = facts.cases["progress-bar-compose"].geometry.frame.height;
  const cap = read((one) => one.strokeCap) === "round" ? height / 2 : 0;
  const stop = read((one) => one.stopIndicatorSize);
  const place = { position: "absolute", top: 0, height, borderRadius: cap };
  const known = ["has:value", "!indeterminate"];
  return {
    ...clone(base),
    source: "measured",
    root: {
      name: "bar",
      style: { height, minWidth: base.root.style.minWidth, width: "fill" },
      parts: [
        { name: "indicator", only: known, style: { ...place, left: 0, width: { times: "value", percent: 100, plus: cap }, background: indicator } },
        { name: "track", only: known, style: { ...place, left: { times: "value", percent: 100, plus: cap + gap }, right: 0, background: track } },
        { name: "stop", only: known, style: { position: "absolute", top: (height - stop) / 2, right: (height - stop) / 2, square: stop, borderRadius: stop / 2, background: indicator } },
      ],
    },
  };
}

/// A circular indicator with round caps: the arc from the top to the value, then the track
/// (`circularDeterminateTrackColor`) around the rest, a gap (`CircularIndicatorTrackGapSize`)
/// between their caps at both ends.
function progressRing(base, facts, tokens) {
  const { read, indicator, track, gap } = progress(facts, tokens, "progress-ring-compose");
  const size = facts.cases["progress-ring-compose"].geometry.frame.width;
  const stroke = read((one) => one.strokeWidth);
  const round = read((one) => one.strokeCap) === "round";
  // The caps stand half a stroke past each end, so the ends are a gap and a stroke apart.
  const apart = Math.round(((gap + (round ? stroke : 0)) / (Math.PI * (size - stroke))) * 10000) / 10000;
  const known = ["has:value", "!indeterminate"];
  return {
    ...clone(base),
    source: "measured",
    root: {
      name: "ring",
      style: { square: size },
      parts: [
        { name: "track", only: known, style: { inset: 0, color: track }, arc: { size, stroke, from: { times: "value", plus: apart }, to: 1 - apart, round } },
        { name: "indicator", only: known, style: { inset: 0, color: indicator }, arc: { size, stroke, from: 0, to: { times: "value" }, round } },
      ],
    },
  };
}

/// What the slider pictures show (slider-compose-light@2x, rows 3 and 24) and `SliderDefaults`
/// does not answer: the track's height, its outer and inner corners, the handle's size, the
/// gap on each side of it, and the handle's width while focused or pressed.
const SLIDER = { track: 16, outer: 8, inner: 2, handle: { width: 4, height: 44 }, gap: 6, narrow: 2 };

/// A slider of the 2024 Material 3 design: an active track up to the handle, a narrow handle
/// with a gap on each side, the inactive track after it, and a stop dot at its end. Positions
/// run along a rail inset by half the handle, so the handle stays inside at both ends.
function slider(base, facts, tokens) {
  const id = "slider-compose";
  const color = (at, name, own) => tokens.of(answer(facts, at, (one) => one.colors[name]), own);
  const stop = answer(facts, id, (one) => one.trackStopIndicatorSize).light;
  const { track, outer, inner, handle, gap, narrow } = SLIDER;
  const top = (handle.height - track) / 2;
  const reach = handle.width / 2 + gap;
  const corners = (start, end) => ({
    borderTopLeftRadius: start, borderBottomLeftRadius: start, borderTopRightRadius: end, borderBottomRightRadius: end,
  });
  const disabled = (name, own) => [{ if: ["disabled"], style: { background: color(`${id}-disabled`, name, own) } }];
  const bar = { position: "absolute", top, height: track };
  return {
    ...clone(base),
    source: "measured",
    root: {
      name: "target",
      style: { ...base.root.style, height: handle.height },
      parts: [{
        name: "rail",
        style: { position: "absolute", top: 0, bottom: 0, left: handle.width / 2, right: handle.width / 2 },
        parts: [
          { name: "active", style: { ...bar, left: 0, width: { times: "value", percent: 100, plus: -reach }, ...corners(outer, inner), background: color(id, "activeTrack") }, when: disabled("disabledActiveTrack") },
          { name: "inactive", style: { ...bar, left: { times: "value", percent: 100, plus: reach }, right: 0, ...corners(inner, outer), background: color(id, "inactiveTrack") }, when: disabled("disabledInactiveTrack") },
          { name: "stop", style: { position: "absolute", top: top + (track - stop) / 2, right: (track - stop) / 2, square: stop, borderRadius: stop / 2, background: color(id, "inactiveTick") }, when: disabled("disabledInactiveTick") },
          {
            name: "handle",
            style: { position: "absolute", top: 0, height: handle.height, width: handle.width, left: { times: "value", percent: 100, plus: -handle.width / 2 }, borderRadius: handle.width / 2, background: color(id, "thumb") },
            when: [
              ...disabled("disabledThumb", "sliderDisabledHandle"),
              ...["focused", "pressed"].map((state) => ({
                if: [state],
                style: { width: narrow, left: { times: "value", percent: 100, plus: -narrow / 2 }, borderRadius: narrow / 2 },
              })),
            ],
          },
        ],
      }],
    },
  };
}

export const CONTROLS = {
  slider,
  button,
  chip,
  checkbox,
  "text-field": textField,
  "progress-bar": progressBar,
  "progress-ring": progressRing,
};
