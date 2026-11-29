import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const repoRoot = process.cwd();
const duiBin = path.join(repoRoot, "target", "debug", "dui");
assert.ok(fs.existsSync(duiBin), `missing built dui binary at ${duiBin}`);

interface RenderNode {
  id: string;
  tag: string;
  text: string;
  rect: { x: number; y: number; width: number; height: number };
  attributes?: Record<string, string>;
}

interface ReportCell {
  path: string;
  width: number;
  status: string;
  image?: string;
  observation?: {
    renderTree?: RenderNode[];
    android?: { serial: string; deepLink?: string };
  };
}

interface RunReport {
  coverage: { verified: number; renderable: number };
  cells: ReportCell[];
}

interface DiffReport {
  summary: { changed: number };
  screens: Array<{
    path: string;
    cells: Array<{
      renderDiff?: {
        textChanged: number;
        changes: Array<{
          kind: string;
          id: string;
          beforeText?: string;
          afterText?: string;
        }>;
      };
    }>;
  }>;
}

function runDui(args: string[], envOverrides: Record<string, string>): unknown {
  const stdout = execFileSync(duiBin, args, {
    encoding: "utf8",
    env: { ...process.env, ...envOverrides },
  });
  return JSON.parse(stdout) as unknown;
}

// A missing environment captures nothing, so dui exits 5 with the unrenderable reply.
function runDuiMissingEnv(args: string[], envOverrides: Record<string, string>): unknown {
  const result = spawnSync(duiBin, args, {
    encoding: "utf8",
    env: { ...process.env, ...envOverrides },
  });
  assert.equal(result.status, 5, result.stderr);
  return JSON.parse(result.stdout) as unknown;
}

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "dui-android-"));
const duiHome = path.join(tmp, ".dui-home");

try {
  const appDir = path.join(tmp, "android-app");
  fs.mkdirSync(appDir, { recursive: true });
  const stateFile = path.join(tmp, "mock-adb-state.txt");
  const versionFile = path.join(appDir, "MainScreen.kt");
  fs.writeFileSync(versionFile, 'const val PAY_LABEL = "Pay $29"\n');

  // Minimal valid 1x1 PNG (RGBA)
  const pngA = Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
    "base64",
  );
  const pngB = Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
    "base64",
  );
  const pngAPath = path.join(tmp, "a.png");
  const pngBPath = path.join(tmp, "b.png");
  fs.writeFileSync(pngAPath, pngA);
  fs.writeFileSync(pngBPath, pngB);

  const mockAdb = path.join(tmp, "mock-adb");
  fs.writeFileSync(
    mockAdb,
    `#!${process.execPath}
import fs from "node:fs";
const args = process.argv.slice(2);
const statePath = ${JSON.stringify(stateFile)};
const versionPath = ${JSON.stringify(versionFile)};
const pngA = ${JSON.stringify(pngAPath)};
const pngB = ${JSON.stringify(pngBPath)};

if (args[0] === "devices") {
  process.stdout.write("List of devices attached\\nemulator-5554\\tdevice\\n");
  process.exit(0);
}

const joined = args.join(" ");
if (joined.includes("am start")) {
  const dIdx = args.indexOf("-d");
  const link = dIdx >= 0 ? args[dIdx + 1] : "app://home";
  fs.writeFileSync(statePath, link);
  process.exit(0);
}

if (joined.includes("screencap -p")) {
  const src = fs.readFileSync(versionPath, "utf8");
  const file = src.includes("Pay $39") ? pngB : pngA;
  process.stdout.write(fs.readFileSync(file));
  process.exit(0);
}

if (joined.includes("uiautomator dump")) {
  const link = fs.existsSync(statePath) ? fs.readFileSync(statePath, "utf8") : "app://home";
  const src = fs.readFileSync(versionPath, "utf8");
  const payLabel = src.includes("Pay $39") ? "Pay $39" : "Pay $29";
  if (link.includes("checkout")) {
    process.stdout.write(\`<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>
<hierarchy rotation="0">
  <node index="0" text="" resource-id="com.example.shop:id/root" class="android.widget.FrameLayout" package="com.example.shop" clickable="false" enabled="true" bounds="[0,0][1080,2400]">
    <node index="0" text="Checkout" resource-id="com.example.shop:id/title" class="android.widget.TextView" package="com.example.shop" clickable="false" enabled="true" bounds="[48,120][640,200]" />
    <node index="1" text="\${payLabel}" resource-id="com.example.shop:id/pay_btn" class="android.widget.Button" package="com.example.shop" clickable="true" enabled="true" bounds="[48,2100][1032,2244]" />
  </node>
</hierarchy>\`);
  } else {
    process.stdout.write(\`<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>
<hierarchy rotation="0">
  <node index="0" text="" resource-id="com.example.shop:id/root" class="android.widget.FrameLayout" package="com.example.shop" clickable="false" enabled="true" bounds="[0,0][1080,2400]">
    <node index="0" text="Shop Home" resource-id="com.example.shop:id/home_title" class="android.widget.TextView" package="com.example.shop" clickable="false" enabled="true" bounds="[48,120][640,200]" />
  </node>
</hierarchy>\`);
  }
  process.exit(0);
}
process.exit(0);
`,
    { mode: 0o755 },
  );

  const manifest = path.join(appDir, "dui.json");
  fs.writeFileSync(
    manifest,
    JSON.stringify({
      host: "android",
      package: "com.example.shop",
      path: "/home",
      deepLink: "app://home",
      widths: [1080],
      settleMs: 0,
      scenarios: [{ path: "/checkout", deepLink: "app://checkout" }],
    }),
  );

  // 1. Capture /home and /checkout via AndroidSurface
  const out1 = path.join(tmp, "out-1");
  runDui(["run", appDir, manifest, out1], { HOME: duiHome, DUI_ADB: mockAdb });
  const report1 = JSON.parse(fs.readFileSync(path.join(out1, "report.json"), "utf8")) as RunReport;
  assert.equal(
    report1.coverage.verified,
    2,
    `expected 2 verified Android cells, got ${report1.coverage.verified}`,
  );
  const checkoutCell = report1.cells.find((c) => c.path === "/checkout");
  assert.ok(checkoutCell?.image && fs.existsSync(path.join(out1, checkoutCell.image)));
  assert.equal(checkoutCell.observation?.android?.serial, "emulator-5554");
  const payNode = checkoutCell.observation?.renderTree?.find((n) => n.id === "pay_btn#0");
  assert.equal(payNode?.text, "Pay $29");
  assert.equal(payNode?.tag, "button");

  // 2. Edit Kotlin source -> cache invalidates -> element-level renderDiff catches Pay $29 -> Pay $39
  fs.writeFileSync(versionFile, 'const val PAY_LABEL = "Pay $39"\n');
  const out2 = path.join(tmp, "out-2");
  runDui(["run", appDir, manifest, out2], { HOME: duiHome, DUI_ADB: mockAdb });
  const diff = runDui(["diff", out1, out2], { HOME: duiHome, DUI_ADB: mockAdb }) as DiffReport;
  assert.ok(diff.summary.changed >= 1, `expected >=1 changed Android cell`);
  const checkoutDiff = diff.screens
    .find((s) => s.path === "/checkout")
    ?.cells.find((c) => c.renderDiff);
  assert.ok(checkoutDiff?.renderDiff, "expected renderDiff on Android /checkout screen");
  assert.ok(
    checkoutDiff.renderDiff.changes.some(
      (ch) => ch.id === "pay_btn#0" && ch.beforeText === "Pay $29" && ch.afterText === "Pay $39",
    ),
    `expected pay_btn#0 text change: ${JSON.stringify(checkoutDiff.renderDiff)}`,
  );

  // 3. Missing adb / emulator reports unrenderable (no-android-emulator)
  const missingReply = runDuiMissingEnv(["run", appDir, manifest, path.join(tmp, "out-missing")], {
    HOME: duiHome,
    DUI_ADB: "/nonexistent/adb",
  }) as { status: string; surface: string; reason: string };
  assert.equal(missingReply.status, "unrenderable");
  assert.equal(missingReply.surface, "android-mobile");
  assert.equal(missingReply.reason, "no-android-emulator");

  // 4. Default `dui map` on both Android fixtures plans statically provable manifest activities
  //    without invoking adb or requiring an emulator, while keeping `--capture` opt-in (#430).
  const adbSpyLog = path.join(tmp, "adb-spy.log");
  const adbSpy = path.join(tmp, "adb-spy");
  fs.writeFileSync(
    adbSpy,
    `#!/bin/sh
echo "adb called: $*" >> ${JSON.stringify(adbSpyLog)}
exit 1
`,
    { mode: 0o755 },
  );

  const fixtureChecks = [
    {
      rel: "fixtures/android-compose",
      expectedActivity: "sh.dui.fixture/.SettingsActivity",
      expectedName: ".SettingsActivity",
      expectedClass: "sh.dui.fixture.SettingsActivity",
      expectedWidths: [720, 1080],
    },
    {
      rel: "fixtures/source-preview-native/android",
      expectedActivity: "sh.dui.sourcepreview/.HostActivity",
      expectedName: ".HostActivity",
      expectedClass: "sh.dui.sourcepreview.HostActivity",
      expectedWidths: [1080],
    },
  ];

  const fixturePlans: Array<{
    fixture: string;
    activity: string;
    planned: number;
    captured: number;
    captureMissingReason: string;
  }> = [];

  for (const check of fixtureChecks) {
    const fixtureRoot = path.join(repoRoot, check.rel);
    const mapRes = spawnSync(duiBin, ["map", fixtureRoot], {
      encoding: "utf8",
      env: {
        ...process.env,
        HOME: duiHome,
        DUI_ADB: adbSpy,
        DUI_CHROMIUM: "/nonexistent/chrome",
      },
    });
    assert.equal(
      mapRes.status,
      0,
      `expected default dui map ${check.rel} to exit 0 without an emulator, got ${mapRes.status}: ${mapRes.stderr}\n${mapRes.stdout}`,
    );
    assert.equal(
      fs.existsSync(adbSpyLog),
      false,
      `default dui map ${check.rel} must not invoke adb`,
    );
    assert.match(mapRes.stderr, /planned without an emulator/);
    const mapReport = JSON.parse(mapRes.stdout) as {
      output: string;
      surface: string;
      browser: unknown;
      androidActivities: Array<{
        name: string;
        component: string;
        className: string;
        source: string;
        line: number;
        exported?: boolean;
      }>;
      screenDiscovery: {
        kind: string;
        mode: string;
        declared: number;
        capturedCells: number;
        limitations: string[];
        sources: Record<string, { kind: string; file: string; line: number; activity: string }>;
      };
      coverage: {
        planned: number;
        captured: number;
        verified: number;
        capturedRenderable: number;
      };
      cells: Array<{
        path: string;
        width: number;
        status: string;
        reason?: string;
        image?: string;
      }>;
    };

    assert.equal(mapReport.surface, "android-mobile");
    assert.equal(mapReport.browser, null);
    assert.equal(mapReport.androidActivities.length, 1);
    assert.equal(mapReport.androidActivities[0]?.name, check.expectedName);
    assert.equal(mapReport.androidActivities[0]?.component, check.expectedActivity);
    assert.equal(mapReport.androidActivities[0]?.className, check.expectedClass);
    assert.equal(mapReport.androidActivities[0]?.source, "src/main/AndroidManifest.xml");
    assert.equal(mapReport.androidActivities[0]?.line, 3);
    assert.equal(mapReport.androidActivities[0]?.exported, true);

    assert.equal(mapReport.screenDiscovery.kind, "android-manifest");
    assert.equal(mapReport.screenDiscovery.declared, 1);
    assert.equal(mapReport.screenDiscovery.capturedCells, 0);
    assert.equal(mapReport.screenDiscovery.sources["/settings"]?.kind, "android-activity");
    assert.equal(mapReport.screenDiscovery.sources["/settings"]?.activity, check.expectedActivity);
    assert.equal(
      mapReport.screenDiscovery.sources["/settings"]?.file,
      "src/main/AndroidManifest.xml",
    );
    assert.equal(mapReport.screenDiscovery.sources["/settings"]?.line, 3);
    assert.ok(
      mapReport.screenDiscovery.limitations.some((line) => /no device or emulator/i.test(line)),
      `missing runtime evidence limitation must be explicit: ${JSON.stringify(mapReport.screenDiscovery.limitations)}`,
    );

    assert.equal(mapReport.coverage.planned, check.expectedWidths.length);
    assert.equal(mapReport.coverage.captured, 0);
    assert.equal(mapReport.coverage.verified, 0);
    assert.equal(mapReport.coverage.capturedRenderable, 0);
    assert.deepEqual(
      mapReport.cells.map((c) => c.width),
      check.expectedWidths,
    );
    assert.ok(
      mapReport.cells.every(
        (c) =>
          c.path === "/settings" &&
          c.status === "unverified" &&
          c.reason === "not-rendered" &&
          !c.image,
      ),
    );

    const graph = JSON.parse(
      fs.readFileSync(path.join(mapReport.output, "graph.json"), "utf8"),
    ) as {
      screenDiscovery?: { kind: string; limitations: string[] };
      nodes: Array<{
        id: string;
        kind: string;
        name?: string;
        location?: { file: string; line: number };
      }>;
    };
    assert.equal(graph.screenDiscovery?.kind, "android-manifest");
    const screenNode = graph.nodes.find((n) => n.id === "route:/settings" && n.kind === "screen");
    assert.equal(screenNode?.name, check.expectedActivity);
    assert.deepEqual(screenNode?.location, { file: "src/main/AndroidManifest.xml", line: 3 });

    // Opt-in `--capture` without an emulator keeps the explicit exit 5 `no-android-emulator` behavior.
    const captureMissing = runDuiMissingEnv(["map", fixtureRoot, "--capture"], {
      HOME: duiHome,
      DUI_ADB: "/nonexistent/adb",
    }) as { status: string; surface: string; reason: string };
    assert.equal(captureMissing.status, "unrenderable");
    assert.equal(captureMissing.surface, "android-mobile");
    assert.equal(captureMissing.reason, "no-android-emulator");

    fixturePlans.push({
      fixture: check.rel,
      activity: check.expectedActivity,
      planned: mapReport.coverage.planned,
      captured: mapReport.coverage.captured,
      captureMissingReason: captureMissing.reason,
    });
  }

  // 5. Zero-config Android project (no dui.json) discovers multiple manifest activities without adb.
  const zeroConfigAndroid = path.join(tmp, "zero-config-android");
  fs.mkdirSync(path.join(zeroConfigAndroid, "app", "src", "main"), { recursive: true });
  fs.writeFileSync(
    path.join(zeroConfigAndroid, "app", "build.gradle.kts"),
    'android { namespace = "com.example.zero" }\n',
  );
  fs.writeFileSync(
    path.join(zeroConfigAndroid, "app", "src", "main", "AndroidManifest.xml"),
    `<manifest xmlns:android="http://schemas.android.com/apk/res/android">
  <application>
    <activity android:name=".MainActivity" android:exported="true">
      <intent-filter>
        <action android:name="android.intent.action.MAIN" />
        <category android:name="android.intent.category.LAUNCHER" />
      </intent-filter>
    </activity>
    <activity android:name=".SettingsActivity" android:exported="true" />
  </application>
</manifest>
`,
  );
  const zeroMap = runDui(["map", zeroConfigAndroid], {
    HOME: duiHome,
    DUI_ADB: adbSpy,
  }) as {
    surface: string;
    androidActivities: Array<{ component: string }>;
    cells: Array<{ path: string; status: string; reason?: string }>;
  };
  assert.equal(fs.existsSync(adbSpyLog), false, "zero-config Android map must not invoke adb");
  assert.equal(zeroMap.surface, "android-mobile");
  assert.deepEqual(
    zeroMap.androidActivities.map((a) => a.component),
    ["com.example.zero/.MainActivity", "com.example.zero/.SettingsActivity"],
  );
  assert.deepEqual(
    zeroMap.cells.map((c) => [c.path, c.status, c.reason]),
    [
      ["/MainActivity", "unverified", "not-rendered"],
      ["/SettingsActivity", "unverified", "not-rendered"],
    ],
  );

  console.log(
    JSON.stringify({
      status: "ok",
      verifiedCells: report1.coverage.verified,
      checkoutNodes: checkoutCell.observation?.renderTree?.length ?? 0,
      diffChangedCells: diff.summary.changed,
      missingEnvReason: missingReply.reason,
      fixturePlans,
    }),
  );
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
