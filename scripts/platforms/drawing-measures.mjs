// Runs the probes behind the numbers of the drawing converters and records what they measure
// in rules/controls/measured/<host>-drawing.v1.json. Opt-in, like the reference hosts:
//
//   node scripts/platforms/drawing-measures.mjs swiftui   (macOS with Xcode)
//   node scripts/platforms/drawing-measures.mjs text-renderer   (the same)
//   node scripts/platforms/drawing-measures.mjs pictures  (the same)
//   node scripts/platforms/drawing-measures.mjs uikit     (as a Mac Catalyst app)
//   node scripts/platforms/drawing-measures.mjs textkit   (the same)
//   node scripts/platforms/drawing-measures.mjs calls     (as a macOS tool and as such an app)
//   node scripts/platforms/drawing-measures.mjs images    (the same)
//   DUI_GRADLE=… JAVA_HOME=… node scripts/platforms/drawing-measures.mjs compose
//   DUI_FLUTTER=…/bin/flutter node scripts/platforms/drawing-measures.mjs flutter
//
// Each compares with the recorded file, or writes it with --write.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { composeMesh, convertDrawing } from "../../adapters/native-map/rust.mts";
import { build, gradle, source as composeSource } from "./compose-controls.mjs";
import { build as buildCatalyst } from "./uikit-controls.mjs";

const path = (relative) =>
  fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const read = (file) => JSON.parse(readFileSync(file, "utf8"));
const target = (name) => {
  mkdirSync(path(`target/drawing-measures/${name}`), { recursive: true });
  return path(`target/drawing-measures/${name}`);
};

/** Compiles Swift sources of this folder as a macOS tool. */
function buildTool(file, options, others = []) {
  const tool = join(target("swiftui"), file);
  const sources = [file, ...others].map((name) =>
    path(`scripts/platforms/${name}.swift`),
  );
  execFileSync(
    "xcrun",
    ["swiftc", "-O", ...options, ...sources, "-o", tool],
    { stdio: ["ignore", "inherit", "inherit"] },
  );
  return tool;
}

const swiftHost = (file, ...options) => () => {
  const tool = buildTool(file, options);
  const { system, ...facts } = JSON.parse(
    execFileSync(tool, { encoding: "utf8", maxBuffer: 1 << 26 }),
  );
  return {
    source: `Measured by scripts/platforms/${file}.swift, macOS ${system}`,
    facts,
  };
};

const catalystHost = (file) => () => {
  const probe = path(`scripts/platforms/${file}.swift`);
  const tool = buildCatalyst("drawing", [probe, "-parse-as-library"]);
  const { system, ...facts } = JSON.parse(
    execFileSync(tool, { encoding: "utf8" }),
  );
  return {
    source: `Measured by scripts/platforms/${file}.swift under Mac Catalyst, iOS ${system}`,
    facts,
  };
};

/** The converted commands of fixtures/native-drawing/apple-calls.json beside the pictures of the calls themselves. */
function calls() {
  const replay = "drawing-replay";
  const tools = {
    mac: buildTool("mac-draw-calls", ["-parse-as-library"], [replay]),
    uikit: buildCatalyst("draw-calls", [
      ...["uikit-draw-calls", replay].map((name) =>
        path(`scripts/platforms/${name}.swift`),
      ),
      "-parse-as-library",
    ]),
  };
  const { size, hosts } = read(path("fixtures/native-drawing/apple-calls.json"));
  const measured = Object.entries(tools).map(([host, tool]) => {
    const given = Object.fromEntries(
      Object.entries(hosts[host]).map(([name, facts]) => [name, convertDrawing(facts, size)]),
    );
    const input = join(target("calls"), `${host}.json`);
    writeFileSync(input, JSON.stringify(given));
    const { system, cases } = JSON.parse(
      execFileSync(tool, [input], { encoding: "utf8" }),
    );
    const rows = Object.entries(cases).map(([name, apart]) => [
      name,
      { ...apart, commands: given[name].commands },
    ]);
    return { system, cases: Object.fromEntries(rows) };
  });
  return {
    source: `Measured by scripts/platforms/{mac,uikit}-draw-calls.swift, ${measured.map(({ system }) => system).join(" and ")}`,
    facts: Object.assign({}, ...measured.map(({ cases }) => cases)),
  };
}

function compose() {
  const classpath = build(gradle());
  const output = join(target("compose"), "facts.json");
  execFileSync(
    join(process.env.JAVA_HOME, "bin/java"),
    ["-cp", classpath, "DrawProbesKt", output],
    { stdio: "inherit" },
  );
  const facts = read(output);
  for (const pictures of [facts.shadows, facts.lines])
    for (const [name, rows] of Object.entries(pictures))
      pictures[name] = everyTenth(rows);
  // The layer that each mesh becomes stands beside its pixels, for the test of the painter.
  for (const mesh of Object.values(facts.meshes)) mesh.paint = composeMesh(mesh.given).paint;
  return { source: composeSource(), facts };
}

function flutter() {
  const command = process.env.DUI_FLUTTER;
  if (!command)
    throw new Error(
      "DUI_FLUTTER must name the flutter command of an installed SDK",
    );
  const pkg = join(target("flutter"), "package");
  cpSync(path("scripts/platforms/flutter-host"), pkg, { recursive: true });
  const output = join(target("flutter"), "facts.json");
  execFileSync(command, ["pub", "get"], { cwd: pkg, stdio: "ignore" });
  execFileSync(command, ["test", "--no-pub", "test/drawing_test.dart"], {
    cwd: pkg,
    stdio: ["ignore", "inherit", "inherit"],
    env: { ...process.env, DUI_FLUTTER_OUT: output },
  });
  const version = JSON.parse(
    execFileSync(command, ["--version", "--machine"], { encoding: "utf8" }),
  );
  return {
    source: `Measured by scripts/platforms/flutter-host/test/drawing_test.dart, Flutter ${version.frameworkVersion}`,
    facts: read(output),
  };
}

/** Every tenth row of a picture of two-digit alphas, as runs: "ff*3 80 00*12". */
function everyTenth(rows) {
  return Object.fromEntries(
    rows.flatMap((row, at) => {
      if (at % 10 !== 0) return [];
      const runs = [];
      for (const [value] of row.matchAll(/../g)) {
        const last = runs.at(-1);
        if (last?.value === value) last.count += 1;
        else runs.push({ value, count: 1 });
      }
      return [
        [
          at,
          runs
            .map(({ value, count }) =>
              count > 1 ? `${value}*${count}` : value,
            )
            .join(" "),
        ],
      ];
    }),
  );
}

/** JSON with a line for each measured thing, two levels down. */
function format(document) {
  const lines = (value, depth, pad) =>
    depth === 0 || typeof value !== "object" || Array.isArray(value)
      ? JSON.stringify(value)
      : `{\n${Object.entries(value)
          .map(
            ([key, inner]) =>
              `${pad}  ${JSON.stringify(key)}: ${lines(inner, depth - 1, `${pad}  `)}`,
          )
          .join(",\n")}\n${pad}}`;
  return `${lines(document, 3, "")}\n`;
}

const HOSTS = {
  swiftui: swiftHost("swiftui-drawing"),
  "text-renderer": swiftHost("swiftui-text-renderer", "-parse-as-library"),
  pictures: swiftHost("appkit-pictures"),
  uikit: catalystHost("uikit-drawing"),
  textkit: catalystHost("uikit-text-calls"),
  images: catalystHost("uikit-images"),
  calls,
  compose,
  flutter,
};

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const host = process.argv[2];
  if (!HOSTS[host])
    throw new Error(`name a host: ${Object.keys(HOSTS).join(", ")}`);
  const { source, facts } = HOSTS[host]();
  const text = format({ schemaVersion: 1, source, measured: facts });
  const output = path(`rules/controls/measured/${host}-drawing.v1.json`);
  if (process.argv.includes("--write")) {
    writeFileSync(output, text);
    console.log(`wrote ${text.length} bytes`);
  } else {
    const same = readFileSync(output, "utf8") === text;
    console.log(
      same
        ? `${host} drawing: same as recorded`
        : `${host} drawing: differs from the recorded file`,
    );
    process.exitCode = same ? 0 : 1;
  }
}
