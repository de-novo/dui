//! Generated boxes, first letters and first lines.

mod counters;
use crate::support::cases::expand;
use crate::support::rules::{generated_source, unbounded_unknown_sheet, with_unknown_sheets};
use crate::support::values::{px, style_value, target};
use dui_core::source_model as sm;

fn generated_icon(css: &str, width: f64) -> sm::Element {
    target(&expand(&generated_source(css), Some(width)).model)
}

#[test]
fn generated_text_uses_compiled_content_without_inventing_dom_children() {
    let css = r#"::before { box-sizing: border-box }
      .panel .glyph::before { content: "\eb0f" }
      .other::before { content: "bad" }
      .glyph::before { content: "lower specificity" }
      .glyph::after { content: "가\"나" }
      @media (min-width: 900px) { .glyph::before { content: "wide" !important } }"#;
    let small = generated_icon(css, 390.);
    assert!(small.children.is_empty());
    let both = small.generated_text.expect("generated text");
    let before = both.before.expect("before");
    assert_eq!(before.text, "\u{eb0f}");
    assert_eq!(before.location.file, "styles/compiled.css");
    assert_eq!(both.after.expect("after").text, "가\"나");
    let wide = generated_icon(css, 1440.);
    assert_eq!(
        wide.generated_text
            .expect("wide")
            .before
            .expect("before")
            .text,
        "wide"
    );
}

#[test]
fn generated_text_withholds_nonliteral_or_separately_styled_pseudo_elements() {
    for extra in [
        "content:none",
        "content:attr(title)",
        "content:counter(item)",
        "content:var(--content)",
        "content:'a' 'b'",
        "content:url(image.png)",
        "display:none",
        "font-size:20px",
        "position:absolute",
        "all:unset",
    ] {
        let css = format!(".glyph::before{{content:'old'}} .glyph::before{{{extra}}}");
        assert!(generated_icon(&css, 390.).generated_text.is_none(), "{css}");
    }
}

#[test]
fn generated_text_requires_closed_sheet_and_selector_evidence() {
    let source = generated_source(".glyph::before{content:'label'}");
    let unreadable = with_unknown_sheets(source, unbounded_unknown_sheet());
    assert!(
        target(&expand(&unreadable, Some(390.)).model)
            .generated_text
            .is_none()
    );
    let uncertain = generated_source(
        ".glyph::before{content:'label'} @media (min-width:800px){.glyph::before{content:'large'}}",
    );
    assert!(
        target(&expand(&uncertain, None).model)
            .generated_text
            .is_none()
    );
}

#[test]
fn generated_text_does_not_turn_the_host_into_a_nonempty_element() {
    let icon = generated_icon(
        ".glyph:empty::before{content:'A'} .glyph:not(:empty)::after{content:'B'}",
        390.,
    );
    let text = icon.generated_text.expect("generated label");
    assert_eq!(text.before.expect("before").text, "A");
    assert!(text.after.is_none());
    assert!(icon.children.is_empty());
}

fn generated_side(css: &str, before: bool) -> Option<sm::Element> {
    let boxes = generated_icon(css, 390.).generated_boxes?;
    let node = if before { boxes.before } else { boxes.after };
    match node {
        Some(sm::Node::Element(element)) => Some(element),
        _ => None,
    }
}

fn generated_box_text(element: &sm::Element) -> String {
    element
        .children
        .iter()
        .filter_map(|child| match child {
            sm::Node::Text(text) => match text.parts.as_slice() {
                [sm::Expr::Literal { value }] => value.as_str().map(str::to_owned),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn generated_boxes_carry_their_own_cascaded_style_and_inherit_from_the_host() {
    let css = r#"
      .glyph { color: rgb(1, 2, 3); font-size: 20px }
      * { width: 99px }
      .glyph::before { content: ""; position: absolute; width: 8px; height: 1em; background-color: red }
      .panel .glyph::before { width: 12px }
      .glyph:after { content: "a" "b"; display: block }"#;
    let before = generated_side(css, true).expect("before box");
    assert_eq!(before.tag, sm::GENERATED_BEFORE_TAG);
    assert_eq!(
        before.id,
        format!("{}::before", generated_icon(css, 390.).id)
    );
    assert!(before.children.is_empty());
    assert_eq!(
        px(style_value(&before, sm::StyleProperty::Width).cloned()),
        Some(12.),
        "* never matches a pseudo-element, and the more specific rule wins"
    );
    assert_eq!(
        style_value(&before, sm::StyleProperty::Position),
        Some(&sm::StyleValue::Keyword {
            value: "absolute".into()
        })
    );
    assert!(before.unmodeled_style.is_empty());
    assert!(before.unresolved_style.is_empty());
    let after = generated_side(css, false).expect("after box");
    assert_eq!(generated_box_text(&after), "ab");
    let host = generated_icon(css, 390.);
    assert!(host.children.is_empty());
    assert_eq!(
        px(style_value(&host, sm::StyleProperty::Width).cloned()),
        Some(99.)
    );
}

#[test]
fn generated_box_content_resolves_custom_properties_and_attributes() {
    for (css, expected) in [
        (
            ".glyph{--c:'x'} .glyph::before{content:var(--c)}",
            Some("x"),
        ),
        (
            ".glyph{--c:'x'} .glyph::before{--c:'own';content:var(--c)}",
            Some("own"),
        ),
        (
            "::before{--c:''} .glyph::before{content:var(--c)}",
            Some(""),
        ),
        (".glyph::before{content:var(--missing)}", None),
        (".glyph::before{content:var(--missing,'f')}", Some("f")),
        (".glyph::before{content:attr(class) '!'}", Some("glyph!")),
        (".glyph::before{content:attr(data-none)}", Some("")),
        (".glyph::before{content:none}", None),
        (".glyph::before{color:red}", None),
        (
            ".glyph::before{content:'a'} .panel .glyph::before{content:none}",
            None,
        ),
    ] {
        assert_eq!(
            generated_side(css, true)
                .as_ref()
                .map(generated_box_text)
                .as_deref(),
            expected,
            "{css}"
        );
    }
}

#[test]
fn generated_content_counts_and_quotes_in_tree_order() {
    for (css, expected) in [
        (".glyph::before{content:counter(item)}", "0"),
        (
            ".panel{counter-reset:item 4} .glyph{counter-increment:item} \
              .glyph::before{content:counter(item) '/' counter(item,lower-roman)}",
            "5/v",
        ),
        (
            ".panel{counter-reset:item 1} .glyph{counter-reset:item 2} \
              .glyph::before{counter-increment:item;content:counters(item,'.')}",
            "1.3",
        ),
        (
            ".glyph{counter-increment:item 2;counter-set:item 9} .glyph::before{content:counter(item)}",
            "9",
        ),
        (
            ".glyph{display:contents;counter-increment:item} .glyph::before{content:counter(item)}",
            "0",
        ),
        (
            ".panel{quotes:'<' '>'} .glyph::before{content:open-quote 'x' close-quote close-quote}",
            "<x>",
        ),
        (
            ".glyph{quotes:'<' '>' '(' ')'} .glyph::before{content:no-open-quote open-quote}",
            "(",
        ),
        (".glyph{quotes:none} .glyph::before{content:open-quote}", ""),
    ] {
        assert_eq!(
            generated_side(css, true)
                .as_ref()
                .map(generated_box_text)
                .as_deref(),
            Some(expected),
            "{css}"
        );
    }
    let css = ".glyph{quotes:'<' '>'} .glyph::before{content:open-quote} .glyph::after{content:close-quote;quotes:'[' ']'}";
    assert_eq!(
        generated_side(css, false).as_ref().map(generated_box_text),
        Some("]".to_owned())
    );
}

#[test]
fn generated_boxes_leave_structural_selectors_alone() {
    let css = ".glyph:empty::before{content:'A'} .glyph:not(:empty)::after{content:'B'} \
      .panel::before{content:'P'} .glyph:first-child:last-child{width:7px}";
    let host = generated_icon(css, 390.);
    assert_eq!(
        px(style_value(&host, sm::StyleProperty::Width).cloned()),
        Some(7.)
    );
    let boxes = host.generated_boxes.expect("boxes");
    assert!(boxes.before.is_some());
    assert!(boxes.after.is_none());
}

#[test]
fn unproven_generated_content_is_reported_on_the_host() {
    for css in [
        ".glyph::before{content:counter(item,unknown-style)}",
        ".glyph::before{content:counter(list-item)}",
        // A url() image becomes an image box; a gradient has no natural size.
        ".glyph::before{content:linear-gradient(red,blue)}",
    ] {
        let host = generated_icon(css, 390.);
        assert!(host.generated_boxes.is_none(), "{css}");
        assert!(
            host.unresolved_style
                .iter()
                .any(|style| style.css_property.as_deref() == Some("content")
                    && style.reason.starts_with("::before box is not drawn")),
            "{css}: {:?}",
            host.unresolved_style
        );
    }
}

#[test]
fn attached_generated_boxes_surround_the_children() {
    let css = ".panel::before{content:'1'} .panel::after{content:'2'}";
    let expanded = expand(&generated_source(css), Some(390.)).model;
    let mut root = expanded.components[0].root.clone();
    assert!(root.has_generated_boxes());
    root.attach_generated_boxes();
    assert!(!root.has_generated_boxes());
    let tags: Vec<_> = root
        .children()
        .into_iter()
        .map(|child| match child {
            sm::Node::Element(element) => element.tag.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        tags,
        [sm::GENERATED_BEFORE_TAG, "i", sm::GENERATED_AFTER_TAG]
    );
}

#[test]
fn quote_content_evidence_resolves_var_on_pseudo_elements_and_keeps_quote_values_blocking() {
    // Tailwind-style reset sets `--tw-content: ""` on `*, ::before, ::after` and uses
    // `content: var(--tw-content)` on pseudo-elements. When the winning value contains no
    // quote keyword, `quotes` is provably inert for the element.
    let inert_reset = expand(
        &generated_source(
            r#"
            *, ::before, ::after { --tw-content: ""; }
            .glyph::before { content: var(--tw-content); }
        "#,
        ),
        Some(800.0),
    );
    assert!(!inert_reset.report.built_css_cascade.quote_content_unknown);
    assert!(
        inert_reset
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .is_empty(),
        "empty --tw-content must not mark quote content possible: {:?}",
        inert_reset
            .report
            .built_css_cascade
            .possible_quote_content_elements
    );

    // Positive control: a quote keyword carried through `--tw-content` keeps `quotes` blocking.
    let quote_via_var = expand(
        &generated_source(
            r#"
            *, ::before, ::after { --tw-content: ""; }
            .glyph::before { --tw-content: open-quote; content: var(--tw-content); }
        "#,
        ),
        Some(800.0),
    );
    let glyph_id = target(&quote_via_var.model).id;
    assert!(
        quote_via_var
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id),
        "quote keyword in pseudo custom property must stay blocking: {:?}",
        quote_via_var
            .report
            .built_css_cascade
            .possible_quote_content_elements
    );

    // Inherited custom property from an ancestor when no pseudo rules declare custom properties.
    let inherited_inert = expand(
        &generated_source(
            r#"
            .panel { --label: "ok"; }
            .glyph::before { content: var(--label); }
        "#,
        ),
        Some(800.0),
    );
    assert!(
        !inherited_inert
            .report
            .built_css_cascade
            .quote_content_unknown
    );
    assert!(
        inherited_inert
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .is_empty()
    );

    let inherited_quote = expand(
        &generated_source(
            r#"
            .panel { --label: close-quote; }
            .glyph::before { content: var(--label); }
        "#,
        ),
        Some(800.0),
    );
    let glyph_id = target(&inherited_quote.model).id;
    assert!(
        inherited_quote
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id)
    );

    // Missing custom property: non-quote fallback is inert, quote fallback and absent fallback stay blocking.
    let fallback_inert = expand(
        &generated_source(r#".glyph::before { content: var(--missing, "x"); }"#),
        Some(800.0),
    );
    assert!(
        fallback_inert
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .is_empty()
    );

    let fallback_quote = expand(
        &generated_source(r#".glyph::before { content: var(--missing, no-close-quote); }"#),
        Some(800.0),
    );
    let glyph_id = target(&fallback_quote.model).id;
    assert!(
        fallback_quote
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id)
    );

    let missing_no_fallback = expand(
        &generated_source(r#".glyph::before { content: var(--missing); }"#),
        Some(800.0),
    );
    let glyph_id = target(&missing_no_fallback.model).id;
    assert!(
        missing_no_fallback
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id)
    );

    // Animated custom property stays conservatively blocking.
    let animated_var = expand(
        &generated_source(
            r#"
            *, ::before, ::after { --tw-content: ""; }
            @keyframes flip { to { --tw-content: open-quote; } }
            .glyph::before { content: var(--tw-content); }
        "#,
        ),
        Some(800.0),
    );
    let glyph_id = target(&animated_var.model).id;
    assert!(
        animated_var
            .report
            .built_css_cascade
            .possible_quote_content_elements
            .contains(&glyph_id)
    );
}

#[test]
fn first_letter_and_first_line_rules_become_style_boxes_with_only_the_properties_that_apply() {
    let css = r#"
      .glyph::first-letter { font-size: 20px; color: red; padding: 2px; width: 50px; position: absolute }
      .glyph::first-line { color: blue; margin-left: 4px }"#;
    let host = generated_panel(&css.replace(".glyph", ".panel"));
    let boxes = host.generated_boxes.expect("typographic boxes");
    assert!(boxes.before.is_none() && boxes.after.is_none());
    let Some(sm::Node::Element(letter)) = boxes.first_letter else {
        panic!("first letter box");
    };
    assert_eq!(letter.tag, sm::GENERATED_FIRST_LETTER_TAG);
    assert_eq!(letter.id, format!("{}::first-letter", host.id));
    assert!(letter.children.is_empty());
    assert_eq!(
        px(style_value(&letter, sm::StyleProperty::FontSize).cloned()),
        Some(20.)
    );
    assert!(style_value(&letter, sm::StyleProperty::PaddingTop).is_some());
    // CSS Pseudo-Elements 4 §2.3.2: sizing and positioning do not apply.
    assert!(style_value(&letter, sm::StyleProperty::Width).is_none());
    assert!(style_value(&letter, sm::StyleProperty::Position).is_none());
    let Some(sm::Node::Element(line)) = boxes.first_line else {
        panic!("first line box");
    };
    assert_eq!(line.tag, sm::GENERATED_FIRST_LINE_TAG);
    assert!(style_value(&line, sm::StyleProperty::Color).is_some());
    // Box edges apply to the first letter only.
    assert!(style_value(&line, sm::StyleProperty::MarginStart).is_none());
    // Without a rule there is no box.
    assert!(
        generated_panel(".panel { color: red }")
            .generated_boxes
            .is_none()
    );
}

#[test]
fn a_text_clipped_drop_cap_keeps_its_clip_and_visibility() {
    // Chrome 160: getComputedStyle(p, '::first-letter') reports backgroundClip `text` and
    // the gradient fills the letter H; visibility: hidden hides it.
    let css = ".panel::first-letter { font-size: 30px; background: linear-gradient(red, blue); \
        -webkit-background-clip: text; color: transparent; visibility: hidden }";
    let host = generated_panel(css);
    let Some(sm::Node::Element(letter)) = host.generated_boxes.and_then(|boxes| boxes.first_letter)
    else {
        panic!("first letter box");
    };
    assert!(style_value(&letter, sm::StyleProperty::BackgroundClip).is_some());
    assert!(style_value(&letter, sm::StyleProperty::Visibility).is_some());
    assert!(style_value(&letter, sm::StyleProperty::FillLayers).is_some());
}

#[test]
fn a_first_line_keeps_only_the_unresolved_values_that_apply_to_it() {
    let host = generated_panel(
        ".panel::first-line { color: env(project-color); width: env(project-width) }",
    );
    let Some(sm::Node::Element(line)) = host.generated_boxes.and_then(|boxes| boxes.first_line)
    else {
        panic!("first line box");
    };
    let unresolved = |name: &str, property: sm::StyleProperty| {
        line.unresolved_style
            .iter()
            .any(|style| style.css_property.as_deref() == Some(name))
            || line.style.iter().any(|declaration| {
                declaration.property == property
                    && matches!(declaration.value, sm::StyleValue::Unresolved { .. })
            })
    };
    assert!(unresolved("color", sm::StyleProperty::Color), "{line:#?}");
    assert!(!unresolved("width", sm::StyleProperty::Width), "{line:#?}");
}

#[test]
fn url_content_becomes_an_image_box_inside_the_generated_box() {
    let css = r#".glyph::before { content: url(images/dot.png) " x" }"#;
    let before = generated_side(css, true).expect("before box");
    let [sm::Node::Element(image), sm::Node::Text(_)] = before.children.as_slice() else {
        panic!("image then text: {:?}", before.children);
    };
    assert_eq!(image.tag, "img");
    assert_eq!(image.id, format!("{}/image-0", before.id));
    let Some(sm::Expr::Literal { value }) = image.props.get("src") else {
        panic!("src: {:?}", image.props);
    };
    assert!(
        value
            .as_str()
            .is_some_and(|src| src.ends_with("images/dot.png")),
        "{value}"
    );
    assert_eq!(generated_box_text(&before), " x");
    // A gradient is valid content the model cannot carry: the box is left out.
    let host = generated_icon(
        ".glyph::before { content: linear-gradient(red, blue) }",
        390.,
    );
    assert!(host.generated_boxes.is_none());
    assert!(
        host.unresolved_style
            .iter()
            .any(|style| style.css_property.as_deref() == Some("content"))
    );
}

/// The `div.panel` host of `generated_source`, after expansion.
fn generated_panel(css: &str) -> sm::Element {
    let expanded = expand(&generated_source(css), Some(390.)).model;
    let sm::Node::Element(root) = &expanded.components[0].root else {
        panic!("root");
    };
    root.clone()
}

#[test]
fn first_letters_and_first_lines_exist_only_on_block_containers() {
    // Chrome 160 enlarges the first letter of a block, a floated span and a flex item, and
    // leaves an inline span and a flex or grid host alone.
    let letter = ".glyph::first-letter { font-size: 30px } .glyph::first-line { color: red }";
    let boxes = |host: &sm::Element| {
        host.generated_boxes
            .as_ref()
            .map(|boxes| (boxes.first_letter.is_some(), boxes.first_line.is_some()))
    };
    let inline = generated_icon(letter, 390.);
    assert_eq!(boxes(&inline), None);
    let floated = generated_icon(&format!("{letter} .glyph {{ float: left }}"), 390.);
    assert_eq!(boxes(&floated), Some((true, true)));
    let item = generated_icon(&format!("{letter} .panel {{ display: flex }}"), 390.);
    assert_eq!(boxes(&item), Some((true, true)));
    let block = generated_icon(
        &format!("{letter} .glyph {{ display: inline-block }}"),
        390.,
    );
    assert_eq!(boxes(&block), Some((true, true)));
    let host = letter.replace(".glyph", ".panel");
    assert_eq!(boxes(&generated_panel(&host)), Some((true, true)));
    for display in ["flex", "grid", "inline", "contents"] {
        let panel = generated_panel(&format!("{host} .panel {{ display: {display} }}"));
        assert_eq!(boxes(&panel), None, "{display}");
    }
    // A display the model cannot carry is reported, not guessed.
    let unknown = generated_panel(&format!("{host} .panel {{ display: -webkit-box }}"));
    assert_eq!(boxes(&unknown), None);
    assert!(
        unknown
            .unresolved_style
            .iter()
            .any(|style| style.reason.contains("block container")),
        "{:#?}",
        unknown.unresolved_style
    );
}

/// The properties `element` declares for its selected text.
fn highlighted(element: &sm::Element) -> Vec<sm::StyleProperty> {
    declared_for(element, sm::Highlight::Selection)
}

/// The properties `element` declares for a part of its text.
fn declared_for(element: &sm::Element, part: sm::Highlight) -> Vec<sm::StyleProperty> {
    element
        .style
        .iter()
        .filter(|declaration| {
            declaration.when.as_ref().and_then(|when| when.highlight) == Some(part)
        })
        .map(|declaration| declaration.property)
        .collect()
}

#[test]
fn selection_rules_become_highlight_declarations_of_the_originating_element() {
    // CSS Pseudo-Elements 4 §3: `::selection` styles the selected text of the element, and
    // only the colour, background, decoration and shadow apply to it (§3.2).
    let css = ".panel::selection { color: #ffffff; background: #ff0000; width: 10px } \
        ::selection { text-shadow: 1px 1px #0000ff }";
    let panel = generated_panel(css);
    let mut own = highlighted(&panel);
    own.sort();
    let mut expected = vec![
        sm::StyleProperty::Color,
        sm::StyleProperty::Background,
        sm::StyleProperty::TextShadow,
    ];
    expected.sort();
    assert_eq!(own, expected);
    // The element's own style is untouched, and no box is left behind.
    assert!(
        panel
            .style
            .iter()
            .all(|declaration| declaration.when.is_some()
                || !matches!(
                    declaration.property,
                    sm::StyleProperty::Color | sm::StyleProperty::Width
                ))
    );
    assert!(panel.generated_boxes.is_none());
    // A bare `::selection` matches the child too; `.panel::selection` does not.
    let Some(sm::Node::Element(glyph)) = panel.children.first() else {
        panic!("glyph");
    };
    assert_eq!(highlighted(glyph), vec![sm::StyleProperty::TextShadow]);
}

#[test]
fn placeholder_rules_become_declarations_for_the_placeholder_of_a_field() {
    // Chrome 161 sizes no field by its placeholder, so a box property of one does nothing.
    let css = "::placeholder { color: #888888; opacity: 1; height: 90px } \
        .glyph::placeholder { opacity: 0.5 !important; font-size: 10px }";
    let expand_with = |css: &str, tag: &str| {
        let mut source = generated_source(css);
        let sm::Node::Element(panel) = &mut source.components[0].root else {
            panic!("panel");
        };
        let sm::Node::Element(field) = &mut panel.children[0] else {
            panic!("field");
        };
        field.tag = tag.to_owned();
        target(&expand(&source, Some(390.)).model)
    };
    let expanded = |tag: &str| expand_with(css, tag);
    for tag in ["input", "textarea"] {
        let field = expanded(tag);
        let mut own = declared_for(&field, sm::Highlight::Placeholder);
        own.sort();
        let mut expected = vec![
            sm::StyleProperty::Color,
            sm::StyleProperty::Opacity,
            sm::StyleProperty::FontSize,
        ];
        expected.sort();
        assert_eq!(own, expected, "{tag}");
        let opacity = field.style.iter().find(|declaration| {
            declaration.property == sm::StyleProperty::Opacity && declaration.when.is_some()
        });
        assert_eq!(
            opacity.map(|declaration| &declaration.value),
            Some(&sm::StyleValue::Number { value: 0.5 })
        );
        assert!(field.children.is_empty() && field.generated_boxes.is_none());
    }
    assert!(declared_for(&expanded("i"), sm::Highlight::Placeholder).is_empty());
    // Chrome 161 draws a placeholder without a color of its own in grey, not in its field's.
    let color = |css: &str| {
        declared_for(&expand_with(css, "input"), sm::Highlight::Placeholder)
            .contains(&sm::StyleProperty::Color)
    };
    assert!(!color(
        "::placeholder { opacity: 1 } .glyph { color: #ff0000 }"
    ));
    assert!(color(
        "::placeholder { color: inherit } .glyph { color: #ff0000 }"
    ));
}
