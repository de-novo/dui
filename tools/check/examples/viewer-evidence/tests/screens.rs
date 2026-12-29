//! Planned cases and what a replay proves about one screen.
use super::*;

#[test]
fn declared_network_and_stylesheet_answers_cannot_verify_the_unmodified_screen() -> Result {
    let direct = row(
        r#"{"network":{"answered":[{"source":"local-file","type":"fetch"}],"failed":[],"pending":[]},
            "stylesheets":[{"kind":"link","source":"local-file"}]}"#,
    )?;
    assert_eq!(direct["mockedResources"].bool(), Some(false));
    assert!(direct["stateMatch"].is("matched"));
    for input in [
        r#"{"network":{"answered":[{"source":"local-file","type":"fetch","provenance":"mock","url":"private-marker"}],"failed":[],"pending":[]}}"#,
        r#"{"network":{"answered":[{"source":"declared","type":"img","body":"private-marker"}],"failed":[],"pending":[]}}"#,
        r#"{"stylesheets":[{"kind":"link","source":"declared-resource","cssText":"private-marker"}]}"#,
    ] {
        let result = row(input)?;
        assert_eq!(result["mockedResources"].bool(), Some(true));
        assert!(result["stateMatch"].is("unverified"));
        assert!(has(&result["blockers"], "mocked-resource"));
        assert!(!result.text().contains("private-marker"));
    }
    for answered in [
        "",
        r#""answered":{},"#,
        r#""answered":[null],"#,
        r#""answered":[{}],"#,
    ] {
        let result = row(&format!(
            r#"{{"network":{{{answered}"failed":[],"pending":[]}}}}"#
        ))?;
        assert!(result["mockedResources"].is_null());
        assert!(has(&result["blockers"], "resource-evidence-missing"));
    }
    Ok(())
}

#[test]
fn session_retries_retain_only_aggregate_evidence_and_never_prove_the_default_state() -> Result {
    let session = r#""authenticatedSession":{"state":"private-profile","source":"declared",
        "keys":{"storage":["private-key"]},"mockValues":[{"value":"private-value"}]}"#;
    for fields in [
        format!("{{{session}}}"),
        format!(r#"{{"metrics":{{{session}}}}}"#),
    ] {
        let result = row(&fields)?;
        assert!(result["execution"].is("executed"));
        assert!(result["authentication"].is("untested"));
        assert!(result["stateMatch"].is("unverified"));
        same(
            &result["sessionEvidence"],
            r#"{"source":"declared","mocked":true}"#,
        )?;
        assert!(has(&result["blockers"], "mocked-session"));
        assert!(!result.text().contains("private-"));
    }
    let unknown = row(r#"{"authenticatedSession":{"source":"private-profile"}}"#)?;
    same(
        &unknown["sessionEvidence"],
        r#"{"source":"unknown","mocked":null}"#,
    )?;
    assert!(has(&unknown["blockers"], "session-unverified"));
    assert!(row("{}")?["stateMatch"].is("matched"));
    assert!(row("{}")?["sessionEvidence"].is_undef());
    Ok(())
}

#[test]
fn route_inventory_distinguishes_missing_dynamic_and_conflicting_evidence() -> Result {
    let mut app = app();
    app.set("expect", data(r#"{"/absent":{}}"#)?);
    let page = page()?;
    let screens = [
        page.clone(),
        page.clone(),
        with(&page, r#"{"route":"/:id"}"#)?,
        with(&page, r#"{"route":"$absent","routeTemplate":"/*other"}"#)?,
    ];
    let cases = plan(&app, &screens, cells()?.items(), &[(390, 844)])?;
    let blocked: Vec<_> = cases.iter().map(|case| case.blocked).collect();
    let expected = [
        "ambiguous-route",
        "unbound-route",
        "unbound-route",
        "missing-route",
    ];
    assert_eq!(blocked, expected.map(Some));
    assert_eq!(cases[0].source, None);
    let cells = data(r#"[{"path":"/ko/start","locale":"ko"},{"path":"/ko/start","locale":"en"}]"#)?;
    let cases = plan(&super::app(), &[page], cells.items(), &[(390, 844)])?;
    assert_eq!(cases[0].blocked, Some("ambiguous-locale"));
    assert!(judge(&item()?, None, "build", None)["execution"].is("untested"));
    Ok(())
}

#[test]
fn exact_replay_locale_inputs_never_create_routes_or_derive_from_expectations() -> Result {
    let app = with(
        &app(),
        r#"{"routeLocales":{"/ko/":"ko-KR","/absent":"fr"},
            "expect":{"/ko/":{"locale":"ja"},"/ko":{"locale":"de"}}}"#,
    )?;
    let page = page()?;
    let pages = [
        with(&page, r#"{"route":"/ko/"}"#)?,
        with(&page, r#"{"id":"b","route":"/ko"}"#)?,
    ];
    let run = |tags: &[&str]| {
        let cells: Vec<Json> = tags
            .iter()
            .map(|tag| obj! { "path" => "/ko/", "locale" => *tag })
            .collect();
        plan(&app, &pages, &cells, &[(390, 844)])
    };
    let jobs = run(&[])?;
    let bound: Vec<_> = jobs
        .iter()
        .map(|case| (case.job.route.as_str(), case.job.locale.as_str()))
        .collect();
    assert_eq!(bound, [("/ko/", "ko-KR"), ("/ko", "en")]);
    assert!(jobs[0].expected["locale"].is("ja"));
    assert_eq!(run(&["ko-kr"])?[0].blocked, None);
    assert_eq!(run(&["en"])?[0].blocked, Some("ambiguous-locale"));
    assert_eq!(run(&["ko-KR", "en"])?[0].blocked, Some("ambiguous-locale"));
    Ok(())
}

#[test]
fn replay_language_bindings_reject_malformed_paths_and_tags() -> Result {
    let long = format!("/{}", "x".repeat(2048));
    let paths = [
        "", "x", "//host", "/x//", "/./x", "/a/../b", "/:id", "/[id]", "/a?b", "/x#y", "/a%2Fb",
        &long,
    ];
    let mut bindings = [
        "null",
        "[]",
        r#""en""#,
        r#"{"/":3}"#,
        r#"{"/":"ko_KR"}"#,
        r#"{"/":""}"#,
    ]
    .map(data)
    .into_iter()
    .collect::<Result<Vec<Json>>>()?;
    bindings.extend(paths.map(|path| obj! { path => "en" }));
    for binding in bindings {
        let mut app = app();
        app.set("routeLocales", binding);
        fails(plan(&app, &[page()?], &[], &[(390, 844)]), "routeLocales");
    }
    Ok(())
}

#[test]
fn replay_binds_language_source_navigation_and_visible_evidence_independently() -> Result {
    let elsewhere = Case {
        source: Some("different".into()),
        ..item()?
    };
    let observed = row("{}")?;
    assert!(observed["expectationMatch"].is("matched"));
    assert!(row_of(&elsewhere, "{}")?["expectationMatch"].is("unmet"));
    assert!(row(r#"{"settled":false}"#)?["expectationMatch"].is("unknown"));
    assert!(row_of(&expecting("{}")?, "{}")?["expectationMatch"].is("unspecified"));
    same(&observed["links"], r#"["/en/next"]"#)?;
    assert_eq!(observed["unmappedLinks"].num(), Some(1.0));
    assert!(observed["sourceMatch"].is("matched"));
    assert!(observed["localeMatch"].is("matched"));
    same(&observed["blockers"], "[]")?;
    for field in ["interaction", "authentication", "pixels"] {
        assert!(observed[field].is("untested"));
    }
    assert!(!observed.text().contains("시작"));
    assert!(!observed.text().contains("other.invalid"));
    assert!(row_of(&elsewhere, "{}")?["sourceMatch"].is("mismatch"));
    for (attributes, expected) in [("{}", "unknown"), (r#"{"lang":"en"}"#, "mismatch")] {
        let mut details = details()?;
        put(&mut details, "tree.attributes", data(attributes)?);
        let result = judge(&item()?, Some(&raw(&item()?, details)), "build", None);
        assert!(result["localeMatch"].is(expected));
    }
    Ok(())
}

#[test]
fn static_fallbacks_wrong_builds_redirects_and_missing_dependencies_never_pass() -> Result {
    for status in [
        "execution-failed",
        "unsupported",
        "timeout",
        "missing-dependency",
    ] {
        let result = outcome(&format!(r#"{{"status":"{status}"}}"#))?;
        assert!(!result["execution"].is("executed"));
        assert!(result["content"].is("unknown"));
    }
    let case = item()?;
    let mut complete = raw(&case, details()?);
    assert!(judge(&case, Some(&complete), "other", None)["execution"].is("blocked"));
    put(&mut complete, "job.width", 1440.0);
    assert!(judge(&case, Some(&complete), "build", None)["execution"].is("blocked"));
    for href in [
        "https://dui.local/ko/start?next=1",
        "https://dui.local/ko/start#account",
        "https://other.invalid/ko/start",
        "https://dui.local/login",
    ] {
        let result = row(&format!(r#"{{"location":{{"href":"{href}"}}}}"#))?;
        assert!(result["reason"].is("different-destination"));
    }
    assert!(row(r#"{"uncaughtErrors":[{}]}"#)?["execution"].is("blocked"));
    assert!(row(r#"{"settled":false}"#)?["execution"].is("blocked"));
    let resource =
        row(r#"{"network":{"failed":[{"type":"fetch","url":"private"}],"pending":[]}}"#)?;
    assert!(has(&resource["blockers"], "resource-unavailable:fetch"));
    assert!(!resource.text().contains("private"));
    Ok(())
}

#[test]
fn hash_routes_require_observed_router_mode_and_an_unchanged_destination() -> Result {
    let run = |routing: &str, end: &str| {
        let mut details = with(&details()?, routing)?;
        let href = "https://dui.local/#/ko/start";
        put(&mut details, "input.baseUrl", href);
        put(&mut details, "location.href", format!("{href}{end}"));
        let result = judge(&item()?, Some(&raw(&item()?, details)), "build", None);
        Ok::<_, crate::Error>(result["execution"].clone())
    };
    let hash = r#"{"routing":{"observedMode":"hash"}}"#;
    assert!(run("{}", "")?.is("blocked"));
    assert!(run(hash, "")?.is("executed"));
    assert!(run(hash, "/other")?.is("blocked"));
    Ok(())
}

#[test]
fn hidden_text_scripts_images_and_controls_cannot_prove_page_content() -> Result {
    let empty = row(r#"{"tree":{"children":[{"tag":"img"},
            {"tag":"script","children":[{"kind":"text","value":"private"}]},
            {"tag":"input","attributes":{"type":"hidden"}},
            {"tag":"section","attributes":{"hidden":""},"children":[{"kind":"text","value":"private"}]}]}}"#)?;
    assert!(empty["content"].is("unknown"));
    for reason in ["heading-mismatch", "missing-link", "missing-control"] {
        assert!(has(&empty["blockers"], reason));
    }
    Ok(())
}

#[test]
fn ordered_headings_preserve_inline_boundaries_order_and_duplicates() -> Result {
    let tree = r#"{"tree":{"kind":"element","tag":"html","attributes":{"lang":"ko"},"children":[
        {"tag":"h1","children":[{"kind":"text","value":"Re"},
          {"tag":"em","children":[{"kind":"text","value":"play"}]},{"kind":"text","value":"  now"}]},
        {"tag":"h1","attributes":{"hidden":""},"children":[{"kind":"text","value":"Next"}]},
        {"tag":"h1","children":[{"kind":"text","value":"Next"}]},
        {"tag":"h1","children":[{"kind":"text","value":"Next"}]}]}}"#;
    let check = |expected: &str| row_of(&expecting(expected)?, tree);
    let matched = check(r#"{"headings":["Replay now","Next","Next"]}"#)?;
    assert!(matched["expectationMatch"].is("matched"));
    let summary = crate::summary::summarize(std::slice::from_ref(&matched), &[]);
    assert_eq!(
        summary["projects"][0]["matchedScreenChecks"].num(),
        Some(1.0)
    );
    assert!(!matched.text().contains("Replay now"));
    assert!(check(r#"{"heading":"Next"}"#)?["expectationMatch"].is("matched"));
    for expected in [
        r#"["Replay nowNextNext"]"#,
        r#"["Replay now","Next"]"#,
        r#"["Next","Replay now","Next"]"#,
        r#"["Replay now","Next","Next","Next"]"#,
    ] {
        let result = check(&format!(r#"{{"headings":{expected}}}"#))?;
        same(&result["blockers"], r#"["heading-mismatch"]"#)?;
    }
    Ok(())
}

#[test]
fn a_mounted_document_requires_a_proven_public_route() -> Result {
    let base = "https://dui.local/app/v1/ko/start";
    let mut deployed = with(
        &details()?,
        &format!(
            r#"{{"location":{{"href":"{base}"}},"settledUrl":"{base}","routing":{{
                "retainedMappedRoute":"/ko/start","documentBinding":{{"matched":true}},"observedMode":"path"}}}}"#
        ),
    )?;
    put(&mut deployed, "input.baseUrl", base);
    put(&mut deployed, "input.sitePrefix", "/app/v1/");
    put(&mut deployed, "input.assetPrefix", "/app/v1/");
    let run = |path: &str, value: Json| {
        let mut details = deployed.clone();
        put(&mut details, path, value);
        let case = item()?;
        Ok::<_, crate::Error>(judge(&case, Some(&raw(&case, details)), "build", None))
    };
    assert!(run("settled", true.into())?["expectationMatch"].is("matched"));
    for (path, value) in [
        ("routing", obj! {}),
        ("routing.retainedMappedRoute", "/other".into()),
        ("routing.observedMode", "hash".into()),
        ("location.href", START.into()),
        ("settledUrl", START.into()),
        ("input.assetPrefix", "/other/".into()),
    ] {
        assert!(
            run(path, value)?["reason"].is("different-destination"),
            "{path}"
        );
    }
    Ok(())
}

#[test]
fn an_expectation_cannot_replace_the_planned_locale_and_inline_text_keeps_its_words() -> Result {
    let english = row_of(
        &expecting(r#"{"locale":"en"}"#)?,
        r#"{"tree":{"kind":"element","tag":"html","attributes":{"lang":"en"},"children":[]}}"#,
    )?;
    assert!(english["localeMatch"].is("mismatch"));
    let split = r#"{"tree":{"kind":"element","tag":"html","attributes":{"lang":"ko"},"children":[
        {"tag":"h1","children":[{"kind":"text","value":"시"},
          {"tag":"span","children":[{"kind":"text","value":"작"}]}]}]}}"#;
    for expected in [r#"{"heading":"시작"}"#, r#"{"headings":["시작"]}"#] {
        assert!(row_of(&expecting(expected)?, split)?["expectationMatch"].is("matched"));
    }
    Ok(())
}

/// A replay that ended at another address, assessed against reviewed routes.
fn arrival(href: &str, mode: &str, extra: &str, failed: bool) -> Result<Json> {
    let mut details = with(&details()?, extra)?;
    if !data(extra)?.has("settledUrl") {
        details.set("settledUrl", href);
    }
    put(&mut details, "location.href", href);
    details.set("routing", obj! { "observedMode" => mode });
    let case = item()?;
    let mut raw = raw(&case, details);
    if failed {
        raw = with(
            &raw,
            r#"{"status":"execution-failed","failure":"execution-proof-missing","expanded":false}"#,
        )?;
    }
    let mut app = app();
    app.set("expect", data(r#"{"/en/next":{},"/dashboard/":{}}"#)?);
    Ok(judge(&case, Some(&raw), "build", Some(&app)))
}

#[test]
fn a_path_change_before_failed_root_proof_preserves_only_reviewed_navigation() -> Result {
    let result = arrival("https://dui.local/dashboard", "path", "{}", true)?;
    same(
        &result["observedNavigation"],
        r#"{"mode":"path","reviewedRoute":"/dashboard/","match":"trailing-slash-difference","documentLanguage":"ko"}"#,
    )?;
    assert!(result["execution"].is("blocked"));
    assert!(result["reason"].is("execution-proof-missing"));
    assert!(result["localeMatch"].is("unknown"));
    same(&result["links"], "[]")
}

#[test]
fn a_hash_navigation_is_a_candidate_only_on_the_same_document() -> Result {
    let target = "https://dui.local/ko/start#/en/next";
    let result = arrival(target, "hash", "{}", false)?;
    assert!(result["observedNavigation"]["match"].is("exact"));
    assert!(result["observedNavigation"]["reviewedRoute"].is("/en/next"));
    assert!(result["reason"].is("different-destination"));
    assert!(result["execution"].is("blocked"));
    for (href, mode) in [
        ("https://dui.local/other#/en/next", "hash"),
        (target, "unresolved"),
    ] {
        assert!(arrival(href, mode, "{}", false)?["observedNavigation"].is_undef());
    }
    Ok(())
}

#[test]
fn guards_literal_strings_and_conflicting_snapshots_cannot_promote_a_reviewed_route() -> Result {
    let guarded = arrival("https://dui.local/login/private-code", "path", "{}", false)?;
    assert!(guarded["observedNavigation"]["match"].is("unlisted"));
    assert!(guarded["observedNavigation"]["reviewedRoute"].is_null());
    assert!(!guarded.text().contains("private-code"));
    let end = "https://dui.local/en/next";
    let settled = format!(r#"{{"settledUrl":"{START}"}}"#);
    for (href, extra) in [
        (
            START,
            r#"{"tree":{"kind":"element","tag":"html","attributes":{"lang":"ko"},"children":[{"kind":"text","value":"/en/next"}]}}"#,
        ),
        ("https://dui.local/en/next?token=private", "{}"),
        ("https://external.invalid/en/next", "{}"),
        (end, &settled),
        (end, r#"{"settled":false}"#),
        (
            end,
            r#"{"input":{"baseUrl":"https://dui.local/ko/start","width":100,"height":844,"root":"build"}}"#,
        ),
        (end, r#"{"timeStates":{"selection":{"timeMs":10}}}"#),
        (end, r#"{"moduleError":{"message":"bad"}}"#),
    ] {
        let result = arrival(href, "path", extra, false)?;
        assert!(result["observedNavigation"].is_undef(), "{href} {extra}");
    }
    Ok(())
}

#[test]
fn viewport_controls_add_to_shared_checks_at_exact_sizes_across_time_states() -> Result {
    let by_size =
        r#""controlsByViewport":{"390x844":["button","contenteditable"],"1440x920":["textarea"]}"#;
    let planned = |expected: &str, times: &str, sizes: &[(u64, u64)]| {
        let app = with(
            &app(),
            &format!(r#"{{{times}"expect":{{"{ROUTE}":{expected}}}}}"#),
        )?;
        let cases = plan(&app, &[page()?], cells()?.items(), sizes)?;
        same(&app["expect"][ROUTE], expected)?;
        Ok::<_, crate::Error>(cases)
    };
    let cases = planned(
        &format!(r#"{{"controls":["button"],{by_size}}}"#),
        r#""times":[0],"#,
        &[(390, 844), (390, 900), (1440, 920)],
    )?;
    let controls: Vec<Json> = cases
        .iter()
        .map(|case| case.expected["controls"].clone())
        .collect();
    same(
        &Json::Arr(controls),
        r#"[["button","contenteditable"],["button","contenteditable"],["button"],["button"],
            ["button","textarea"],["button","textarea"]]"#,
    )?;
    same(&cases[2].expected, r#"{"controls":["button"]}"#)?;
    let other = planned(&format!("{{{by_size}}}"), "", &[(768, 1024)])?;
    same(&other[0].expected, "{}")?;
    let check = |children: &str| {
        let tree = format!(
            r#"{{"tree":{{"kind":"element","tag":"html","attributes":{{"lang":"ko"}},"children":[{children}]}}}}"#
        );
        row_of(&cases[0], &tree)
    };
    for value in ["", "trUE", "plaintext-only"] {
        let editor = format!(r#"{{"tag":"div","attributes":{{"contenteditable":"{value}"}}}}"#);
        let result = check(&format!(r#"{{"tag":"button"}},{editor}"#))?;
        same(&result["controls"], r#"["button","contenteditable"]"#)?;
        assert!(result["expectationMatch"].is("matched"));
        assert!(has(&check(&editor)?["blockers"], "missing-control"));
    }
    for node in [
        r#"{"tag":"textarea"}"#,
        r#"{"tag":"div","attributes":{"role":"textbox"}}"#,
        r#"{"tag":"div","attributes":{"contenteditable":"false"}}"#,
        r#"{"tag":"div","attributes":{"contenteditable":"inherit"}}"#,
        r#"{"tag":"div","attributes":{"contenteditable":"true","aria-hidden":"TRUE"}}"#,
        r#"{"tag":"input","attributes":{"type":"HIDDEN","contenteditable":"true"}}"#,
        r#"{"tag":"div","attributes":{"style":"display:none !important"},"children":[{"tag":"div","attributes":{"contenteditable":""}}]}"#,
    ] {
        let result = check(&format!(r#"{{"tag":"button"}},{node}"#))?;
        assert!(has(&result["blockers"], "missing-control"), "{node}");
        assert!(!has(&result["controls"], "contenteditable"));
        assert!(!has(&result["controls"], "input"));
    }
    Ok(())
}

#[test]
fn unknown_imports_block_clean_coverage_independently_of_network_success() -> Result {
    let inspect = |count: &str| outcome(&format!(r#"{{"unknownSheetCount":{count}}}"#));
    assert_eq!(inspect("0")?["unknownSheetCount"].num(), Some(0.0));
    assert!(inspect("1")?["execution"].is("executed"));
    same(&inspect("1")?["blockers"], r#"["unreadable-stylesheet"]"#)?;
    for count in [
        r#""$absent""#,
        "null",
        "-1",
        "0.25",
        r#"{"href":"private-marker"}"#,
    ] {
        let observed = inspect(count)?;
        assert!(observed["unknownSheetCount"].is_null());
        same(&observed["blockers"], r#"["stylesheet-evidence-missing"]"#)?;
        assert!(!observed.text().contains("private-marker"));
    }
    Ok(())
}
