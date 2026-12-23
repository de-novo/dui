import assert from "node:assert/strict";
import test from "node:test";
import { projectArchiveFonts } from "./lib/pagesFonts.ts";

test("published fonts keep their address and drop the bytes the archive does not ship", () => {
  const sha256 = "a".repeat(64);
  const bytes = { asset: `asset-${sha256}.woff2`, sha256, bytes: 4 };
  const local = { kind: "local", name: "Inter" };
  const linked = { kind: "external", url: "https://fonts.example/unfetched.woff2" };
  const location = { file: "app.css", line: 1, column: 1 };
  const model = {
    documentStyle: {
      fontFaces: [
        {
          family: "Inter",
          location,
          sources: [
            local,
            { kind: "asset", path: "fonts/inter.woff2", format: "woff2", ...bytes },
            {
              kind: "external",
              url: "https://fonts.example/inter.woff2",
              retrievedUrl: "https://cdn.example/inter.woff2",
              license: "OFL-1.1",
              ...bytes,
            },
          ],
        },
        { family: "Other", location, sources: [linked] },
      ],
    },
    diagnostics: [] as unknown[],
  };
  projectArchiveFonts(model);
  const once = structuredClone(model);
  projectArchiveFonts(model);
  assert.deepEqual(model, once);
  assert.deepEqual(model.documentStyle.fontFaces[0]?.sources, [
    local,
    { kind: "unavailable", path: "fonts/inter.woff2", format: "woff2" },
    { kind: "external", url: "https://fonts.example/inter.woff2", license: "OFL-1.1" },
  ]);
  assert.deepEqual(model.documentStyle.fontFaces[1]?.sources, [linked]);
  assert.deepEqual(model.diagnostics, [
    {
      code: "archive-font-unavailable",
      message: "Font unavailable because this archive does not ship the file.",
      location,
    },
  ]);
});
