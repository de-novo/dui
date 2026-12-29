//! Whether the texts of a case are there, in their color, and where a host puts them.
use super::{
    super::texts::{Fault, Texts, compare_texts, text_frames, text_places},
    *,
};

const GREY: Color = [190; 3];
const SAVE: &str = "{'texts':{'label':'Save'},'parts':{'labels':[{'frame':{'x':6,'y':1,'width':20,'height':12}}]},'scenes':{}}";

fn word(color: Color, x: usize) -> Block {
    ([x, 8], [6, 4], color)
}
fn model(texts: &[&str]) -> Json {
    let text = |value: &&str| obj! { "kind" => "text", "parts" => [obj! { "value" => *value }] };
    obj! { "kind" => "element", "children" => texts.iter().map(text).collect::<Vec<_>>() }
}
fn drawn(ground: Color, blocks: &[Block]) -> Image {
    picture([40, 20], ground, blocks)
}
fn reasons(found: &Texts) -> Vec<&'static str> {
    let all = found.missing.iter().chain(&found.recolored);
    all.map(|Fault { why, .. }| why.text()).collect()
}
fn compared(ground: Color, ours: &[Block], theirs: &[Block]) -> Result<Vec<&'static str>> {
    let pictures = (&drawn(ground, ours), &drawn(ground, theirs));
    let found = compare_texts(&json(SAVE)?, &model(&["Save"]), pictures, (4.0, 1), 24)?;
    assert_eq!(found.unchecked, 0.0);
    Ok(reasons(&found))
}

#[test]
fn a_text_is_there_where_both_pictures_show_it_at_its_place() -> Result<()> {
    let host = [word(BLACK, 12)];
    let rows: [(&[Block], &[Block], &[&str]); 5] = [
        (&[word(BLACK, 13)], &host, &[]),
        (&[], &host, &["not drawn"]),
        (&host, &[], &["only in ours"]),
        (&[], &[], &[]),
        (&[word(BLACK, 33)], &host, &["not drawn"]),
    ];
    for (ours, theirs, why) in rows {
        assert_eq!(compared(WHITE, ours, theirs)?, why);
    }
    Ok(())
}

#[test]
fn a_text_in_another_color_is_not_equal_on_whatever_ground() -> Result<()> {
    let night = [20, 18, 24];
    let sharp = ([12, 8], [6, 4], [53; 3]);
    let flat = |color| ([12, 8], [6, 3], color);
    let another: &[&str] = &["another color"];
    let rows: [(Color, Block, Block, &[&str]); 9] = [
        (BLUE, word(GREY, 12), word(BLACK, 12), another),
        (WHITE, word(GREY, 12), word(BLACK, 12), another),
        // Its hue or its strength is another.
        (
            night,
            word([202, 196, 208], 12),
            word([208, 188, 255], 12),
            another,
        ),
        (night, word([230, 224, 233], 12), word(WHITE, 12), another),
        (night, word([240, 236, 245], 12), word(WHITE, 12), &[]),
        // The same ink spread over more pixels is the rasterizer's.
        (WHITE, ([12, 8], [8, 4], [103; 3]), sharp, &[]),
        // A text squeezed to a few rows of pixels has no color to compare.
        (WHITE, flat([143; 3]), flat([100; 3]), &[]),
        (WHITE, word([143; 3], 12), word([100; 3], 12), another),
        (WHITE, word(BLACK, 12), word(BLACK, 12), &[]),
    ];
    for (ground, ours, theirs, why) in rows {
        assert_eq!(compared(ground, &[ours], &[theirs])?, why, "{ours:?}");
    }
    let pictures = (
        &drawn(BLUE, &[word(GREY, 12)]),
        &drawn(BLUE, &[word(BLACK, 12)]),
    );
    let found = compare_texts(&json(SAVE)?, &model(&["Save"]), pictures, (4.0, 1), 24)?;
    assert_eq!((found.missing.len(), found.recolored.len()), (0, 1));
    Ok(())
}

#[test]
fn the_edge_of_what_stands_beside_a_text_is_not_its_color() -> Result<()> {
    let button = |x| ([x, 5], [1, 12], BLUE);
    // The last column belongs to the edge of the place, the one before it to its inside.
    for (own, host, [left, right], why) in [
        (BLACK, BLACK, [10, 9], &[][..]),
        (GREY, BLACK, [10, 9], &["another color"]),
        (GREY, GREY, [28, 29], &[]),
    ] {
        let (ours, theirs) = (
            [word(own, 12), button(left)],
            [word(host, 12), button(right)],
        );
        assert_eq!(compared(WHITE, &ours, &theirs)?, why);
    }
    Ok(())
}

/// Compares facts of a case with a model of these texts. The host draws the text; ours does
/// only where `is_drawn`.
fn of(facts: &str, texts: &[&str], is_drawn: bool, place: (f64, usize)) -> Result<Texts> {
    let host = [word(BLACK, 12)];
    let ours = drawn(WHITE, if is_drawn { &host } else { &[] });
    compare_texts(
        &json(facts)?,
        &model(texts),
        (&ours, &drawn(WHITE, &host)),
        place,
        24,
    )
}

#[test]
fn a_text_the_model_has_no_place_for_is_missing_at_any_depth_of_the_content() -> Result<()> {
    let facts = SAVE.replacen('{', "{'slots':{'actions':[{'slots':{'label':'Undo'}}]},", 1);
    let found = of(&facts, &["Save"], true, (4.0, 1))?;
    assert_eq!(reasons(&found), ["no place in the model"]);
    assert_eq!(found.missing[0].text.as_deref(), Some("Undo"));
    assert!(
        of(&facts, &["Save", "Undo"], true, (4.0, 1))?
            .missing
            .is_empty()
    );
    // The color that a picker shows is a value, not a text it writes.
    let picker = SAVE.replace("'Save'", "'Save','color':'#123456'");
    let found = of(&picker, &["Save"], true, (4.0, 1))?;
    assert_eq!((reasons(&found), found.unchecked), (vec![], 0.0));
    Ok(())
}

#[test]
fn a_text_is_looked_for_where_its_host_recorded_it() -> Result<()> {
    let without = of(
        "{'texts':{'label':'Save'},'scenes':{}}",
        &["Save"],
        true,
        (4.0, 1),
    )?;
    assert_eq!(without.unchecked, 1.0);
    // A mark that is tight around its ink takes its ground from around it.
    let mark = "{'texts':{'label':'Save'},'scenes':{'light':{'measured':{'words.label':{'x':8,'y':4,'width':6,'height':4}}}}}";
    assert_eq!(reasons(&of(mark, &["Save"], true, (4.0, 1))?), [""; 0]);
    assert_eq!(
        reasons(&of(mark, &["Save"], false, (4.0, 1))?),
        ["not drawn"]
    );
    let label = "{'x':6,'y':1,'width':20,'height':12}";
    let described = format!(
        "{{'texts':{{'label':'Save'}},'parts':{{'described':[{{'text':'Save','frame':{label}}},{{'text':'','frame':{label}}}]}},'scenes':{{}}}}"
    );
    let found = of(&described, &["Save"], false, (4.0, 1))?;
    let texts: Vec<_> = found
        .missing
        .iter()
        .map(|one| one.text.as_deref())
        .collect();
    assert_eq!(texts, [Some("Save")]);
    // The place follows the pixels that a picture has for a point.
    let halved = SAVE.replace(label, "{'x':3,'y':0.5,'width':10,'height':6}");
    assert_ne!(halved, SAVE);
    assert_eq!(
        reasons(&of(&halved, &["Save"], false, (2.0, 2))?),
        ["not drawn"]
    );
    Ok(())
}

#[test]
fn a_place_has_the_words_of_the_host_only_where_the_host_says_what_it_shows_there() -> Result<()> {
    let marks = |label: &str, value: &str| {
        let mark = |name: &str, distance: &str| {
            format!("'words.{name}':{{'x':0,'y':0,'width':20,'height':10{distance}}}")
        };
        let (label, value) = (
            mark("label", label),
            value.split_once('|').unwrap_or_default(),
        );
        format!(
            "'scenes':{{'light':{{'measured':{{{label},{}}}}}}}",
            mark(value.0, value.1)
        )
    };
    let speed = "'slots':{'label':'Speed','value-label':'40'}";
    let at = |distance: &str| format!(",'distance':{distance}");
    let rows: [(String, &[(&str, bool)]); 8] = [
        (
            "'parts':{'labels':[{'text':'One','frame':F}]}".into(),
            &[("One", true)],
        ),
        // The only text in the only place, but not two texts in some order.
        (
            "'content':['One'],'parts':{'labels':[{'frame':F}]}".into(),
            &[("One", true)],
        ),
        (
            "'content':['One','Two'],'parts':{'labels':[{'frame':F},{'frame':F}]}".into(),
            &[("One", false), ("Two", false)],
        ),
        // What a screen reader says, and the ink of a mark.
        (
            "'parts':{'labels':[],'described':[{'text':'Sunday, June 1','frame':F}]}".into(),
            &[("Sunday, June 1", false)],
        ),
        (
            "'parts':{},'scenes':{'light':{'measured':{'words.label':F}}}".into(),
            &[("words.label", false)],
        ),
        // A mark on the ink of a slot shows the text that the slot was given.
        (
            format!(
                "{speed},{}",
                marks(&at("0.7"), &format!("value|{}", at("0")))
            ),
            &[("Speed", true), ("40", true)],
        ),
        // Two texts in one slot, and a mark that no slot has the name of.
        (
            format!(
                "'slots':{{'label':['One','Two']}},{}",
                marks(&at("0"), &format!("badge.3|{}", at("0")))
            ),
            &[("words.label", false), ("words.badge.3", false)],
        ),
        // Other ink than that of the word, and a mark for which the host looked for no word.
        (
            format!("{speed},{}", marks(&at("1.4"), "value|")),
            &[("words.label", false), ("words.value", false)],
        ),
    ];
    for (facts, expected) in rows {
        let facts = facts.replace('F', "{'x':0,'y':0,'width':20,'height':10}");
        let places = text_places(&json(&format!("{{{facts}}}"))?, 0.0, 1);
        let found: Vec<_> = places
            .iter()
            .map(|one| (one.text.as_str(), one.is_said))
            .collect();
        assert_eq!(found, expected, "{facts}");
    }
    Ok(())
}

#[test]
fn a_control_without_a_text_and_a_line_without_words_have_no_place() -> Result<()> {
    let label = "{'x':6,'y':1,'width':20,'height':12}";
    let cell = format!("'cell':{{'titleRect':{label}}},'scenes':{{}}");
    let icon = "'given':{'slots':{'icon':[{'block':{'color':'#008080'}}]}}";
    for facts in [format!("{{{cell}}}"), format!("{{{cell},{icon}}}")] {
        let facts = json(&facts)?;
        assert!(text_places(&facts, 4.0, 1).is_empty());
        assert!(text_frames(&facts, 4.0, 1).is_empty());
    }
    let titled = json(&format!("{{{cell},'texts':{{'string':'Text'}}}}"))?;
    assert_eq!(text_places(&titled, 4.0, 1).len(), 1);
    for (line, count) in [
        ("{'x':0,'y':0,'width':40,'height':14}".to_owned(), 0),
        (format!("{{'text':'Alpha','frame':{label}}}"), 1),
    ] {
        let facts = json(&format!(
            "{{'parts':{{'labels':[],'lines':[{line}]}},'scenes':{{}},'texts':{{'string':'Alpha Beta'}}}}"
        ))?;
        assert_eq!(text_frames(&facts, 4.0, 1).len(), count, "{line}");
    }
    Ok(())
}
