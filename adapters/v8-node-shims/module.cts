// Leaving with step C: `node:module`. Only the server worker loads code at run time; the client
// bundle has everything inside, so nothing here may load more.
import { absent, withAbsent } from "./host.cts";

const exported = withAbsent("module", {
  createRequire: absent("module.createRequire"),
  registerHooks: absent("module.registerHooks"),
});
export = exported;
