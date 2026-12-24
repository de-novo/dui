import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { adapterRoot, type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { location, declaration, text, openModel } from "./kit.js";

export async function positionTests(cdp: ChromeCdp, scratch: string) {
  // Regression fixture for #1017: two oracle scenarios (sticky and fixed) whose position
  // value is unresolved, plus proven sticky/fixed boxes with an unresolved inset, all at a
  // scrolled reference position. The renderer may use normal flow only as a labelled
  // approximation when the scheme itself is unknown; with a proven scheme it must preserve
  // that layout participation while leaving the unknown inset unproven and unmeasured.
  const positionFixturePath = resolve(adapterRoot, "fixtures/unresolved-position-scroll.json");
  const positionFixture = JSON.parse(readFileSync(positionFixturePath, "utf8")) as Json;
  const positionPage = await openModel(
    cdp,
    scratch,
    "unresolved-position-scroll",
    positionFixture,
    { component: "root", unresolvedLabels: true },
  );
  await cdp.evaluate(positionPage.page, "window.scrollTo(0, 500)", true);
  await cdp.evaluate(
    positionPage.page,
    "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
    true,
  );
  const positionProbe = (await cdp.evaluate(
    positionPage.page,
    `(() => {
        const byId = (id) => document.querySelector('[data-dui-node="' + id + '"]');
        const probe = (id) => {
          const element = byId(id);
          if (!(element instanceof HTMLElement)) return null;
          return {
            inlinePosition: element.style.position,
            inlineTop: element.style.top,
            computedPosition: getComputedStyle(element).position,
            positioning: element.getAttribute('data-dui-positioning'),
            reason: element.getAttribute('data-dui-positioning-reason'),
            approximation: element.getAttribute('data-dui-positioning-approximation'),
            unresolved: element.getAttribute('data-dui-unresolved'),
          };
        };
        return {
          scrollY: window.scrollY,
          stickyPosition: probe('sticky-position-unresolved'),
          fixedPosition: probe('fixed-position-unresolved'),
          stickyInset: probe('sticky-inset-unresolved'),
          fixedInset: probe('fixed-inset-unresolved'),
          staticInset: probe('static-inset-unresolved'),
          inlineOverride: probe('inline-override-control'),
          cascadeOverride: probe('cascade-override-control'),
          independent: probe('independent-control'),
          labels: [...document.querySelectorAll('.dui-unresolved-label')]
            .filter((label) => !label.hidden)
            .map((label) => label.textContent),
        };
      })()`,
  )) as Json;
  assert.equal(positionProbe.scrollY, 500, JSON.stringify(positionProbe));
  for (const key of ["stickyPosition", "fixedPosition"]) {
    const probe = positionProbe[key] as Json;
    assert.equal(probe.inlinePosition, "", `${key}: ${JSON.stringify(positionProbe)}`);
    assert.equal(probe.inlineTop, "", `${key}: ${JSON.stringify(positionProbe)}`);
    assert.equal(probe.positioning, "unverified", `${key}: ${JSON.stringify(positionProbe)}`);
    assert.equal(probe.approximation, "normal-flow", `${key}: ${JSON.stringify(positionProbe)}`);
    assert.match(
      String(probe.reason),
      /normal-flow layout is only an unverified approximation/,
      `${key}: ${JSON.stringify(positionProbe)}`,
    );
  }
  for (const [key, scheme] of [
    ["stickyInset", "sticky"],
    ["fixedInset", "fixed"],
  ] as const) {
    const probe = positionProbe[key] as Json;
    assert.equal(probe.inlinePosition, scheme, `${key}: ${JSON.stringify(positionProbe)}`);
    assert.equal(probe.inlineTop, "", `${key}: ${JSON.stringify(positionProbe)}`);
    assert.equal(probe.computedPosition, scheme, `${key}: ${JSON.stringify(positionProbe)}`);
    assert.equal(probe.positioning, "unverified", `${key}: ${JSON.stringify(positionProbe)}`);
    assert.equal(probe.approximation, "proven-scheme", `${key}: ${JSON.stringify(positionProbe)}`);
    assert.match(
      String(probe.reason),
      /painted position is only an unverified approximation/,
      `${key}: ${JSON.stringify(positionProbe)}`,
    );
  }
  assert.match(String(positionProbe.stickyPosition.reason), /position is unresolved/);
  assert.match(String(positionProbe.fixedPosition.reason), /position is unresolved/);
  assert.match(String(positionProbe.stickyInset.reason), /position sticky depends/);
  assert.match(String(positionProbe.fixedInset.reason), /position fixed depends/);
  assert.equal(positionProbe.staticInset.positioning, null, JSON.stringify(positionProbe));
  assert.equal(
    positionProbe.staticInset.inlinePosition,
    "static",
    "an unresolved inset is irrelevant to a proven static box",
  );
  assert.equal(positionProbe.independent.positioning, null, JSON.stringify(positionProbe));
  assert.equal(positionProbe.independent.inlinePosition, "relative");
  assert.equal(positionProbe.inlineOverride.positioning, null, JSON.stringify(positionProbe));
  assert.equal(
    positionProbe.inlineOverride.inlinePosition,
    "fixed",
    "a fully proven inline style object is the later cascade input and overrides the unproven declaration",
  );
  assert.equal(positionProbe.inlineOverride.inlineTop, "0px");
  assert.equal(positionProbe.cascadeOverride.positioning, null, JSON.stringify(positionProbe));
  assert.equal(
    positionProbe.cascadeOverride.inlinePosition,
    "fixed",
    "a later proven declaration is the winning cascade input and overrides the unproven earlier one",
  );
  assert.equal(
    (positionProbe.labels as string[]).filter(
      (label) => label === "!position unknown (normal-flow approximation)",
    ).length,
    2,
    JSON.stringify(positionProbe.labels),
  );
  assert.equal(
    (positionProbe.labels as string[]).filter(
      (label) => label === "!position unknown (proven-scheme approximation)",
    ).length,
    2,
    JSON.stringify(positionProbe.labels),
  );
  await cdp.closePage(positionPage.page);

  const positionBoxesPath = join(scratch, "unresolved-position-boxes.json");
  execFileSync(
    process.execPath,
    [
      resolve(adapterRoot, "dist/render-model.js"),
      "--model",
      positionFixturePath,
      "--component",
      "root",
      "--width",
      "390",
      "--height",
      "844",
      "--scroll-y",
      "500",
      "--out",
      join(scratch, "unresolved-position.png"),
      "--boxes-out",
      positionBoxesPath,
    ],
    { encoding: "utf8", stdio: "pipe" },
  );
  const positionBoxes = new Map<string, Json>(
    (JSON.parse(readFileSync(positionBoxesPath, "utf8")) as Json[]).map((box) => [
      String(box.id),
      box,
    ]),
  );
  for (const id of ["sticky-position-unresolved", "fixed-position-unresolved"]) {
    assert.deepEqual(
      positionBoxes.get(id)?.positioning,
      {
        status: "unverified",
        reason:
          "box position is unknown because position is unresolved (Cannot prove the winning built CSS cascade); normal-flow layout is only an unverified approximation",
        approximation: "normal-flow",
        properties: ["position"],
      },
      `${id}: ${JSON.stringify(positionBoxes.get(id))}`,
    );
  }
  for (const id of ["sticky-inset-unresolved", "fixed-inset-unresolved"]) {
    assert.equal(positionBoxes.get(id)?.positioning?.status, "unverified", id);
    assert.equal(positionBoxes.get(id)?.positioning?.approximation, "proven-scheme", id);
    assert.deepEqual(positionBoxes.get(id)?.positioning?.properties, ["top"], id);
    assert.match(
      String(positionBoxes.get(id)?.positioning?.reason),
      /the proven scheme is preserved/,
      id,
    );
  }
  assert.equal(positionBoxes.get("static-inset-unresolved")?.positioning, undefined);
  assert.equal(positionBoxes.get("inline-override-control")?.positioning, undefined);
  assert.equal(positionBoxes.get("cascade-override-control")?.positioning, undefined);
  assert.equal(positionBoxes.get("independent-control")?.positioning, undefined);
  assert.equal(
    positionBoxes.get("fixed-inset-unresolved")?.y,
    1032,
    "the proven fixed scheme stays out of flow; only its exact position is unverified metadata",
  );
  assert.equal(
    positionBoxes.get("independent-control")?.y,
    576,
    "a position-dependent inset approximation must not push independent normal-flow siblings",
  );

  const packageBoundaryNames = ["Link", "Meta", "Title", "Style"];
  const packageBoundaryModel: Json = {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: {
          kind: "element",
          id: "package-boundary-root",
          tag: "main",
          children: [
            ...packageBoundaryNames.map((name) => ({
              kind: "element",
              id: `package-boundary-${name}`,
              tag: name,
              module: "example-package",
              children: [text(`package-boundary-text-${name}`, `visible ${name}`)],
              location,
            })),
            {
              kind: "element",
              id: "package-boundary-childless",
              tag: "Meta",
              module: "example-package",
              location,
            },
            {
              kind: "element",
              id: "package-boundary-solid",
              tag: "Overlay",
              module: "example-package",
              style: [
                declaration("position", { kind: "keyword", value: "fixed" }),
                declaration("top", { kind: "length", value: 0, unit: "px" }),
                declaration("left", { kind: "length", value: 0, unit: "px" }),
                declaration("right", { kind: "length", value: 0, unit: "px" }),
                declaration("bottom", { kind: "length", value: 0, unit: "px" }),
                declaration("width", { kind: "length", value: 1440, unit: "px" }),
                declaration("height", { kind: "length", value: 920, unit: "px" }),
                declaration("backgroundColor", {
                  kind: "color",
                  value: "#000000",
                  css: "rgb(0, 0, 0)",
                }),
                declaration("zIndex", { kind: "number", value: 50 }),
              ],
              location,
            },
          ],
          location,
        },
      },
    ],
  };
  const packageBoundaryPage = await openModel(
    cdp,
    scratch,
    "package-boundary-html-name-collisions",
    packageBoundaryModel,
    { component: "root", unresolvedLabels: false },
  );
  const packageBoundaryRows = (await cdp.evaluate(
    packageBoundaryPage.page,
    `(() => [...document.querySelectorAll('[data-dui-node^="package-boundary-"]')]
        .filter((element) => element.getAttribute('data-dui-node') !== 'package-boundary-root')
        .map((element) => {
          const rect = element.getBoundingClientRect();
          return {
            id: element.getAttribute('data-dui-node'),
            localName: element.localName,
            display: getComputedStyle(element).display,
            position: getComputedStyle(element).position,
            backgroundColor: getComputedStyle(element).backgroundColor,
            width: rect.width,
            height: rect.height,
            text: element.textContent?.trim(),
            placeholder: element.classList.contains('dui-placeholder'),
            reason: element.getAttribute('aria-description') ?? element.getAttribute('title'),
          };
        }))()`,
  )) as Json[];
  assert.equal(packageBoundaryRows.length, packageBoundaryNames.length + 2);
  for (const [index, row] of packageBoundaryRows.slice(0, packageBoundaryNames.length).entries()) {
    const name = packageBoundaryNames[index];
    assert.notEqual(row.localName, name.toLowerCase(), JSON.stringify(row));
    assert.notEqual(row.display, "none", JSON.stringify(row));
    assert.ok(Number(row.height) > 0, JSON.stringify(row));
    assert.equal(row.text, `visible ${name}`, JSON.stringify(row));
  }
  const childlessPackageBoundary = packageBoundaryRows.find(
    (row) => row.id === "package-boundary-childless",
  );
  assert.equal(
    childlessPackageBoundary?.localName,
    "div",
    JSON.stringify(childlessPackageBoundary),
  );
  assert.equal(
    childlessPackageBoundary?.placeholder,
    true,
    JSON.stringify(childlessPackageBoundary),
  );
  assert.match(
    String(childlessPackageBoundary?.reason),
    /package component implementation is not described/,
    JSON.stringify(childlessPackageBoundary),
  );
  assert.ok(Number(childlessPackageBoundary?.height) > 0, JSON.stringify(childlessPackageBoundary));
  // A childless package boundary is presence-unproven: even with every declaration proven, the
  // package may render no host element at all, so none of them may paint solid content.
  const solidPackageBoundary = packageBoundaryRows.find(
    (row) => row.id === "package-boundary-solid",
  );
  assert.equal(solidPackageBoundary?.placeholder, true, JSON.stringify(solidPackageBoundary));
  // Proven geometry still applies because it is the best evidence for where the host would be,
  // but the solid paint that masqueraded as real UI is cleared.
  assert.equal(solidPackageBoundary?.position, "fixed", JSON.stringify(solidPackageBoundary));
  assert.notEqual(
    solidPackageBoundary?.backgroundColor,
    "rgb(0, 0, 0)",
    JSON.stringify(solidPackageBoundary),
  );
  assert.equal(
    solidPackageBoundary?.backgroundColor,
    "rgba(0, 0, 0, 0)",
    JSON.stringify(solidPackageBoundary),
  );
  assert.equal(Number(solidPackageBoundary?.width), 390, JSON.stringify(solidPackageBoundary));
  await cdp.closePage(packageBoundaryPage.page);
}
