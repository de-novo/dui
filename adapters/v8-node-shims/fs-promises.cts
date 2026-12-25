// Leaving with step C: `node:fs/promises` is the promise half of the fs shim.
const fs: typeof import("./fs.cts") = require("./fs.cts");

const exported = fs.promises;
export = exported;
