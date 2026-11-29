import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { discover } from "./discover-js.mjs";

const require = createRequire(import.meta.url);
function fixture(t, files, dependencies) {
  const root = mkdtempSync(join(tmpdir(), "dui-native-js-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  writeFileSync(join(root, "package.json"), JSON.stringify({ dependencies }));
  // Resolve from this fixture; the adapter itself must always use the project's compiler.
  mkdirSync(join(root, "node_modules"));
  symlinkSync(
    dirname(require.resolve("typescript/package.json")),
    join(root, "node_modules", "typescript"),
    "junction",
  );
  return root;
}

test("Expo route groups, dynamic index, default exports, variants and exclusions", async (t) => {
  const view = "export default function Page() { return null }";
  const root = fixture(
    t,
    {
      "src/app/(private)/user/[id]/index.tsx": view,
      "src/app/(public)/user/[id]/index.tsx": "export { default } from './component'",
      "src/app/_layout.tsx": view,
      "src/app/_layout.ios.tsx": view,
      "src/app/+native-intent.ts": "export function redirectSystemPath() {}",
      "src/app/orders+api.ts": "export function GET() {}",
      "src/app/+not-found.tsx": view,
      "src/app/settings.tsx": "\n" + view,
      "src/app/settings.ios.tsx": view,
      "src/app/settings.web.tsx": view,
      "src/app/stray.android.tsx": view,
      "src/app/data.ts": "export const x = 17",
      "app/unused.tsx": view,
    },
    { "expo-router": "*" },
  );
  const result = await discover(root);
  assert.deepEqual(
    result.screens.map((s) => [s.name, s.path, s.dynamic ?? false]),
    [
      ["/+not-found", "/+not-found", false],
      ["/settings", "/settings", false],
      ["/(private)/user/[id]", "/user/[id]", true],
      ["/(public)/user/[id]", "/user/[id]", true],
    ],
  );
  assert.equal(result.screens[1].line, 2);
  assert.ok(result.limitations.some((m) => m.includes("data.ts")));
  assert.ok(result.limitations.some((m) => m.includes("stray")));
});

test("React Navigation declarations require navigator ownership and preserve conditional scopes", async (t) => {
  const root = fixture(
    t,
    {
      "stack.ts":
        "export { createNativeStackNavigator as make } from '@react-navigation/native-stack'",
      "Routes.tsx": `
import { make } from './stack'
const extra = { Profile: { screen: Profile, linking: { path: 'people/:id' } } } as const
const menu = make({
  screens: {
    ...extra,
    ...(flag ? { Preview: Preview } : { Published }),
    ...customScreens(),
  },
  groups: { Account: { if: isLoggedIn, screens: { Preferences } } },
})
const Stack = make()
const Other = unrelatedNavigator()
export function Screens() {
  return <Stack.Navigator>
    <Stack.Screen name="Home" component={Home}/>
    {enabled && <Stack.Group><Stack.Screen name={'Activity'} component={Feed}/></Stack.Group>}
    <Other.Screen name="Outside"/>
    <Stack.Screen name={runtimeName}/>
  </Stack.Navigator>
}
export const unrelated = <Stack.Screen name="Stray"/>
const sample = { screens: { Imaginary: Foo } }
`,
    },
    { "@react-navigation/native-stack": "*" },
  );
  const result = await discover(root);
  assert.deepEqual(
    result.screens.map((s) => [s.name, s.path, s.condition ?? null, s.dynamic ?? false]),
    [
      ["Profile", "/people/:id", null, true],
      ["Activity", "Activity", "enabled", false],
      ["Home", "Home", null, false],
      ["Preferences", "Preferences", "isLoggedIn", false],
      ["Preview", "Preview", "flag", false],
      ["Published", "Published", "!(flag)", false],
    ],
  );
  assert.ok(result.screens.every((s) => s.source === "Routes.tsx" && s.line > 1));
  assert.ok(result.limitations.some((m) => m.includes("Registration object")));
  assert.ok(result.limitations.some((m) => m.includes("Dynamic screen name")));
});

test("Expo Router emits source-proven navigation edges and records ambiguous/unresolved targets", async (t) => {
  const root = fixture(
    t,
    {
      "app/index.tsx": `
import { Link, useRouter } from 'expo-router'
import { Link as LinkIcon } from 'lucide-react-native'
import { ActionBar } from '../src/ActionBar'

export default function Home({ itemId, runtimeRoute, ok }: { itemId: string; runtimeRoute: string; ok: boolean }) {
  const router = useRouter()
  const list: string[] = []
  list.push('/settings')
  const s = '/about'.replace('/', '')
  const open = () => {
    router.push('/settings')
    router.push(\`/items/\${itemId}\`)
    router.replace(ok ? '/about' : '/settings')
    router.push('/user/42')
    router.push(runtimeRoute)
    router.push('/missing')
    router.back()
  }
  return (
    <>
      <Link href="/about" />
      <Link href="https://example.com/docs" />
      <LinkIcon size={16} />
      <ActionBar mode="open" />
    </>
  )
}
`,
      "src/useNav.ts": `
import { useRouter } from 'expo-router'
export function useNav() {
  return useRouter()
}
`,
      "src/ActionBar.tsx": `
import { useNav } from './useNav'
export function ActionBar(props: { mode: string }) {
  const router = useNav()
  if (props.mode === 'open') {
    router.push({ pathname: '/items/[id]', params: { id: '1' } })
  }
  if (props.mode === 'dead') {
    router.push('/about')
  }
  return null
}
`,
      "app/settings.tsx": `
import { Redirect } from 'expo-router'
export default function Settings() {
  return <Redirect href="/about" />
}
`,
      "app/about.tsx": "export default function About() { return null }",
      "app/items/[id].tsx": "export default function Item() { return null }",
      "app/(private)/user/[id].tsx": "export default function PrivateUser() { return null }",
      "app/(public)/user/[id].tsx": "export default function PublicUser() { return null }",
    },
    { "expo-router": "*" },
  );
  const result = await discover(root);
  const pairs = [...new Set(result.edges.map((e) => `${e.from.path}->${e.to.path}:${e.navigationKind}`))].sort();
  assert.deepEqual(pairs, [
    "/->/about:link",
    "/->/about:navigate",
    "/->/items/[id]:navigate",
    "/->/settings:navigate",
    "/settings->/about:redirect",
  ]);
  // Dead branch in ActionBar (props.mode === 'dead') must not produce an edge from ActionBar.
  assert.ok(!result.edges.some((e) => e.source === "src/ActionBar.tsx" && e.to.path === "/about"));
  // Positive ActionBar edge keeps component provenance.
  const actionEdge = result.edges.find((e) => e.source === "src/ActionBar.tsx");
  assert.deepEqual(actionEdge?.via, ["ActionBar"]);
  assert.equal(actionEdge?.to.path, "/items/[id]");
  // Ambiguous route group target is never guessed and records both candidates.
  const ambiguous = result.unresolvedEdges.find((u) => u.reason === "ambiguous-target");
  assert.ok(ambiguous, JSON.stringify(result.unresolvedEdges));
  assert.equal(ambiguous.target, "/user/42");
  assert.deepEqual(
    ambiguous.candidates.map((c) => c.name).sort(),
    ["/(private)/user/[id]", "/(public)/user/[id]"],
  );
  // Dynamic and unknown targets retain exact reasons and locations.
  const dynamic = result.unresolvedEdges.find((u) => u.reason === "dynamic-target");
  assert.equal(dynamic?.source, "app/index.tsx");
  assert.ok(dynamic?.call.includes("router.push(runtimeRoute)"));
  const unknown = result.unresolvedEdges.find((u) => u.reason === "unknown-target");
  assert.equal(unknown?.target, "/missing");
});

test("React Navigation emits source-proven edges, honors navigator scope, and retains unresolved reasons", async (t) => {
  const root = fixture(
    t,
    {
      "src/HomeScreen.tsx": `
import { CommonActions, Link, StackActions, useNavigation } from '@react-navigation/native'
import { DetailPanel } from './DetailPanel'

const ROUTES = { SETTINGS: 'Settings' } as const

export function HomeScreen({ dynamicScreen, unknownAction }: { dynamicScreen: string; unknownAction: any }) {
  const navigation = useNavigation()
  const items: string[] = []
  items.push('Profile')
  const open = () => {
    navigation.navigate('Profile')
    navigation.navigate(ROUTES.SETTINGS)
    navigation.dispatch(StackActions.push('Shared'))
    navigation.dispatch(CommonActions.navigate('Dup'))
    navigation.navigate(dynamicScreen)
    navigation.navigate('Ghost')
    navigation.dispatch(unknownAction)
    navigation.dispatch(StackActions.pop())
    navigation.goBack()
  }
  return (
    <>
      <Link screen="Settings">Settings</Link>
      <DetailPanel section="primary" />
    </>
  )
}
`,
      "src/DetailPanel.tsx": `
import { StackActions, useNavigation } from '@react-navigation/native'
export function DetailPanel(props: { section: string }) {
  const navigation = useNavigation()
  if (props.section === 'primary') {
    navigation.dispatch(StackActions.replace('Profile'))
  }
  if (props.section === 'secondary') {
    navigation.navigate('Settings')
  }
  return null
}
`,
      "src/ProfileScreen.tsx": `
export function ProfileScreen({ navigation }: { navigation: any }) {
  navigation.replace('Home')
  return null
}
`,
      "src/Other.tsx": "export function Stub() { return null }",
      "src/Routes.tsx": `
import { createNativeStackNavigator } from '@react-navigation/native-stack'
import { HomeScreen } from './HomeScreen'
import { ProfileScreen } from './ProfileScreen'
import { Stub } from './Other'

const Main = createNativeStackNavigator()
const Preview = createNativeStackNavigator()

export function AppRoutes({ flag }: { flag: boolean }) {
  return (
    <>
      <Main.Navigator>
        <Main.Screen name="Home" component={HomeScreen} />
        <Main.Screen name="Profile" component={ProfileScreen} />
        <Main.Screen name="Settings" component={Stub} />
        <Main.Screen name="Shared" component={Stub} />
        {flag ? <Main.Screen name="Dup" component={Stub} /> : <Main.Screen name="Dup" component={Stub} />}
      </Main.Navigator>
      <Preview.Navigator>
        <Preview.Screen name="Shared" component={Stub} />
      </Preview.Navigator>
    </>
  )
}
`,
    },
    { "@react-navigation/native": "*", "@react-navigation/native-stack": "*" },
  );
  const result = await discover(root);
  const pairs = [...new Set(result.edges.map((e) => `${e.from.name}->${e.to.name}:${e.navigationKind}`))].sort();
  assert.deepEqual(pairs, [
    "Home->Profile:navigate",
    "Home->Settings:link",
    "Home->Settings:navigate",
    "Home->Shared:navigate",
    "Profile->Home:navigate",
  ]);
  // Shared resolves to Main's Shared screen (line 17), not Preview's Shared screen (line 21).
  const sharedEdge = result.edges.find((e) => e.from.name === "Home" && e.to.name === "Shared");
  assert.equal(sharedEdge?.to.line, 17);
  // Dead branch in DetailPanel must not emit Home -> Settings from DetailPanel.
  assert.ok(!result.edges.some((e) => e.source === "src/DetailPanel.tsx" && e.to.name === "Settings"));
  // Dup in Main matches two conditional declarations -> ambiguous, never guessed.
  const dup = result.unresolvedEdges.find((u) => u.reason === "ambiguous-target");
  assert.equal(dup?.target, "Dup");
  assert.equal(dup?.candidates.length, 2);
  // Dynamic target, unknown target, and dynamic dispatch action are preserved with reasons.
  assert.ok(result.unresolvedEdges.some((u) => u.reason === "dynamic-target" && u.call.includes("dynamicScreen")));
  assert.ok(result.unresolvedEdges.some((u) => u.reason === "unknown-target" && u.target === "Ghost"));
  assert.ok(result.unresolvedEdges.some((u) => u.reason === "dynamic-action" && u.call.includes("unknownAction")));
});
