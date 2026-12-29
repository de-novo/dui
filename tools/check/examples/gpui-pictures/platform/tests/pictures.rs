//! Boxes and widths behind the texts, solid parts, heights, faint fills and the verdicts.
use super::{
    super::{
        extents::{Resized, extents_in, report_wider},
        heights::{Height, Heights, compare_heights},
        rules::{Found, LeftOut, Verdict, needs_mac, report_strict, report_total, strict_verdict},
        solids::{FaintFill, Square, faint_fill, largest_square, solid_difference},
        texts::Place,
        words::Line,
    },
    *,
};

const GREY: Color = [238, 238, 239];
const FIELD: [usize; 2] = [40, 20];

fn boxed(color: Color, x: usize, wide: usize) -> Block {
    ([x, 4], [wide, 12], color)
}
fn word(color: Color, x: usize, wide: usize) -> Block {
    ([x, 8], [wide, 4], color)
}
/// The edge and the width that two pictures of blocks on white differ in.
fn extents(ours: &[Block], theirs: &[Block], scale: usize) -> Result<(Vec<usize>, i32)> {
    let [ours, theirs] = [ours, theirs].map(|blocks| picture(FIELD, WHITE, blocks));
    let found = extents_in(&ours, &theirs, &frame(2, 2, 36, 16), scale)?;
    Ok((found.edge, found.wider))
}

#[test]
fn the_same_box_and_word_differ_in_nothing_also_a_few_pixels_off() -> Result<()> {
    let host = [boxed(GREY, 4, 32), word(BLACK, 12, 14)];
    assert_eq!(extents(&host, &host, 1)?, (vec![], 0));
    let off = [boxed(GREY, 4, 32), word(BLACK, 16, 14)];
    assert_eq!(extents(&off, &host, 1)?, (vec![], 0));
    Ok(())
}

#[test]
fn a_faint_box_that_ends_elsewhere_is_seen_but_not_by_the_pixel_next_to_its_edge() -> Result<()> {
    let host = [boxed(GREY, 4, 32), word(BLACK, 12, 14)];
    let found = |x| extents(&[boxed(GREY, x, 36 - x), word(BLACK, 12, 14)], &host, 1);
    assert!(found(5)?.0.is_empty());
    let edge = found(7)?.0;
    assert!(edge.len() > 30);
    assert!(edge.iter().all(|at| [4, 5, 6].contains(&(at % 40))));
    Ok(())
}

#[test]
fn a_box_of_another_color_is_seen_but_not_white_letters_elsewhere_on_a_box() -> Result<()> {
    let own = [boxed(BLUE, 4, 32), word(WHITE, 12, 14)];
    let host = [boxed(GREY, 4, 32), word(WHITE, 12, 14)];
    assert!(extents(&own, &host, 1)?.0.len() > 200);
    let elsewhere = [boxed(BLUE, 4, 32), word(WHITE, 16, 14)];
    assert!(extents(&elsewhere, &own, 1)?.0.is_empty());
    Ok(())
}

#[test]
fn a_word_is_wider_from_more_than_a_point_on_and_a_cut_one_has_no_width() -> Result<()> {
    for (own, host, scale, wider) in [
        (15, 14, 1, 0),
        (17, 14, 1, 3),
        (11, 14, 2, -3),
        (17, 14, 3, 0),
    ] {
        let found = extents(&[word(BLACK, 8, own)], &[word(BLACK, 8, host)], scale)?;
        assert_eq!(found.1, wider, "{own} {host} {scale}");
    }
    assert_eq!(
        extents(&[word(BLACK, 1, 38)], &[word(BLACK, 8, 14)], 1)?.1,
        0
    );
    let save = [Resized {
        text: "Save".into(),
        wider: -9,
    }];
    assert_eq!(
        report_wider(
            &[("button", "light", &save), ("switch", "light", &[])],
            "uikit"
        ),
        [
            "uikit button (light) \"Save\": -9 px wide",
            "1 texts of another width, whose pixels count"
        ]
    );
    Ok(())
}

#[test]
fn every_case_that_is_not_compared_is_named_with_its_reason() -> Result<()> {
    let one = json("{'scenes':{'light':{},'dark':{}}}")?;
    let both = ["light", "dark"];
    let mut left = LeftOut::default();
    left.check("button", &one, true, true, &both);
    left.check("form", &one, true, false, &both);
    left.check("form.plain", &one, true, false, &both);
    left.check("blocks", &one, false, true, &both);
    left.check("badge", &one, true, true, &[]);
    left.check("chip", &one, true, true, &["light"]);
    left.check("value", &obj! {}, true, true, &["light"]);
    assert_eq!(
        left.report("uikit"),
        [
            "uikit: 2 cases left out, no look draws the kind: form, form.plain",
            "uikit: 1 cases left out, not compared with this host: blocks",
            "uikit: 1 cases left out, no picture of the host: badge",
            "uikit: 1 cases left out, no picture of the host in dark: chip",
        ]
    );
    Ok(())
}

#[test]
fn only_a_text_in_san_francisco_needs_a_mac_outside_the_total() -> Result<()> {
    let one = json("{'parts':{'labels':[{'frame':{},'text':'9'}]}}")?;
    let bare = json("{'parts':{'labels':[]}}")?;
    assert!(needs_mac(true, &one, false));
    assert!(!needs_mac(true, &one, true));
    assert!(!needs_mac(true, &bare, false));
    assert!(!needs_mac(false, &one, false));
    let rows = [
        Verdict::Equal,
        Verdict::NeedsMac,
        Verdict::Near,
        Verdict::Equal,
    ];
    let total = "3 pictures: {\"equal\":2,\"near\":1}";
    assert_eq!(
        report_total(&rows),
        [
            "1 of 4 pictures need a Mac, because their texts are in San Francisco; they are not judged here",
            total
        ]
    );
    assert_eq!(
        report_total(&[Verdict::Equal, Verdict::Near, Verdict::Equal]),
        [total]
    );
    Ok(())
}

/// The side of the square pictures that the rules look at.
const SIDE: usize = 60;
type Part = ([usize; 2], [usize; 2]);

fn is_in(([x, y], [wide, high]): Part, column: usize, row: usize) -> bool {
    (x..x + wide).contains(&column) && (y..y + high).contains(&row)
}
/// The marks of a comparison in which these parts differ.
fn marked(parts: &[Part]) -> Vec<u8> {
    let is_marked = |at: usize| parts.iter().any(|part| is_in(*part, at % SIDE, at / SIDE));
    (0..SIDE * SIDE).map(|at| is_marked(at).into()).collect()
}
fn none(_: usize, _: usize) -> bool {
    false
}

#[test]
fn a_solid_part_is_a_square_that_no_other_rule_judges() {
    let corners = marked(&[([0, 0], [5, 9]), ([53, 53], [7, 7])]);
    assert_eq!(
        largest_square(&corners, SIDE),
        Some(Square {
            side: 7,
            x: 53,
            y: 53
        })
    );
    assert_eq!(largest_square(&marked(&[]), SIDE), None);
    // A long edge that stands a pixel further is none, and an icon is one.
    let edge = ([2, 10], [50, 1]);
    assert_eq!(solid_difference(&marked(&[edge]), SIDE, 1, none), 1.0);
    let icon = marked(&[edge, ([20, 30], [8, 10])]);
    assert_eq!(solid_difference(&icon, SIDE, 2, none), 4.0);
    let text = ([20, 30], [12, 12]);
    let is_text = |x, y| is_in(text, x, y);
    assert_eq!(solid_difference(&marked(&[text]), SIDE, 1, is_text), 0.0);
}

fn place(text: &str, frame: Frame) -> Place {
    Place {
        text: text.into(),
        frame,
        is_said: false,
    }
}
fn words(height: i32) -> Place {
    place("word word", frame(5, 10, 40, height))
}
fn line(y: i32, width: i32) -> Line {
    Line {
        node: "label".into(),
        text: "word".into(),
        frame: frame(6, y, width, 12),
    }
}
fn glyphs(y: usize, color: Color) -> Block {
    ([8, y + 2], [12, 8], color)
}
fn heights(place: Place, painted: &[Line], ours: &[Block], theirs: &[Block]) -> Heights {
    let [ours, theirs] = [ours, theirs].map(|blocks| picture([SIDE; 2], WHITE, blocks));
    compare_heights(&[place], painted, &ours, &theirs)
}
fn counts(found: &Heights) -> (usize, usize) {
    (found.other.len(), found.unchecked.len())
}

#[test]
fn a_text_of_another_number_of_lines_has_another_height() {
    let (first, second) = (glyphs(10, BLACK), glyphs(22, BLACK));
    let found = heights(
        words(12),
        &[line(10, 30), line(22, 30)],
        &[first, second],
        &[first],
    );
    assert_eq!(counts(&found), (1, 0));
    let Height { place, ours, host } = &found.other[0];
    assert_eq!((place, *ours, *host), (&words(12), 20, 8));
    let less = heights(words(24), &[line(10, 30)], &[first], &[first, second]);
    assert_eq!(less.other.len(), 1);
    let moved = heights(words(12), &[line(11, 30)], &[glyphs(11, BLACK)], &[first]);
    assert_eq!(counts(&moved), (0, 0));
    // An edge that is half as strong as the text is no line of it.
    let border = |color| ([0, 24], [60, 1], color);
    let field = place_of_field();
    let own = [first, border([126; 3])];
    assert_eq!(
        heights(field, &[line(10, 30)], &own, &[first, border([130; 3])])
            .other
            .len(),
        0
    );
    // A line that runs out of its box over a ground like its letters is still one line.
    let (box_, first, second) = (
        ([0, 5], [46, 34], BLACK),
        glyphs(10, WHITE),
        glyphs(22, WHITE),
    );
    let long = heights(
        words(24),
        &[line(10, 52)],
        &[box_, first],
        &[box_, first, second],
    );
    assert_eq!(long.other.len(), 1);
}
fn place_of_field() -> Place {
    place("word", frame(0, 5, 60, 22))
}

#[test]
fn a_text_whose_height_cannot_be_told_is_counted() {
    let text = glyphs(10, BLACK);
    assert_eq!(heights(words(12), &[], &[text], &[text]).unchecked.len(), 1);
    assert_eq!(
        heights(words(12), &[line(10, 30)], &[], &[text])
            .unchecked
            .len(),
        1
    );
}

static ALL_EQUAL: Heights = Heights {
    other: Vec::new(),
    unchecked: Vec::new(),
};

fn right() -> Found<'static> {
    Found {
        id: "field",
        scene: "light",
        solid: 0.0,
        heights: &ALL_EQUAL,
        lost: &[],
        faint_fill: None,
        open: &[],
    }
}

#[test]
fn the_rules_make_a_verdict_worse_and_never_better() {
    use Verdict::{Different, Equal, Limited, Near};
    let unknown = ["The look does not describe the variant sparkling".to_owned()];
    let unsized_ = [
        "The look does not describe the size medium",
        "The focus ring",
    ]
    .map(String::from);
    let other = Heights {
        other: vec![Height {
            place: words(12),
            ours: 20,
            host: 8,
        }],
        unchecked: Vec::new(),
    };
    let lost = [words(12)];
    let right = right();
    let rows = [
        (Equal, right, Equal),
        (Near, right, Near),
        (Different, right, Different),
        (
            Equal,
            Found {
                open: &unknown,
                ..right
            },
            Limited,
        ),
        (
            Near,
            Found {
                open: &unknown,
                ..right
            },
            Limited,
        ),
        (
            Different,
            Found {
                open: &unknown,
                ..right
            },
            Different,
        ),
        (
            Near,
            Found {
                solid: 4.0,
                ..right
            },
            Different,
        ),
        (
            Near,
            Found {
                solid: 3.5,
                ..right
            },
            Near,
        ),
        (
            Equal,
            Found {
                heights: &other,
                ..right
            },
            Different,
        ),
        (
            Near,
            Found {
                lost: &lost,
                ..right
            },
            Different,
        ),
        (
            Equal,
            Found {
                open: &unsized_,
                ..right
            },
            Equal,
        ),
    ];
    for (verdict, found, strict) in rows {
        assert_eq!(strict_verdict(verdict, &found), strict, "{found:?}");
    }
}

#[test]
fn a_fill_a_little_off_to_one_side_is_a_fault_from_ten_steps_on_and_near_at_best() {
    let filled = |color| picture([SIDE; 2], WHITE, &[([10, 10], [12, 10], color)]);
    let host = filled([200; 3]);
    let (off, slight) = (filled([200, 189, 200]), filled([192, 200, 200]));
    let fill = |over, is_fault| {
        Some(FaintFill {
            side: 5.0,
            x: 5.0,
            y: 5.0,
            over,
            is_fault,
        })
    };
    assert_eq!(faint_fill(&off, &host, 2, none), fill(9, true));
    assert_eq!(faint_fill(&slight, &host, 2, none), fill(6, false));
    assert_eq!(faint_fill(&filled([195, 200, 200]), &host, 2, none), None);
    assert_eq!(faint_fill(&off, &host, 3, none), None);
    assert_eq!(faint_fill(&off, &host, 2, |_, _| true), None);
    for (ours, verdict) in [(off, Verdict::Near), (slight, Verdict::Equal)] {
        let faint_fill = faint_fill(&ours, &host, 2, none);
        assert_eq!(
            strict_verdict(
                Verdict::Equal,
                &Found {
                    faint_fill,
                    ..right()
                }
            ),
            verdict
        );
    }
}

#[test]
fn the_report_names_what_the_rules_found_and_counts_it() {
    let row = Found {
        faint_fill: Some(FaintFill {
            side: 5.0,
            x: 1.0,
            y: 2.0,
            over: 9,
            is_fault: true,
        }),
        lost: &[place("Name", frame(5, 10, 40, 12))],
        open: &["The look does not describe the size mini".to_owned()],
        ..right()
    };
    assert_eq!(
        report_strict(&[row], "appkit"),
        [
            "appkit field (light) \"Name\": not found near its place",
            "appkit field (light) faint fill: a square of 5 pt at 1,2 is over 9 steps off",
            "1 texts not found near their places, 0 with another number of lines, 0 solid parts that differ",
            "1 faint fills, 0 more by few steps, which change no verdict",
            "1 pictures of a size that the look does not describe",
        ]
    );
}
