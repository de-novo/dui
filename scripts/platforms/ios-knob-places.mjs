// Where the controls with parts of glass stand on the page `knobs` of ios-panels-host (Knobs.swift),
// which shows them all at once. `stands` names the case of the UIKit host that is the same control:
// the runtime of an iPhone without a device leaves the knob out of its picture, so the look takes
// the color of the knob from here.
const COLUMNS = [20, 210];
const place = (column, row, width, height) => ({ screen: "knobs", frame: { x: COLUMNS[column], y: 100 + 60 * row, width, height }, margin: 8, window: [-7, -7] });
const SLIDER = { minimum: 0, maximum: 1, value: 0.3 };
const NAMES = ["One", "Two", "Three"];

const slider = (column, states) => ({ kind: "slider", ...place(column, 0, 160, 34), states, numbers: SLIDER, points: { thumb: [55, 17] } });
const toggle = (column, row, states) => ({ kind: "switch", ...place(column, row, 63, 28), states, points: { knob: [states.includes("checked") ? 42 : 21, 14] } });
const segments = (column, row, more) => ({ kind: "segmented-control", ...place(column, row, 165, 32), points: { selected: [12, 5] }, ...more });
/// Segments of which one is turned off, with the first one chosen.
const partOff = (off) => ({ slots: { content: NAMES.map((name, at) => ({ kind: "segment", slots: { label: [name] }, numbers: at === off ? { off: 1 } : {}, ...(at === 0 ? { state: ["selected"] } : {}) })) } });
const button = (column, variant) => ({ kind: "button", variant, size: "medium", ...place(column, 6, 75, 34), slots: { label: ["Button"] } });

export const KNOBS = {
  "knob-slider": { ...slider(0, []), stands: "slider" },
  "knob-slider-disabled": { ...slider(1, ["disabled"]), stands: "slider-disabled" },
  "knob-switch-checked": { ...toggle(0, 1, ["checked"]), stands: "switch-checked" },
  "knob-switch": { ...toggle(1, 1, []), stands: "switch" },
  "knob-switch-checked-disabled": { ...toggle(0, 2, ["checked", "disabled"]), stands: "switch-checked-disabled" },
  "knob-switch-disabled": { ...toggle(1, 2, ["disabled"]), stands: "switch-disabled" },
  "knob-segments": { ...segments(0, 3, { texts: { segments: NAMES }, numbers: { index: 0 } }), stands: "segmented-control" },
  "knob-segments-disabled": { ...segments(1, 3, { texts: { segments: NAMES }, numbers: { index: 0 }, states: ["disabled"] }), stands: "segmented-control-disabled" },
  "knob-segments-selected-off": { ...segments(0, 4, partOff(0)), stands: "segmented-control.selected-disabled" },
  "knob-segments-part-off": { ...segments(1, 4, partOff(1)), stands: "segmented-control.part-disabled" },
  "knob-button-glass": button(0, "glass"),
  "knob-button-prominent-glass": button(1, "prominent-glass"),
};
