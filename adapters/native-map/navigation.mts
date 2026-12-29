// The callback table re-enters the existing Rust observation and tree ports.
// Retain JS identity for shared indicator parts across calls.
import { project } from "./rust.mts";
import { plan } from "./observations.mts";
import { holds } from "./widgets.mts";
import { overlay, topItem, tabItemNumbers } from "./tree.mts";

const ports = { plan, holds, overlay, topItem, tabItemNumbers };
const indicators = project("navigation_indicators");
const action = (name: string) => (found: object, value: unknown, context: object) =>
  project("navigation", name, found, value, context, ports, indicators, null);
export const accessories = action("accessories");
export const stack = action("stack");
export const outline = action("outline");
export const pagePictureActions = { pagePictures: action("pagePictures") };
export const tabs = action("tabs");
export const buttons = action("buttons");
export const pagesInSidebar = (pages: object[], given: object, rule: object) =>
  project("navigation", "listed", pages, given, rule, ports, indicators, null);
