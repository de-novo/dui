// The ways to choose a time: the dial and the two fields to type into (`MaterialTimePicker`).
import { selector } from "../compose-look/time.mjs";
import { CENTRED, Window, ground, inks, rule, touches } from "./dialogs.mjs";

const [QUIET, INK] = ["$onSurfaceVariant", "$onSurface"];
/// How opaque a pointer, a finger and the focus are.
const TOUCH = [0.08, 0.08, 0.1];

/// What a design gives the picker: the colors of its grounds, texts and lines. `typed` are the
/// ones of the box that is typed into, and `onHand` is that of a number below the disc.
const MATERIAL_3 = {
  ground: "$surfaceContainerHigh",
  title: { ink: QUIET },
  mode: QUIET,
  caption: QUIET,
  box: { ground: "$surfaceContainerHighest", ink: INK, corner: 8 },
  chosen: { ground: "$primaryContainer", ink: "$onPrimaryContainer" },
  typed: { ink: "$onPrimaryContainer", line: "$outline" },
  half: { ground: "$tertiaryContainer", ink: "$onTertiaryContainer", line: "$outline" },
  dial: "$surfaceContainerHighest",
  onHand: "$surface",
  touched: {
    mode: inks(INK, TOUCH),
    box: inks(INK, TOUCH, "$onPrimaryContainer"),
    chosen: inks("$onPrimaryContainer", TOUCH),
    half: inks(QUIET, TOUCH, "$onTertiaryContainer"),
    chosenHalf: inks("$onTertiaryContainer", TOUCH),
  },
};
const HALF = "!variant:twenty-four";
const FULL = "variant:twenty-four";
/// The minutes are being chosen, not the hours.
const MINUTES = "is:minute-dial=1";
/// The twelve numbers of a ring.
const STEPS = 12;
const TURN = 360 / STEPS;
const upTo = (count, name) => Array.from({ length: count }, (_, at) => name(at));

const chosenBox = (name) => (name === "minute" ? MINUTES : `!${MINUTES}`);

/// How high a pressed box stands. It is a chip, and only a pressed one has a shadow.
function raised(facts, name) {
  const [box, resting] = [`time-picker-${name}-pressed`, "time-picker"].map((id) => facts.case(id).parts.nodes.find((one) => one.id === `material_${name}_tv`));
  if (!box.elevation || resting.elevation) throw new Error(`the box of the ${name} is not raised by a finger alone`);
  return box.elevation;
}

/// The box of the hour or the minute, in two colors: one for the part being chosen.
function field(facts, window, design, name, words, box) {
  const chosen = chosenBox(name);
  const [plain, marked] = [design.box, design.chosen];
  const { color: _, ...font } = window.font(words, (name === "minute" ? plain : marked).ink);
  const { box: quiet, chosen: strong } = design.touched;
  facts.paint(window.id, `${name}Box`, (name === "minute" ? plain : marked).ground);
  if (window.id === "time-picker") window.touched(name, name === "minute" ? quiet : strong, (name === "minute" ? plain : marked).ground);
  return {
    name,
    style: {
      ...CENTRED,
      ...font,
      width: box.width,
      height: box.height,
      borderRadius: plain.corner,
      background: plain.ground,
      color: plain.ink,
    },
    when: [
      ...(window.id === "time-picker" ? [rule([`has:touched-${name}`, "pressed"], { elevation: raised(facts, name) })] : []),
      ...touches(name, quiet, plain.ground),
      rule([chosen], { background: marked.ground, color: marked.ink }),
      ...touches(name, strong, marked.ground).map(({ if: when, style }) => rule([chosen, ...when], style)),
    ],
    slot: name,
  };
}

/// The hour, a colon and the minute in a row.
function time(facts, window, design, hour, minute) {
  return {
    name: "time",
    // The row cuts off the shadow of a pressed box.
    style: { position: "absolute", left: hour.x, top: hour.y, width: minute.x + minute.width - hour.x, height: hour.height, overflow: "hidden" },
    parts: [
      field(facts, window, design, "hour", "09", hour),
      {
        name: "separator",
        style: {
          ...CENTRED,
          ...window.font(":", INK),
          width: minute.x - hour.x - hour.width,
          height: hour.height,
        },
        text: ":",
      },
      field(facts, window, design, "minute", "30", minute),
    ],
  };
}

/// The two halves of the day in one outline with a line between them. The lines of the outline
/// lie over the ground of the chosen half, which shows through them where they are see-through.
function period(facts, window, design) {
  const { x, width } = window.named("material_clock_period_toggle");
  const { ground: chosen, ink, line: color } = design.half;
  const { touched } = design;
  const lines = [`${color} over ${chosen} over ${design.ground}`, `${color} over ${design.ground}`];
  const [top, line, end] = facts
    .probe(window.id, "halves")
    .filter(([, , paint]) => lines.some((one) => facts.shows(one, paint, "light")));
  facts.paint(window.id, "chosenHalf", `${chosen} over ${design.ground}`);
  const [start, height] = [line[0] - top[0], end[0] + end[1] - top[0]];
  const half = (name, words, isChosen, from, length) => ({
    name,
    style: {
      ...CENTRED,
      ...window.font("PM", design.title.ink),
      position: "absolute",
      left: 0,
      right: 0,
      top: from,
      height: length,
    },
    when: [
      ...touches(name, touched.half),
      rule([isChosen], { background: chosen, color: window.font("AM", ink).color }),
      ...touches(name, touched.chosenHalf, chosen).map(({ if: when, style }) => rule([isChosen, ...when], style)),
    ],
    text: words,
  });
  return {
    name: "period",
    only: [HALF],
    style: {
      position: "absolute",
      left: x,
      top: top[0],
      width,
      height,
      borderRadius: design.box.corner,
      overflow: "hidden",
    },
    parts: [
      half("am", "AM", "!variant:pm", 0, start + line[1]),
      half("pm", "PM", "variant:pm", start, height - start),
      {
        name: "line",
        style: {
          position: "absolute",
          left: 1,
          right: 1,
          top: start,
          height: line[1],
          background: color,
        },
      },
      {
        name: "outline",
        style: { inset: 0, border: 1, borderColor: color, borderRadius: "inherit" },
      },
    ],
  };
}

/// The title, the button to the other way to choose and the two buttons of the dialog.
const around = (window, { title, mode, touched }, glyph) => [
  window.highlight("toggle", window.named("material_timepicker_mode_button"), touched.mode, 9999),
  window.text("Select time", title.ink, { name: "title", text: "Select time" }, title),
  window.picture("mode", window.named("material_timepicker_mode_button"), glyph, mode),
  ...window.action("cancel", "material_timepicker_cancel_button", "Cancel"),
  ...window.action("confirm", "material_timepicker_ok_button", "OK"),
];

/// The numbers of a ring where the host has them, from the corner of the dial. `from` numbers
/// come before the first one.
function ring(window, dial, from, names) {
  const { nodes } = window.facts.case(window.id).parts;
  const start = nodes.findIndex(({ name }) => name === "ClockHandView") + 1 + from;
  return names.map((words, at) => {
    const { x, y, width } = nodes[start + at].frame;
    return { words, at, box: { x: x - dial.x, y: y - dial.y, width } };
  });
}

function dialParts(facts, design, [half, full, minute]) {
  const dial = (window) => window.named("material_clock_face");
  const size = dial(half).width;
  const paint = () => "$primary";
  facts.run(half.id, "hand", paint());
  const font = half.font("3", INK);
  const chosen = half.font("9", design.onHand).color;
  const numbers = (all, only, is) =>
    all.map(({ words, box }) => ({
      name: "label",
      only,
      style: {
        ...CENTRED,
        ...font,
        position: "absolute",
        left: box.x,
        top: box.y,
        square: box.width,
      },
      when: [rule([is(words)], { color: chosen })],
      text: words,
    }));
  const hours = ["12", ...upTo(STEPS - 1, (at) => `${at + 1}`)];
  const plain = ring(half, dial(half), 0, hours);
  const [outer, inner] = [0, STEPS].map((from) =>
    ring(
      full,
      dial(full),
      from,
      upTo(STEPS, (at) => `${from + at}`),
    ),
  );
  const steps = ring(
    minute,
    dial(minute),
    0,
    upTo(STEPS, (at) => `${at * 5}`.padStart(2, "0")),
  );
  // The hand turns around the middle of the dial, and its disc is where the number above is.
  const hand = (only, [top], rotate) => selector(paint, only, size, top.box, rotate);
  const byHour = { times: "hour", by: TURN };
  const is = (words) => `is:hour=${words}`;
  return [
    hand([HALF, `!${MINUTES}`], plain, byHour),
    ...numbers(plain, [HALF, `!${MINUTES}`], is),
    hand([FULL, `!${MINUTES}`, ...inner.map(({ words }) => `!${is(words)}`)], outer, byHour),
    ...inner.map(({ words, at }) => hand([FULL, `!${MINUTES}`, is(words)], inner, at * TURN)),
    ...numbers([...outer, ...inner], [FULL, `!${MINUTES}`], is),
    hand([MINUTES], steps, { times: "minute", by: TURN / 5 }),
    ...numbers(steps, [MINUTES], (words) => `is:minute=${Number(words)}`),
  ];
}

export function timePicker({ facts }, design = MATERIAL_3) {
  const windows = ["", ".twenty-four", "-minutes"].map(
    (form) => new Window(facts, `time-picker${form}`),
  );
  const [half, full] = windows;
  const [hour, minute] = ["hour", "minute"].map((name) => half.named(`material_${name}_tv`));
  const [dial, whole] = [half, full].map((window) => window.named("material_clock_face"));
  const between = upTo(STEPS, (step) => `!is:minute=${step * 5}`);
  const row = time(facts, half, design, hour, minute);
  const { mode, half: quiet, chosenHalf } = design.touched;
  half.touched("toggle", mode, design.ground);
  half.touched("am", chosenHalf, `${design.half.ground} over ${design.ground}`);
  half.touched("pm", quiet, design.ground);
  return {
    source: "measured",
    open: [
      { if: ["!has:hour"], what: "The hand of the dial; the hour is not known" },
      {
        if: [MINUTES, "has:minute", ...between],
        what: "The part of a number the disc covers, which takes the color of the chosen one",
      },
    ],
    root: {
      name: "picker",
      style: { width: half.frame.width, height: half.frame.height, ...ground(facts, half.id, design.ground) },
      when: [rule([FULL], { width: full.frame.width })],
      parts: [
        ...around(half, design, "materialKeyboard"),
        { ...row, when: [rule([FULL], { left: full.named("material_hour_tv").x })] },
        period(facts, half, design),
        {
          name: "dial",
          style: {
            position: "absolute",
            left: dial.x,
            top: dial.y,
            square: dial.width,
            borderRadius: 9999,
            background: design.dial,
          },
          when: [rule([FULL], { left: whole.x })],
          parts: dialParts(facts, design, windows),
        },
      ],
    },
  };
}

export function timeInput({ facts }, design = MATERIAL_3) {
  const [half, full] = ["time-input", "time-input.twenty-four"].map((id) => new Window(facts, id));
  const [hour, minute] = [0, 1].map((at) => half.view("Chip", at));
  const row = time(facts, half, { ...design, chosen: { ...design.chosen, ...design.typed } }, hour, minute);
  for (const one of row.parts.filter(({ slot }) => slot))
    one.when.push(rule([chosenBox(one.name)], { border: 1, borderColor: design.typed.line }));
  return {
    source: "measured",
    root: {
      name: "input",
      style: { width: half.frame.width, height: half.frame.height, ...ground(facts, half.id, design.ground) },
      when: [rule([FULL], { width: full.frame.width })],
      parts: [
        ...around(half, design, "materialClock"),
        row,
        ...["Hour", "Minute"].map((words) =>
          half.text(words, design.caption, { name: "caption", text: words }),
        ),
        period(facts, half, design),
      ],
    },
  };
}
