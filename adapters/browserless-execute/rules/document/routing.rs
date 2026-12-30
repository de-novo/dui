//! Combine route observations at the selected time. Counts include
//! attribute handlers for the final report but only registered listeners
//! can justify scanning links for a popstate-only router.

use super::{
    HASH, HASH_CHANGED, HASH_LINKS, LINK_ELSEWHERE, LINK_FRAGMENT, PATH, RETAINED_BODY,
    RETAINED_PATH, RETAINED_ROUTE, SCAN_LINKS,
};

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_history(
    hash_listeners: u32,
    popstate_listeners: u32,
    hash_calls: u32,
    path_calls: u32,
    popstate_handler: bool,
    fragment_route: bool,
    same_fragment: bool,
) -> u32 {
    let mut result = 0;
    if fragment_route && !same_fragment {
        result |= HASH_CHANGED;
    }
    // A router for paths can listen to fragments too, for anchors on the page. It is one when it
    // wrote a path and no fragment route.
    let writes_paths = popstate_listeners != 0 && path_calls != 0 && !fragment_route;
    let listens = hash_listeners != 0 && !writes_paths;
    if listens || hash_calls != 0 || result & HASH_CHANGED != 0 {
        result |= HASH;
    } else if popstate_listeners != 0 && path_calls == 0 {
        result |= SCAN_LINKS;
    }
    if popstate_listeners != 0 || popstate_handler || path_calls != 0 {
        result |= PATH;
    }
    result
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_link(links: u32, local: bool, fragment_route: bool, here: bool) -> u32 {
    if !local {
        return links;
    }
    let mut state = links;
    if fragment_route {
        state |= LINK_FRAGMENT;
    }
    if !here {
        state |= LINK_ELSEWHERE;
    }
    state
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_retains_content(
    same_main: bool,
    same_headings: bool,
    same_text: bool,
    same_title: bool,
    markup: bool,
    inline_data: u32,
    modules: u32,
    loaded: u32,
) -> bool {
    same_main
        && same_headings
        && same_text
        && same_title
        && markup
        && inline_data > 0
        && modules > 0
        && loaded > 0
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_address(
    same_url: bool,
    initial_hash: bool,
    settled_hash: bool,
    changed: bool,
    hash_calls: u32,
) -> bool {
    same_url && !initial_hash && !settled_hash && !changed && hash_calls == 0
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_route(
    history: u32,
    links: u32,
    opened_hash: bool,
    read_hash: bool,
    read_path: bool,
    unchanged: bool,
    archive_here: bool,
    path_calls: u32,
    clean: bool,
    same_body: bool,
    same_content: bool,
) -> u32 {
    let retained_body = clean && same_body;
    let mapped = unchanged && clean && (same_body || same_content) && path_calls == 0;
    // A fragment listener can be for editor state on a route-specific
    // document. A listener alone cannot overrule a proven document path.
    let retained =
        unchanged && ((archive_here && path_calls > 0) || (mapped && history & HASH != 0));
    let hash_links = history & SCAN_LINKS != 0 && links == LINK_FRAGMENT;
    let asked_for_hash = opened_hash && read_hash && !read_path && path_calls == 0;
    let mut result = if retained {
        PATH | RETAINED_PATH
    } else if history & HASH != 0 || hash_links || asked_for_hash {
        HASH
    } else {
        history & PATH
    };
    if hash_links {
        result |= HASH_LINKS;
    }
    if mapped {
        result |= RETAINED_ROUTE;
    }
    if retained_body {
        result |= RETAINED_BODY;
    }
    result | (history & HASH_CHANGED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_same_origin_links_to_this_document_explain_a_popstate_listener() {
        let h = dui_dom_history(0, 1, 0, 0, false, false, true);
        let choose = |links| {
            dui_dom_route(
                h, links, false, false, false, true, false, 0, true, false, false,
            )
        };
        assert_eq!(choose(0), PATH);
        let other_origin = dui_dom_link(0, false, true, false);
        assert_eq!(choose(other_origin), PATH);
        let here = dui_dom_link(other_origin, true, true, true);
        assert_eq!(choose(here), HASH | HASH_LINKS);
        assert_eq!(choose(dui_dom_link(here, true, false, false)), PATH);
        let assigned = dui_dom_history(0, 0, 0, 0, true, false, true);
        assert_eq!(assigned, PATH);
    }

    #[test]
    fn listeners_cannot_displace_a_retained_body_but_a_script_failure_can() {
        let h = dui_dom_history(1, 0, 0, 0, false, false, true);
        let choose = |clean, same_url, body, heading| {
            dui_dom_route(
                h, 0, false, false, false, same_url, false, 0, clean, body, heading,
            )
        };
        let retained = PATH | RETAINED_PATH | RETAINED_ROUTE;
        assert_eq!(choose(true, true, true, false), retained | RETAINED_BODY);
        assert_eq!(choose(true, true, false, true), retained);
        assert_eq!(choose(false, true, true, true), HASH);
        assert_eq!(choose(true, false, true, true), HASH | RETAINED_BODY);
        assert_eq!(choose(true, true, false, false), HASH);
        assert!(!dui_dom_retains_content(
            true, true, true, true, true, 1, 1, 0
        ));
        assert!(!dui_dom_retains_content(
            true, true, true, false, true, 1, 1, 1
        ));
        assert!(dui_dom_retains_content(
            true, true, true, true, true, 1, 1, 1
        ));
    }

    #[test]
    fn a_path_router_that_also_listens_to_fragments_is_no_hash_router() {
        let history = |popstate, hash_calls, path_calls, fragment_route| {
            dui_dom_history(
                1,
                popstate,
                hash_calls,
                path_calls,
                false,
                fragment_route,
                true,
            )
        };
        assert_eq!(history(1, 0, 1, false), PATH);
        assert_eq!(history(1, 0, 0, false), PATH | HASH);
        assert_eq!(history(0, 0, 1, false), PATH | HASH);
        assert_eq!(history(1, 1, 1, false), PATH | HASH);
        assert_eq!(history(1, 0, 1, true), PATH | HASH);
    }

    #[test]
    fn fragment_reads_and_history_are_distinct_from_address_retention() {
        let h = dui_dom_history(0, 0, 0, 0, false, true, false);
        assert_eq!(h, HASH | HASH_CHANGED);
        let read =
            |path| dui_dom_route(0, 0, true, true, path, false, false, 0, true, false, false);
        assert_eq!(read(false), HASH);
        assert_eq!(read(true), 0);
        let changed = |hash_calls| dui_dom_address(true, false, false, false, hash_calls);
        assert!(changed(0));
        assert!(!changed(1));
        assert!(!dui_dom_address(true, false, false, true, 0));
        assert_eq!(
            dui_dom_route(h, 0, false, false, false, true, true, 1, true, false, false),
            PATH | RETAINED_PATH | HASH_CHANGED
        );
    }
}
