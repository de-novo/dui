// Values that a view hands to the controls in it, and content that is left out of a picture.
import { BLUE, RED, dp, view } from "./given.mjs";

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

/// A redacted text shows a bar for each letter and each end of a line, and no word. The bar is a
/// glyph of the system font.
const redacted = (height, facts, content) => {
  const child = text(facts, content);
  return { ...hosted([160, height], child), shows: "\u{100bb7}".repeat(child.text.length) };
};

/// Known under Mac Catalyst and on an iPhone.
export const BARS = { of: "dui", what: "The first of two lines of bars reaches the end of the room. dui makes both as wide as their glyphs and centers them." };

/// A control of UIKit in the frame that it has for this width, with a value of the app.
const colored = (type, [width, height], values, facts) => {
  const { facts: frame, ...control } = view(type, [8, 8, width, height], [], { values });
  // UIKit lays out the marks of a slider when its size changes, so the frame comes last.
  const child = { ...control, facts: [...facts.map(([name, value]) => [`UIKit.${type}.${name}`, value]), ...frame] };
  return { size: [width + 16, height + 16], tree: true, root: view("UIView", [0, 0, width + 16, height + 16], [], { children: [child] }) };
};

export const controls = {
  "control-slider-track": colored("UISlider", [160, 34], { value: 0.4 }, [["maximumTrackTintColor", RED]]),
  "control-slider-thumb": colored("UISlider", [160, 34], { value: 0.4 }, [["thumbTintColor", RED]]),
  "control-slider-ticks": colored("UISlider", [160, 34], { value: 0.4 }, [["TrackConfiguration.init(allowsTickValuesOnly:neutralValue:enabledRange:numberOfTicks:)", { numberOfTicks: known(5) }]]),
  "control-slider-tick-places": colored("UISlider", [160, 34], { value: 0.4 }, [["TrackConfiguration.ticks", [0.1, 0.35, 0.8]]]),
  "control-switch-thumb": colored("UISwitch", [63, 28], { isOn: true }, [["thumbTintColor", BLUE]]),
  "control-progress-track": colored("UIProgressView", [160, 4], { progress: 0.4 }, [["trackTintColor", RED]]),
  "control-size-mini": sized("mini"),
  "control-size-small": sized("small"),
  "control-size-regular": sized("regular"),
  "control-size-large": sized("large"),
  "control-size-extra-large": sized("extraLarge"),
  "control-size-around": hosted([200, 60], row),
  "redacted-line": redacted(60, [["redacted(reason:)", "placeholder"]], "Harbour"),
  "redacted-lines": { ...redacted(112, [["redacted(reason:)", "placeholder"]]), gap: BARS },
  "redacted-unmarked": hosted([160, 112], text([["redacted(reason:)", "privacy"]])),
  "redacted-private": redacted(112, [["privacySensitive(_:)", true], ["redacted(reason:)", "privacy"]], "Harbour"),
};
