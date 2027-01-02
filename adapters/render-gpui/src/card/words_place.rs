//! Where a viewer writes over a card: beside what the page shows, when there is room for it.

use super::Card;
use dui_layout::{BoxNode, transform::map_point};

/// The top and the bottom of each thing that a page shows, in its own pixels.
pub(super) type Rows = Vec<(f64, f64)>;

/// The fewest lines of a notice with a reason: its title and the start of the reason.
const LEAST: usize = 2;

/// How many lines of a notice a card shows, and whether they stand at its bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WordsPlace {
    pub lines: usize,
    pub low: bool,
}

impl Card {
    /// The place for up to `lines` lines over the top or the bottom of the card. They go where
    /// they hide nothing, with fewer lines when only those fit there. When both places are free,
    /// `prefers_low` decides. It also does when none is, and then all lines stay. `height` is
    /// the shown part of the page. `room` gives what a number of lines takes at the top and at
    /// the bottom. All are in pixels of the page.
    pub fn words_place(
        &self,
        prefers_low: bool,
        height: f64,
        lines: usize,
        room: impl Fn(usize) -> (f64, f64),
    ) -> WordsPlace {
        let rows = self.rows.get_or_init(|| self.shown_rows());
        let free = |from: f64, to: f64| {
            from >= 0. && to <= height && !rows.iter().any(|(top, end)| *top < to && *end > from)
        };
        let mut places = (LEAST.min(lines)..=lines).rev().filter_map(|lines| {
            let (top, bottom) = room(lines);
            let low = match (free(0., top), free(height - bottom, height)) {
                (true, true) => prefers_low,
                (above, below) if above || below => below,
                _ => return None,
            };
            Some(WordsPlace { lines, low })
        });
        let usual = WordsPlace {
            lines,
            low: prefers_low,
        };
        places.next().unwrap_or(usual)
    }

    /// The texts of the page, and the boxes without others inside, such as a picture or a field.
    fn shown_rows(&self) -> Rows {
        let root = self.context.scrolled_root(&self.layout.tree.root);
        let mut rows = Rows::new();
        let mut boxes = vec![(&root, None)];
        while let Some((node, page)) = boxes.pop() {
            let page = node.transform.as_ref().map(|own| &own.page).or(page);
            let mut add = |x: f64, y: f64, width: f64, height: f64| {
                if width <= 0. || height <= 0. {
                    return;
                }
                let (left, top) = (node.x + x, node.y + y);
                let (right, bottom) = (left + width, top + height);
                let corners = [(left, top), (right, top), (right, bottom), (left, bottom)];
                let shown = corners.map(|(x, y)| page.map_or(Some((x, y)), |p| map_point(p, x, y)));
                let sides = shown.iter().flatten().map(|(_, y)| *y);
                let row = sides.fold((f64::MAX, f64::MIN), |(top, end), y| {
                    (top.min(y), end.max(y))
                });
                rows.extend((row.0 < row.1).then_some(row));
            };
            for line in &node.text_lines {
                if !line.text.trim().is_empty() {
                    add(line.x, line.y, line.width, line.height);
                }
            }
            if is_alone(node) {
                add(0., 0., node.width, node.height);
            }
            boxes.extend(node.children.iter().map(|child| (child, page)));
        }
        rows
    }
}

fn is_alone(node: &BoxNode) -> bool {
    node.children.is_empty() && node.text_lines.is_empty()
}

#[cfg(test)]
mod tests {
    use super::{Card, WordsPlace};
    use crate::{RenderEnv, viewer::live::LiveNotice};
    use gpui::{TextSystem, WindowTextSystem};
    use serde_json::{Value, json};
    use std::{borrow::Cow, rc::Rc, sync::Arc};

    fn place() -> Value {
        json!({"file": "index.html", "line": 1, "column": 1, "start": 0, "end": 1})
    }

    fn words(id: &str) -> Value {
        json!({"kind": "element", "id": id, "tag": "p", "location": place(), "style": [], "children": [
            {"kind": "text", "id": format!("{id}/text"), "location": place(),
                "parts": [{"kind": "literal", "value": "Two open orders"}]}]})
    }

    /// A box as high as `height` whose content stands at its end.
    fn at_the_end(height: f32, child: &Value) -> Value {
        let style = |property: &str, value: Value| {
            json!({"property": property, "value": value,
                "from": {"syntax": "inline", "text": "css", "location": place()}})
        };
        json!({"kind": "element", "id": "column", "tag": "div", "location": place(), "children": [child],
        "style": [style("paddingTop", json!({"kind": "length", "value": height - 40., "unit": "px"}))]})
    }

    fn card((width, height): (f32, f32), children: &[Value]) -> Card {
        let root = json!({"kind": "element", "id": "root", "tag": "main", "location": place(),
            "style": [], "children": children});
        let model = json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
            "files": [], "components": [
                {"id": "page", "name": "page", "location": place(), "root": root}]});
        crate::installed_fonts::WEB_TEST.set(true);
        let platform =
            gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans");
        let faces = crate::web_faces().map(Cow::Borrowed);
        gpui::PlatformTextSystem::add_fonts(&platform, faces.into()).expect("faces");
        let system = WindowTextSystem::new(Arc::new(TextSystem::new(Arc::new(platform))));
        let env = RenderEnv {
            width,
            height,
            ..RenderEnv::default()
        };
        Card::lay_out(&model, &env, None, Rc::new(system)).expect("a card")
    }

    /// A card of the map as the viewer draws it: the size of its page and the zoom.
    const CARDS: [((f32, f32), f64); 2] = [((390., 844.), 0.47), ((1440., 920.), 0.9)];
    /// The title with one line of a reason, and with eight.
    const NOTICES: [usize; 2] = [2, 9];

    fn place_on(card: &Card, prefers_low: bool, lines: usize, zoom: f64) -> WordsPlace {
        let room = |lines: usize| (18. * lines as f64 + 8.) / zoom;
        let height = f64::from(card.env.height);
        card.words_place(prefers_low, height, lines, |lines| {
            (room(lines), room(lines))
        })
    }

    #[test]
    fn a_notice_goes_where_it_hides_nothing() {
        for (size, zoom) in CARDS {
            let end = at_the_end(size.1, &words("end"));
            let start = words("start");
            for (children, low) in [
                (vec![start], Some(true)),
                (vec![end], Some(false)),
                (vec![], None),
            ] {
                let card = card(size, &children);
                for lines in NOTICES {
                    for prefers_low in [false, true] {
                        let low = low.unwrap_or(prefers_low);
                        assert_eq!(
                            place_on(&card, prefers_low, lines, zoom),
                            WordsPlace { lines, low },
                            "{size:?} {children:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_page_with_something_at_both_ends_keeps_the_usual_place() {
        for (size, zoom) in CARDS {
            let end = at_the_end(size.1 - 20., &words("end"));
            let card = card(size, &[words("start"), end]);
            for lines in NOTICES {
                for low in [false, true] {
                    let place = place_on(&card, low, lines, zoom);
                    assert_eq!(place, WordsPlace { lines, low }, "{size:?}");
                }
            }
        }
    }

    #[test]
    fn a_small_card_shows_as_many_lines_as_fit_beside_its_page() {
        let card = card((1440., 920.), &[words("start")]);
        // The card is 184 high, of which its text takes 4. All nine lines take 170.
        let place = place_on(&card, false, 9, 0.2);
        let nine = WordsPlace {
            lines: 9,
            low: true,
        };
        assert_eq!(place, nine);
        // It is 92 high here, so four lines fit, which take 80.
        let four = WordsPlace {
            lines: 4,
            low: true,
        };
        assert_eq!(place_on(&card, false, 9, 0.1), four);
    }

    /// Layouts can stand around the page of a route whose component nobody found.
    #[test]
    fn a_card_without_a_component_knows_why() {
        let gap = |subject: &str| {
            json!({"kind": "placeholder", "id": "gap", "location": place(),
                "reason": "the module is not there", "subject": subject})
        };
        let layout = |child: Value| {
            json!({"kind": "element", "id": "layout", "tag": "div", "location": place(),
                "style": [], "children": [words("menu"), child]})
        };
        let reason = |child| card(CARDS[0].0, &[child]).no_component;
        let why = Some("the module is not there".to_owned());
        assert_eq!(reason(gap("unresolved route")), why);
        assert_eq!(reason(layout(gap("unresolved route"))), why);
        assert_eq!(reason(layout(gap("a list"))), None, "one part of a page");
    }

    /// A file that was saved later does not make a page old that never had a picture.
    #[test]
    fn a_page_without_a_build_and_a_server_says_what_it_waits_for() {
        let gap = json!({"kind": "placeholder", "id": "gap", "location": place(),
            "reason": "Build it,\nor give a server", "subject": "No build and no server"});
        let waits = card(CARDS[0].0, &[gap]);
        let saved = || Some(LiveNotice::Unbuilt(vec!["a file was saved".to_owned()]));
        let needs = ["Build it,", "or give a server"].map(str::to_owned);
        // The empty page is no preview of anything, so this comes before "Saved preview".
        let preview = || Some(LiveNotice::Preview(Vec::new()));
        for said in [None, saved(), preview()] {
            let notice = LiveNotice::over(said, &waits, false);
            assert_eq!(notice, Some(LiveNotice::NoSource(needs.to_vec())));
        }
        // With a server the page comes, so only the server says what is wrong.
        assert_eq!(LiveNotice::over(None, &waits, true), None);
        assert_eq!(LiveNotice::over(saved(), &waits, true), saved());
        assert_eq!(LiveNotice::over(preview(), &waits, true), preview());
        let page = card(CARDS[0].0, &[words("start")]);
        assert_eq!(LiveNotice::over(None, &page, false), None);
    }
}
