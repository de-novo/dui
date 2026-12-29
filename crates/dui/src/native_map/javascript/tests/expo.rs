//! Routes and links of Expo Router.
use super::*;
use crate::native_map::edges::RawEdge;

#[test]
fn expo_route_groups_dynamic_index_default_exports_variants_and_exclusions() {
    let view = "export default function Page() { return null }";
    let result = inventory_of(
        &[
            ("src/app/(private)/user/[id]/index.tsx", view),
            (
                "src/app/(public)/user/[id]/index.tsx",
                "export { default } from './component'",
            ),
            ("src/app/_layout.tsx", view),
            ("src/app/_layout.ios.tsx", view),
            (
                "src/app/+native-intent.ts",
                "export function redirectSystemPath() {}",
            ),
            ("src/app/orders+api.ts", "export function GET() {}"),
            ("src/app/+not-found.tsx", view),
            ("src/app/settings.tsx", &format!("\n{view}")),
            ("src/app/settings.ios.tsx", view),
            ("src/app/settings.web.tsx", view),
            ("src/app/stray.android.tsx", view),
            ("src/app/data.ts", "export const x = 17"),
            ("app/unused.tsx", view),
        ],
        &["expo-router"],
    );
    let screens: Vec<_> = result
        .screens
        .iter()
        .map(|screen| {
            (
                screen.declaration.name.as_str(),
                screen.path.as_str(),
                screen.declaration.dynamic,
            )
        })
        .collect();
    assert_eq!(
        screens,
        [
            ("/+not-found", "/+not-found", false),
            ("/settings", "/settings", false),
            ("/(private)/user/[id]", "/user/[id]", true),
            ("/(public)/user/[id]", "/user/[id]", true),
        ]
    );
    assert_eq!(
        result.screens[1].declaration.line.map(|line| line.get()),
        Some(2)
    );
    assert!(has_limitation(&result, "data.ts"));
    assert!(has_limitation(&result, "stray"));
}

#[test]
fn expo_router_emits_source_proven_edges_and_records_ambiguous_and_unresolved_targets() {
    let result = inventory_of(
        &[
            (
                "app/index.tsx",
                r#"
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
    router.push(`/items/${itemId}`)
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
"#,
            ),
            (
                "src/useNav.ts",
                r#"
import { useRouter } from 'expo-router'
export function useNav() {
  return useRouter()
}
"#,
            ),
            (
                "src/ActionBar.tsx",
                r#"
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
"#,
            ),
            (
                "app/settings.tsx",
                r#"
import { Redirect } from 'expo-router'
export default function Settings() {
  return <Redirect href="/about" />
}
"#,
            ),
            (
                "app/about.tsx",
                "export default function About() { return null }",
            ),
            (
                "app/items/[id].tsx",
                "export default function Item() { return null }",
            ),
            (
                "app/(private)/user/[id].tsx",
                "export default function PrivateUser() { return null }",
            ),
            (
                "app/(public)/user/[id].tsx",
                "export default function PublicUser() { return null }",
            ),
        ],
        &["expo-router"],
    );
    let pairs: BTreeSet<String> = result
        .edges
        .iter()
        .map(|edge| {
            format!(
                "{}->{}:{:?}",
                edge.from.path, edge.to.path, edge.navigation_kind
            )
        })
        .collect();
    assert_eq!(
        pairs.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "/->/about:Link",
            "/->/about:Navigate",
            "/->/items/[id]:Navigate",
            "/->/settings:Navigate",
            "/settings->/about:Redirect",
        ]
    );
    // The dead branch in ActionBar (props.mode === 'dead') must not produce an edge.
    let from_bar = |edge: &&RawEdge| edge.source == "src/ActionBar.tsx";
    assert!(
        !result
            .edges
            .iter()
            .filter(from_bar)
            .any(|edge| edge.to.path == "/about")
    );
    // The live ActionBar edge keeps component provenance.
    let action = result.edges.iter().find(from_bar).expect("ActionBar edge");
    assert_eq!(action.via, ["ActionBar"]);
    assert_eq!(action.to.path, "/items/[id]");
    // An ambiguous route group target is never guessed and records both candidates.
    let ambiguous = unresolved(&result, "ambiguous-target");
    assert_eq!(ambiguous.target.as_deref(), Some("/user/42"));
    let mut candidates: Vec<_> = ambiguous
        .candidates
        .iter()
        .map(|screen| screen.name.as_str())
        .collect();
    candidates.sort_unstable();
    assert_eq!(candidates, ["/(private)/user/[id]", "/(public)/user/[id]"]);
    // Dynamic and unknown targets retain exact reasons and locations.
    let dynamic = unresolved(&result, "dynamic-target");
    assert_eq!(dynamic.source, "app/index.tsx");
    assert!(dynamic.call.contains("router.push(runtimeRoute)"));
    assert_eq!(
        unresolved(&result, "unknown-target").target.as_deref(),
        Some("/missing")
    );
}
