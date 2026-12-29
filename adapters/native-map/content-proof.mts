// Marshal live mutations and return values for the Rust integration test.
import { readFileSync } from "node:fs";
import { checkedProject } from "./rust.mts";
import * as items from "./content-items.mts";
import { accessories, tabs, outline, buttons, pagePictureActions, stack } from "./navigation.mts";

const api = {
  accessories,
  tabs,
  outline,
  buttons,
  stack,
  ...pagePictureActions,
  ...items.cellPulseActions,
  ...items.gtkCellActions,
  ...items.stripActions,
  ...items.edgeActions,
  ...items.paletteActions,
  ...items.plainButtonActions,
  ...items.sceneWindowActions,
  ...items.pagingActions,
  ...items.attachedImageActions,
  browse: items.browse,
  sharedItems: items.sharedItems,
};
const requests = JSON.parse(readFileSync(0, "utf8"));
process.stdout.write(
  JSON.stringify(checkedProject("live_actions", "programs.mutations", [requests, api])),
);
