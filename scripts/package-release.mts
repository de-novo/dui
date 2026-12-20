// Build a native Unix distribution with the project's locked dependencies.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

interface CargoPackage {
  name: string;
  version: string;
  source: string | null;
  manifest_path: string;
  license_file: string | null;
}

process.chdir(fileURLToPath(new URL("../", import.meta.url)));
const output = (command: string, args: string[]) =>
  execFileSync(command, args, { encoding: "utf8", maxBuffer: 8 * 1024 * 1024 }).trim();
const adapter = resolve("adapters/render-gpui");
const wasmTarget = "wasm32-unknown-unknown";

function buildViewer() {
  if (process.env.DUI_GPUI_WEB_DIR) return resolve(process.env.DUI_GPUI_WEB_DIR);
  try {
    output("trunk", ["--version"]);
  } catch {
    throw new Error(
      "Install Trunk (cargo install trunk --version '=0.22.2' --locked) or set DUI_GPUI_WEB_DIR",
    );
  }
  const lib = output("rustc", ["--print", "target-libdir", "--target", wasmTarget]);
  if (!existsSync(lib) || !readdirSync(lib).some((name) => /^libstd-.*\.rlib$/.test(name))) {
    throw new Error(`Run rustup target add ${wasmTarget} or set DUI_GPUI_WEB_DIR`);
  }
  execFileSync(
    "trunk",
    ["build", "--release", "--locked", "--cargo-profile", "release-wasm", "--public-url", "./"],
    {
      cwd: adapter,
      stdio: "inherit",
    },
  );
  return join(adapter, "target/web");
}

const web = buildViewer();
const index = readFileSync(join(web, "index.html"), "utf8");
const viewerFiles = ["index.html"];
for (const ext of ["js", "wasm"]) {
  const name = readdirSync(web).find(
    (file) =>
      file.startsWith("dui-render-gpui-web") && file.endsWith("." + ext) && index.includes(file),
  );
  if (!name) throw new Error(`Missing GPUI .${ext} referenced by ${web}/index.html`);
  viewerFiles.push(name);
}

function verifyViewer(binary: string) {
  const bytes = readFileSync(binary);
  for (const name of viewerFiles) {
    const asset = readFileSync(join(web, name));
    if (name.endsWith(".wasm") && !WebAssembly.validate(asset))
      throw new Error(`Invalid GPUI module: ${name}`);
    if (!asset.length || !bytes.includes(asset))
      throw new Error(`Packaged dui does not embed ${name}`);
  }
  console.log("Verified embedded GPUI viewer:", viewerFiles.join(", "));
}

function assertNoBuildOnlyArtifacts(rootDir: string) {
  const stack = [rootDir];
  while (stack.length > 0) {
    const current = stack.pop();
    if (!current) continue;
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      const full = join(current, entry.name);
      if (/^lightningcss(?:-[a-z0-9-]+)?(?:\.|$)|\.node$/i.test(entry.name)) {
        throw new Error(`Build-only artifact must not enter release archive: ${full}`);
      }
      if (entry.isDirectory()) stack.push(full);
    }
  }
}

// Some published crates omit their repository license. Pin the upstream
// files to the crate's VCS revision (for seahash, the following license commit).
const upstreamLicenses: Record<string, [string, string]> = {
  "accesskit-0.24.1": [
    "https://raw.githubusercontent.com/AccessKit/accesskit/a55d3e1a18bb9ef0e4bccc9083fb13c3e0ad8969/LICENSE-MIT",
    "sha256-I/GOA9xJ35FiL+KnYXZJdATkbO2KcV2dK2enRGVxzKM=",
  ],
  "alloc-stdlib-0.3.0": [
    "https://raw.githubusercontent.com/dropbox/rust-alloc-no-stdlib/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE",
    "sha256-wMVvJtnAUcrE0gDDTITnrpqqhT4BqYKh3wiwmTHlGK4=",
  ],
  "harfrust-0.5.2": [
    "https://raw.githubusercontent.com/harfbuzz/harfrust/efdae3142ab76a2f1524d72cff9e3dfdc5afd7ca/LICENSE",
    "sha256-Onw/C4h6u3xjj68CLSkldBhFhhTGcksSDO7/snn5x9I=",
  ],
  "lyon_geom-1.0.20": [
    "https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT",
    "sha256-gPJ16Q15mRHtODCn8kKi71pK3iCS/gqge/stLPLyuV4=",
  ],
  "lyon_path-1.0.19": [
    "https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-MIT",
    "sha256-gPJ16Q15mRHtODCn8kKi71pK3iCS/gqge/stLPLyuV4=",
  ],
  "profiling-1.0.18": [
    "https://raw.githubusercontent.com/aclysma/profiling/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT",
    "sha256-yBZ/3u7UbT8kTT+Fxb+ZjOiJNDaRwyvixhqLxLXAgzM=",
  ],
  "profiling-procmacros-1.0.18": [
    "https://raw.githubusercontent.com/aclysma/profiling/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT",
    "sha256-yBZ/3u7UbT8kTT+Fxb+ZjOiJNDaRwyvixhqLxLXAgzM=",
  ],
  "seahash-4.1.0": [
    "https://gitlab.redox-os.org/api/v4/projects/redox-os%2Fseahash/repository/files/LICENSE/raw?ref=74c02182146d1edd7c91a9e6eddefc7390682a70",
    "sha256-I/GOA9xJ35FiL+KnYXZJdATkbO2KcV2dK2enRGVxzKM=",
  ],
  "spirv-0.4.0+sdk-1.4.341.0": [
    "https://raw.githubusercontent.com/gfx-rs/rspirv/8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4/LICENSE",
    "sha256-z8d0m5b2O9McPEK1xHG/dWgUBT6EfBDz6wA0F7xSPTA=",
  ],
  "svg_fmt-0.4.5": [
    "https://raw.githubusercontent.com/nical/rust_debug/93f414cd572b5c2781df93dbdc068ed13443d05a/LICENSE",
    "sha256-fpi+1/EAdHqq59gquU++a3b9a4SwmjqqQTv/gZbQ+7E=",
  ],
  "taffy-0.16.1": [
    "https://raw.githubusercontent.com/DioxusLabs/taffy/d0ab9cf7344d702d2d24774d31e5237bde989c14/LICENSE",
    "sha256-+X2vGgEkQT3M85mk5mJrS3Ss0FKC+AttZKyCIlZQt3o=",
  ],
  "tree-sitter-0.25.10": [
    "https://raw.githubusercontent.com/tree-sitter/tree-sitter/da6fe9beb4f7f67beb75914ca8e0d48ae48d6406/LICENSE",
    "sha256-X5z5+2rLGXKzWuKRGc5WO7YOwJdla8S2m5usLQTHoUc=",
  ],
  "tree-sitter-typescript-0.23.2": [
    "https://raw.githubusercontent.com/tree-sitter/tree-sitter-typescript/f975a621f4e7f532fe322e13c4f79495e0a7b2e7/LICENSE",
    "sha256-Sb8zz3jvWJfk4WHOFRfffeGuUEKmW2vP1EQB4PxgZVk=",
  ],
  "zune-core-0.4.12": [
    "https://raw.githubusercontent.com/etemesi254/zune-image/f8fbb123d5ed04441e8324a555bfcda0cb1bd28f/LICENSE.md",
    "sha256-xt/xRqnzGEisKW+qWgikJTyvLDhMhvkG3Jnn/Ao5zIw=",
  ],
  "zune-jpeg-0.4.21": [
    "https://raw.githubusercontent.com/etemesi254/zune-image/fa2c767a01d7d9373911d0bf63e0588553d67e0e/LICENSE.md",
    "sha256-xt/xRqnzGEisKW+qWgikJTyvLDhMhvkG3Jnn/Ao5zIw=",
  ],
};

async function copyUpstreamLicense(dest: string) {
  const id = basename(dest);
  const pinned = upstreamLicenses[id];
  if (!pinned) throw new Error(`No license file found for ${id}`);
  const [url, integrity] = pinned;
  const response = await fetch(url, {
    integrity,
    redirect: "error",
    signal: AbortSignal.timeout(30000),
  });
  if (!response.ok) throw new Error(`Cannot fetch ${url}: HTTP ${response.status}`);
  const license = await response.bytes();
  if (!license.length) throw new Error(`Empty license for ${id}`);
  writeFileSync(join(dest, "LICENSE"), license);
}

const host = output("rustc", ["-vV"]).match(/^host: (\S+)$/m)?.[1];
if (!host) throw new Error("rustc did not report a host target");
const metadata: { packages: CargoPackage[]; target_directory: string } = JSON.parse(
  output("cargo", ["metadata", "--locked", "--format-version", "1", "--filter-platform", host]),
);
const cli = metadata.packages.find((pkg) => pkg.source === null && pkg.name === "dui");
if (!cli) throw new Error("dui package missing from Cargo workspace");

execFileSync("cargo", ["build", "--release", "--locked", "--bin", cli.name, "--target", host], {
  stdio: "inherit",
  env: { ...process.env, DUI_EMBED_GPUI_WASM: "1", DUI_GPUI_WEB_DIR: web },
});
const binary = join(metadata.target_directory, host, "release", "dui");
const { version }: { version: string } = JSON.parse(output(binary, ["--version"]));
const name = `dui-${version}-${host}`;
const filename = name + ".tar.gz";
const out = join(metadata.target_directory, "dist");
mkdirSync(out, { recursive: true });
const stage = mkdtempSync(join(out, ".package-"));
try {
  const dir = join(stage, name);
  mkdirSync(dir);
  copyFileSync(binary, join(dir, "dui"));
  verifyViewer(join(dir, "dui"));
  for (const file of ["LICENSE", "NOTICE", "THIRD_PARTY_NOTICES"])
    copyFileSync(file, join(dir, file));
  copyFileSync("docs/binary-install.md", join(dir, "README.md"));

  const notices = join(dir, "licenses");
  mkdirSync(notices);
  copyFileSync(join(adapter, "fonts/NOTICE"), join(notices, "DroidSansFallback-NOTICE"));
  // The embedded viewer has its own locked workspace. Shared dependencies
  // need only one copy of their notices.
  const viewer: { packages: CargoPackage[] } = JSON.parse(
    output("cargo", [
      "metadata",
      "--manifest-path",
      join(adapter, "Cargo.toml"),
      "--locked",
      "--format-version",
      "1",
      "--filter-platform",
      wasmTarget,
    ]),
  );
  for (const pkg of [...metadata.packages, ...viewer.packages]) {
    if (pkg.source === null) continue;
    const dest = join(notices, `${pkg.name}-${pkg.version}`);
    if (existsSync(dest)) continue;
    const source = dirname(pkg.manifest_path);
    const files = new Set(
      readdirSync(source, { withFileTypes: true })
        .filter(
          (entry) =>
            entry.isFile() &&
            /^(licen[sc]e|copying|copyright|notice|unlicense)([-._]|$)/i.test(entry.name),
        )
        .map((entry) => entry.name),
    );
    if (pkg.license_file) files.add(pkg.license_file);
    mkdirSync(dest);
    if (!files.size) await copyUpstreamLicense(dest);
    for (const file of files) copyFileSync(join(source, file), join(dest, basename(file)));
  }
  const rust = join(
    output("rustc", ["--print", "sysroot"]),
    "share/doc/rust/COPYRIGHT-library.html",
  );
  if (existsSync(rust)) copyFileSync(rust, join(notices, "rust-std.html"));

  // When Canvas is explicitly co-embedded, ship the npm package's Apache-2.0
  // license and NOTICE beside the binary since npm notices are not Cargo metadata.
  if (process.env.DUI_EMBED_CANVAS === "1") {
    const canvasPackage = join("apps/canvas/node_modules/@de-novo/canvas");
    const canvasVersion = JSON.parse(
      readFileSync(join(canvasPackage, "package.json"), "utf8"),
    ).version;
    const canvasNotices = join(notices, `de-novo-canvas-${canvasVersion}`);
    mkdirSync(canvasNotices);
    for (const file of ["LICENSE", "NOTICE"]) {
      const source = join(canvasPackage, file);
      if (!existsSync(source)) throw new Error(`Missing @de-novo/canvas ${file}`);
      copyFileSync(source, join(canvasNotices, file));
    }
  }

  assertNoBuildOnlyArtifacts(dir);
  const archive = join(stage, filename);
  execFileSync("tar", ["-czf", archive, "-C", stage, name], {
    env: { ...process.env, COPYFILE_DISABLE: "1" },
  });
  const digest = createHash("sha256").update(readFileSync(archive)).digest("hex");
  writeFileSync(archive + ".sha256", digest + "  " + filename + "\n");
  const installer = readFileSync("scripts/install.sh.in", "utf8").replace("@VERSION@", version);
  writeFileSync(join(stage, "install.sh"), installer, { mode: 0o755 });
  renameSync(archive, join(out, filename));
  renameSync(archive + ".sha256", join(out, filename + ".sha256"));
  renameSync(join(stage, "install.sh"), join(out, "install.sh"));
  console.log(join(out, filename));
} finally {
  rmSync(stage, { recursive: true, force: true });
}
