// Where the pictures of the sheets and the alerts of iOS are read (ios-panels-host/Sheets.swift), in
// points from the corner of each. A sheet covers the screen, which iOS dims behind it, so its case is
// the whole screen, without the status bar of the device.
const SCREEN = { x: 0, y: 0, width: 402, height: 874 };
const PLAIN = { light: "#ffffff", dark: "#000000" };
const WHITE = { light: "#ffffff", dark: "#ffffff" };
const sheet = (more) => ({ kind: "bottom-sheet", frame: SCREEN, statusBar: 62, page: PLAIN, ...more, points: { scrim: [201, 100], ...more.points } });

/// What the application puts on its sheets: a block near the corner of a UIView, and one in the middle
/// of a page of SwiftUI, which stands on a white page of its own in both schemes.
const CORNER = { slots: { content: [{ at: [40, 60], block: { color: "#000000", width: 20, height: 20 } }] } };
const MIDDLE = { page: WHITE, slots: { content: [{ block: { color: "#000000", width: 120, height: 80 } }] } };
const BLUE = "#3366ff";
const numbers = (given) => ({ numbers: given });

/// The three pixels of the light in the lower edge of a sheet that floats.
const RIM = { "rim.0": [201, 865.83], "rim.1": [201, 865.5], "rim.2": [201, 865.17] };

const SHEETS = {
  "sheet-large": sheet({ ...CORNER, ...numbers({ full: 1 }), points: { sheet: [201, 300] } }),
  "sheet-large-grabber": sheet({ ...CORNER, ...numbers({ full: 1, grabber: 1 }), marks: { grabber: [170, 64, 62, 12] } }),
  "sheet-medium": sheet({ ...CORNER, ...numbers({ full: 1, fraction: 0.56 }), points: { sheet: [201, 640], ...RIM } }),
  "sheet-height": sheet({ ...CORNER, ...numbers({ full: 1, height: 300 }) }),
  // Several sizes: SwiftUI shows then that the sheet can be pulled, and UIKit only when it is told to.
  "sheet-both": sheet({ ...CORNER, ...numbers({ full: 1, fraction: 0.56 }) }),
  "sheet-swiftui-both": sheet({ ...MIDDLE, ...numbers({ fraction: 0.56, grabber: 1 }) }),
  "sheet-height-low": sheet({ ...CORNER, ...numbers({ full: 1, height: 120 }) }),
  "sheet-height-half": sheet({ ...CORNER, ...numbers({ full: 1, height: 500 }) }),
  "sheet-height-tall": sheet({ ...CORNER, ...numbers({ full: 1, height: 620 }) }),
  "sheet-fraction": sheet({ ...CORNER, ...numbers({ full: 1, fraction: 0.25 }) }),
  "sheet-grabber": sheet({ ...CORNER, ...numbers({ full: 1, fraction: 0.56, grabber: 1 }), marks: { grabber: [170, 417, 62, 11] } }),
  "sheet-filled": sheet({ ...numbers({ full: 1, fraction: 0.56, grabber: 1 }), slots: { background: [{ cover: BLUE }], ...CORNER.slots }, marks: { grabber: [170, 417, 62, 11] } }),
  "sheet-corner": sheet({ ...numbers({ full: 1, fraction: 0.56, corner: 10 }), slots: { background: [{ cover: BLUE }], ...CORNER.slots } }),
  "sheet-undimmed": sheet({ ...CORNER, ...numbers({ full: 1, fraction: 0.56, undimmed: 1 }), points: { sheet: [201, 640], ...RIM } }),
  "sheet-swiftui": sheet({ ...MIDDLE, points: { sheet: [201, 300] } }),
  "sheet-swiftui-medium": sheet({ ...MIDDLE, ...numbers({ fraction: 0.56 }), points: { sheet: [201, 800], ...RIM } }),
  "sheet-swiftui-fraction": sheet({ ...MIDDLE, ...numbers({ fraction: 0.25 }) }),
  "sheet-swiftui-height": sheet({ ...MIDDLE, ...numbers({ height: 300 }) }),
};

/// An alert stands in the middle of the screen. Its picture also holds the shadow around it.
const action = (label, variant, state) => ({ kind: "dialog-action", ...(variant ? { variant } : {}), ...(state ? { state: [state] } : {}), slots: { label: [label] } });
const alert = (height, actions, more = {}) => ({
  kind: "alert-dialog", frame: { x: 41, y: 451 - height / 2, width: 320, height }, margin: 40, page: PLAIN,
  slots: { title: ["Title"], text: ["Message"], actions: actions.map((one) => action(...one)) },
  ...more,
});
const PAIR = [["Cancel", "default"], ["OK"]];

const ALERTS = {
  alert: alert(152, PAIR, {
    points: { surface: [160, 10], button: [30, 112], "rim.0": [160, 0.17], "rim.1": [160, 0.5], "rim.2": [160, 0.83] },
    words: { title: [28, 20, 60, 22], message: [28, 48, 80, 22], cancel: [56, 100, 60, 24] },
  }),
  "alert-destructive": alert(152, [["Cancel", "default"], ["Delete", "destructive"]], { words: { delete: [205, 100, 60, 24] } }),
  "alert-preferred": alert(152, [["Cancel", "default"], ["OK", "preferred"]], { points: { preferred: [180, 112] }, words: { ok: [216, 100, 40, 24] } }),
  "alert-many": alert(264, [["One"], ["Two"], ["Delete", "destructive"]], { marks: { button: [6, 84, 20, 56], tall: [200, 30, 10, 112] } }),
  "alert-disabled": alert(152, [["Cancel", "default", "disabled"], ["Delete", "destructive", "disabled"]], { words: { cancel: [56, 100, 60, 24], delete: [205, 100, 60, 24] } }),
  "alert-preferred-disabled": alert(152, [["Cancel", "default", "disabled"], ["OK", "preferred", "disabled"]], { points: { preferred: [180, 112] }, words: { ok: [216, 100, 40, 24] } }),
  "alert-title": alert(126, [["OK"]], { slots: { title: ["Title"], actions: [action("OK")] } }),
  // The way out stands first beside one other action, and last under several, wherever it was added.
  "alert-order": alert(152, PAIR),
  "alert-many-order": alert(264, [["One"], ["Two"], ["Cancel", "default"]]),
  "action-sheet-order": alert(264, [["One"], ["Two"], ["Cancel", "default"]], { kind: "action-sheet" }),
  // iOS 26 shows the sheet of actions on the panel of an alert.
  "action-sheet": alert(264, [["One"], ["Delete", "destructive"], ["Cancel", "default"]], { kind: "action-sheet" }),
  // SwiftUI shows its question in a bubble over the view that asks, on the page as it is.
  "confirmation-dialog": alert(208, [["One"], ["Delete", "destructive"]], {
    kind: "action-sheet", frame: { x: 81, y: 215, width: 240, height: 208 }, margin: 0, page: WHITE, numbers: { anchored: 1 },
    points: { surface: [120, 85], button: [60, 95], "rim.0": [120, 0.17], "rim.1": [120, 0.5], "rim.2": [120, 0.83] }, words: { title: [28, 22, 60, 22], message: [28, 48, 80, 22], one: [90, 98, 60, 28], delete: [85, 154, 70, 28] },
  }),
  // It shows no way out: a touch beside the bubble closes it.
  "confirmation-dialog-cancel": alert(208, [["One"], ["Delete", "destructive"]], {
    kind: "action-sheet", frame: { x: 81, y: 215, width: 240, height: 208 }, margin: 0, page: WHITE, numbers: { anchored: 1 },
    words: { title: [28, 22, 60, 22], message: [28, 48, 80, 22], one: [90, 98, 60, 28], delete: [85, 154, 70, 28] },
  }),
};

export const SHEET_PLACES = { ...SHEETS, ...ALERTS };
