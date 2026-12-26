//! CSS animations and transitions as model animations.

use dui_core::motion::{Moment, MotionNoteKind, Places, sample};
use dui_core::source_model as sm;
use dui_expand::motion::{MotionExpansion, expand_change, expand_with_motion};
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport};
use serde_json::{Value, json};
use sm::{StyleProperty as P, StyleValue as V};
use std::collections::BTreeMap;

fn location() -> Value {
    json!({ "file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1 })
}

fn element(id: &str, class: &str, children: Vec<Value>) -> Value {
    json!({
        "kind": "element", "id": id, "tag": "div",
        "props": { "class": { "kind": "literal", "value": class } },
        "children": children, "location": location()
    })
}

/// `html > #parent.parent > #child.child` with the style sheet `css`.
fn page(css: &str, parent: &str, child: &str) -> sm::SourceModel {
    let file = dui_css::StylesheetFile::parse("a.css", css.into()).expect("a style sheet");
    let table = dui_css::parse_file(&file).model;
    let mut body = element(
        "body",
        "",
        vec![element(
            "parent",
            parent,
            vec![element("child", child, Vec::new())],
        )],
    );
    body["tag"] = json!("html");
    let digest = "0".repeat(64);
    serde_json::from_value(json!({
        "schemaVersion": 1, "extractor": { "name": "dui-lang-html", "version": "0" },
        "files": [
            { "path": "a.css", "language": "css", "sha256": digest },
            { "path": "a.html", "language": "html", "sha256": digest }
        ],
        "components": [{ "id": "page", "name": "page", "location": location(), "root": body }],
        "builtCssCascade": table
    }))
    .expect("a model")
}

fn options() -> ExpandOptions {
    ExpandOptions {
        component: "page".into(),
        values: InputValues::default(),
        viewport: Some(Viewport {
            width: 800.0,
            height: Some(600.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: MediaEnvironment::default(),
        }),
        root_font_size: None,
        settled_execution: false,
        proven_container_inline_sizes: BTreeMap::new(),
    }
}

fn motion(css: &str) -> MotionExpansion {
    expand_with_motion(&page(css, "parent", "child"), &options()).expect("an expansion")
}

/// The values of the parent and the child at one time.
fn at(expansion: &MotionExpansion, time_ms: f64, property: P) -> [Option<V>; 2] {
    let moment = Moment {
        time_ms,
        ..Moment::default()
    };
    let sampled = sample(&expansion.expanded.model, &moment, |_| Places::new());
    assert_eq!(sampled.notes, []);
    let body = &sampled.model.components[0].root;
    let parent = body.children()[0];
    [parent, parent.children()[0]].map(|node| {
        let sm::Node::Element(element) = node else {
            panic!("an element");
        };
        let style = element.style.iter().rev();
        let mut found = style.filter(|entry| entry.property == property);
        found.next().map(|entry| entry.value.clone())
    })
}

fn px(value: f64) -> Option<V> {
    let unit = sm::LengthUnit::Px;
    Some(V::Length { value, unit })
}

fn color(value: &str) -> Option<V> {
    let value = value.into();
    Some(V::Color { value, css: None })
}

fn number(value: f64) -> Option<V> {
    Some(V::Number { value })
}

#[test]
fn keyframes_animate_the_element_and_what_depends_on_it() {
    let expansion = motion(
        ".parent{color:#000000;border:1px solid;font-size:10px;animation:k 1s linear both}\
         .child{width:2em}\
         @keyframes k{to{color:#ffffff;font-size:30px}}",
    );
    assert_eq!(expansion.notes, []);
    assert_eq!(
        at(&expansion, 500.0, P::BorderTopColor)[0],
        color("#808080")
    );
    let [parent, _] = at(&expansion, 500.0, P::FontSize);
    assert_eq!(parent, px(20.0));
}

#[test]
fn a_keyframe_that_repeats_the_resting_value_still_counts() {
    let expansion = motion(
        ".parent{opacity:1;animation:k 1s linear}\
         @keyframes k{0%{opacity:0}50%{opacity:1}100%{opacity:0}}",
    );
    assert_eq!(at(&expansion, 250.0, P::Opacity)[0], number(0.5));
    assert_eq!(at(&expansion, 750.0, P::Opacity)[0], number(0.5));
}

#[test]
fn important_declarations_stand_above_the_animation_and_normal_ones_below() {
    let expansion = motion(
        ".parent{width:5px!important;height:5px;animation:k 1s linear}\
         @keyframes k{from,to{width:50px;height:50px}}",
    );
    assert_eq!(at(&expansion, 500.0, P::Width)[0], px(5.0));
    assert_eq!(at(&expansion, 500.0, P::Height)[0], px(50.0));
}

#[test]
fn individual_transforms_turn_on_their_own() {
    let expansion = motion(
        ".parent{scale:2;animation:turn 1s linear, walk 2s linear}\
         @keyframes turn{to{rotate:360deg}}@keyframes walk{to{translate:80px}}",
    );
    assert_eq!(expansion.notes, []);
    let [transform, _] = at(&expansion, 500.0, P::Transform);
    let text = serde_json::to_value(transform).expect("json")["operations"].to_string();
    let expected = json!([
        { "scale": { "x": 2, "y": 2 } },
        { "rotate": { "degrees": 180 } },
        { "translate": { "x": { "value": 20, "unit": "px" }, "y": { "value": 0, "unit": "px" } } }
    ]);
    assert_eq!(text, expected.to_string());
}

#[test]
fn an_important_part_of_the_transform_is_not_counted_twice() {
    let expansion = motion(
        ".parent{scale:3!important;animation:k 1s linear}\
         @keyframes k{to{translate:80px;scale:9}}",
    );
    let [transform, _] = at(&expansion, 500.0, P::Transform);
    let text = serde_json::to_value(transform).expect("json")["operations"].to_string();
    let expected = json!([
        { "scale": { "x": 3, "y": 3 } },
        { "translate": { "x": { "value": 40, "unit": "px" }, "y": { "value": 0, "unit": "px" } } }
    ]);
    assert_eq!(text, expected.to_string());
}

#[test]
fn a_grid_line_changes_halfway() {
    let expansion = motion(
        ".parent{animation:k 1s linear}\
         @keyframes k{from{grid-column-start:1}to{grid-column-start:3}}",
    );
    let line = |time| at(&expansion, time, P::GridColumnStart)[0].clone();
    assert_eq!([line(499.0), line(500.0)], [number(1.0), number(3.0)]);
}

#[test]
fn an_unreadable_part_is_named() {
    let expansion = motion(
        ".parent{animation:k 1s}.child{animation:missing 1s}\
         @media (some-feature: 1){@keyframes k{to{opacity:0}}}",
    );
    assert_eq!(expansion.notes.len(), 1);
    assert_eq!(expansion.notes[0].animation, "k");
}

#[test]
fn starting_style_begins_a_transition() {
    let expansion = motion(
        ".parent{opacity:1;transition:opacity 1s linear}\
         @starting-style{.parent{opacity:0;width:3px}}",
    );
    assert_eq!(at(&expansion, 250.0, P::Opacity)[0], number(0.25));
    assert_eq!(at(&expansion, 1000.0, P::Opacity)[0], number(1.0));
    assert_eq!(at(&expansion, 0.0, P::Width)[0], None);
}

#[test]
fn a_change_of_state_runs_the_transitions_of_the_new_state() {
    let css = ".parent{color:#000000;left:0px;display:block;translate:0 0}\
               .on{color:#ffffff;left:10px;display:flex;translate:10px 0;rotate:40deg;\
               transition:color 1s linear,left .5s linear .5s,display 1s,translate 1s linear}";
    let [before, after] = ["parent", "parent on"].map(|class| page(css, class, "child"));
    let options = options();
    let expansion = expand_change((&before, &options), (&after, &options)).expect("an expansion");
    assert_eq!(expansion.notes, []);
    assert_eq!(at(&expansion, 500.0, P::Color)[0], color("#808080"));
    assert_eq!(at(&expansion, 250.0, P::Left)[0], px(0.0));
    assert_eq!(at(&expansion, 750.0, P::Left)[0], px(5.0));
    let flex = V::Keyword {
        value: "flex".into(),
    };
    assert_eq!(at(&expansion, 1.0, P::Display)[0], Some(flex));
    let [transform, _] = at(&expansion, 500.0, P::Transform);
    let operations = serde_json::to_value(transform).expect("json")["operations"].clone();
    assert_eq!(operations[1]["translate"]["x"]["value"], json!(5));
    assert_eq!(operations[0]["rotate"]["degrees"], json!(40));
}

/// The page with `extra` in front of the child, and `animations` of the source.
fn screen(css: &str, extra: Option<&str>, animations: Value) -> sm::SourceModel {
    let mut model = page(css, "parent", "child");
    let sm::Node::Element(body) = &mut model.components[0].root else {
        panic!("an element");
    };
    let sm::Node::Element(parent) = &mut body.children[0] else {
        panic!("an element");
    };
    if let Some(class) = extra {
        let extra = element("extra", class, Vec::new());
        let extra = serde_json::from_value(extra).expect("an element");
        parent.children.insert(0, extra);
    }
    model.animations = serde_json::from_value(animations).expect("animations");
    model
}

fn change(before: &sm::SourceModel, after: &sm::SourceModel) -> MotionExpansion {
    let options = options();
    expand_change((before, &options), (after, &options)).expect("an expansion")
}

#[test]
fn a_node_that_was_not_there_starts_from_its_starting_style() {
    let css = ".new{opacity:1;color:#ffffff;transition:opacity 1s linear,color 1s linear}\
               @starting-style{.new{opacity:0}}";
    let before = screen(css, None, json!([]));
    let expansion = change(&before, &screen(css, Some("new"), json!([])));
    assert_eq!(expansion.notes, []);
    let animations = &expansion.expanded.model.animations;
    let moved: Vec<P> = animations
        .iter()
        .map(|entry| entry.tracks[0].property)
        .collect();
    assert_eq!(moved, [P::Opacity], "the child keeps its values");
}

#[test]
fn a_node_that_was_hidden_has_no_values_to_start_from() {
    let css = ".hidden{display:none;opacity:0}.shown{opacity:1;transition:opacity 1s}";
    let expansion = change(&page(css, "hidden", ""), &page(css, "shown", ""));
    assert_eq!(expansion.expanded.model.animations, []);
}

#[test]
fn an_animation_that_goes_on_through_a_change_is_named() {
    let css = ".parent{animation:k 1s linear infinite}.on{color:#ffffff}\
               @keyframes k{to{opacity:0}}";
    let expansion = change(&page(css, "parent", ""), &page(css, "parent on", ""));
    let kinds: Vec<_> = expansion
        .notes
        .iter()
        .map(|note| note.kind.clone())
        .collect();
    let expected = MotionNoteKind::Open(dui_expand::motion::BEGAN_BEFORE);
    assert_eq!(kinds, [expected]);
}

fn native(target: &str, trigger: Value, rest: Value) -> Value {
    let mut animation = json!({
        "id": format!("{target}/motion-1"), "target": target, "trigger": trigger,
        "timing": { "durationMs": 1000, "fill": "both" }, "location": location()
    });
    let fields = animation.as_object_mut().expect("an object");
    fields.extend(rest.as_object().expect("an object").clone());
    animation
}

#[test]
fn a_change_gives_the_animations_of_the_source_their_ends() {
    let css = ".parent{opacity:0;width:4px}.on{opacity:1;width:4px}";
    let tracks = json!({ "tracks": [{ "property": "opacity" }, { "property": "width" }] });
    let animations = json!([native("parent", json!({ "kind": "change" }), tracks)]);
    let mut before = screen(css, None, animations.clone());
    let mut after = page(css, "parent on", "child");
    after.animations = before.animations.clone();
    let expansion = change(&before, &after);
    assert_eq!(expansion.notes, []);
    let [animation] = &expansion.expanded.model.animations[..] else {
        panic!("one animation");
    };
    assert_eq!(animation.tracks.len(), 1, "the width does not change");
    assert_eq!(at(&expansion, 250.0, P::Opacity)[0], number(0.25));

    before.animations.clear();
    let still = change(&after, &after);
    assert_eq!(still.expanded.model.animations, []);
}

#[test]
fn what_appears_runs_its_enter_animation_and_what_leaves_is_named() {
    let fade = |phase: &str, from: f64, to: f64| {
        let end = |offset: f64, value: f64| json!({ "offset": offset, "value": { "kind": "number", "value": value } });
        let trigger = json!({ "kind": "presence", "phase": phase });
        let tracks =
            json!([{ "property": "opacity", "keyframes": [end(0.0, from), end(1.0, to)] }]);
        let mut animation = native("extra", trigger, json!({ "tracks": tracks }));
        animation["id"] = json!(format!("extra/{phase}"));
        animation
    };
    let animations = json!([fade("enter", 0.0, 1.0), fade("exit", 1.0, 0.0)]);
    let shown = screen("", Some("extra"), animations.clone());
    let hidden = screen("", None, animations);

    let expansion = change(&hidden, &shown);
    let sampled = sample(
        &expansion.expanded.model,
        &Moment {
            time_ms: 250.0,
            ..Moment::default()
        },
        |_| Places::new(),
    );
    assert_eq!(
        sampled.notes.len(),
        1,
        "only the exit waits: {:?}",
        sampled.notes
    );
    let text = serde_json::to_string(&sampled.model.components).expect("json");
    assert!(text.contains("0.25"), "the enter animation runs");

    let expansion = change(&shown, &hidden);
    assert_eq!(expansion.expanded.model.animations, []);
    assert_eq!(expansion.notes[0].animation, "extra/exit");
}

#[test]
fn a_moved_node_comes_from_its_box_before_the_change() {
    let trigger = json!({ "kind": "change" });
    let moved = native(
        "child",
        trigger,
        json!({ "geometry": { "changes": "position" } }),
    );
    let before = screen("", None, json!([moved]));
    let after = screen("", Some("extra"), json!([moved]));
    let expansion = change(&before, &after);
    let [animation] = &expansion.expanded.model.animations[..] else {
        panic!("one animation");
    };
    let matched = animation
        .geometry
        .as_ref()
        .and_then(|entry| entry.matched.clone());
    assert_ne!(matched.as_deref(), Some(animation.target.as_str()));
    let old = &expansion
        .before
        .expect("the screen before")
        .model
        .components[0]
        .root;
    let child = old.children()[0].children()[0];
    assert_eq!(matched.as_deref(), Some(child.id()));
}

#[test]
fn the_outline_of_a_drawing_moves_point_by_point() {
    let css = ".parent{animation:k 1s linear}\
        @keyframes k{from{d:path('M0 0L10 0')}to{d:path('M0 20L30 0')}}";
    let expansion = motion(css);
    assert_eq!(expansion.notes, []);
    let halfway = at(&expansion, 500.0, P::PathData)[0].clone();
    let outline = serde_json::to_value(halfway).expect("a value");
    let segments = &outline["clips"][0]["shape"]["path"]["segments"];
    assert_eq!(segments[0]["y"], 10.0, "{outline}");
    assert_eq!(segments[1]["x"], 20.0, "{outline}");
}

#[test]
fn both_radii_of_a_corner_move() {
    let css = ".parent{animation:k 1s linear}\
        @keyframes k{from{border-radius:0 30px}to{border-radius:30px 0/10px 20px}}";
    let expansion = motion(css);
    assert_eq!(expansion.notes, []);
    let px = |value: f64| {
        Some(V::Length {
            value,
            unit: sm::LengthUnit::Px,
        })
    };
    let halfway = |property| at(&expansion, 500.0, property)[0].clone();
    assert_eq!(halfway(P::BorderTopLeftRadius), px(15.0));
    assert_eq!(halfway(P::BorderTopLeftRadiusY), px(5.0));
    // A keyframe with one radius gives it to both directions.
    assert_eq!(halfway(P::BorderTopRightRadius), px(15.0));
    assert_eq!(halfway(P::BorderTopRightRadiusY), px(25.0));
}

#[test]
fn a_property_without_a_place_in_the_model_is_named() {
    let css =
        ".parent{animation:k 1s}@keyframes k{to{-webkit-box-pack:end;cursor:pointer;opacity:0}}";
    let notes = motion(css).notes;
    let kinds: Vec<_> = notes.iter().map(|note| note.kind.clone()).collect();
    assert_eq!(
        kinds,
        [MotionNoteKind::Unmodeled("-webkit-box-pack".into())]
    );
}

#[test]
fn a_text_that_changes_on_the_way_is_named() {
    let css = ".parent::before{content:\"a\";animation:k 1s}@keyframes k{to{content:\"b\"}}";
    let notes = motion(css).notes;
    let kinds: Vec<_> = notes.iter().map(|note| note.kind.clone()).collect();
    assert_eq!(kinds, [MotionNoteKind::Unmodeled("content".into())]);
}

mod named_timelines {
    use super::*;
    use sm::animation::{AnimationTimeline, ScrollAxis, TimelineRange};

    fn example(parent: &str, child: &str) -> MotionExpansion {
        motion(&format!(
            "@keyframes fade{{from{{opacity:0}}to{{opacity:1}}}}
             .parent{{overflow:auto;height:100px;{parent}}}
             .child{{height:300px;opacity:1;animation:fade 1s linear both;animation-timeline:--Read;{child}}}"
        ))
    }

    fn only(expansion: &MotionExpansion) -> &sm::animation::Animation {
        assert_eq!(expansion.notes, []);
        let [animation] = expansion.expanded.model.animations.as_slice() else {
            panic!("one animation expected")
        };
        animation
    }

    fn ids(expansion: &MotionExpansion) -> (String, String) {
        let parent = expansion.expanded.model.components[0].root.children()[0];
        let id = |node: &sm::Node| {
            let sm::Node::Element(el) = node else {
                panic!("element")
            };
            el.id.clone()
        };
        (id(parent), id(parent.children()[0]))
    }

    #[test]
    fn named_scroll_timeline_repeats_axes_and_samples_its_range() {
        let expansion = example(
            "scroll-timeline-name:none,--Read,--other;scroll-timeline-axis:x,y",
            "animation-range:20% 80%",
        );
        let anim = only(&expansion);
        assert_eq!(
            anim.timeline,
            Some(AnimationTimeline::Scroll {
                axis: ScrollAxis::Y,
                source: Some(ids(&expansion).0),
                range: Some(TimelineRange {
                    start: 0.2,
                    end: 0.8
                }),
            })
        );
        let moment = Moment {
            progress: BTreeMap::from([(anim.id.clone(), 0.5)]),
            ..Moment::default()
        };
        let sampled = sample(&expansion.expanded.model, &moment, |_| Places::new());
        assert_eq!(sampled.notes, []);
        let child = sampled.model.components[0].root.children()[0].children()[0];
        let sm::Node::Element(child) = child else {
            panic!("element")
        };
        assert!(
            child
                .style
                .iter()
                .rev()
                .find(|d| d.property == P::Opacity)
                .is_some_and(|d| matches!(&d.value,V::Number{value} if (*value-0.5).abs()<1e-6))
        );
    }

    #[test]
    fn closest_definition_wins_and_a_later_shorthand_resets_the_axis() {
        let view = example(
            "scroll-timeline:--Read y",
            "view-timeline-axis:x;view-timeline:--Read;view-timeline-inset:auto",
        );
        assert_eq!(
            only(&view).timeline,
            Some(AnimationTimeline::View {
                axis: ScrollAxis::Block,
                subject: Some(ids(&view).1),
                range: None,
            })
        );
        let scroll = example(
            "scroll-timeline:--Read x, --Read inline;view-timeline:--Read y",
            "",
        );
        assert_eq!(
            only(&scroll).timeline,
            Some(AnimationTimeline::Scroll {
                axis: ScrollAxis::Inline,
                source: Some(ids(&scroll).0),
                range: None,
            })
        );
        let important = example(
            "view-timeline-axis:y!important;view-timeline:--Read inline",
            "",
        );
        assert_eq!(
            only(&important).timeline,
            Some(AnimationTimeline::View {
                axis: ScrollAxis::Y,
                subject: Some(ids(&important).0),
                range: None,
            })
        );
    }

    #[test]
    fn missing_or_unsupported_bindings_never_use_the_clock_or_an_outer_definition() {
        for (parent, child) in [
            ("", ""),
            ("scroll-timeline:--read", ""),
            ("scroll-timeline:--Read", "timeline-scope:--Read"),
            (
                "scroll-timeline:--Read",
                "view-timeline-name:--Read;view-timeline-inset:10%",
            ),
            ("scroll-timeline:--Read;scroll-timeline-name:none", ""),
        ] {
            let expansion = example(parent, child);
            assert!(
                expansion.expanded.model.animations.is_empty(),
                "{parent} {child}"
            );
            assert!(
                expansion
                    .notes
                    .iter()
                    .any(|note| matches!(note.kind, MotionNoteKind::Open(_))),
                "{parent} {child}"
            );
        }
        let reset = example("scroll-timeline:--Read", "animation:fade 1s linear both");
        assert_eq!(only(&reset).timeline, None);
    }

    #[test]
    fn explicit_scope_can_bind_a_descendant_subject() {
        let expansion = motion(
            ".parent{timeline-scope:--Read;opacity:1;animation:fade 1s both;animation-timeline:--Read}
             .child{--id:--Read;view-timeline-name:var(--id);view-timeline-axis:inline}
             @keyframes fade{from{opacity:0}to{opacity:1}}"
        );
        assert_eq!(
            only(&expansion).timeline,
            Some(AnimationTimeline::View {
                axis: ScrollAxis::Inline,
                subject: Some(ids(&expansion).1),
                range: None,
            })
        );
    }

    // One 100px scrollport and a 300px subject. These offsets are playback
    // inputs, not measurements inferred by the converter from CSS dimensions.
    fn timeline_css(family: &str, phase: &str) -> String {
        let mut css = String::from(
            "@keyframes fade{from{opacity:0}to{opacity:1}}\
             .parent{width:200px;height:100px;overflow:auto;scrollbar-width:none}\
             .child{width:200px;height:300px;background-color:#1164ba}",
        );
        let target = if family == "scope" { "parent" } else { "child" };
        css.push_str(&format!(
            ".{target}{{opacity:0.2;animation:fade 1s linear both;animation-timeline:--Read;"
        ));
        css.push_str(match phase {
            "wrong" => "animation-range-start:0%;animation-range-end:50%}",
            "no-range" => "}",
            _ => "animation-range:25% 75%}",
        });
        if family == "scope" {
            css.push_str(".child{--name:--Read;view-timeline:var(--name) y}");
        }
        if phase != "omitted" {
            css.push_str(match family {
                "scroll" => ".parent{scroll-timeline:--Read y}",
                "view" => ".child{view-timeline-name:--Read;view-timeline-axis:y;view-timeline-inset:auto}",
                "scope" => ".parent{timeline-scope:--Read}",
                _ => panic!("unknown family"),
            });
        }
        css.push_str(match phase {
            "inset" => ".child{view-timeline-inset:10px}",
            "case" => ".parent{scroll-timeline-name:--read;scroll-timeline-axis:y}",
            "blocked" => ".parent{timeline-scope:--Other}",
            _ => "",
        });
        css
    }

    fn sampled_opacity(expansion: &MotionExpansion, family: &str, along: f64) -> f64 {
        let moment = Moment {
            progress: BTreeMap::from([(only(expansion).id.clone(), along)]),
            ..Moment::default()
        };
        let sampled = sample(&expansion.expanded.model, &moment, |_| Places::new());
        assert_eq!(sampled.notes, []);
        let parent = sampled.model.components[0].root.children()[0];
        let target = if family == "scope" {
            parent
        } else {
            parent.children()[0]
        };
        let sm::Node::Element(el) = target else {
            panic!("element")
        };
        let style = el
            .style
            .iter()
            .rev()
            .find(|d| d.property == P::Opacity)
            .expect("opacity");
        let V::Number { value } = &style.value else {
            panic!("numeric opacity")
        };
        *value
    }

    fn bound_samples(expansion: &MotionExpansion, family: &str, phase: &str) -> Vec<Value> {
        let (parent, child) = ids(expansion);
        let animation = only(expansion);
        let edges = match phase {
            "present" => (0.25, 0.75),
            "wrong" => (0., 0.5),
            "no-range" => (0., 1.),
            _ => panic!("not a bound timeline"),
        };
        let range = (phase != "no-range").then_some(TimelineRange {
            start: edges.0,
            end: edges.1,
        });
        let axis = ScrollAxis::Y;
        let expected = if family == "scroll" {
            AnimationTimeline::Scroll {
                source: Some(parent.clone()),
                axis,
                range,
            }
        } else {
            AnimationTimeline::View {
                subject: Some(child.clone()),
                axis,
                range,
            }
        };
        assert_eq!(animation.timeline.as_ref(), Some(&expected));
        assert_eq!(
            animation.target,
            if family == "scope" { parent } else { child }
        );
        let missing = sample(&expansion.expanded.model, &Moment::default(), |_| {
            Places::new()
        });
        assert!(missing.notes.iter().any(
            |note| matches!(note.kind, MotionNoteKind::Open(reason) if reason.contains("progress"))
        ));
        [0, 50, 100, 150, 200]
            .into_iter()
            .map(|offset| {
                let along = if family == "scroll" {
                    f64::from(offset) / 200.
                } else {
                    (f64::from(offset) + 100.) / 400.
                };
                let opacity = sampled_opacity(expansion, family, along);
                let expected = ((along - edges.0) / (edges.1 - edges.0)).clamp(0., 1.);
                assert!(
                    (opacity - expected).abs() < 1e-6,
                    "{family} {along} {opacity}"
                );
                json!({"offset":offset,"progress":along,"opacity":opacity})
            })
            .collect()
    }

    #[test]
    fn compiled_timeline_controls() {
        for (family, fallback) in [("scroll", "case"), ("view", "inset"), ("scope", "blocked")] {
            for phase in ["present", "wrong", "no-range", "omitted", fallback] {
                let css = timeline_css(family, phase);
                let expansion = motion(&css);
                let samples = if matches!(phase, "present" | "wrong" | "no-range") {
                    bound_samples(&expansion, family, phase)
                } else {
                    assert!(expansion.expanded.model.animations.is_empty(), "{css}");
                    let reason = if phase == "inset" {
                        "inset needs geometry"
                    } else {
                        "no matching named timeline"
                    };
                    assert!(
                        expansion.notes.iter().any(|note| matches!(note.kind, MotionNoteKind::Open(text) if text.contains(reason))),
                        "{css} {:?}", expansion.notes
                    );
                    Vec::new()
                };
                println!(
                    "timeline-input {}",
                    json!({
                        "family":family,"phase":phase,"css":css,"samples":samples,
                        "animations":expansion.expanded.model.animations,"notes":format!("{:?}",expansion.notes)
                    })
                );
            }
        }
    }

    // Keep the original omitted-driver cases intact. A later shorthand resets the
    // named timeline to the clock. Pausing makes its first and middle frames
    // independent of how long the reference renderer takes to settle.
    #[test]
    fn unbound_names_are_distinct_from_removed_and_reset_animations() {
        for family in ["scroll", "view", "scope"] {
            let original = timeline_css(family, "omitted");
            let (target, index) = if family == "scope" {
                ("parent", 0)
            } else {
                ("child", 1)
            };
            for (phase, rule) in [
                ("no-animation", "animation-name:none"),
                ("reset", "animation:fade 1s linear both paused"),
                ("midpoint", "animation:fade 1s linear -500ms both paused"),
                ("delay-none", "animation-delay:1s;animation-fill-mode:none"),
                (
                    "delay-backwards",
                    "animation-delay:1s;animation-fill-mode:backwards",
                ),
                ("delay-both", "animation-delay:1s;animation-fill-mode:both"),
                ("reverse", "animation-direction:reverse"),
            ] {
                let css = format!("{original}.{target}{{{rule}}}");
                let expansion = motion(&css);
                let animations = &expansion.expanded.model.animations;
                let expected = match phase {
                    "no-animation" => {
                        assert!(animations.is_empty());
                        assert!(expansion.notes.is_empty());
                        Some(0.2)
                    }
                    "reset" | "midpoint" => {
                        let animation = only(&expansion);
                        assert_eq!(animation.timeline, None);
                        assert!(animation.timing.paused);
                        let delay = (phase == "midpoint").then_some(-500.);
                        assert_eq!(animation.timing.delay_ms, delay);
                        Some(if phase == "midpoint" { 0.5 } else { 0. })
                    }
                    _ => {
                        assert!(animations.is_empty());
                        assert!(expansion.notes.iter().any(|note| matches!(
                            note.kind, MotionNoteKind::Open(reason) if reason.contains("no matching named timeline")
                        )), "{css} {:?}", expansion.notes);
                        None
                    }
                };
                // A missing binding has no Rust playback result. Do not equate
                // the static underlying declaration with a sampled animation.
                let opacity = expected.map(|wanted: f64| {
                    [0., 1500.].map(|ms| {
                        let values = at(&expansion, ms, P::Opacity);
                        let Some(V::Number { value }) = &values[index] else {
                            panic!("missing opacity for {css}")
                        };
                        assert!((*value - wanted).abs() < 1e-6, "{css} {value}");
                        *value
                    })
                });
                println!(
                    "timeline-control {}",
                    json!({
                        "family":family,"phase":phase,"css":css,"animations":animations,
                        "notes":format!("{:?}",expansion.notes),"opacity":opacity
                    })
                );
            }
        }
    }
}
