use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextAppRoute {
    pub path: String,
    pub file: String,
    pub is_client_component: bool,
    pub is_dynamic: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boundary_note: Option<String>,
}

pub const APP_ROUTER_EXTENSIONS: [&str; 4] = ["tsx", "ts", "jsx", "js"];

pub fn is_app_router_page_file(file_name: &str) -> bool {
    matches!(file_name, "page.tsx" | "page.ts" | "page.jsx" | "page.js")
}

pub fn is_app_router_layout_file(file_name: &str) -> bool {
    matches!(
        file_name,
        "layout.tsx" | "layout.ts" | "layout.jsx" | "layout.js"
    )
}

fn is_intercepting_segment(seg: &str) -> bool {
    seg.starts_with("(.)") || seg.starts_with("(..)") || seg.starts_with("(...)")
}

/// If `rel_file` names a Next.js App Router root layout (`app/layout.{tsx,ts,jsx,js}`,
/// `src/app/layout.{tsx,ts,jsx,js}`, or nested under a workspace member prefix), return
/// `(app_dir, router_dir)` as forward-slash relative paths (`app_dir` is `""` at project root).
pub fn parse_app_router_root_layout(rel_file: &str) -> Option<(String, String)> {
    let normalized = rel_file.replace('\\', "/");
    let parts: Vec<&str> = normalized.split('/').collect();
    if parts.len() < 2
        || parts
            .iter()
            .any(|seg| seg.is_empty() || matches!(*seg, "." | ".." | "node_modules"))
    {
        return None;
    }
    let file_name = *parts.last()?;
    if !is_app_router_layout_file(file_name) {
        return None;
    }
    let dir_parts = &parts[..parts.len() - 1];
    if *dir_parts.last()? != "app" {
        return None;
    }
    let router_dir = dir_parts.join("/");
    let app_parts = if dir_parts.len() >= 2 && dir_parts[dir_parts.len() - 2] == "src" {
        &dir_parts[..dir_parts.len() - 2]
    } else {
        &dir_parts[..dir_parts.len() - 1]
    };
    Some((app_parts.join("/"), router_dir))
}

/// Convert a project-relative Next.js App Router file path into its URL route path.
/// Supports `app/**/page.{tsx,ts,jsx,js}` and `src/app/**/page.{tsx,ts,jsx,js}`,
/// strips `(group)` route groups, ignores `_private` folders, parallel `@slots`,
/// and intercepting segments `(.)`/`(..)`/`(...)`, and converts `[param]` / `[...slug]` /
/// `[[...slug]]` segments to `:param` / `*slug` / `*slug?`.
pub fn parse_app_router_path(rel_file: &str) -> Option<(String, bool)> {
    let normalized = rel_file.replace('\\', "/");
    let stripped = normalized
        .strip_prefix("src/app/")
        .or_else(|| normalized.strip_prefix("app/"))?;
    let parts: Vec<&str> = stripped.split('/').collect();
    let file_name = *parts.last()?;
    if !is_app_router_page_file(file_name) {
        return None;
    }
    let dir_segments = &parts[..parts.len() - 1];
    let mut url_segments = Vec::new();
    let mut is_dynamic = false;
    for &seg in dir_segments {
        if seg.is_empty()
            || seg.starts_with('_')
            || seg.starts_with('@')
            || is_intercepting_segment(seg)
        {
            return None;
        }
        if seg.starts_with('(') && seg.ends_with(')') && seg.len() > 2 {
            // Route group — transparent in URL path
            continue;
        }
        if let Some(optional_inner) = seg.strip_prefix("[[").and_then(|s| s.strip_suffix("]]")) {
            let rest = optional_inner.strip_prefix("...")?;
            if rest.is_empty() {
                return None;
            }
            is_dynamic = true;
            url_segments.push(format!("*{rest}?"));
        } else if let Some(inner) = seg.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if inner.is_empty() {
                return None;
            }
            is_dynamic = true;
            if let Some(rest) = inner.strip_prefix("...") {
                if rest.is_empty() {
                    return None;
                }
                url_segments.push(format!("*{rest}"));
            } else {
                url_segments.push(format!(":{inner}"));
            }
        } else {
            url_segments.push(seg.to_owned());
        }
    }
    let path = if url_segments.is_empty() {
        "/".to_owned()
    } else {
        format!("/{}", url_segments.join("/"))
    };
    Some((path, is_dynamic))
}

/// Detect whether a Next.js source file begins with a `"use client"` / `'use client'` directive.
pub fn is_use_client_source(source: &str) -> bool {
    let mut in_block_comment = false;
    for raw_line in source.lines() {
        let mut line = raw_line.trim();
        if in_block_comment {
            if let Some(end) = line.find("*/") {
                in_block_comment = false;
                line = line[end + 2..].trim();
            } else {
                continue;
            }
        }
        while line.starts_with("/*") {
            if let Some(end) = line.find("*/") {
                line = line[end + 2..].trim();
            } else {
                in_block_comment = true;
                line = "";
                break;
            }
        }
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let cleaned = line.trim_end_matches(';').trim();
        return cleaned == "\"use client\"" || cleaned == "'use client'";
    }
    false
}

pub fn build_next_route(rel_file: &str, source: &str) -> Option<NextAppRoute> {
    let (path, is_dynamic) = parse_app_router_path(rel_file)?;
    let is_client_component = is_use_client_source(source);
    let boundary_note = (!is_client_component).then(|| {
        "server-component: direct client-hook state injection unavailable; rendered via Next.js server".to_owned()
    });
    Some(NextAppRoute {
        path,
        file: rel_file.replace('\\', "/"),
        is_client_component,
        is_dynamic,
        boundary_note,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_app_router_pages_route_groups_and_dynamic_segments() {
        assert_eq!(
            parse_app_router_path("app/page.tsx"),
            Some(("/".into(), false))
        );
        assert_eq!(
            parse_app_router_path("src/app/(marketing)/pricing/page.tsx"),
            Some(("/pricing".into(), false))
        );
        assert_eq!(
            parse_app_router_path("app/orders/[id]/page.tsx"),
            Some(("/orders/:id".into(), true))
        );
        assert_eq!(
            parse_app_router_path("app/docs/[...slug]/page.tsx"),
            Some(("/docs/*slug".into(), true))
        );
        assert_eq!(
            parse_app_router_path("src/app/docs/[[...slug]]/page.tsx"),
            Some(("/docs/*slug?".into(), true))
        );
        assert_eq!(
            parse_app_router_path("app/(marketing)/(landing)/page.js"),
            Some(("/".into(), false))
        );
        assert_eq!(
            parse_app_router_path("app/redirect/page.ts"),
            Some(("/redirect".into(), false))
        );
        assert_eq!(parse_app_router_path("app/layout.tsx"), None);
        assert_eq!(parse_app_router_path("app/_components/page.tsx"), None);
        assert_eq!(parse_app_router_path("app/@modal/login/page.tsx"), None);
        assert_eq!(parse_app_router_path("app/(.)photo/[id]/page.tsx"), None);
        assert_eq!(parse_app_router_path("app/(..)feed/page.tsx"), None);
        assert_eq!(parse_app_router_path("app/(...)about/page.tsx"), None);
    }

    #[test]
    fn parses_app_router_root_layout_entries() {
        assert_eq!(
            parse_app_router_root_layout("app/layout.tsx"),
            Some(("".into(), "app".into()))
        );
        assert_eq!(
            parse_app_router_root_layout("src/app/layout.jsx"),
            Some(("".into(), "src/app".into()))
        );
        assert_eq!(
            parse_app_router_root_layout("apps/web/src/app/layout.tsx"),
            Some(("apps/web".into(), "apps/web/src/app".into()))
        );
        assert_eq!(
            parse_app_router_root_layout("apps/web/app/layout.js"),
            Some(("apps/web".into(), "apps/web/app".into()))
        );
        assert_eq!(
            parse_app_router_root_layout("src/app/dashboard/layout.tsx"),
            None
        );
        assert_eq!(parse_app_router_root_layout("app/page.tsx"), None);
        assert_eq!(
            parse_app_router_root_layout("node_modules/next/app/layout.tsx"),
            None
        );
        assert_eq!(parse_app_router_root_layout("../app/layout.tsx"), None);
    }

    #[test]
    fn detects_use_client_directive_and_reports_server_component_boundary() {
        let client_route = build_next_route(
            "app/pricing/page.tsx",
            "// banner\n\"use client\";\nexport default function Page() {}",
        )
        .expect("client route");
        assert!(client_route.is_client_component);
        assert_eq!(client_route.boundary_note, None);

        let server_route = build_next_route(
            "app/page.tsx",
            "export default async function Home() { return <main />; }",
        )
        .expect("server route");
        assert!(!server_route.is_client_component);
        assert!(
            server_route
                .boundary_note
                .as_deref()
                .is_some_and(|n| n.contains("server-component"))
        );
    }
}
