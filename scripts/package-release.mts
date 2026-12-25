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
import { installer as renderInstaller } from "./release-assets.mts";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

interface CargoPackage {
  name: string;
  version: string;
  source: string | null;
  manifest_path: string;
  license_file: string | null;
}

const initialCwd = process.cwd();
const { values: cliArgs } = parseArgs({
  args: process.argv.slice(2),
  options: {
    target: { type: "string" },
    "out-dir": { type: "string" },
    "with-desktop": { type: "boolean", default: false },
  },
  strict: true,
});

process.chdir(fileURLToPath(new URL("../", import.meta.url)));
const output = (command: string, args: string[]) =>
  execFileSync(command, args, { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 }).trim();
const adapter = resolve("adapters/render-gpui");
const desktopManifest = resolve("apps/desktop/Cargo.toml");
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
// files to the crate's VCS revision (for seahash and simd_helpers, the following license commit).
const upstreamLicenses: Record<string, [string, string]> = {
  "accesskit-0.24.1": [
    "https://raw.githubusercontent.com/AccessKit/accesskit/a55d3e1a18bb9ef0e4bccc9083fb13c3e0ad8969/LICENSE-MIT",
    "sha256-I/GOA9xJ35FiL+KnYXZJdATkbO2KcV2dK2enRGVxzKM=",
  ],
  "accesskit_consumer-0.38.0": [
    "https://raw.githubusercontent.com/AccessKit/accesskit/c88605b96d04431f9c3c792464a0f2f253480e94/LICENSE-MIT",
    "sha256-I/GOA9xJ35FiL+KnYXZJdATkbO2KcV2dK2enRGVxzKM=",
  ],
  "accesskit_macos-0.26.3": [
    "https://raw.githubusercontent.com/AccessKit/accesskit/c88605b96d04431f9c3c792464a0f2f253480e94/LICENSE-MIT",
    "sha256-I/GOA9xJ35FiL+KnYXZJdATkbO2KcV2dK2enRGVxzKM=",
  ],
  "alloc-stdlib-0.3.0": [
    "https://raw.githubusercontent.com/dropbox/rust-alloc-no-stdlib/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE",
    "sha256-wMVvJtnAUcrE0gDDTITnrpqqhT4BqYKh3wiwmTHlGK4=",
  ],
  "anes-0.1.6": [
    "https://raw.githubusercontent.com/zrzka/anes-rs/378ac7461ecac29fde9e10df7b08359d1315a9ad/LICENSE-MIT",
    "sha256-I/GOA9xJ35FiL+KnYXZJdATkbO2KcV2dK2enRGVxzKM=",
  ],
  "block2-0.5.1": [
    "https://raw.githubusercontent.com/madsmtm/objc2/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt",
    "sha256-41PzexKu+7n5spSQ6DfP7gXZvacIBLNWKDmjKFwd8eU=",
  ],
  "block2-0.6.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/b4167b582b2f75f9a1be75495c41b765344fd03c/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "dispatch2-0.3.1": [
    "https://raw.githubusercontent.com/madsmtm/objc2/8852b424193ca41602281b3d7540d7c8ed51e49a/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "gpui-kit-0.10.0": [
    "https://raw.githubusercontent.com/longbridge/gpui-kit/f697c3133d55c64fa8a5b67926147fb3dadd276d/LICENSE-APACHE",
    "sha256-0bBEnlR4xXS6T2hsJlbff+d9ZoIaYfi27TN4pY7ZqBE=",
  ],
  "harfrust-0.5.2": [
    "https://raw.githubusercontent.com/harfbuzz/harfrust/efdae3142ab76a2f1524d72cff9e3dfdc5afd7ca/LICENSE",
    "sha256-Onw/C4h6u3xjj68CLSkldBhFhhTGcksSDO7/snn5x9I=",
  ],
  "lyon-1.0.19": [
    "https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-MIT",
    "sha256-gPJ16Q15mRHtODCn8kKi71pK3iCS/gqge/stLPLyuV4=",
  ],
  "lyon_algorithms-1.0.22": [
    "https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT",
    "sha256-gPJ16Q15mRHtODCn8kKi71pK3iCS/gqge/stLPLyuV4=",
  ],
  "lyon_geom-1.0.20": [
    "https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT",
    "sha256-gPJ16Q15mRHtODCn8kKi71pK3iCS/gqge/stLPLyuV4=",
  ],
  "lyon_path-1.0.19": [
    "https://raw.githubusercontent.com/nical/lyon/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-MIT",
    "sha256-gPJ16Q15mRHtODCn8kKi71pK3iCS/gqge/stLPLyuV4=",
  ],
  "lyon_tessellation-1.0.23": [
    "https://raw.githubusercontent.com/nical/lyon/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT",
    "sha256-gPJ16Q15mRHtODCn8kKi71pK3iCS/gqge/stLPLyuV4=",
  ],
  "mac-0.1.1": [
    "https://raw.githubusercontent.com/reem/rust-mac/66afc663b68a65633ea165c742b5a9c6734581c2/README.md",
    "sha256-jtt6kS0pWs8eHP6v3RmmgTpjswHHu/2jxn9lUJvY2Mw=",
  ],
  "objc-sys-0.3.5": [
    "https://raw.githubusercontent.com/madsmtm/objc2/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt",
    "sha256-41PzexKu+7n5spSQ6DfP7gXZvacIBLNWKDmjKFwd8eU=",
  ],
  "objc2-0.5.3": [
    "https://raw.githubusercontent.com/madsmtm/objc2/5237cbf081d04ef75a1f6a207b4018e7c1ae7438/LICENSE.txt",
    "sha256-41PzexKu+7n5spSQ6DfP7gXZvacIBLNWKDmjKFwd8eU=",
  ],
  "objc2-0.6.5": [
    "https://raw.githubusercontent.com/madsmtm/objc2/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-app-kit-0.2.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt",
    "sha256-41PzexKu+7n5spSQ6DfP7gXZvacIBLNWKDmjKFwd8eU=",
  ],
  "objc2-app-kit-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-cloud-kit-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-core-data-0.2.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt",
    "sha256-41PzexKu+7n5spSQ6DfP7gXZvacIBLNWKDmjKFwd8eU=",
  ],
  "objc2-core-data-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-core-foundation-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-core-graphics-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-core-image-0.2.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt",
    "sha256-41PzexKu+7n5spSQ6DfP7gXZvacIBLNWKDmjKFwd8eU=",
  ],
  "objc2-core-image-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-core-services-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-core-text-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-core-video-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-encode-4.1.0": [
    "https://raw.githubusercontent.com/madsmtm/objc2/8d214f5477365ffcbcbb7de058c86ed9a518efb7/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-foundation-0.2.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt",
    "sha256-41PzexKu+7n5spSQ6DfP7gXZvacIBLNWKDmjKFwd8eU=",
  ],
  "objc2-foundation-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-io-surface-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-metal-0.2.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt",
    "sha256-41PzexKu+7n5spSQ6DfP7gXZvacIBLNWKDmjKFwd8eU=",
  ],
  "objc2-metal-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-quartz-core-0.2.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt",
    "sha256-41PzexKu+7n5spSQ6DfP7gXZvacIBLNWKDmjKFwd8eU=",
  ],
  "objc2-quartz-core-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-security-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-uniform-type-identifiers-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "objc2-user-notifications-0.3.2": [
    "https://raw.githubusercontent.com/madsmtm/objc2/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md",
    "sha256-f5dvfpyy2H33IwYG/rkyw/IawOZkBFp3W2AARv+FDFQ=",
  ],
  "pathfinder_geometry-0.5.1": [
    "https://raw.githubusercontent.com/servo/pathfinder/6c3c0466f451c5bd2007087728cd168798cd64e8/LICENSE-MIT",
    "sha256-BiGHjmHw0P2gVLy+At91GSwoveHsyCicvYauui3XJyA=",
  ],
  "pathfinder_simd-0.5.6": [
    "https://raw.githubusercontent.com/servo/pathfinder/6c3c0466f451c5bd2007087728cd168798cd64e8/LICENSE-MIT",
    "sha256-BiGHjmHw0P2gVLy+At91GSwoveHsyCicvYauui3XJyA=",
  ],
  "profiling-1.0.18": [
    "https://raw.githubusercontent.com/aclysma/profiling/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT",
    "sha256-yBZ/3u7UbT8kTT+Fxb+ZjOiJNDaRwyvixhqLxLXAgzM=",
  ],
  "profiling-procmacros-1.0.18": [
    "https://raw.githubusercontent.com/aclysma/profiling/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT",
    "sha256-yBZ/3u7UbT8kTT+Fxb+ZjOiJNDaRwyvixhqLxLXAgzM=",
  ],
  "rust-i18n-macro-4.2.4": [
    "https://raw.githubusercontent.com/longbridge/rust-i18n/5f3ea5ba03395f2f2908e3587e01788cfdfd3555/LICENSE",
    "sha256-1v3mwo7LzPx/bZfAutuxS76izI9egajBU3IEvf7ZptU=",
  ],
  "rust-i18n-support-4.2.4": [
    "https://raw.githubusercontent.com/longbridge/rust-i18n/5f3ea5ba03395f2f2908e3587e01788cfdfd3555/LICENSE",
    "sha256-1v3mwo7LzPx/bZfAutuxS76izI9egajBU3IEvf7ZptU=",
  ],
  "seahash-4.1.0": [
    "https://gitlab.redox-os.org/api/v4/projects/redox-os%2Fseahash/repository/files/LICENSE/raw?ref=74c02182146d1edd7c91a9e6eddefc7390682a70",
    "sha256-I/GOA9xJ35FiL+KnYXZJdATkbO2KcV2dK2enRGVxzKM=",
  ],
  "simd_helpers-0.1.0": [
    "https://raw.githubusercontent.com/lu-zero/simd_helpers/82040194cd05affb060bf94d6f19f82a771d07fb/LICENSE",
    "sha256-1p8krYTsKt5kwLaL2zG0EXDpl7FYNwNCBWkYMpzJrx4=",
  ],
  "spirv-0.4.0+sdk-1.4.341.0": [
    "https://raw.githubusercontent.com/gfx-rs/rspirv/8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4/LICENSE",
    "sha256-z8d0m5b2O9McPEK1xHG/dWgUBT6EfBDz6wA0F7xSPTA=",
  ],
  "svg_fmt-0.4.5": [
    "https://raw.githubusercontent.com/nical/rust_debug/93f414cd572b5c2781df93dbdc068ed13443d05a/LICENSE",
    "sha256-fpi+1/EAdHqq59gquU++a3b9a4SwmjqqQTv/gZbQ+7E=",
  ],
  "taffy-0.15.1": [
    "https://raw.githubusercontent.com/DioxusLabs/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE",
    "sha256-+X2vGgEkQT3M85mk5mJrS3Ss0FKC+AttZKyCIlZQt3o=",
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
  // crates.io's v8 package ships no licence file; this is rusty_v8's MIT licence at tag v158.1.0.
  "v8-158.1.0": [
    "https://raw.githubusercontent.com/denoland/rusty_v8/f7258fb721d8c52a96ea366a94f67c17c846fbfe/LICENSE",
    "sha256-HGNW+3UdRfDFMJPr+Kf15YDoAvUZmReOGdYPPsOeFH0=",
  ],
  "zune-core-0.4.12": [
    "https://raw.githubusercontent.com/etemesi254/zune-image/f8fbb123d5ed04441e8324a555bfcda0cb1bd28f/LICENSE.md",
    "sha256-xt/xRqnzGEisKW+qWgikJTyvLDhMhvkG3Jnn/Ao5zIw=",
  ],
  "zune-inflate-0.2.54": [
    "https://raw.githubusercontent.com/etemesi254/zune-image/69502ce83fdfecdd0beefd677e2abb3781b29d98/LICENSE.md",
    "sha256-6HDX/XgZqfBFPGJ5jLUq6V0UioyR3C3h2YP5lxQ8ct4=",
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
const target = cliArgs.target ?? host;
const withDesktop = cliArgs["with-desktop"];
if (withDesktop && !target.endsWith("-apple-darwin")) {
  throw new Error(`--with-desktop is only supported on macOS (*-apple-darwin), got ${target}`);
}

const metadata: { packages: CargoPackage[]; target_directory: string } = JSON.parse(
  output("cargo", ["metadata", "--locked", "--format-version", "1", "--filter-platform", target]),
);
const cli = metadata.packages.find((pkg) => pkg.source === null && pkg.name === "dui");
if (!cli) throw new Error("dui package missing from Cargo workspace");

execFileSync("cargo", ["build", "--release", "--locked", "--bin", cli.name, "--target", target], {
  stdio: "inherit",
  env: { ...process.env, DUI_EMBED_GPUI_WASM: "1", DUI_GPUI_WEB_DIR: web },
});
const binary = join(metadata.target_directory, target, "release", "dui");
const { version }: { version: string } =
  target === host ? JSON.parse(output(binary, ["--version"])) : { version: cli.version };

let desktopBinary: string | undefined;
let desktopPackages: CargoPackage[] = [];
if (withDesktop) {
  const desktopMeta: { packages: CargoPackage[]; target_directory: string } = JSON.parse(
    output("cargo", [
      "metadata",
      "--manifest-path",
      desktopManifest,
      "--locked",
      "--format-version",
      "1",
      "--filter-platform",
      target,
    ]),
  );
  execFileSync(
    "cargo",
    [
      "build",
      "--release",
      "--locked",
      "--manifest-path",
      desktopManifest,
      "--bin",
      "dui-desktop",
      "--target",
      target,
    ],
    { stdio: "inherit" },
  );
  desktopBinary = join(desktopMeta.target_directory, target, "release", "dui-desktop");
  desktopPackages = desktopMeta.packages;
}

const name = `dui-${version}-${target}`;
const filename = name + ".tar.gz";
const out = cliArgs["out-dir"]
  ? resolve(initialCwd, cliArgs["out-dir"])
  : join(metadata.target_directory, "dist");
mkdirSync(out, { recursive: true });
const stage = mkdtempSync(join(out, ".package-"));
try {
  const dir = join(stage, name);
  mkdirSync(dir);
  copyFileSync(binary, join(dir, "dui"));
  verifyViewer(join(dir, "dui"));
  if (desktopBinary) {
    copyFileSync(desktopBinary, join(dir, "dui-desktop"));
  }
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
  for (const pkg of [...metadata.packages, ...viewer.packages, ...desktopPackages]) {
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

  assertNoBuildOnlyArtifacts(dir);
  const archive = join(stage, filename);
  execFileSync("tar", ["-czf", archive, "-C", stage, name], {
    env: { ...process.env, COPYFILE_DISABLE: "1" },
  });
  const digest = createHash("sha256").update(readFileSync(archive)).digest("hex");
  writeFileSync(archive + ".sha256", digest + "  " + filename + "\n");
  const installer = renderInstaller(version);
  writeFileSync(join(stage, "install.sh"), installer, { mode: 0o755 });
  renameSync(archive, join(out, filename));
  renameSync(archive + ".sha256", join(out, filename + ".sha256"));
  renameSync(join(stage, "install.sh"), join(out, "install.sh"));
  console.log(join(out, filename));
} finally {
  rmSync(stage, { recursive: true, force: true });
}
