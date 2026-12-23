// The search field of iOS 26 and what a search bar shows with it: tokens before the words, the
// scope bar under the field, and the list of suggestions while the search is active. The
// places of the words are UIKit's answers; fills, corners and marks come from the host's
// pictures.
import { round } from "../look-facts.mjs";
import { magnifier } from "../shapes.mjs";
import { font, label, text, unmeasured, WEIGHTS } from "./shared.mjs";

const FIELD = "search-field";
const TOKENS = "search-field.tokens";
const SCOPES = "search-field.bar.scopes";
const ICONS = "search-field.bar.icons";
const LIST = "search-field.bar.suggestions-focused";
const endX = ({ x, width }) => x + width;
const endY = ({ y, height }) => y + height;

/// A token: `UISearchToken`, a filled box around its picture and words.
export function token(facts) {
  const { height } = facts.probe(TOKENS, "token.Two");
  const { x: start } = facts.probe(TOKENS, "token.One");
  const [one, two] = ["One", "Two"].map((words) => label(facts, TOKENS, words));
  const icon = facts.case(TOKENS).parts.pictures.at(-1);
  return {
    source: "search",
    open: [unmeasured("A chosen token", "selected")],
    root: {
      name: "token",
      source: "measured",
      style: {
        alignItems: "center",
        height,
        paddingX: round(one.frame.x - start),
        borderRadius: facts.case(TOKENS).parts.cornerRadius,
        whiteSpace: "nowrap",
        ...font(one),
        color: one.color.light,
        background: facts.color("searchToken", TOKENS, "token.One", "color"),
      },
      parts: [
        { name: "icon", style: { marginEnd: round(two.frame.x - endX(icon)) }, slot: "icon" },
        text("label", "label"),
        text("content", "content"),
      ],
    },
  };
}

/// The tokens before the words: where the first starts and the space after each.
function tokens(facts, words) {
  const [one, two] = ["One", "Two"].map((name) => label(facts, TOKENS, name).frame);
  const start = facts.probe(TOKENS, "token.One").x;
  const pad = one.x - start;
  const icon = facts.case(TOKENS).parts.pictures.at(-1);
  if (endX(two) > endX(words)) throw new Error("the measured tokens leave the field");
  return {
    name: "token",
    repeat: "slot:tokens",
    style: { marginEnd: round(icon.x - endX(one) - 2 * pad) },
    when: [{ if: ["first"], style: { marginStart: round(start - words.x) } }],
    slot: "item",
  };
}

/// The scope bar: a glass capsule in the middle under the field, with a capsule behind the
/// chosen scope. `border` is the edge of the field, inside which parts are placed.
function scopeBar(facts, field, border) {
  const { scopesFrame: bar } = facts.case(SCOPES).parts;
  const chosen = facts.probe(SCOPES, "scopeSelected");
  const inset = round(chosen.y - bar.y);
  const one = label(facts, SCOPES, "One");
  const weight = (words) => WEIGHTS[facts.probe(SCOPES, `scopeWeight.${words}`).weight];
  const glass = (token, name, field) => facts.color(token, SCOPES, name, field);
  return {
    name: "scope-bar",
    only: ["slot:scopes"],
    style: { position: "absolute", top: round(bar.y - field.y - border), left: -border, right: -border, justifyContent: "center" },
    parts: [
      {
        name: "scope-track",
        style: { height: bar.height, maxWidth: "100%", borderRadius: bar.height / 2, boxShadow: `inset 0px 0px 0px ${border}px $searchEdge`, background: glass("searchScopes", "scopeFill") },
        parts: [
          {
            name: "scope",
            repeat: "slot:scopes",
            style: { position: "relative", width: bar.width / 2, shrink: 1, minWidth: 0, alignItems: "center", justifyContent: "center", whiteSpace: "nowrap", ...font(one), fontWeight: weight("Two"), color: glass("searchScopeInk", "scopeInk", "color") },
            when: [{ if: ["current:scope"], style: { fontWeight: weight("One") } }],
            parts: [
              { name: "scope-chosen", only: ["current:scope"], style: { position: "absolute", top: inset, bottom: inset, left: inset, right: inset, borderRadius: chosen.height / 2, background: glass("searchScope", "scopeSelected", "color") } },
              { name: "scope-label", style: { position: "relative", minWidth: 0, lineHeight: one.frame.height, marginTop: round(2 * (one.frame.y - bar.y) + one.frame.height - bar.height) }, slot: "item" },
            ],
          },
        ],
      },
    ],
  };
}

/// The list of suggestions of an active search, as wide as the screen: rows between lines, the
/// first and the last of which cross the whole width.
function suggestions(facts, field, border) {
  const { width } = facts.frame(LIST);
  const [top, between] = ["rowTop", "rowLine"].map((name) => facts.probe(LIST, name));
  const outside = round((width - (facts.case(SCOPES).parts.fieldFrame.width + width - facts.frame(SCOPES).width)) / 2);
  const line = (style) => ({ position: "absolute", height: top.height, background: facts.color("searchLine", LIST, "rowTop", "color"), ...style });
  return {
    name: "suggestions",
    only: ["slot:suggestions", "focused"],
    style: { position: "absolute", top: round(top.y - field.y - border), left: -(field.x + outside + border), right: -(field.x + outside + border), direction: "column", background: facts.color("searchList", LIST, "rowFill") },
    parts: [
      {
        name: "suggestion",
        repeat: "slot:suggestions",
        style: { position: "relative", direction: "column" },
        parts: [
          { name: "suggestion-row", slot: "item" },
          { name: "suggestion-line", only: ["!last"], style: line({ bottom: 0, left: between.x, right: between.x }) },
        ],
      },
      { name: "suggestions-start", style: line({ top: 0, left: 0, right: 0 }) },
      { name: "suggestions-end", style: line({ bottom: 0, left: 0, right: 0 }) },
    ],
  };
}

/// The pictures an application puts in a search bar: one in place of the magnifier, and one for
/// the bookmark button at the end. Each stands at its own size around the measured middle.
function pictures(facts, field, border, words) {
  const [icon, button] = facts.case(ICONS).parts.pictures;
  const middle = (one) => round(2 * (one.y - field.y) + one.height - field.height);
  const color = facts.color("searchIcon", ICONS, "magnifier", "color");
  const placeholder = label(facts, ICONS, "Search");
  return {
    icon: { name: "icon", style: { marginStart: round(icon.x - field.x - words.x), marginTop: middle(icon), marginEnd: round(placeholder.frame.x - endX(icon)), color }, slot: "icon" },
    trailing: { name: "trailing", only: ["slot:trailing"], style: { position: "absolute", top: 0, bottom: 0, right: round(endX(field) - endX(button) - border), alignItems: "center", marginTop: middle(button), color }, slot: "trailing" },
  };
}

/// A search field: a glass capsule with a 1-point edge, the magnifier, and the words where the
/// text rect starts. As a `bar`, a UISearchBar, it is taller and stands inside its bar; the
/// scope bar and, while the search is active, the suggestions stand under it.
export function search(facts) {
  const border = 1;
  const { width, height } = facts.frame(FIELD);
  const mark = facts.probe(FIELD, "magnifier");
  const heavy = facts.probe(SCOPES, "magnifier");
  facts.glyph("magnifier", magnifier(mark, "drawn"));
  facts.glyph("magnifierBar", magnifier(heavy, "drawn"));
  const { textRect: words } = facts.case(FIELD).parts;
  const { fieldFrame: field } = facts.case(SCOPES).parts;
  const placeholder = label(facts, SCOPES, "Search");
  const color = facts.color("magnifier", FIELD, "magnifier", "color", { light: facts.probe(FIELD, "fill"), dark: facts.probe(FIELD, "fill", "dark") });
  // Both marks stand a little above the middle of the field.
  const glyph = (name, only, one, box, next) => ({
    name,
    only: [only, "!slot:icon"],
    glyph: name,
    style: { width: one.width, height: one.height, marginTop: round(2 * (one.y - box.y) + one.height - box.height), marginEnd: round(next - endX(one)), color },
  });
  const { icon, trailing } = pictures(facts, field, border, mark);
  return {
    source: "search",
    open: [
      { what: "The glass material: its blur, its shadow and the light along its edge; one measured fill and edge color are drawn" },
      { what: "The magnifier is our own drawing from plain geometry at the measured box and stroke; the symbol UIKit draws has its own curves" },
      { what: "The clear button, which UIKit does not draw in a window off the screen" },
      { if: ["slot:scopes"], what: "The width of a scope bar with long titles; two short titles are measured" },
      { if: ["slot:suggestions"], what: "The lines of SwiftUI's own list of suggestions, which all start 16 points from the edge; UIKit's are drawn" },
    ],
    root: {
      name: "field",
      source: "measured",
      style: { position: "relative", alignItems: "center", width: "fill", height, paddingStart: mark.x - border, paddingEnd: round(width - endX(words) - border), borderRadius: height / 2, borderWidth: border, borderStyle: "solid", borderColor: facts.color("searchEdge", FIELD, "edge"), background: facts.color("searchFill", FIELD, "fill"), color: "$label" },
      when: [
        { if: ["variant:bar"], style: { height: field.height, borderRadius: field.height / 2, width: { percent: 100, plus: -2 * field.x }, marginStart: field.x } },
        { if: ["slot:scopes"], style: { marginBottom: round(facts.frame(SCOPES).height - endY(field)) } },
      ],
      parts: [
        glyph("magnifier", "!variant:bar", mark, { y: 0, height }, words.x),
        glyph("magnifierBar", "variant:bar", heavy, field, placeholder.frame.x),
        icon,
        tokens(facts, words),
        text("text", "text"),
        { ...text("placeholder", "placeholder", { color: "$placeholderText" }), when: [{ if: ["variant:bar"], style: font(placeholder) }] },
        text("content", "content"),
        trailing,
        scopeBar(facts, field, border),
        suggestions(facts, field, border),
      ],
    },
  };
}
