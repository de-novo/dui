// Runs the filters of an app's Core Image recipe on the platform's own Core Image and gives the
// picture with its record (docs/en/source-model.md, Executed pictures). The record holds every
// filter with its inputs, so an equal recipe on an equal system is not run again.
//
// The host runs confined like that of the shaders (confined.mjs). A recipe that cannot run gives
// a reason and no picture.
import { copyFileSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { CONFINER, MEMORY_LIMIT, UNCONFINED, buildHost, confined, ownFolder, sha256 } from "./confined.mjs";

const HOST = fileURLToPath(new URL("./core-image-host/main.swift", import.meta.url));

export const openCoreImageHost = () => buildHost("core-image-host", HOST);

/** Each input of `programs` as `write` gives it, also the picture an `extent` is taken of. */
function eachInput(programs, write) {
  const one = (input) => (input.of ? { ...input, of: one(input.of) } : write(input));
  return programs.map(({ function: name, inputs }) => ({
    function: name,
    inputs: Object.fromEntries(Object.entries(inputs).map(([key, input]) => [key, one(input)])),
  }));
}

const bytesOf = ({ path, base64 }) => (path ? readFileSync(path) : Buffer.from(base64, "base64"));
const isFile = ({ kind }) => kind === "image" || kind === "data";

/** The record of a run before it ran: all but the picture and its size, which the filters give. */
function record(host, { appPlatform, programs, fromOrigin }) {
  const recorded = eachInput(programs, (input) => (isFile(input) ? { kind: input.kind, sha256: sha256(bytesOf(input)) } : input));
  return {
    host: "Core Image CIContext",
    tools: host.tools,
    appPlatform,
    ...(appPlatform === "macOS" ? {} : { unverified: `run on macOS; nobody compared the picture with ${appPlatform}` }),
    programs: recorded.map((program) => ({ effect: "filter", ...program })),
    ...(fromOrigin ? { fromOrigin } : {}),
  };
}

const GIVEN_BY_RUN = new Set(["width", "height", "scale", "sha256"]);

/** Whether an earlier run had the same recipe on the same system, so that its picture holds. */
function sameRecipe(earlier, planned) {
  const before = Object.fromEntries(Object.entries(earlier).filter(([key]) => !GIVEN_BY_RUN.has(key)));
  return JSON.stringify(before) === JSON.stringify(planned);
}

/** The size of a PNG in pixels, from its first chunk. */
const sizeOf = (png) => ({ width: png.readUInt32BE(16), height: png.readUInt32BE(20) });

/**
 * Runs `given`: { appPlatform, programs: [{ function, inputs: { KEY: INPUT } }] }, where an INPUT
 * is an argument of the model, with the `path` or the `base64` bytes of a file for its hash.
 * `fromOrigin` is for a representation that the app draws through `NSImage.draw(in:)`.
 * Gives { png, execution } or { reason }. `earlier` is such a result, used again when its recipe,
 * its files and the system are the same.
 */
export function runCoreImage(host, given, earlier) {
  if (!existsSync(CONFINER)) return { reason: UNCONFINED };
  const planned = record(host, given);
  if (earlier && sameRecipe(earlier.execution, planned) && sha256(earlier.png) === earlier.execution.sha256)
    return { ...earlier, reused: true };
  const folder = ownFolder("core-image");
  try {
    let files = 0;
    const bring = (input) => {
      if (!isFile(input)) return input;
      const path = join(folder, `input-${(files += 1)}`);
      writeFileSync(path, bytesOf(input));
      return { kind: input.kind, path };
    };
    const [spec, out, binary] = ["run.json", "out.png", "core-image-host"].map((name) => join(folder, name));
    writeFileSync(spec, JSON.stringify({ programs: eachInput(given.programs, bring), fromOrigin: Boolean(given.fromOrigin), memoryLimit: MEMORY_LIMIT }));
    copyFileSync(host.binary, binary);
    const problem = confined({ folder, sdk: host.sdk }, binary, [spec, out]);
    if (problem) return { reason: `the filters could not run: ${problem.split("\n").slice(0, 3).join(" ")}` };
    const png = readFileSync(out);
    return { png, execution: { ...planned, ...sizeOf(png), scale: 1, sha256: sha256(png) } };
  } finally {
    rmSync(folder, { recursive: true });
  }
}

/**
 * The drawing of a representation as AppKit draws it in `into`, a rectangle [x, y, width, height]
 * of a view of the size `view`: the picture of the run, scaled like any other. Without them it is
 * the picture in its own size.
 */
export function representation(execution, view, into) {
  const { width, height } = execution;
  const [x, y, across, down] = into ?? [0, 0, width, height];
  const image = { kind: "asset", asset: `asset-${execution.sha256}.png`, execution };
  return {
    source: "core-graphics",
    width: view?.[0] ?? width,
    height: view?.[1] ?? height,
    commands: [{ op: "image", image, x, y, width: across, height: down, interpolation: "stepped", opacity: 1, blend: "source-over" }],
  };
}
