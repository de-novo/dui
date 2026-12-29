//! Screens and navigation of React Navigation.
use super::*;

#[test]
fn react_navigation_declarations_require_ownership_and_preserve_conditional_scopes() {
    let result = inventory_of(
        &[
            (
                "stack.ts",
                "export { createNativeStackNavigator as make } from '@react-navigation/native-stack'",
            ),
            (
                "Routes.tsx",
                r#"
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
"#,
            ),
        ],
        &["@react-navigation/native-stack"],
    );
    let screens: Vec<_> = result
        .screens
        .iter()
        .map(|screen| {
            (
                screen.declaration.name.as_str(),
                screen.path.as_str(),
                screen.declaration.condition.as_deref(),
                screen.declaration.dynamic,
            )
        })
        .collect();
    assert_eq!(
        screens,
        [
            ("Profile", "/people/:id", None, true),
            ("Activity", "Activity", Some("enabled"), false),
            ("Home", "Home", None, false),
            ("Preferences", "Preferences", Some("isLoggedIn"), false),
            ("Preview", "Preview", Some("flag"), false),
            ("Published", "Published", Some("!(flag)"), false),
        ]
    );
    assert!(result.screens.iter().all(|screen| {
        screen.declaration.source == "Routes.tsx"
            && screen.declaration.line.is_some_and(|line| line.get() > 1)
    }));
    assert!(has_limitation(&result, "Registration object"));
    assert!(has_limitation(&result, "Dynamic screen name"));
}

#[test]
fn react_navigation_emits_edges_honors_scope_and_retains_unresolved_reasons() {
    let result = inventory_of(
        &[
            (
                "src/HomeScreen.tsx",
                r#"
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
"#,
            ),
            (
                "src/DetailPanel.tsx",
                r#"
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
"#,
            ),
            (
                "src/ProfileScreen.tsx",
                r#"
export function ProfileScreen({ navigation }: { navigation: any }) {
  navigation.replace('Home')
  return null
}
"#,
            ),
            ("src/Other.tsx", "export function Stub() { return null }"),
            (
                "src/Routes.tsx",
                r#"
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
"#,
            ),
        ],
        &["@react-navigation/native", "@react-navigation/native-stack"],
    );
    let pairs: BTreeSet<String> = result
        .edges
        .iter()
        .map(|edge| {
            format!(
                "{}->{}:{:?}",
                edge.from.name, edge.to.name, edge.navigation_kind
            )
        })
        .collect();
    assert_eq!(
        pairs.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "Home->Profile:Navigate",
            "Home->Settings:Link",
            "Home->Settings:Navigate",
            "Home->Shared:Navigate",
            "Profile->Home:Navigate",
        ]
    );
    // Shared is Main's screen on line 17, not Preview's on line 21.
    let shared = result
        .edges
        .iter()
        .find(|edge| edge.from.name == "Home" && edge.to.name == "Shared")
        .expect("Shared edge");
    assert_eq!(shared.to.line.map(|line| line.get()), Some(17));
    // The dead branch in DetailPanel must not lead from Home to Settings.
    assert!(
        !result
            .edges
            .iter()
            .any(|edge| edge.source == "src/DetailPanel.tsx" && edge.to.name == "Settings")
    );
    // Dup in Main matches two conditional declarations, so it is ambiguous and never guessed.
    let dup = unresolved(&result, "ambiguous-target");
    assert_eq!(dup.target.as_deref(), Some("Dup"));
    assert_eq!(dup.candidates.len(), 2);
    // Dynamic target, unknown target and dynamic action are preserved with reasons.
    let has = |reason: &str, matches: &dyn Fn(&RawUnresolvedEdge) -> bool| {
        result
            .unresolved_edges
            .iter()
            .any(|edge| edge.reason == reason && matches(edge))
    };
    assert!(has("dynamic-target", &|edge| {
        edge.call.contains("dynamicScreen")
    }));
    assert!(has("unknown-target", &|edge| {
        edge.target.as_deref() == Some("Ghost")
    }));
    assert!(has("dynamic-action", &|edge| {
        edge.call.contains("unknownAction")
    }));
}
