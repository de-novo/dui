// The parts of an Android widget that follow from the state of the device: the time of a clock, the
// items that a bar has room for, and the window that shows while the application starts.
import { withActionItems } from "./action-items.mjs";
import { withClockText } from "./calendar-host.mjs";
import { withStartWindow } from "./start-window.mjs";

export const withDeviceParts = ({ clocks, actionItems, startWindow }, node) =>
  withStartWindow(startWindow, withActionItems(actionItems, withClockText(clocks, node, node.environment?.locale)));
