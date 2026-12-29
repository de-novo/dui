import { android } from "../../../adapters/native-map/rust.mts";
// Buttons, groups of buttons and floating ones.
const {
  ON_COLOR,
  ON_SURFACE,
  ROUND,
  icon,
  layered,
  layers,
  recolored,
  rule,
  text,
} = android.older;

/// A button is 36dp high in a view of 48dp. Its shadow grows while it is pointed at, has the
/// focus or is touched.
export function button({ facts }) {
  const over = ([share]) => `$onPrimary/${share} over $primary`;
  layered(facts, [
    ["button-hovered", "fill", over([ON_COLOR.hovered])],
    ["button-pressed", "fill", over([ON_COLOR.pressed])],
    ["button-focused", "fill", over([ON_COLOR.focused])],
    ["button-disabled", "fill", "$onSurface/0.12"],
    ["button.text-hovered", "fill", `$primary/${ON_SURFACE.hovered}`],
    ["button.text-pressed", "fill", `$primary/${ON_SURFACE.pressed}`],
    ["button.text-focused", "fill", `$primary/${ON_SURFACE.focused}`],
  ]);
  const flat = "variant:unelevated|outlined|text|button-bar";
  const clear = "variant:outlined|text|button-bar";
  const states = layers("$onPrimary", ON_COLOR);
  recolored(states, clear, "$primary", ON_SURFACE);
  // The ripple covers the line of the button too.
  for (const one of states) one.when.push(rule(["variant:outlined"], { inset: -1 }));
  const raised = (id) => facts.elevation(id);
  return {
    root: {
      name: "container",
      type: "labelLarge",
      style: {
        alignItems: "center",
        justifyContent: "center",
        height: 36,
        minWidth: facts.size("button.text").width,
        minInteractiveSize: facts.size("button").height,
        paddingX: facts.label("button").frame.x,
        gap: 8,
        borderRadius: 4,
        background: "$primary",
        color: facts.textColor("button", "$onPrimary"),
        elevation: raised("button"),
      },
      when: [
        rule(["slot:icon"], { paddingStart: 12 }),
        rule([clear], { background: "#00000000", color: "$primary" }),
        rule(["variant:outlined"], { border: 1, borderColor: "$onSurface/0.12", paddingX: 15 }),
        rule(["variant:outlined", "slot:icon"], { paddingStart: 11 }),
        rule(["variant:text|button-bar"], { paddingX: 8, gap: 4 }),
        rule(["variant:button-bar"], {
          minWidth: facts.view("alert-dialog", "MaterialButton", 1).width,
        }),
        ...["hovered", "focused"].map((state) =>
          rule([state], { elevation: raised(`button-${state}`) }),
        ),
        rule(["pressed"], { elevation: raised("button-pressed") }),
        rule([flat], { elevation: 0 }),
        rule(["disabled"], {
          color: facts.textColor("button-disabled", "$onSurface/0.38"),
          elevation: 0,
        }),
        rule(["disabled", `!${clear}`], { background: "$onSurface/0.12" }),
      ],
      parts: [
        ...states,
        icon(18),
        text("content", "labelLarge"),
        text("label", "labelLarge"),
      ],
    },
  };
}

const CORNERS = {
  first: { borderTopLeftRadius: 4, borderBottomLeftRadius: 4 },
  last: { borderTopRightRadius: 4, borderBottomRightRadius: 4 },
};

/// A button of a group. The chosen one has its own line all around, over those next to it.
export function segment({ facts }) {
  const ends = Object.entries(CORNERS).map(([end, style]) => rule([end], style));
  return {
    root: {
      name: "container",
      type: "labelLarge",
      style: {
        alignItems: "center",
        justifyContent: "center",
        height: 36,
        minWidth: facts.view("segmented-control", "MaterialButton").width,
        paddingX: 16,
        color: facts.textColor("segmented-control", "$onSurface/0.6"),
        grow: 1,
      },
      when: [
        rule(["selected"], {
          background: "$primary/0.08",
          color: facts.textColor("segmented-control", "$primary", 1),
        }),
        rule(["disabled"], { color: "$onSurface/0.38" }),
        ...ends,
      ],
      parts: [
        ...layers("$primary", ON_SURFACE),
        {
          name: "outline",
          only: ["selected"],
          style: { position: "absolute", inset: 0, border: 1, borderColor: "$primary" },
          when: ends,
        },
        icon(18, "selected-icon"),
        icon(18),
        text("content", "labelLarge"),
        text("label", "labelLarge"),
      ],
    },
  };
}

export function segmentedControl({ facts }) {
  const [first, second] = [0, 1].map((at) => facts.view("segmented-control", "MaterialButton", at));
  const line = "$onSurface/0.12";
  return {
    root: {
      name: "row",
      style: { height: 36, minInteractiveSize: facts.size("segmented-control").height },
      parts: [
        {
          name: "outline",
          style: { position: "absolute", inset: 0, border: 1, borderColor: line, borderRadius: 4 },
        },
        {
          name: "item",
          repeat: "slot:content",
          when: [rule(["!first"], { marginStart: second.x - first.width })],
          parts: [
            {
              name: "line",
              only: ["!last"],
              style: { position: "absolute", right: 0, top: 1, bottom: 1, width: 1, background: line },
            },
            { name: "segment", slot: "item", style: { grow: 1 } },
          ],
        },
      ],
    },
  };
}

/// A floating button is a circle in the second color, and one with a text half round.
export function floatingButton({ facts }) {
  const id = "floating-action-button";
  const over = (share) => `$onSecondary/${share} over $secondary`;
  layered(facts, [
    [`${id}-hovered`, "fill", over(ON_COLOR.hovered)],
    [`${id}-pressed`, "fill", over(ON_COLOR.pressed)],
    [`${id}-focused`, "fill", over(ON_COLOR.focused)],
  ]);
  const extended = facts.size(`${id}.extended`);
  const { width: picture } = facts.drawable(id, "FloatingActionButton", "image");
  return {
    root: {
      name: "container",
      type: "labelLarge",
      style: {
        alignItems: "center",
        justifyContent: "center",
        height: facts.size(id).height,
        minWidth: facts.size(id).width,
        minInteractiveSize: 48,
        gap: 12,
        borderRadius: ROUND,
        background: "$secondary",
        color: facts.textColor(`${id}.extended`, "$onSecondary"),
        elevation: facts.elevation(id),
      },
      when: [
        rule(["size:small"], { height: 40, minWidth: 40 }),
        rule(["slot:label"], {
          height: extended.height,
          minWidth: extended.width,
          paddingX: 20,
        }),
        rule(["slot:label", "slot:icon"], { paddingStart: 12 }),
        ...["hovered", "focused"].map((state) =>
          rule([state], { elevation: facts.elevation(`${id}-${state}`) }),
        ),
        rule(["pressed"], { elevation: facts.elevation(`${id}-pressed`) }),
        rule(["disabled"], {
          background: "$onSurface/0.12",
          color: "$onSurface/0.38",
          elevation: 0,
        }),
      ],
      parts: [
        ...layers("$onSecondary", ON_COLOR),
        icon(picture),
        icon(picture, "content"),
        text("label", "labelLarge"),
      ],
    },
  };
}
