import { android } from "../../../adapters/native-map/rust.mts";
// Checkboxes, radio buttons, switches and chips.
const { ROUND, SELF_DRAWN, clone, extend, halo, layered, part, rule, text } = android.older;

/// Nothing was drawn under a pointer.
const NOT_POINTED_AT = {
  if: ["hovered"],
  what: "The highlight under a pointer was not drawn by the host",
};

const isLayer = ({ name }) => ["hover", "press", "focus"].includes(name);

/// The round highlight of a mark: gray, and in the second color once it is checked.
function highlighted(target) {
  const states = [
    ["press", ["pressed", "!disabled"], "$pressed", "$checkedPressed"],
    ["focus", ["focused", "!disabled", "!pressed"], "$focused", "$secondary/0.12"],
  ].map(([name, only, plain, checked]) => ({
    name,
    only,
    style: { inset: 0, borderRadius: ROUND, background: plain },
    when: [rule(["checked"], { background: checked })],
  }));
  target.parts = [...states, ...target.parts.filter((one) => !isLayer(one))];
}

/// The line of a mark lets nothing through: it is mixed with the color of the page.
const lined = (facts, id) => {
  const seen = (state, x, color) => {
    for (const scheme of ["light", "dark"]) {
      const [, , paint] = facts
        .probe(`${id}${state}`, "row", scheme)
        .find(([start, length]) => start <= x && x < start + length);
      if (!facts.shows(color, paint, scheme)) throw new Error(`${id}${state} is not ${color}`);
    }
  };
  const x = id === "checkbox" ? 15.5 : 7;
  seen("", x, "$mark");
  seen("-disabled", x, "$markDisabled");
  seen("-checked", x, "$secondary");
  seen("-checked-disabled", x, "$markDisabled");
};

/// The box is one picture with a hole where the mark is, and a mixed one looks as if nothing
/// was chosen.
export function checkbox({ newer, facts }) {
  lined(facts, "checkbox");
  return extend(newer.checkbox, (entry) => {
    const { root } = entry;
    highlighted(part(root, "touch"));
    const box = part(root, "box");
    box.style = { alignItems: "center", justifyContent: "center", square: 18, borderRadius: 2 };
    delete box.when;
    box.parts = [
      {
        name: "ring",
        only: ["!checked"],
        style: { inset: 0, borderRadius: 2, border: 2, borderColor: "$mark" },
        when: [rule(["disabled"], { borderColor: "$markDisabled" })],
      },
      {
        name: "fill",
        only: ["checked"],
        style: { inset: 0, color: "$secondary" },
        when: [rule(["disabled"], { color: "$markDisabled" })],
        glyph: "checkedBox",
      },
    ];
    entry.open = [NOT_POINTED_AT];
  });
}

export function radioButton({ newer, facts }) {
  lined(facts, "radio-button");
  return extend(newer["radio-button"], (entry) => {
    const { root } = entry;
    highlighted(part(root, "touch"));
    const [ring, dot] = [part(root, "ring"), part(root, "dot")];
    ring.style.borderColor = "$mark";
    ring.when = [
      rule(["checked"], { borderColor: "$secondary" }),
      rule(["disabled"], { borderColor: "$markDisabled" }),
    ];
    dot.style.background = "$secondary";
    dot.when = [rule(["disabled"], { background: "$markDisabled" })];
    entry.open = [NOT_POINTED_AT];
  });
}

/// The switch of appcompat in the colors of the library: a knob over a lower track.
export function toggleSwitch({ views, facts }) {
  const { width, height } = facts.size("switch");
  facts.paint("switch-disabled", "thumb", "$switchThumb");
  const entry = clone(views.switch);
  const { root } = entry;
  Object.assign(root.style, { minHeight: height, minWidth: width, color: "$onSurface" });
  root.when = [
    rule(["!slot:label|content"], { justifyContent: "end" }),
    rule(["disabled"], { color: "$onSurface/0.38" }),
  ];
  for (const name of ["label", "content"]) part(root, name).type = "bodyMedium";
  part(root, "label").style.letterSpacing = 0;
  const [box, track, thumb] = ["box", "track", "thumb"].map((name) => part(root, name));
  const room = facts.size("switch-label").width - facts.label("switch-label").frame.width;
  box.style = { width: room, height: 20 };
  track.style = {
    ...track.style,
    left: 4,
    width: 32,
    top: 3,
    background: "$switchTrack",
  };
  track.when = [
    rule(["checked"], { background: "$switchTrackChecked" }),
    rule(["disabled"], { background: "$switchTrackDisabled" }),
    rule(["disabled", "checked"], { background: "$switchTrackCheckedDisabled" }),
  ];
  thumb.style = { ...thumb.style, left: 0, top: 0, background: "$switchThumb" };
  thumb.when = [
    rule(["checked"], { left: 20, background: "$switchThumbChecked" }),
    rule(["disabled", "checked"], { background: "$switchThumbCheckedDisabled" }),
  ];
  const lies = [
    ["press", ["pressed", "!disabled"], "$pressed", "$checkedPressed"],
    ["focus", ["focused", "!disabled", "!pressed"], "$focused", "$secondary/0.12"],
  ].flatMap(([name, only, plain, checked]) => [
    halo(name, [...only, "!checked"], plain, { left: -10, top: -10 }),
    halo(name, [...only, "checked"], checked, { left: 10, top: -10 }),
  ]);
  box.parts = [...lies, track, thumb];
  entry.open = [NOT_POINTED_AT];
  return entry;
}

/// The mark of a chosen chip: a plain check, or one in a gray circle on a chip of the user's.
const marks = () => {
  const [filter, input] = ["variant:filter", "!variant:filter|choice"];
  const only = (variant) => [variant, "selected", "!slot:icon|avatar"];
  return [
    { name: "check", only: only(filter), style: { square: 24, color: "#000000" }, glyph: "chipCheck" },
    {
      name: "check",
      only: only(input),
      style: { square: 24, borderRadius: ROUND, background: "#19191980", color: "#ffffff" },
      parts: [{ name: "mark", style: { square: 24 }, glyph: "chipCircledCheck" }],
    },
  ];
};

export function chip({ facts }) {
  const { frame } = facts.label("chip.assist");
  const chosen = facts.label("chip.filter-selected").frame;
  const side = frame.x;
  const states = [
    ["hover", ["hovered", "!disabled", "!pressed", "!focused"], "$onSurface/0.04"],
    ["press", ["pressed", "!disabled"], "$onSurface/0.1"],
    ["focus", ["focused", "!disabled", "!pressed"], "$onSurface/0.12"],
  ].map(([name, only, background]) => ({
    name,
    only,
    style: { inset: 0, borderRadius: ROUND, background },
  }));
  layered(facts, [
    ["chip.assist-focused", "fill", "$onSurface/0.12 over $chip"],
    ["chip.assist-pressed", "fill", "$onSurface/0.1 over $chip"],
    ["chip.filter-selected-disabled", "fill", "$chipDisabled"],
    ["chip.input-selected", "fill", "$chipSelected"],
  ]);
  const led = rule(["slot:icon|avatar"], { paddingStart: 4 });
  return {
    root: {
      name: "container",
      type: "bodyMedium",
      style: {
        alignItems: "center",
        justifyContent: "center",
        height: 32,
        minInteractiveSize: facts.size("chip.assist").height,
        paddingX: side,
        gap: 8,
        borderRadius: ROUND,
        background: "$chip",
        color: facts.textColor("chip.assist", "$onChip"),
      },
      when: [
        led,
        rule(["selected", "!variant:choice"], { background: "$chipSelected", paddingStart: chosen.x - 24 - 8 }),
        rule(["selected", "variant:choice"], {
          background: "$chipChosen",
          color: facts.textColor("chip.choice-selected", "$primary"),
        }),
        rule(["variant:input"], { paddingEnd: 8 }),
        rule(["pressed"], { elevation: facts.node("chip.assist-pressed", "Chip").elevation }),
        rule(["disabled"], {
          background: "$chipDisabled",
          color: facts.textColor("chip.assist-disabled", "$onChipDisabled"),
          elevation: 0,
        }),
      ],
      parts: [
        ...states,
        { name: "avatar", slot: "avatar", style: { square: 24, borderRadius: ROUND, overflow: "hidden" } },
        { name: "icon", slot: "icon", style: { square: 24 } },
        ...marks(),
        text("content", "bodyMedium", { fontExtentPadding: "none", ...SELF_DRAWN }),
        text("label", "bodyMedium", { fontExtentPadding: "none", ...SELF_DRAWN }),
        { name: "trailing-icon", slot: "trailing-icon", style: { square: 18 } },
        {
          name: "remove",
          only: ["variant:input", "!slot:trailing-icon"],
          style: { square: 18, color: "$onChip" },
          when: [
            ...["pressed", "focused", "hovered"].map((state) => rule([state], { color: "$onSurface" })),
            rule(["disabled"], { color: "$onSurface/0.21" }),
          ],
          glyph: "chipClose",
        },
      ],
    },
  };
}
