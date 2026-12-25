// The chips of Compose. They show what the app puts into them and nothing of their own: no check
// in a chosen filter chip and no cross in an input chip. An icon keeps the size that it has.
import { answer, extend, part } from "./entries.mjs";
import { followContent } from "./state-layers.mjs";

type Style = Record<string, string | number>;
type Rule = { if: string[]; style: Style };
type Part = { name: string; only?: string[]; style: Style; when?: Rule[]; parts?: Part[] };
type Entry = { root: Part };
type Frame = { x: number; y: number; width: number; height: number };
type Measured = { colors: Record<string, string>; border: { color: string } };
type Case = { parts: { frames: Record<string, Frame>; labels: { frame: Frame }[] } };
type Facts = { cases: Record<string, Case> };
type Tokens = { of(color: { light: string; dark: string }): string };

/// The variants, and whether a chip of each can be chosen.
const VARIANTS: Record<string, boolean[]> = {
  filter: [false, true],
  input: [false, true],
  assist: [false],
  suggestion: [false],
};
/// The look draws the border inside the box, where Compose draws it over the padding.
const BORDER = 1;

/// One rule for each variant in each state that has colors of its own.
function rules(style: (variant: string, selected: boolean, disabled: boolean) => Style): Rule[] {
  return Object.entries(VARIANTS).flatMap(([variant, choices]) =>
    choices.flatMap((selected) =>
      [false, true].map((disabled) => ({
        if: [
          `variant:${variant}`,
          ...(choices.length > 1 ? [selected ? "selected" : "!selected"] : []),
          disabled ? "disabled" : "!disabled",
        ],
        style: style(variant, selected, disabled),
      })),
    ),
  );
}

/// The color of the label or of an icon.
function inkRules(facts: Facts, tokens: Tokens, name: string): Rule[] {
  const capital = name[0]?.toUpperCase() + name.slice(1);
  return rules((variant, selected, disabled) => {
    const fact = disabled ? `disabled${capital}` : selected ? `selected${capital}` : name;
    return {
      color: tokens.of(
        answer(facts, `chip.${variant}-compose`, (one: Measured) => one.colors[fact]),
      ),
    };
  });
}

/// The container and the border, which tell a chosen chip that is disabled from one that is not chosen.
function boxRules(facts: Facts, tokens: Tokens): Rule[] {
  return rules((variant, selected, disabled) => {
    const id = [
      `chip.${variant}-compose`,
      ...(selected ? ["selected"] : []),
      ...(disabled ? ["disabled"] : []),
    ].join("-");
    const fill = selected
      ? disabled
        ? "disabledSelectedContainer"
        : "selectedContainer"
      : disabled
        ? "disabledContainer"
        : "container";
    return {
      background: tokens.of(answer(facts, id, (one: Measured) => one.colors[fill])),
      borderColor: tokens.of(answer(facts, id, (one: Measured) => one.border.color)),
    };
  });
}

function placesOf(facts: Facts, id: string) {
  const found = facts.cases[`chip.${id}`]?.parts;
  if (!found) throw new Error(`no measured chip ${id}`);
  const at = (frame: Frame | undefined) => {
    if (!frame) throw new Error(`a piece of chip ${id} has no frame`);
    return frame;
  };
  return { label: at(found.labels[0]?.frame), frame: (name: string) => at(found.frames[name]) };
}

/// The room beside the outermost piece: less beside an icon, and least beside a picture.
function paddings(facts: Facts): Rule[] {
  const input = placesOf(facts, "input-compose").label.x - BORDER;
  const icon = placesOf(facts, "assist-compose-icons").frame("icon").x - BORDER;
  const avatar = placesOf(facts, "input-compose-avatar").frame("avatar").x - BORDER;
  return [
    { if: ["variant:input"], style: { paddingStart: input, paddingEnd: input } },
    { if: ["slot:icon"], style: { paddingStart: icon } },
    { if: ["slot:avatar"], style: { paddingStart: avatar } },
    { if: ["slot:trailing-icon"], style: { paddingEnd: icon } },
  ];
}

export function chip(base: Entry, facts: Facts, tokens: Tokens): Entry {
  return extend(base, ({ root }: Entry) => {
    const icons = placesOf(facts, "assist-compose-icons");
    const icon = icons.frame("icon");
    Object.assign(root.style, {
      paddingX: placesOf(facts, "assist-compose").label.x - BORDER,
      gap: icons.label.x - icon.x - icon.width,
    });
    root.when = [
      ...paddings(facts),
      ...inkRules(facts, tokens, "label"),
      ...boxRules(facts, tokens),
    ];
    root.parts = root.parts?.filter((one) => !["check", "remove"].includes(one.name)) ?? [];
    followContent(root);
    const middle: Style = { alignItems: "center", justifyContent: "center", shrink: 0 };
    // A picture takes the place of the icon.
    Object.assign(part(root, "icon"), {
      only: ["!slot:avatar"],
      style: middle,
      when: inkRules(facts, tokens, "leading"),
    });
    Object.assign(part(root, "trailing-icon"), {
      style: middle,
      when: inkRules(facts, tokens, "trailing"),
    });
    Object.assign(part(root, "avatar"), {
      style: { ...middle, borderRadius: 9999, overflow: "hidden" },
      when: [{ if: ["disabled"], style: { opacity: 0.38 } }],
    });
  });
}
