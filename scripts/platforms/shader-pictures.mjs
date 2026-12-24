// The shaders that an app runs, as pictures of the model: a use that shader-calls.mjs found,
// run by shader-run.mjs with the element's content (docs/en/source-model.md, Executed
// pictures).
import { canvasCommands, canvasPrograms, runShaders } from "./shader-run.mjs";

const missing = (what) => ({ reason: `the shader needs ${what}` });

/** The file of a library key, such as `default`, or the path an app reads one from. */
const fileOf = (key, libraries = {}) => libraries[key] ?? (/^(url|data):/.test(key) ? key.slice(key.indexOf(":") + 1) : undefined);

function argumentOf(argument, images) {
  if (!argument.name) return argument;
  const path = images[`${argument.bundle}/${argument.name}`];
  return path && { kind: argument.kind, path };
}

/**
 * Runs one use of a shader for an element. `given` is what the app does not say in its code:
 *   { appPlatform, libraries: { default: PATH }, images: { "default/NAME": PATH }, content,
 *     width, height, scale, timeMs, path }
 * `content` is what the element, the canvas operation or the layer paints without the shader,
 * and `path` the shape that a style or a shading fills. Gives { png, drawing } for a view,
 * { png, commands } for a canvas and a style, or { reason }.
 */
export function runUse(host, use, { libraries, images = {}, path, ...given }, earlier) {
  if (use.gaps.length) return { reason: use.gaps.map(({ reason }) => reason).join("; ") };
  const keys = new Set(use.programs.map(({ library }) => library));
  if (keys.size > 1) return { reason: "shaders of several libraries on one view are not run together" };
  const [key] = keys;
  const library = fileOf(key, libraries);
  if (!library) return missing(`the library ${key}`);
  const programs = [];
  for (const { library: _, arguments: list, ...program } of use.programs) {
    const read = list.map((one) => argumentOf(one, images));
    const at = read.findIndex((one) => !one);
    if (at >= 0) return missing(`the picture ${list[at].name}`);
    programs.push({ ...program, arguments: read });
  }
  const reads = programs[0].effect !== "paint";
  if (reads && !given.content?.length) return missing("a picture of the content");
  const { content, ...rest } = given;
  const placed = use.target === "canvas" ? canvasPrograms(programs, use.bounds) : programs;
  const run = runShaders(host, { ...rest, ...(reads ? { content } : {}), library, programs: placed }, earlier);
  if (run.reason || use.target === "view") return run;
  const { execution } = run.drawing.commands[0].image;
  return { png: run.png, reused: run.reused, commands: canvasCommands(execution, path) };
}
