import assert from "node:assert/strict";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { location, declaration, text, fixtureModel, resolvedBackground, openModel } from "./kit.js";

export async function mediaColorSchemeTests(cdp: ChromeCdp, scratch: string) {
  const mediaSchemeModel: Json = {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    documentStyle: { rootFontSize: { value: 16, unit: "px" } },
    builtCssCascade: {
      version: 1,
      layers: [],
      rules: [
        {
          id: "scheme-light",
          selector: ":root",
          selectorAst: { compounds: [] },
          specificity: [0, 1, 0],
          sourceOrder: 0,
          important: false,
          declarations: [
            {
              cssProperty: "--scheme-width",
              important: false,
              longhands: [
                {
                  cssProperty: "--scheme-width",
                  value: { kind: "length", value: 120, unit: "px" },
                },
              ],
              from: { syntax: "stylesheet", text: "--scheme-width:120px;", location },
            },
          ],
        },
        {
          id: "scheme-dark",
          selector: ":root",
          selectorAst: { compounds: [] },
          specificity: [0, 1, 0],
          sourceOrder: 1,
          important: false,
          when: [{ query: "(prefers-color-scheme: dark)", colorScheme: "dark" }],
          declarations: [
            {
              cssProperty: "--scheme-width",
              important: false,
              longhands: [
                {
                  cssProperty: "--scheme-width",
                  value: { kind: "length", value: 240, unit: "px" },
                },
              ],
              from: { syntax: "stylesheet", text: "--scheme-width:240px;", location },
            },
          ],
        },
      ],
      registeredProperties: [],
      candidateSets: [],
      matchLimits: [],
    },
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: {
          kind: "element",
          id: "media-scheme-root",
          tag: "main",
          style: [
            declaration("width", {
              kind: "unresolved",
              text: "var(--scheme-width)",
              reason: "Cannot determine style value from built CSS",
            }),
            declaration("height", { kind: "length", value: 20, unit: "px" }),
          ],
          children: [],
          location,
        },
      },
    ],
  };
  const mediaSchemeWidth = async (name: string, schemeInput?: "dark") => {
    const mediaInput: Json = { component: "root", unresolvedLabels: true };
    if (schemeInput) mediaInput.colorScheme = schemeInput;
    const page = await openModel(cdp, scratch, name, mediaSchemeModel, mediaInput);
    const result = (await cdp.evaluate(
      page.page,
      `(() => ({
          darkMedia: matchMedia('(prefers-color-scheme: dark)').matches,
          width: getComputedStyle(document.querySelector('[data-dui-node="media-scheme-root"]')).width,
          marker: document.documentElement.dataset.duiUnresolved ?? '',
        }))()`,
    )) as Json;
    await cdp.closePage(page.page);
    return result;
  };
  const defaultScheme = await mediaSchemeWidth("media-scheme-default");
  assert.equal(defaultScheme.darkMedia, false, "the default render is pinned light");
  assert.equal(defaultScheme.width, "120px", "the light custom-property rule applies by default");
  assert.match(String(defaultScheme.marker), /color scheme is unproven/);
  const explicitDarkScheme = await mediaSchemeWidth("media-scheme-dark", "dark");
  assert.equal(explicitDarkScheme.darkMedia, true, "--color-scheme dark is pinned dark");
  assert.equal(explicitDarkScheme.width, "240px", "the dark custom-property rule applies");
  assert.equal(explicitDarkScheme.marker, "", "an explicit scheme has no fallback marker");

  for (const scheme of ["dark", "light"] as const) {
    const inheritModel = fixtureModel(resolvedBackground);
    inheritModel.documentStyle.body.style.push(
      declaration("color", { kind: "color", value: "#eeeef0" }, { colorScheme: "dark" }),
      declaration("color", { kind: "color", value: "#161618" }, { colorScheme: "light" }),
    );
    inheritModel.components[0].root.children.push({
      kind: "element",
      id: `inherit-parent-${scheme}`,
      tag: "p",
      style: [
        declaration("color", {
          kind: "unresolved",
          text: "var(--foreground)",
          reason: "Cannot determine style value from built CSS",
        }),
      ],
      children: [
        {
          kind: "element",
          id: `inherit-link-${scheme}`,
          tag: "a",
          props: { href: { kind: "literal", value: "#" } },
          style: [declaration("color", { kind: "keyword", value: "inherit" })],
          children: [text(`inherit-text-${scheme}`, "inherited")],
          location,
        },
      ],
      location,
    });
    const inheritPage = await openModel(cdp, scratch, `inherit-${scheme}`, inheritModel, {
      component: "root",
      colorScheme: scheme,
      unresolvedLabels: true,
    });
    const inherited = (await cdp.evaluate(
      inheritPage.page,
      `(() => {
          const link = document.querySelector('[data-dui-node="inherit-link-${scheme}"]');
          return {
            inline: link instanceof HTMLElement ? link.style.color : '',
            computed: link ? getComputedStyle(link).color : '',
            marked: link instanceof HTMLElement ? link.dataset.duiUnresolved ?? '' : '',
          };
        })()`,
    )) as Json;
    assert.notEqual(
      inherited.inline,
      "",
      "color:inherit is not dropped for a missing model parent value",
    );
    assert.equal(
      inherited.computed,
      scheme === "dark" ? "rgb(238, 238, 240)" : "rgb(22, 22, 24)",
      "the link uses the document colour inherited through the parent rather than the UA link colour",
    );
    assert.match(String(inherited.marked), /color/);
    await cdp.closePage(inheritPage.page);
  }
}
