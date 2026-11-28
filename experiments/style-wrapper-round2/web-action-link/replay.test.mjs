import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { interpretButton, interpretClicks, interpretLink } from "./causes.mjs";
import {compareSuppliedPair} from "./provenance-probe.mjs";
import {assignOrigin} from "./provenance.mjs";
import { MEASUREMENT_FRAME, readFacts, renderNeutral, shareCaptions } from "./replay.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = join(here, "../../run39-rule-fixtures/evidence/models");
const banned = ["control.action", "navigation.destination", "control-action", "navigation-destination", "/inbox", "/archive"];

function model(name) {
  return JSON.parse(readFileSync(join(fixtures, name), "utf8"));
}

function element(tag, props, children, id = tag) {
  return { kind: "element", id, tag, props, children };
}

function text(value, id = "text") {
  return { kind: "text", id, parts: [{ kind: "literal", value }] };
}

function wrap(root, edges) {
  return { screens: [{ component: "c" }], components: [{ id: "c", root }], edges };
}

test("measurement frame does not force button font inheritance", () => {
  assert.equal(MEASUREMENT_FRAME.includes("button"), false);
  assert.equal(MEASUREMENT_FRAME.includes("font:inherit"), false);
  for (const name of ["replay.mjs", "provenance.mjs", "causes.mjs"]) {
    const source = readFileSync(join(here, name), "utf8");
    for (const token of banned) assert.equal(source.includes(token), false, name + " contains " + token);
  }
});

test("button facts keep label and enabled and record the missing action", () => {
  const drawn = renderNeutral(model("control-action-390.json"));
  assert.equal(drawn.facts.controls.length, 1);
  assert.equal(drawn.facts.controls[0].label, "Save");
  assert.equal(drawn.facts.controls[0].enabled, false);
  assert.equal(drawn.facts.controls[0].action, null);
  assert.ok(drawn.losses.some((loss) => loss.code === "action-not-authored"));
  assert.match(drawn.html, /<button\b[^>]*\sdisabled[\s>]/);
  assert.equal(drawn.html.includes("href="), false);
  assert.equal(drawn.html.includes("font:inherit"), false);
  assert.deepEqual(readFacts(model("control-action-1440.json")).controls, drawn.facts.controls);
});

test("link facts keep two destinations, recover one physical margin, and stay inert", () => {
  const drawn = renderNeutral(model("navigation-destination-390.json"));
  const destinations = drawn.facts.links.map((link) => link.destination);
  assert.equal(destinations.length, 2);
  assert.notEqual(destinations[0], destinations[1]);
  assert.ok(destinations.every((destination) => destination.startsWith("/")));
  assert.ok(drawn.losses.some((loss) => loss.code === "arguments-not-authored"));
  assert.equal(drawn.recovered.length, 2);
  assert.ok(drawn.recovered.every((item) => item.property === "margin-right" && item.text.includes(item.property)));
  assert.equal(drawn.html.split("margin-right:").length - 1, 2);
  assert.equal(drawn.html.includes("href="), false);
  assert.equal(drawn.html.includes("http://"), false);
  assert.equal(drawn.html.includes("https://"), false);
  for (const destination of destinations) assert.ok(drawn.html.includes("data-destination=\"" + destination + "\""));
  assert.deepEqual(readFacts(model("navigation-destination-1440.json")).links.map((link) => link.destination), destinations);
});

test("equal captions do not change destinations", () => {
  const source = model("navigation-destination-390.json");
  const shared = shareCaptions(source, "Same");
  const before = readFacts(source).links;
  const after = readFacts(shared).links;
  assert.deepEqual(after.map((link) => link.destination), before.map((link) => link.destination));
  assert.equal(new Set(after.map((link) => link.label)).size, 1);
  assert.equal(after[0].label, "Same");
  assert.notEqual(before[0].label, before[1].label);
});

test("query arguments, external destinations, conflicts, and unsupported enabled stay explicit", () => {
  const queried = renderNeutral(wrap(element("a", { href: { kind: "literal", value: "/item?from=desk" } }, [text("Open")])));
  assert.equal(queried.facts.links[0].destination, "/item?from=desk");
  assert.deepEqual(queried.facts.links[0].arguments, { from: "desk" });
  assert.equal(queried.losses.some((loss) => loss.code === "arguments-not-authored"), false);
  assert.ok(queried.html.includes("data-arguments="));

  const external = renderNeutral(wrap(element("a", { href: { kind: "literal", value: "https://example.com/gone" } }, [text("Go")])));
  assert.equal(external.html.includes("example.com"), false);
  assert.equal(external.html.includes("href="), false);
  assert.ok(external.losses.some((loss) => loss.code === "destination-external"));

  const conflict = renderNeutral(wrap(
    element("a", { href: { kind: "literal", value: "/two" } }, [text("Two")]),
    [{ kind: "link", from: "a", to: { kind: "route", route: "/one" } }],
  ));
  assert.equal(conflict.facts.links[0].destination, null);
  assert.equal(conflict.html.includes("data-destination"), false);
  assert.ok(conflict.losses.some((loss) => loss.code === "destination-conflict"));

  const odd = renderNeutral(wrap(element("button", { disabled: { kind: "slot", slot: "enabled" } }, [text("Save")])));
  assert.equal(odd.facts.controls[0].enabled, null);
  assert.equal(/<button\b[^>]*\sdisabled[\s>]/.test(odd.html), false);
  assert.ok(odd.losses.some((loss) => loss.code === "enabled-unsupported"));

  const named = renderNeutral(wrap(element("button", {
    disabled: { kind: "literal", value: false },
    action: { kind: "literal", value: "save" },
  }, [text("Save")])));
  assert.equal(named.facts.controls[0].enabled, true);
  assert.equal(named.facts.controls[0].action, "save");
  assert.ok(named.html.includes("data-action=\"save\""));
  assert.equal(/<button\b[^>]*\sdisabled[\s>]/.test(named.html), false);
});

test("supplied stylesheets locate the winner, and node.style order does not", async () => {
  const report = await compareSuppliedPair();
  const sample = {unresolvedStyle: [{syntax: "class", text: "probe"}]};
  const isolated = (file) => assignOrigin([{file, css: readFileSync(join(here, "provenance", file), "utf8")}], sample).winners;
  const early = isolated("early.css");
  const late = isolated("late.css");
  assert.notEqual(early[0].value, late[0].value);
  assert.equal(report.neutral.status, "located");
  assert.equal(report.neutral.winners[0].file, "late.css");
  assert.equal(report.neutral.winners[0].value, late[0].value);
  assert.equal(report.reversedNeutral.winners[0].file, "late.css");
  const [earlyFirst, lateFirst] = report.orders;
  assert.equal(earlyFirst.wrapper.file, "early.css");
  assert.equal(earlyFirst.wrapper.value, late[0].value);
  assert.equal(earlyFirst.neutral.winners[0].file, "late.css");
  assert.equal(earlyFirst.wrapperFileFollowsNodeStyleOrder, true);
  assert.equal(lateFirst.wrapper.file, "late.css");
  assert.equal(lateFirst.wrapper.value, late[0].value);
  assert.equal(lateFirst.neutral.winners[0].file, "late.css");
  assert.equal(report.unknown.neutral.status, "unknown-origin");
  assert.equal(report.unknown.neutral.winners.length, 0);
  assert.equal(report.unknown.wrapper.file, "late.css");
  assert.equal(report.unknown.wrapper.file === report.unknown.neutral.winners[0]?.file, false);
});

test("an important declaration in an earlier sheet beats later source order", () => {
  const sheets = [
    { file: "early.css", css: ".probe { color: #111111 !important; }" },
    { file: "late.css", css: ".probe { color: #222222; }" },
  ];
  const node = { unresolvedStyle: [{ syntax: "class", text: "probe" }], style: [{ from: { location: { file: "late.css" } } }] };
  const located = assignOrigin(sheets, node);
  assert.equal(located.status, "located");
  assert.equal(located.winners[0].file, "early.css");
  assert.equal(located.winners[0].value, "#111111");
  const missing = assignOrigin([], node);
  assert.equal(missing.status, "unknown-origin");
});

test("cause notes follow the counts they are given", () => {
  const button = interpretButton({
    repeat: 0, stock: 9, neutral: 0, neutralRepeat: 0, negative: 4,
    uaDisabled: 0, uaEnabled: 4, inheritDisabled: 7, inheritEnabled: 9,
  });
  assert.ok(button.some((note) => note.code === "ua-font-reduces-mismatch"));
  assert.ok(button.some((note) => note.code === "disabled-attribute-reduces-mismatch"));
  assert.ok(button.some((note) => note.code === "enabled-cell-matches-negative-pixels"));
  assert.ok(button.some((note) => note.code === "neutral-residual" && note.mismatch === 0));
  const link = interpretLink({ repeat: 0, stock: 8, neutral: 1 }, {
    localDispatched: ["/a", "/b"],
    historyStates: ["/a", "/b", "/a"],
    localHistoryUnchanged: true,
    destinationRequests: [],
    captionsEqualDestinationsDiffer: true,
  });
  assert.ok(link.some((note) => note.code === "physical-margin-reduces-mismatch"));
  assert.ok(link.some((note) => note.code === "channels-separated" && note.captionsEqualDestinationsDiffer === true));
  const clicks = interpretClicks({
    chrome: 0, neutral: 0, uaDisabled: 0, inheritDisabled: 0,
    negative: 1, uaEnabled: 1, inheritEnabled: 1, stock: 1,
  });
  assert.equal(clicks.code, "activation-follows-disabled-attribute");
  assert.equal(clicks.stockClicks, 1);
});
