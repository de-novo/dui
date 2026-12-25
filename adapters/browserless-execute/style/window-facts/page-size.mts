// The size of the page's window, from the worker's arguments, given to the DOM engine's record
// before the document exists (environment.mts knows no page).
import { height, width } from "../../host/options.mjs";
import { setWindowSize } from "./environment.mts";

setWindowSize(width, height);
