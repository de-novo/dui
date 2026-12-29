// What each kind of rule in rules/input/content.v1.json does with the value of an argument.
import {
  card,
  sharePreview,
  sheetActions,
  decorations,
  hosted,
  windowTabs,
  scrollViewActions,
  movedContentActions,
} from "./window-host.mts";
import { appearance } from "./appearance.mts";
import { plan } from "./observations.mts";
import { accessories, buttons, outline, pagePictureActions, stack, tabs } from "./navigation.mts";
import { column, panes, selects, selectsTexts, groundActions } from "./tree.mts";
import { meshView, partImageActions, particles } from "./drawing.mts";
import { isDeepStrictEqual } from "node:util";
import { shortcutActions } from "./shortcut-host.mts";
import { annotatedTextActions } from "./rich-text.mts";
import { flutterActions } from "./flutter.mts";
import { calendarParts, isCalendarValue } from "./calendar-values.mts";
import { preparedActions } from "./prepared-host.mts";
import { contentValue } from "./content-values.mts";
import { iconSymbol } from "./icon-host.mts";
import { grid, collectionActions } from "./collections.mts";
import {
  cellPulseActions,
  paletteActions,
  gtkCellActions,
  plainButtonActions,
  sharedItems,
  edgeActions,
  stripActions,
  attachedImageActions,
  browse,
  pagingActions,
  sceneWindowActions,
} from "./content-items.mts";
import { gtkAboutActions, gtkFontsActions } from "./dialog-host.mts";
import { gtkAppsActions } from "./shortcut-host.mts";

import { sizingActions, maskActions, hiddenTextActions } from "./widgets.mts";
import { columns, rows, table, pagedRowsActions } from "./tables.mts";

import { rich, textPorts } from "./rich-text.mts";
const ports = {
  ...textPorts,
  appearance,
  plan,
  meshView,
  particles,
  iconSymbol,
  isCalendarValue,
  calendarParts,
  equal: isDeepStrictEqual,
  children: contentValue("children"),
  string: String,
  control: (item: { control?: unknown }) => item.control,
  argumentsOf: ({ arguments: tick }: { arguments?: object }) => tick,
  typeOf: (value: unknown) => typeof value,
  fixed: (value: number, digits: number) => value.toFixed(digits),
  predicate:
    (mode: string, value: unknown, values: unknown[], key: string) =>
    (item: unknown, index: number): unknown =>
      rich("testSelection", { mode, value, values, key }, item, index, ports),
};
const action = (name: string) => (found: object, value: unknown, context?: object) =>
  rich(name, found, value, context, ports);
export const partOf = (item: unknown, part: unknown, state: unknown[] = []) =>
  rich("partOf", item, part, state, ports);

/** What each rule does with a value. An action adds to `found` and answers `false` for a value
 * it does not understand. `read` reads the content of a widget inside the value. */
export const ACTIONS = {
  accessories,
  tabs,
  stack,
  column,
  buttons,
  table,
  columns,
  panes,
  outline,
  selects,
  selectsTexts,
  grid,
  windowTabs,
  hosted,
  browse,
  sharedItems,
  sharePreview,
  card,
  // Child widgets, or a text written as one.
  children: contentValue("children"),
  // What code of the app makes of the content, which shows in its place.
  replaces: contentValue("replaces"),
  // A text whose lines the widget may run together, with a sign where each of them ended.
  paragraph: contentValue("paragraph"),
  // Content over the screen or next to the widget, in a control of its own when `draws` says so.
  overlay: contentValue("overlay"),
  // A view that fills the widget behind all that it shows.
  // Where the content of a slot stands in the room of the slot.
  standsIn: contentValue("standsIn"),
  behind: contentValue("behind"),
  // A bar that takes room from what the widget shows, at the edge that another argument names.
  barAt: contentValue("barAt"),
  // Several children in one object, such as a list delegate.
  inline: action("inline"),
  // A class that shows every picture as an icon (`asIcon`) has a size of its own for it.
  image: action("image"),
  // The first picture of a sequence, which shows while the sequence has not begun.
  firstPicture: action("firstPicture"),
  symbol: action("symbol"),
  glyph: contentValue("glyph"),
  // The one child that shows, by its place.
  pick: contentValue("pick"),
  // A number of a style property. `none` is the one that sets nothing.
  number: contentValue("number"),
  // A named value of a style property. Its names can mean something else while the argument
  // `while` is true.
  keyword: contentValue("keyword"),
  // A named value that is several style properties, for a text of `oneLine`: while none of these
  // arguments asks for more lines.
  styles: contentValue("styles"),
  // A color of the widget itself, such as the one a color button holds.
  color: contentValue("color"),
  // A number written as text, with as many decimals as another argument says, or `else`. It
  // is the value itself or the argument `of`, and it can give the control a `variant`.
  written: action("written"),
  // A text in the markup of Pango, or a plain one while the argument `by` is not true.
  markup: action("markup"),
  // One of several icons, by where the value of the control lies in its range: the first for
  // the lowest value, the second for the highest, and the others evenly between them.
  icons: contentValue("icons"),
  // The pages of a container that shows one of them: their titles, and what the current holds.
  pages: contentValue("pages"),
  // An argument the model has no place for, which changes nothing at these values.
  only: contentValue("only"),
  // An argument that code reads. What the code made of it is in another argument, and without
  // that the value stays open.
  through: contentValue("through"),
  // Something the control draws itself while the value is true, such as a busy ring.
  shows: contentValue("shows"),
  decorations,
  ...hiddenTextActions,
  ...collectionActions,
  ...pagingActions,
  ...sceneWindowActions,
  ...scrollViewActions,
  ...attachedImageActions,
  ...edgeActions,
  ...sizingActions,
  ...movedContentActions,
  ...groundActions,
  ...pagePictureActions,
  ...plainButtonActions,
  ...partImageActions,
  ...sheetActions,
  ...flutterActions,
  ...shortcutActions,
  ...preparedActions,
  ...pagedRowsActions,
  ...cellPulseActions,
  ...gtkAboutActions,
  ...gtkAppsActions,
  ...maskActions,
  ...paletteActions,
  ...stripActions,
  ...gtkCellActions,
  ...gtkFontsActions,
  ...annotatedTextActions,
  // One name or a list of names, each of which is a state, the variant or a number of the
  // control, 1 for a part that is there. Content of its own class, such as another track,
  // goes by the name of the class. `beside` has other marks for a widget that has that argument too.
  marks: contentValue("marks"),
  // A size that is larger than another one, such as a screen that is wider than high.
  exceeds: contentValue("exceeds"),
  // The marks of a slider, each with its value, its side and perhaps a text in markup. The first
  // on a side is the number `NAME-1` of the control, and its text the slot of that name.
  ticks: action("ticks"),
  // A named entry of the platform, with the text, the icon, the numbers, the variant or the part
  // of a date control it always has. Several arguments can take their names from one list of the platform.
  stands: contentValue("stands"),
  // The entries of a list, each in a place of its own, or in that which a style has for it. An
  // entry without a place is not on screen, such as the second page of a stack.
  places: contentValue("places"),
  // Content in a named place of the control.
  slot: contentValue("slot"),
  // A text that shows one character in place of each of its own.
  state: contentValue("state"),
  // A radio button is on when its own value is that of the group.
  equals: contentValue("equals"),
  range: contentValue("range"),
  // A number of the control, such as the buffered part of a slider. A part that is there or
  // not, such as a close button, counts as one or none. With `among` it is the place of the
  // entry that carries the value. A `callback` counts when there is one. `times` names another
  // argument that it is multiplied by, with the usual value of that one; none is no number then.
  amount: contentValue("amount"),
  // A date or a time. What it shows depends on the other ones (calendar-values.mts).
  calendar: action("calendar"),
  // The item of the control that is selected: by its place, by its value or by a list that
  // says it for each one.
  select: action("select"),
  selectBy: action("selectBy"),
  // How many parts a place of the control has: those the application left out are empty.
  length: contentValue("length"),
  // A map from values to the content of each segment.
  entries: contentValue("entries"),
  // A closed list shows the item that is chosen, by its value or its place.
  chosen: contentValue("chosen"),
  rows,
  mesh: action("mesh"),
  particles: action("particles"),
};
