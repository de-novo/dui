//! Tracks that add a percentage and a length. The expected sizes were measured in Chrome 161
//! with items of 20x10 where nothing else is said.
use super::*;
use sm::LengthUnit::{Percent, Px};
use sm::StyleProperty as P;

/// `calc(percent% + px)`.
fn sum(percent: f64, px: f64) -> sm::GridTrack {
    let part = |value, unit| sm::Length { value, unit };
    sm::GridTrack::Length(sm::LengthSum::of([part(percent, Percent), part(px, Px)]))
}

fn fixed(px: f64) -> sm::GridTrack {
    sm::GridTrack::Length(sm::LengthSum::px(px))
}

fn fr() -> sm::GridTrack {
    sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 })
}

fn minmax(min: sm::GridTrack, max: sm::GridTrack) -> sm::GridTrack {
    sm::GridTrack::MinMax(sm::MinMaxTrack {
        min: Box::new(min),
        max: Box::new(max),
    })
}

/// A grid with `style` and stretched items of these sizes.
fn grid(style: Vec<(P, sm::StyleValue)>, items: [(f64, f64); 2]) -> BoxTree {
    let items = items.iter().enumerate().map(|(at, (width, height))| {
        let mut content = element(&format!("c{at}"), "div", Vec::new());
        content.style = vec![
            declaration(P::Width, px(*width)),
            declaration(P::Height, px(*height)),
        ];
        let content = vec![sm::Node::Element(content)];
        sm::Node::Element(element(&format!("i{at}"), "div", content))
    });
    let mut grid = element("grid", "div", items.collect());
    grid.style = vec![declaration(P::Display, keyword("grid"))];
    let style = style.into_iter();
    grid.style
        .extend(style.map(|(name, value)| declaration(name, value)));
    layout_test_tree(element("root", "div", vec![sm::Node::Element(grid)]))
}

fn tracks(tracks: impl Into<Vec<sm::GridTrack>>) -> sm::StyleValue {
    sm::StyleValue::Tracks {
        tracks: tracks.into(),
    }
}

/// The width and height of the grid and of its two items.
fn sizes(tree: &BoxTree) -> [(f64, f64); 3] {
    ["grid", "i0", "i1"].map(|id| {
        let found = box_by_id(tree, id);
        assert_eq!(found.unresolved, Vec::<String>::new(), "{id}");
        (found.width, found.height)
    })
}

const SMALL: [(f64, f64); 2] = [(20.0, 10.0), (20.0, 10.0)];

#[test]
fn a_column_adds_its_length_to_the_share_of_the_grid() {
    let columns = |list: [sm::GridTrack; 2]| {
        let style = vec![
            (P::Width, px(200.0)),
            (P::GridTemplateColumns, tracks(list)),
        ];
        let [_, first, second] = sizes(&grid(style, SMALL));
        (first.0, second.0)
    };
    assert_eq!(columns([sum(50.0, -10.0), fr()]), (90.0, 110.0));
    assert_eq!(columns([sum(10.0, -50.0), fr()]), (0.0, 200.0));
    let (least, most) = (sum(20.0, 5.0), sum(20.0, 5.0));
    assert_eq!(columns([minmax(least, fr()), fixed(60.0)]), (140.0, 60.0));
    assert_eq!(
        columns([minmax(fixed(20.0), most), fixed(60.0)]),
        (45.0, 60.0)
    );
}

#[test]
fn a_grid_as_wide_as_its_content_keeps_that_width() {
    let style = vec![
        (P::Float, keyword("left")),
        (
            P::GridTemplateColumns,
            tracks([sum(50.0, 10.0), fixed(40.0)]),
        ),
    ];
    let [all, first, second] = sizes(&grid(style, [(60.0, 10.0), (20.0, 10.0)]));
    assert_eq!((all.0, first.0, second.0), (100.0, 60.0, 40.0));
}

#[test]
fn a_row_follows_the_height_of_the_grid_also_when_the_rows_made_it() {
    let rows = |mut style: Vec<_>, property, list: Vec<sm::GridTrack>, items| {
        style.extend([(P::Width, px(200.0)), (property, tracks(list))]);
        sizes(&grid(style, items)).map(|(_, height)| height)
    };
    let tall = [(20.0, 40.0), (20.0, 10.0)];
    let pair = || vec![sum(50.0, 10.0), fixed(30.0)];
    let height = |value| vec![(P::Height, px(value))];
    assert_eq!(
        rows(
            height(120.0),
            P::GridTemplateRows,
            vec![sum(50.0, -10.0), fr()],
            SMALL
        ),
        [120.0, 50.0, 70.0]
    );
    assert_eq!(
        rows(Vec::new(), P::GridTemplateRows, pair(), tall),
        [70.0, 45.0, 30.0]
    );
    let least = vec![(P::MinHeight, px(120.0))];
    assert_eq!(
        rows(least, P::GridTemplateRows, pair(), tall),
        [120.0, 70.0, 30.0]
    );
    assert_eq!(
        rows(height(100.0), P::GridAutoRows, vec![sum(20.0, 5.0)], SMALL),
        [100.0, 25.0, 25.0]
    );
}
