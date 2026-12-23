// The alert of UIAlertController. The texts and their places are the labels' answers; the panel
// and the buttons come from the host's pictures. Mac Catalyst lays the alert out as UIKit does
// and puts it on the panel a Mac window has.
import { round } from "../look-facts.mjs";
import { cornerAt, font, label, text, tinted, type } from "./shared.mjs";

const [WHOLE, PREFERRED, TITLE] = ["alert-dialog", "alert-dialog.preferred", "alert-dialog.title"];
const [DISABLED, OFF] = ["alert-dialog.disabled", "alert-dialog.preferred-disabled"];
const end = ({ y, height }) => y + height;

export function alertDialog(facts) {
  const { width, height } = facts.frame(WHOLE);
  const [title, message] = ["Title", "Message"].map((words) => label(facts, WHOLE, words));
  const [first, second, last] = ["Delete", "Other", "Cancel"].map((words) => facts.probe(WHOLE, `button.${words}`));
  const alone = label(facts, TITLE, "Title");
  const gap = facts.probe(TITLE, "button.OK").y - end(alone.frame);
  const { cornerRadius } = facts.case(WHOLE).parts;
  const edge = facts.probe(WHOLE, "edge", "dark");
  const own = (token, name, field) => facts.color(token, WHOLE, name, field);
  const line = (one, words) => ({ ...font(one), lineHeight: one.frame.height, color: own(`alert${words}`, `ink.${words}`, "color") });
  return {
    source: "alert",
    open: [
      { what: "The panel's shadow and blur, which belong to its window" },
      { what: "Two short actions side by side, as an iPhone shows them; Mac Catalyst stacks every action" },
    ],
    root: {
      name: "surface",
      source: "catalyst",
      style: { direction: "column", width, borderRadius: cornerRadius, overflow: "hidden", background: own("alertSurface", "surface"), color: "$label", paddingTop: title.frame.y, paddingBottom: round(height - end(last)) },
      parts: [
        {
          name: "head",
          only: ["slot:title|text|content"],
          style: { direction: "column", marginStart: title.frame.x, marginEnd: round(width - title.frame.x - title.frame.width) },
          parts: [
            {
              name: "title",
              style: { ...line(alone, "Title"), justifyContent: "center", textAlign: "center" },
              when: [{ if: ["slot:text|content"], style: { ...font(title), justifyContent: "start", textAlign: "start" } }],
              slot: "title",
            },
            { name: "text", style: { ...line(message, "Message"), marginTop: round(message.frame.y - end(title.frame)) }, slot: "text" },
            { name: "content", style: { direction: "column", marginTop: round(message.frame.y - end(title.frame)) }, slot: "content" },
          ],
        },
        {
          name: "actions",
          only: ["slot:actions"],
          style: { direction: "column", marginTop: gap, marginStart: first.x, marginEnd: first.x, gap: round(second.y - end(first)) },
          when: [{ if: ["slot:text|content"], style: { marginTop: round(first.y - end(message.frame)) } }],
          slot: "actions",
        },
        {
          name: "edge",
          style: { position: "absolute", left: 0, top: 0, right: 0, bottom: 0, borderRadius: cornerRadius, borderWidth: edge.height, borderStyle: "solid", borderColor: own("alertEdge", "edge", "color") },
        },
      ],
    },
  };
}

export function alertAction(facts) {
  const plain = facts.probe(WHOLE, "button.Other");
  const [title, strong] = [label(facts, WHOLE, "Other"), label(facts, PREFERRED, "OK")];
  const { x } = facts.probe(PREFERRED, "button.OK");
  const corner = facts.probe(PREFERRED, "corner.OK");
  const { y } = facts.probe(PREFERRED, "button.OK");
  return {
    source: "alert",
    root: {
      name: "action",
      source: "measured",
      style: { alignItems: "center", justifyContent: "center", width: "fill", height: plain.height, borderRadius: plain.height / 2, background: facts.color("alertButton", WHOLE, "button.Other", "color"), ...type(facts, "alertAction", title) },
      when: [
        { if: ["variant:destructive"], style: { color: facts.color("alertDestructive", WHOLE, "ink.Delete", "color") } },
        {
          if: ["variant:preferred"],
          style: {
            ...font(strong),
            borderRadius: Math.round(cornerAt(corner.x - x, corner.at.y - y)),
            background: tinted(facts, "alertPreferredFill", PREFERRED, "button.OK", "color"),
            color: facts.color("alertPreferred", PREFERRED, "ink.OK", "color", undefined, { inactive: false }),
          },
        },
        { if: ["disabled"], style: { color: facts.color("alertActionDisabled", DISABLED, "ink.Other", "color") } },
        { if: ["variant:destructive", "disabled"], style: { color: facts.color("alertDestructiveDisabled", DISABLED, "ink.Delete", "color") } },
        { if: ["variant:preferred", "disabled"], style: { color: facts.color("alertPreferredDisabled", OFF, "ink.OK", "color", undefined, { inactive: false }) } },
      ],
      parts: [text("label", "label"), text("content", "content")],
    },
  };
}
