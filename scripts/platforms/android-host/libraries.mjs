// Downloads the libraries of a host and the AndroidX libraries they need, as listed with their
// sums in material.txt (Material Components for Android, about 11 MB) or in compose.txt (Jetpack
// Compose, about 25 MB), all under the Apache License 2.0, none of it shipped by dui. An
// application's build gives each library the class `R` with the numbers of its resources; this
// writes and compiles those classes, and the list of numbers for the host.
//
//   JAVA_HOME=… node scripts/platforms/android-host/libraries.mjs target/android-host material
//   JAVA_HOME=… node scripts/platforms/android-host/libraries.mjs target/android-host compose
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";

const NAME = process.argv[3];
if (!["material", "compose"].includes(NAME)) throw new Error("name the libraries: material or compose");
const LIST = fileURLToPath(new URL(`${NAME}.txt`, import.meta.url));
const GOOGLE = "https://dl.google.com/dl/android/maven2/";
const CENTRAL = "https://repo1.maven.org/maven2/";
/// The number of an application's first resource; the third byte is that of its type.
const FIRST = 0x7f000000;

async function load(path, sum, file) {
  if (!existsSync(file)) {
    const answer = await fetch((/^(?:org|com)\//.test(path) ? CENTRAL : GOOGLE) + path);
    if (!answer.ok) throw new Error(`${path}: ${answer.status}`);
    writeFileSync(file, Buffer.from(await answer.arrayBuffer()));
  }
  if (createHash("sha256").update(readFileSync(file)).digest("hex") === sum) return;
  rmSync(file);
  throw new Error(`${path} has another sum`);
}

/// The symbols of a library: names by type, and the attributes of each styleable.
function symbols(text) {
  const names = [];
  const styleables = [];
  for (const line of text.split("\n")) {
    const array = line.match(/^int\[\] styleable (\S+) \{(.*)\}/);
    const [, type, name, value] = line.match(/^int (\S+) (\S+) (\S+)$/) ?? [];
    if (array) styleables.push({ name: array[1], values: array[2].split(",").map((one) => one.trim()).filter(Boolean), at: [] });
    else if (type === "styleable") styleables.at(-1).at[Number(value)] = name.slice(styleables.at(-1).name.length + 1);
    else if (type) names.push([type, name]);
  }
  return { names, styleables };
}

/// One number for each name of a type, the same in every library.
class Numbers {
  types = new Map();

  of(type, name) {
    if (!this.types.has(type)) this.types.set(type, new Map());
    const known = this.types.get(type);
    if (!known.has(name)) known.set(name, FIRST + (([...this.types.keys()].indexOf(type) + 1) << 16) + known.size);
    return known.get(name);
  }

  /// `type name number`, one to a line.
  list() {
    return [...this.types].flatMap(([type, names]) => [...names].map(([name, number]) => `${type} ${name} ${number}\n`)).join("");
  }
}

/// The Java source of a library's `R`.
function source(name, { names, styleables }, numbers) {
  const types = Map.groupBy(names, ([type]) => type);
  const inner = [...types].map(([type, all]) => `public static final class ${type} {${all.map(([, one]) => `public static final int ${one}=${numbers.of(type, one)};`).join("\n")}}`);
  const arrays = styleables.map(({ name: group, values, at }) => {
    // An attribute of the framework comes with its number, one of a library with none or its own.
    const given = values.map((value, index) => (Number(value) >>> 24 === 1 ? value : numbers.of("attr", at[index])));
    return `public static final int[] ${group}={${given.join(",")}};\n${at.map((one, index) => `public static final int ${group}_${one}=${index};`).join("\n")}`;
  });
  return `package ${name};\npublic final class R {\n${inner.join("\n")}\npublic static final class styleable {${arrays.join("\n")}}\n}\n`;
}

const unzip = (file, folder, ...names) => execFileSync("unzip", ["-qo", file, ...names, "-d", folder], { stdio: ["ignore", "ignore", "inherit"] });

if (!process.env.JAVA_HOME) throw new Error("JAVA_HOME must name a JDK 21");
const root = join(process.argv[2], NAME);
const [files, libraries, sources, classes] = ["files", "libraries", "sources", "classes"].map((name) => join(root, name));
mkdirSync(files, { recursive: true });
for (const folder of [libraries, sources, classes]) rmSync(folder, { recursive: true, force: true });
for (const folder of [libraries, classes]) mkdirSync(folder);
const listed = readFileSync(LIST, "utf8").trim().split("\n").map((line) => line.split(" "));
await Promise.all(listed.map(([path, sum]) => load(path, sum, join(files, basename(path)))));

const numbers = new Numbers();
for (const [path] of listed.filter(([one]) => one.endsWith(".aar"))) {
  const folder = join(libraries, basename(path, ".aar"));
  unzip(join(files, basename(path)), folder);
  const name = readFileSync(join(folder, "AndroidManifest.xml"), "utf8").match(/package="([^"]+)"/)[1];
  const place = join(sources, ...name.split("."));
  mkdirSync(place, { recursive: true });
  writeFileSync(join(place, "R.java"), source(name, symbols(readFileSync(join(folder, "R.txt"), "utf8")), numbers));
}
writeFileSync(join(root, "numbers.txt"), numbers.list());
const written = readdirSync(sources, { recursive: true }).filter((name) => name.endsWith(".java")).map((name) => join(sources, name));
execFileSync(join(process.env.JAVA_HOME, "bin", "javac"), ["-nowarn", "-d", classes, ...written], { stdio: "inherit" });
console.log(`The ${NAME} libraries are in ${root}`);
