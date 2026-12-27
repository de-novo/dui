import { resolve } from "node:path";
import { capture } from "./host.mts";
import { resetResources } from "./resets.mts";
await capture(resolve(process.argv[2]), resetResources);
