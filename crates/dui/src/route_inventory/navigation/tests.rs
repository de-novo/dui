//! Original navigation cases. Each observation pins the target, source bytes,
//! line, Unicode column, ID, origin and link or call order.
use super::*;
#[test]
fn navigation_cases() {
    for (i, case) in cases().into_iter().enumerate() {
        let root = tempfile::tempdir().expect("project");
        for (file, text) in case["files"].as_object().expect("files") {
            let path = root.path().join(file);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
            std::fs::write(path, text.as_str().expect("source")).expect("write");
        }
        // A computed or overridden template URL must never register this file.
        std::fs::write(root.path().join("package.json"), "{}").expect("package");
        let routes = Routes {
            screens: serde_json::from_value(case["screens"].clone()).expect("screens"),
            redirects: case["redirects"]
                .as_array()
                .expect("redirects")
                .iter()
                .filter_map(|e| {
                    Some((
                        e["from"].as_str()?.to_owned(),
                        e["to"]["route"].as_str()?.to_owned(),
                    ))
                })
                .collect(),
        };
        let mut files = vec![];
        let edges = extract(
            root.path(),
            &routes,
            case["id"].as_str().expect("id"),
            case["file"].as_str().expect("file"),
            case["name"].as_str(),
            case["isSvelte"] == true,
            &mut files,
        )
        .expect("evidence");
        let expected = case["results"].as_array().expect("expected navigation");
        assert_eq!(edges.len(), expected.len(), "case {i}");
        for (j, (edge, row)) in edges.iter().zip(expected).enumerate() {
            let [suffix, kind, destination, file, line, column, start, end] =
                row.as_array().expect("expected row").as_slice()
            else {
                panic!("case {i}, malformed row {j}")
            };
            let from = format!("{}@0", case["id"].as_str().expect("component"));
            let suffix = suffix.as_str().expect("suffix");
            let to = match kind.as_str() {
                Some("screen") => json!({"kind":"screen","screen":destination}),
                Some("route") => json!({"kind":"route","route":destination}),
                Some("opaque") => {
                    json!({"kind":"opaque","expr":{"kind":"opaque","text":destination}})
                }
                _ => panic!("case {i}, malformed target {j}"),
            };
            assert_eq!(
                edge,
                &json!({"id":format!("{from}:{suffix}"),"from":from,"kind":suffix.split('.').next(),"to":to,"origin":"syntax","location":{"file":file,"line":line,"column":column,"start":start,"end":end}}),
                "case {i}, edge {j}"
            );
        }
        if i == 1 {
            assert_eq!(files.len(), 1);
            assert_eq!(files[0]["path"], "src/app/shell.component.html");
            assert_eq!(files[0]["language"], "html");
        } else {
            assert!(
                files.is_empty(),
                "unexpected template registration in case {i}"
            );
        }
    }
}

// Expected rows contain ID suffix, target kind, target text, source file,
// one-based line and column, and the half-open UTF-8 byte range.
fn cases() -> Vec<Value> {
    vec![
        json!({
        "id":"src/routes/+page.svelte#+page",
        "file":"src/routes/+page.svelte",
        "name":null,
        "isSvelte":true,
        "screens":{"/": "route:/", "/users": "route:/users"},
        "redirects":[],
        "files":{
"src/routes/+page.svelte":r####"<script lang="ts">
  import { goto, goto as navigateTo } from '$app/navigation';
  // goto('/commented-out')
  const note = "goto('/inside-string')";
  function openUsers() {
    goto('/users');
    navigateTo('/missing');
    window.location.assign('/external-nav');
  }
</script>
<!-- <a href="/ignored-comment">Ignored</a> -->
<nav>
  <a href="/users">Users — 한글</a>
  <a href={'/'}>Home</a>
  <a href="/users/42">Concrete User</a>
  <a href="/users/{user.id}">Interpolated</a>
  <a href={`/users/${user.id}`}>Template</a>
  <a href={dynamicTarget}>Dynamic</a>
  <a {href}>Shorthand</a>
  <a href="details">Relative</a>
  <a href="javascript:void(0)">Script Href</a>
  <a href="https://example.com">External</a>
  <a href="#top">Hash</a>
</nav>"####,
        },
        "results":[
        ["link.1", "screen", "route:/users", "src/routes/+page.svelte", 13, 6, 341, 354],
        ["link.2", "screen", "route:/", "src/routes/+page.svelte", 14, 6, 381, 391],
        ["link.3", "route", "/users/42", "src/routes/+page.svelte", 15, 6, 406, 422],
        ["link.4", "opaque", "href=\"/users/{user.id}\"", "src/routes/+page.svelte", 16, 6, 446, 469],
        ["link.5", "opaque", "href={`/users/${user.id}`}", "src/routes/+page.svelte", 17, 6, 492, 518],
        ["link.6", "opaque", "href={dynamicTarget}", "src/routes/+page.svelte", 18, 6, 537, 557],
        ["link.7", "opaque", "{href}", "src/routes/+page.svelte", 19, 6, 575, 581],
        ["link.8", "opaque", "href=\"details\"", "src/routes/+page.svelte", 20, 6, 601, 615],
        ["link.9", "opaque", "href=\"javascript:void(0)\"", "src/routes/+page.svelte", 21, 6, 634, 659],
        ["navigate.1", "opaque", "goto('/users')", "src/routes/+page.svelte", 6, 5, 179, 193],
        ["navigate.2", "opaque", "navigateTo('/missing')", "src/routes/+page.svelte", 7, 5, 199, 221],
        ["navigate.3", "opaque", "window.location.assign('/external-nav')", "src/routes/+page.svelte", 8, 5, 227, 266],
        ]
        }),
        json!({
        "id":"src/app/shell.component.ts#ShellComponent",
        "file":"src/app/shell.component.ts",
        "name":"ShellComponent",
        "isSvelte":false,
        "screens":{"/dashboard": "route:/dashboard", "/library/list": "route:/library/list"},
        "redirects":[{"from": "/legacy", "to": {"kind": "route", "route": "/dashboard"}}],
        "files":{
"src/app/shell.component.ts":r####"import { Component } from '@angular/core';
@Component({
  selector: 'app-shell',
  templateUrl: './shell.component.html',
})
export class ShellComponent {
  // this.router.navigate(['/ignored']);
  openItem(id: string) {
    this.router.navigate(['/library', id]);
    this.router.navigateByUrl('/dashboard');
  }
}"####,
"src/app/shell.component.html":r####"<!-- <a routerLink="/commented">Commented</a> -->
<nav>
  <a routerLink="/dashboard" href="/dashboard">Dashboard</a>
  <button [routerLink]="['/library', 'list']">Library</button>
  <a routerLink="/legacy">Legacy Redirect</a>
  <a href="/library/list">Static Anchor</a>
  <a href="/unregistered">Unregistered</a>
  <a [routerLink]="['/library', item.id]">Parameterized</a>
  <a routerLink="/library/{{ item.id }}">Interpolated</a>
  <a routerLink="../relative">Relative</a>
  <a href="https://example.org">External</a>
</nav>"####,
        },
        "results":[
        ["link.1", "screen", "route:/dashboard", "src/app/shell.component.html", 3, 6, 61, 84],
        ["link.2", "screen", "route:/library/list", "src/app/shell.component.html", 4, 11, 127, 162],
        ["link.3", "screen", "route:/dashboard", "src/app/shell.component.html", 5, 6, 185, 205],
        ["link.4", "screen", "route:/library/list", "src/app/shell.component.html", 6, 6, 231, 251],
        ["link.5", "route", "/unregistered", "src/app/shell.component.html", 7, 6, 275, 295],
        ["link.6", "opaque", "[routerLink]=\"['/library', item.id]\"", "src/app/shell.component.html", 8, 6, 318, 354],
        ["link.7", "opaque", "routerLink=\"/library/{{ item.id }}\"", "src/app/shell.component.html", 9, 6, 378, 413],
        ["link.8", "opaque", "routerLink=\"../relative\"", "src/app/shell.component.html", 10, 6, 436, 460],
        ["navigate.1", "opaque", "this.router.navigate(['/library', id])", "src/app/shell.component.ts", 9, 5, 225, 263],
        ["navigate.2", "opaque", "this.router.navigateByUrl('/dashboard')", "src/app/shell.component.ts", 10, 5, 269, 308],
        ]
        }),
        json!({
        "id":"src/app/dashboard.component.ts#DashboardComponent",
        "file":"src/app/dashboard.component.ts",
        "name":"DashboardComponent",
        "isSvelte":false,
        "screens":{"/library/list": "route:/library/list"},
        "redirects":[],
        "files":{
"src/app/dashboard.component.ts":r####"import { Component } from '@angular/core';
@Component({
  selector: 'app-dash',
  template: `
    <main>
      <a routerLink="/library/list">Browse</a>
    </main>
  `,
})
export class DashboardComponent {}"####,
        },
        "results":[
        ["link.1", "screen", "route:/library/list", "src/app/dashboard.component.ts", 6, 10, 114, 140],
        ]
        }),
        json!({
        "id":"home",
        "file":"home.svelte",
        "name":null,
        "isSvelte":true,
        "screens":{"/users": "users"},
        "redirects":[],
        "files":{
"home.svelte":r####"<script>import A from './Button.svelte';</script>
<A href="/users"/><Area href="/users"/>
한글 <a href="/users" {...props}>go</a>
<a {...props} href="/users">go</a>
<a href="/users">go</a>"####,
        },
        "results":[
        ["link.1", "opaque", "href=\"/users\" {...props}", "home.svelte", 3, 7, 100, 124],
        ["link.2", "screen", "users", "home.svelte", 4, 15, 146, 159],
        ["link.3", "screen", "users", "home.svelte", 5, 4, 170, 183],
        ]
        }),
        json!({
        "id":"home",
        "file":"home.ts",
        "name":"Home",
        "isSvelte":false,
        "screens":{"/users": "users"},
        "redirects":[],
        "files":{
        "home.ts":r####"@Component({template: `<a routerLink="/users">go</a>`}) export class Other { go(){this.router.navigate(["/other"])} } export class Home {}"####,
        },
        "results":[
        ]
        }),
        json!({
        "id":"home",
        "file":"home.ts",
        "name":"Home",
        "isSvelte":false,
        "screens":{"/users": "users"},
        "redirects":[],
        "files":{
"home.ts":r####"@Component({template: `<a routerLink="/users">go</a>`}) export class Other { go(){this.router.navigate(["/other"])} }
@Component({template: `한글 <a routerLink="/users">go</a>`})
class Actual { go(){this.router.navigateByUrl("/users")} }
export { Actual as Home };
location.assign("/outside");"####.replace('\n', "\r\n"),
        },
        "results":[
        ["link.1", "screen", "users", "home.ts", 2, 30, 152, 171],
        ["navigate.1", "opaque", "this.router.navigateByUrl(\"/users\")", "home.ts", 3, 21, 203, 238],
        ]
        }),
        json!({
        "id":"Home",
        "file":"Home.svelte",
        "name":null,
        "isSvelte":true,
        "screens":{"/users": "users", "/home": "home"},
        "redirects":[],
        "files":{
"Home.svelte":r####"{'<a href="/users">text</a>'}
<textarea><a href="/users">text</a></textarea>
<title><a href="/users">text</a></title>
{#if ok}<a href="/home">real</a>{/if}
<a href="/home">real</a>"####,
        },
        "results":[
        ["link.1", "screen", "home", "Home.svelte", 4, 12, 129, 141],
        ["link.2", "screen", "home", "Home.svelte", 5, 4, 159, 171],
        ]
        }),
        json!({
        "id":"Home",
        "file":"home.ts",
        "name":"Home",
        "isSvelte":false,
        "screens":{"/users": "users", "/home": "home"},
        "redirects":[],
        "files":{
        "home.ts":r####"@Component({template: `<a href="/users">fake</a>`, ...settings}) export class Home {}"####,
        },
        "results":[
        ]
        }),
        json!({
        "id":"Home",
        "file":"home.ts",
        "name":"Home",
        "isSvelte":false,
        "screens":{"/users": "users", "/home": "home"},
        "redirects":[],
        "files":{
        "home.ts":r####"@Component({template: `<a href="/users">fake</a>` + suffix}) export class Home {}"####,
        },
        "results":[
        ]
        }),
        json!({
        "id":"Home",
        "file":"home.ts",
        "name":"Home",
        "isSvelte":false,
        "screens":{"/users": "users", "/home": "home"},
        "redirects":[],
        "files":{
        "home.ts":r####"@Component({template: `<a href="/users">fake</a>`, template: dynamic}) export class Home {}"####,
        },
        "results":[
        ]
        }),
        json!({
        "id":"Home",
        "file":"home.ts",
        "name":"Home",
        "isSvelte":false,
        "screens":{"/users": "users", "/home": "home"},
        "redirects":[],
        "files":{
        "home.ts":r####"@Component({templateUrl: './package.json', ...settings}) export class Home {}"####,
        },
        "results":[
        ]
        }),
        json!({
        "id":"Home",
        "file":"home.ts",
        "name":"Home",
        "isSvelte":false,
        "screens":{"/users": "users", "/home": "home"},
        "redirects":[],
        "files":{
        "home.ts":r####"@Component({templateUrl: './package.json' + suffix}) export class Home {}"####,
        },
        "results":[
        ]
        }),
        json!({
        "id":"Home",
        "file":"home.ts",
        "name":"Home",
        "isSvelte":false,
        "screens":{"/users": "users", "/home": "home"},
        "redirects":[],
        "files":{
        "home.ts":r####"@Component({providers: [{useValue:{templateUrl: './package.json'}}]}) export class Home {}"####,
        },
        "results":[
        ]
        }),
        json!({
        "id":"Home",
        "file":"home.ts",
        "name":"Home",
        "isSvelte":false,
        "screens":{"/users": "users", "/home": "home"},
        "redirects":[],
        "files":{
"home.ts":r####"@Component({providers:[{provide: CONFIG, useValue:{template: `<a href="/users">fake</a>`}}],
template: `한글 <a href="/home">real</a>`}) export class Home {}"####,
        },
        "results":[
        ["link.1", "screen", "home", "home.ts", 2, 18, 114, 126],
        ]
        }),
    ]
}

#[test]
fn local_export_before_from_prefixed_call_is_not_a_reexport() {
    let component = "@Component({template: '<a routerLink=\"/\">Go</a>'}) class Home {}";
    let local = format!("{component}\nexport {{ Home as Page }}\nfromSignal(value)");
    assert!(script::decorator(&local, "Page").is_some());
    let remote = format!("{component}\nexport {{ Home as Page }} from './other'");
    assert!(script::decorator(&remote, "Page").is_none());
}
