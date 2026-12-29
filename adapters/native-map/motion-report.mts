// Node ESM entry for the motion command. Both reports use the same live Wasm instance.
import { run } from "./verdict-host.mts";
run(import.meta.url, true);
