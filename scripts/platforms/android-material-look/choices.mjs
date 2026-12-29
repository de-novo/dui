import { android } from "../../../adapters/native-map/rust.mts";
// Checkboxes, radio buttons, switches, chips and groups of buttons.
const { SELF_DRAWN, agrees, extend, halo, paddingOf, part, restyle, rule } = android.material;

/// What the finger or the focus is about to change to colors the highlight: a mark that is not
/// checked gets the accent color under the finger and the text color with the focus, and one
/// that is checked the other way round.
function highlights(root, facts, id) {
  const [text, accent] = ["$onSurface/0.1", "$primary/0.1"];
  part(root, "press").style.background = accent;
  part(root, "press").when = ["checked", "mixed"].map((state) =>
    rule([state], { background: text }),
  );
  part(root, "focus").style.background = facts.paint(`${id}-focused`, "halo", text);
  part(root, "focus").when = ["checked", "mixed"].map((state) =>
    rule([state], {
      background: facts.paint(`${id}-checked-focused`, "halo", accent),
    }),
  );
}

/// The text of a mark stands 32dp from the start of the view, the mark in the middle of that.
function labelled(root, facts, id, only) {
  const label = facts.label(`${id}-label`).frame;
  const touch = part(root, "touch");
  const words = part(root, "label");
  words.type = "bodyMedium";
  words.style = { ...words.style, color: "$onSurface" };
  root.style = { ...root.style, justifyContent: "start" };
  const start = label.x / 2 - touch.style.square / 2;
  const style = {
    marginStart: start,
    marginEnd: label.x - start - touch.style.square,
  };
  if (only) (touch.when ??= []).push(rule(only, style));
  else touch.style = { ...touch.style, ...style };
}

export function checkbox({ base, facts }) {
  return extend(base.checkbox, ({ root }) => {
    highlights(root, facts, "checkbox");
    labelled(root, facts, "checkbox", ["slot:label"]);
    root.when = [...(root.when ?? []), rule(["!slot:label"], { justifyContent: "center" })];
    part(root, "mark").glyph = "materialCheck";
    part(root, "dash").glyph = "materialDash";
  });
}

/// A radio button without a text stands where one with a text does, not in the middle.
export function radioButton({ base, facts }) {
  return extend(base["radio-button"], ({ root }) => {
    highlights(root, facts, "radio-button");
    labelled(root, facts, "radio-button");
  });
}

/// The knob keeps its size under the finger and gets a highlight, which lies below the track.
export function toggleSwitch({ base }) {
  return extend(base.switch, ({ root }) => {
    part(root, "label").type = "bodyMedium";
    const [track, handle] = [part(root, "track"), part(root, "handle")];
    handle.when = [
      ...handle.when.filter((one) => !one.if.includes("pressed")),
      rule(["pressed", "!checked", "!disabled"], {
        background: "$onSurfaceVariant",
      }),
      rule(["pressed", "checked", "!disabled"], {
        background: "$primaryContainer",
      }),
    ];
    const at = (x) => ({ left: x - 20, top: -4 });
    const lies = [
      ["press", "pressed", "Pressed"],
      ["focus", "focused", "Focused"],
    ].flatMap(([name, state, token]) => [
      halo(name, [state, "!disabled", "!checked"], `$switch${token}`, at(16)),
      halo(name, [state, "!disabled", "checked"], `$switchChecked${token}`, at(36)),
    ]);
    const face = { ...track, name: "track", style: { ...track.style } };
    Object.assign(track, {
      name: "box",
      style: { width: track.style.width, height: track.style.height },
      parts: [...lies, face],
    });
    delete track.when;
  });
}

export function chip({ base, facts }) {
  return extend(base.chip, ({ root }) => {
    const [label, closed] = [
      facts.label("chip.filter-selected").frame,
      facts.label("chip.input").frame,
    ];
    const end = facts.size("chip.input").width - closed.x - closed.width;
    restyle(root, ["label", "content"], {
      fontExtentPadding: paddingOf(facts.label("chip.assist")),
      ...SELF_DRAWN,
    });
    const icon = part(root, "check").style.square;
    part(root, "check").glyph = "materialChipCheck";
    const isFilled = (one) => one.if.includes("disabled") && one.if.includes("selected");
    root.when = root.when.filter((one) => !isFilled(one));
    // The line of the chip counts to its padding.
    root.when.find(
      (one) => one.if.includes("variant:filter") && one.if.includes("selected"),
    ).style.paddingStart = 7;
    root.when.push(
      rule(["variant:filter", "selected"], {
        gap: agrees(6, label.x - 8 - icon, "the gap after the check"),
      }),
      rule(["variant:input"], {
        paddingStart: closed.x - 1,
        paddingEnd: agrees(7, end - icon - 8 - 1, "the room after the close mark"),
      }),
      rule(["focused", "!disabled"], { borderColor: "$onSurfaceVariant" }),
      rule(["disabled", "selected"], {
        background: "#00000000",
        borderColor: "$onSurface/0.12",
      }),
    );
  });
}

/// Two buttons next to each other share a line, and the chosen one has no mark.
export function segment({ base, facts }) {
  return extend(base.segment, ({ root }) => {
    const [button, label] = [
      facts.view("segmented-control", "MaterialButton"),
      facts.label("segmented-control", 1).frame,
    ];
    root.parts = root.parts.filter((one) => one.name !== "check");
    root.style = {
      ...root.style,
      minWidth: button.width,
      paddingX: facts.label("button").frame.x,
      grow: 1,
    };
    root.when = root.when
      .map((one) => ({
        ...one,
        style: Object.fromEntries(
          Object.entries(one.style).filter(([name]) => name !== "paddingEnd"),
        ),
      }))
      .filter((one) => Object.keys(one.style).length);
    if (label.width > button.width)
      throw new Error("a button of the group is narrower than its text");
  });
}

export function segmentedControl({ base }) {
  return extend(base["segmented-control"], ({ root }) => {
    const { display, gridAutoFlow, gridAutoColumns, ...style } = root.style;
    if (!display || !gridAutoFlow || !gridAutoColumns)
      throw new Error("the group is no longer a grid");
    root.style = style;
    // A button lies over the outline of the one before it, and its own outline is all of the line.
    const item = part(root, "item");
    delete item.slot;
    item.when = [rule(["!first"], { marginStart: -1 })];
    item.parts = [
      { name: "segment", slot: "item", style: { grow: 1 } },
      {
        name: "line",
        only: ["!first"],
        style: {
          position: "absolute",
          left: 0,
          top: 0,
          bottom: 0,
          width: 1,
          background: "$outline",
        },
        when: [rule(["disabled"], { background: "$onSurface/0.12" })],
      },
    ];
  });
}
