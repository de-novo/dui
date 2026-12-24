// Runs the shaders of an app with the platform's own toolchain and gives the picture as a
// model drawing (docs/en/source-model.md, Executed pictures). A run is fixed by its record:
// the library, the function, the arguments, the content, the size, the scale and the time.
//
// The compiler and the host run under `sandbox-exec` without network, without the user's
// files and with one folder to write in, for a limited time and with limited memory. There is
// no window and no simulator. A shader that cannot run gives a reason and no picture.
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const HOST = fileURLToPath(new URL("./shader-host/main.swift", import.meta.url));
export const TIME_LIMIT = 30_000;
const MEMORY_LIMIT = 1024 ** 3;

export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** The rules of the sandbox: everything of the system, nothing of the user but `folder`. */
export const profile = (folder) => `(version 1)
(allow default)
(deny network*)
(deny file-read* (subpath "/Users") (subpath "/Volumes") (subpath "/private/tmp")
  (subpath "/private/var/folders"))
(deny file-write*)
(allow file-read* file-write* (subpath ${JSON.stringify(folder)}))
(allow file-write* (literal "/dev/null"))
(deny appleevent-send)
(deny process-exec* (subpath "/Users"))
(allow process-exec* (subpath ${JSON.stringify(folder)}))`;

const text = (command, ...args) => execFileSync(command, args, { encoding: "utf8" }).trim();

export function confined({ folder, sdk }, command, args, limit = TIME_LIMIT) {
  const run = spawnSync("/usr/bin/sandbox-exec", ["-p", profile(folder), command, ...args], {
    cwd: folder,
    encoding: "utf8",
    timeout: limit,
    killSignal: "SIGKILL",
    maxBuffer: 1 << 22,
    env: { PATH: "/usr/bin:/bin", HOME: folder, TMPDIR: folder, SDKROOT: sdk },
  });
  if (run.error?.code === "ETIMEDOUT") return `it did not end in ${limit / 1000} seconds`;
  if (run.status === 3) return `it needed more than ${MEMORY_LIMIT / 1024 ** 2} MiB of memory`;
  if (run.status !== 0) return (run.stderr || run.error?.message || `it ended with ${run.signal}`).trim();
  return null;
}

/** The host, built once in a folder of its own, with the versions that decide the picture. */
export function openShaderHost() {
  const folder = realpathSync(mkdtempSync(join(tmpdir(), "dui-shader-host-")));
  const binary = join(folder, "shader-host");
  execFileSync("xcrun", ["swiftc", "-O", "-parse-as-library", HOST, "-o", binary]);
  const metal = text("xcrun", "--find", "metal");
  const tools = [
    { name: "macOS", version: `${text("sw_vers", "-productVersion")} (${text("sw_vers", "-buildVersion")})` },
    { name: "metal", version: text(metal, "--version").split("\n")[0] },
    { name: "shader-host", version: sha256(readFileSync(HOST)).slice(0, 16) },
  ];
  return { folder, binary, metal, sdk: text("xcrun", "--show-sdk-path"), tools, close: () => rmSync(folder, { recursive: true }) };
}

/** The record of a run before it ran: everything but the picture. */
function record(host, given) {
  const { appPlatform, programs, width, height, scale, timeMs, content, library } = given;
  const elsewhere = appPlatform !== "macOS";
  return {
    host: "SwiftUI ImageRenderer",
    tools: host.tools,
    appPlatform,
    ...(elsewhere ? { unverified: `run on macOS; nobody compared the picture with ${appPlatform}${appPlatform === "iOS" ? ", only that of Mac Catalyst (shader-proof.mjs), which is the same" : ""}` } : {}),
    programs: programs.map(({ effect, function: name, arguments: args, maxSampleOffset, dithersColor }) => ({
      effect,
      function: name,
      librarySha256: sha256(readFileSync(library)),
      ...(args?.length ? { arguments: args.map(recorded) } : {}),
      ...(maxSampleOffset ? { maxSampleOffset } : {}),
      ...(dithersColor ? { dithersColor } : {}),
    })),
    ...(content?.length ? { contentSha256: content.map((path) => sha256(readFileSync(path))) } : {}),
    width,
    height,
    scale,
    ...(timeMs === undefined ? {} : { timeMs }),
  };
}

const recorded = ({ path, ...argument }) =>
  path ? { ...argument, sha256: sha256(readFileSync(path)) } : argument;

/** Whether an earlier run had the same inputs, so that its picture still holds. */
export function sameRun(earlier, planned) {
  const { sha256: _, ...before } = earlier;
  return JSON.stringify(before) === JSON.stringify(planned);
}

/** Moves the files of a run into its folder, the only one that the sandbox opens. */
function gather(folder, { library, content, programs, ...given }) {
  let files = 0;
  const bring = (path) => {
    const own = join(folder, `input-${(files += 1)}`);
    copyFileSync(path, own);
    return own;
  };
  return {
    source: library.endsWith(".metallib") ? null : bring(library),
    library: library.endsWith(".metallib") ? bring(library) : join(folder, "library.metallib"),
    run: {
      ...given,
      content: (content ?? []).map(bring),
      memoryLimit: MEMORY_LIMIT,
      programs: programs.map((program) => ({
        ...program,
        arguments: program.arguments?.map((one) => (one.path ? { ...one, path: bring(one.path) } : one)),
      })),
    },
  };
}

/**
 * Runs `given`: { appPlatform, programs, library, content, width, height, scale, timeMs }.
 * `library` is a `.metal` source without includes of the app or a `.metallib`, `content` a
 * PNG of the element's size for each thing it paints without its shaders, in painting order: SwiftUI
 * runs a shader on each of them alone. A view that is composited first is one PNG. An argument with the app's time is given
 * like any other; `timeMs` records which time it was.
 * Gives { png, drawing } or { reason }. `earlier` is the record of an earlier run and its
 * picture, which are used again when nothing changed.
 */
export function runShaders(host, given, earlier) {
  if (!existsSync("/usr/bin/sandbox-exec")) return { reason: "this system has no sandbox-exec to confine the shader" };
  const planned = record(host, given);
  if (earlier && sameRun(earlier.execution, planned) && sha256(earlier.png) === earlier.execution.sha256)
    return { png: earlier.png, drawing: drawing(earlier.execution), reused: true };
  const folder = realpathSync(mkdtempSync(join(tmpdir(), "dui-shader-")));
  try {
    const { source, library, run } = gather(folder, given);
    const [spec, out, binary] = ["run.json", "out.png", "shader-host"].map((name) => join(folder, name));
    writeFileSync(spec, JSON.stringify(run));
    copyFileSync(host.binary, binary);
    const place = { folder, sdk: host.sdk };
    const problem =
      (source &&
        confined(place, host.metal, ["-x", "metal", `-fmodules-cache-path=${folder}`, "-o", library, source])) ||
      confined(place, binary, [spec, library, out]);
    if (problem) return { reason: `the shader could not run: ${problem.split("\n").slice(0, 3).join(" ")}` };
    const png = readFileSync(out);
    return { png, drawing: drawing({ ...planned, sha256: sha256(png) }) };
  } finally {
    rmSync(folder, { recursive: true });
  }
}

/**
 * The programs of a shader inside a `GraphicsContext`, for a run of the canvas's size. There
 * SwiftUI gives a filter an empty bounding rectangle, and a shading the `bounds` of its call,
 * which are empty when the app names none.
 */
export function canvasPrograms(programs, bounds = [0, 0, 0, 0]) {
  const rectangle = (effect) => ({ kind: "float", values: effect === "paint" ? bounds : [0, 0, 0, 0] });
  return programs.map((program) => ({
    ...program,
    arguments: program.arguments?.map((one) => (one.kind === "boundingRect" ? rectangle(program.effect) : one)),
  }));
}

/**
 * The commands of a drawing that paint the picture of a shader inside a `GraphicsContext`: of
 * a filter, whose content is one operation or one `drawLayer`, or of a shading in `path`.
 */
export function canvasCommands(execution, path) {
  const { commands, replacesElement } = drawing(execution);
  const image = { ...commands[0], x: replacesElement.x, y: replacesElement.y };
  return path ? [{ op: "save" }, { op: "clip", path, fillRule: "nonzero" }, image, { op: "restore" }] : [image];
}

/** The drawing of a picture that stands in place of all its element paints. */
export function drawing(execution) {
  const { width, height, programs } = execution;
  const [across, down] = [0, 1].map((axis) =>
    programs.reduce((sum, { maxSampleOffset }) => sum + Math.ceil(maxSampleOffset?.[axis] ?? 0), 0),
  );
  const size = { width: width + 2 * across, height: height + 2 * down };
  const image = { kind: "asset", asset: `asset-${execution.sha256}.png`, execution };
  return {
    source: "swiftui-graphics-context",
    ...size,
    commands: [{ op: "image", image, x: 0, y: 0, ...size, opacity: 1, blend: "source-over" }],
    // Not negative zero, which JSON would not keep.
    replacesElement: { x: 0 - across, y: 0 - down, width, height },
  };
}
