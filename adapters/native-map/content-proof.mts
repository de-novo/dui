// Marshal live mutations and return values for the Rust integration test.
import { readFileSync } from "node:fs";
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
type Request = [keyof typeof api, unknown, object, object];
const requests: Request[] = JSON.parse(readFileSync(0, "utf8"));
process.stdout.write(
  JSON.stringify(
    requests.map(([key, value, rule, given]) => {
      const found = { numbers: {}, slots: {}, style: [], states: [], children: [] };
      return [api[key](found, value, { rule, given }), found];
    }),
  ),
);
