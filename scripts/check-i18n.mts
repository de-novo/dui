// Verify multi-locale capture (screen × state × width × locale), missing translation key
// detection, text overflow flagging with cell + selector, and RTL mismatch detection.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { findChrome } from "./chromium-page.mts";

type LocaleOverflow = {
  selector: string;
  text: string;
  scrollWidth: number;
  clientWidth: number;
};

type LocaleAudit = {
  locale: string;
  missingKeys: string[];
  overflows: LocaleOverflow[];
  rtlExpected: boolean;
  documentDir: string;
  rtlMismatch: { expected: string; observed: string } | null;
};

type I18nReport = {
  cells: {
    locale?: string;
    width: number;
    status: string;
    localeAudit?: LocaleAudit;
  }[];
  locales: Record<
    string,
    {
      cells: number;
      verified: number;
      unverified: number;
      unrenderable: number;
      missingKeys: string[];
      overflowCount: number;
      rtlMismatches: number;
    }
  >;
};

const root = resolve(import.meta.dirname, "..");
const template = join(root, "fixtures/toggle");
const binary = resolve(process.argv[2] ?? join(root, "target/debug/dui"));

function hasChrome(): boolean {
  try {
    return Boolean(findChrome());
  } catch {
    return false;
  }
}

/** What this check needs and this checkout does not have, each with the way to get it. */
function missingPrerequisites(): string[] {
  const missing: string[] = [];
  if (!existsSync(binary)) missing.push(`the dui binary ${binary}: cargo build --locked`);
  if (!existsSync(join(template, "node_modules")))
    missing.push("the packages of fixtures/toggle: npm ci --prefix fixtures/toggle");
  if (!hasChrome()) missing.push("Chrome or Chromium: set DUI_CHROMIUM to its path");
  return missing;
}

const missing = missingPrerequisites();
if (missing.length > 0) {
  console.error(
    `check:i18n did not run. It needs\n${missing.map((need) => `- ${need}`).join("\n")}`,
  );
  // A gate that skips itself would pass without a check.
  process.exit(process.env.CI ? 1 : 0);
}

const stage = mkdtempSync(join(tmpdir(), "dui-i18n-check-"));
try {
  const appDir = join(stage, "app");
  const homeDir = join(stage, "home");
  cpSync(template, appDir, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(join(template, "node_modules"), join(appDir, "node_modules"), "dir");
  mkdirSync(join(appDir, "locales"), { recursive: true });

  writeFileSync(
    join(appDir, "locales", "en.json"),
    JSON.stringify({
      title: "Settings",
      subtitle: "Manage preferences",
      action: "Save",
    }),
  );
  writeFileSync(
    join(appDir, "locales", "de.json"),
    JSON.stringify({
      title: "Einstellungen",
      // Intentionally omit `subtitle` to test missing-key reporting in `de` only.
      action: "Einstellungen speichern und synchronisieren",
    }),
  );
  writeFileSync(
    join(appDir, "locales", "ar.json"),
    JSON.stringify({
      title: "الإعدادات",
      subtitle: "إدارة التفضيلات",
      action: "حفظ",
    }),
  );

  writeFileSync(
    join(appDir, "main.tsx"),
    [
      'import { createRoot } from "react-dom/client";',
      'import en from "./locales/en.json";',
      'import de from "./locales/de.json";',
      'import ar from "./locales/ar.json";',
      "",
      "const catalogs: Record<string, Record<string, string>> = { en, de, ar };",
      "const active = (navigator.language || 'en').split('-')[0];",
      "const msgs = catalogs[active] ?? en;",
      "",
      "function Settings() {",
      "  return (",
      '    <main data-testid="settings-screen" style={{ fontFamily: "sans-serif", padding: "16px" }}>',
      "      <h1>{msgs.title}</h1>",
      '      <p data-testid="subtitle">{msgs.subtitle ?? "missing"}</p>',
      "      <button",
      '        type="button"',
      '        data-testid="save-action"',
      '        style={{ width: "100px", overflow: "hidden", whiteSpace: "nowrap", display: "block" }}',
      "      >",
      "        {msgs.action}",
      "      </button>",
      "    </main>",
      "  );",
      "}",
      'createRoot(document.getElementById("app")!).render(<Settings />);',
    ].join("\n"),
  );

  writeFileSync(
    join(appDir, "dui.json"),
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/",
        widths: [375],
        locales: ["en", "de", "ar"],
        readySelector: "[data-testid=settings-screen]",
      },
      null,
      2,
    ),
  );

  const runOut = join(stage, "run-out");
  const res = spawnSync(binary, ["run", appDir, join(appDir, "dui.json"), runOut], {
    env: { ...process.env, HOME: homeDir },
    encoding: "utf8",
  });
  assert.equal(res.status, 0, `dui run failed (${res.status}): ${res.stdout}\n${res.stderr}`);
  const report = JSON.parse(readFileSync(join(runOut, "report.json"), "utf8")) as I18nReport;

  // AC 1: Produces cells for each configured locale and groups report.locales by locale.
  assert.deepEqual(Object.keys(report.locales).sort(), ["ar", "de", "en"]);
  assert.equal(report.locales.en.cells, 1);
  assert.equal(report.locales.de.cells, 1);
  assert.equal(report.locales.ar.cells, 1);

  // AC 2: Missing key `subtitle` is reported for `de` only.
  assert.deepEqual(report.locales.en.missingKeys, []);
  assert.deepEqual(report.locales.de.missingKeys, ["subtitle"]);
  assert.deepEqual(report.locales.ar.missingKeys, []);

  // AC 3: Text overflow in `de` is flagged with the cell and selector `[data-testid="save-action"]`.
  const enCell = report.cells.find((c) => c.locale === "en");
  const deCell = report.cells.find((c) => c.locale === "de");
  const arCell = report.cells.find((c) => c.locale === "ar");
  assert(enCell && deCell && arCell);
  assert.equal(enCell.localeAudit?.overflows.length, 0);
  assert.equal(report.locales.en.overflowCount, 0);
  assert(
    deCell.localeAudit?.overflows.some((o) => o.selector === '[data-testid="save-action"]'),
    `expected overflow on [data-testid="save-action"], got ${JSON.stringify(deCell.localeAudit)}`,
  );
  assert(report.locales.de.overflowCount >= 1);
  // RTL mismatch detected on `ar` rendered as LTR.
  assert.equal(arCell.localeAudit?.rtlMismatch?.expected, "rtl");
  assert.equal(arCell.localeAudit?.rtlMismatch?.observed, "ltr");
  assert.equal(report.locales.ar.rtlMismatches, 1);
  console.log(
    JSON.stringify({
      locales: report.locales,
      deOverflowSelector: deCell.localeAudit?.overflows[0]?.selector ?? null,
    }),
  );
} finally {
  rmSync(stage, { recursive: true, force: true });
}
