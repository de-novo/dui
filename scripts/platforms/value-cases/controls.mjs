// Values that a view hands to the controls in it, and content that is left out of a picture.
import { BLUE, dp, view } from "./given.mjs";

const VIEW = "SwiftUICore.View";
const known = (value) => ({ value });
const fact = ([path, value]) => [`${VIEW}.${path}`, value];

const hosted = (size, child) => ({ size, root: view("SwiftUI", [0, 0, ...size], [], { children: [child] }) });
const button = (facts) => ({ view: "Button", control: { kind: "button", variant: "bordered-accent" }, text: "Button", facts: facts.map(fact) });
const sized = (name) => hosted([120, 60], button([["controlSize(_:)", name]]));

/// Two buttons in a stack that says how large its controls are.
const row = {
  view: "HStack",
  facts: [["SwiftUICore.HStack.init(alignment:spacing:content:)", { alignment: known("center"), spacing: dp(8) }], fact(["controlSize(_:)", "small"])],
  children: [button([]), button([["controlSize(_:)", "large"]])],
};

const text = (facts, content = "Harbour\nBridge\nLantern") => ({
  view: "Text",
  text: content,
  facts: [["font(_:)", { api: "SwiftUICore.Font.title" }], ["foregroundStyle(_:)", { "style.color": known(BLUE) }], ...facts].map(fact),
});

export const controls = {
  "control-size-mini": sized("mini"),
  "control-size-small": sized("small"),
  "control-size-regular": sized("regular"),
  "control-size-large": sized("large"),
  "control-size-extra-large": sized("extraLarge"),
  "control-size-around": hosted([200, 60], row),
  "redacted-line": hosted([160, 60], text([["redacted(reason:)", "placeholder"]], "Harbour")),
  "redacted-lines": hosted([160, 112], text([["redacted(reason:)", "placeholder"]])),
  "redacted-unmarked": hosted([160, 112], text([["redacted(reason:)", "privacy"]])),
  "redacted-private": hosted([160, 112], text([["privacySensitive(_:)", true], ["redacted(reason:)", "privacy"]], "Harbour")),
};
