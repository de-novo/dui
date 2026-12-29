//! One picture of dui against the host's: what differs, what is excused, and what it counts as.
use super::{
    Result,
    extents::{Extents, Resized, extents_in},
    heights::{Heights, compare_heights},
    json::{Json, obj, read},
    pixels::{Frame, color_at, spread},
    rules::{Found, Verdict, needs_mac, rgb, strict_verdict},
    run::{Job, Run},
    shifts::{Moved, is_another_text, is_lost, shift_of},
    solids::{FaintFill, faint_fill, solid_difference},
    texts::{Fault, Place, Texts, compare_texts, text_frames, text_places},
    words::{Line, compare_words, ways_to_write},
};
use crate::image::{self, Image, window_end};
use std::collections::HashSet;

/// What the comparison of one picture found.
#[derive(Debug, Default)]
pub struct Comparison {
    /// The pixels that differ outside of the texts, in the texts, and past the window's end.
    pub pixels: usize,
    pub text: usize,
    pub skipped: usize,
    pub texts: Texts,
    /// The places where dui writes another text, and those where it writes none.
    pub wrong: Vec<Json>,
    pub unread: Vec<Json>,
    pub heights: Heights,
    pub solid: f64,
    pub lost: Vec<Place>,
    pub faint_fill: Option<FaintFill>,
    pub moved: Vec<Moved>,
    pub resized: Vec<Resized>,
    /// The faint colors that were checked, and the names of those that our picture lacks.
    pub checked: usize,
    pub faint_missing: Vec<String>,
    pub unrenderable: Vec<Json>,
}

pub struct Row {
    pub id: String,
    pub scene: &'static str,
    pub kind: Json,
    pub verdict: Verdict,
    /// What was found, or why dui drew no picture.
    pub found: std::result::Result<Comparison, Json>,
    pub open: Vec<String>,
    pub capture_limit: Json,
    pub gap: Json,
}

fn named(text: &str, frame: &Frame) -> Json {
    obj! { "text" => text, "frame" => frame.json() }
}

impl Comparison {
    fn json(&self) -> Json {
        let fault = |one: &Fault| {
            obj! {
                "text" => one.text.as_deref(), "frame" => one.frame.as_ref().map(Frame::json),
                "why" => one.why.text(),
            }
        };
        let faults = |list: &[Fault]| list.iter().map(fault).collect::<Vec<_>>();
        let place = |one: &Place| named(&one.text, &one.frame);
        let places = |list: &[Place]| list.iter().map(place).collect::<Vec<_>>();
        let others = self.heights.other.iter().map(|one| {
            place(&one.place)
                .with("ours", one.ours)
                .with("host", one.host)
        });
        let moved = self.moved.iter().map(|one| {
            obj! { "text" => one.text.as_str(), "dx" => one.dx, "dy" => one.dy }
        });
        let resized = self.resized.iter().map(|one| {
            obj! { "text" => one.text.as_str(), "wider" => one.wider }
        });
        obj! {
            "pixels" => self.pixels, "text" => self.text, "skipped" => self.skipped,
            "texts" => obj! {
                "missing" => faults(&self.texts.missing),
                "recolored" => faults(&self.texts.recolored),
                "unchecked" => self.texts.unchecked,
            },
            "words" => obj! { "wrong" => self.wrong.clone(), "unread" => self.unread.clone() },
            "heights" => obj! {
                "other" => others.collect::<Vec<_>>(),
                "unchecked" => places(&self.heights.unchecked),
            },
            "solid" => self.solid, "lost" => places(&self.lost),
            "faintFill" => self.faint_fill.map(|fill| fill.json()),
            "moved" => moved.collect::<Vec<_>>(), "resized" => resized.collect::<Vec<_>>(),
            "faint" => obj! {
                "checked" => self.checked, "missing" => self.faint_missing.clone(),
            },
            "unrenderable" => self.unrenderable.clone(),
        }
    }
}

impl Row {
    pub fn json(&self) -> Json {
        let mut row = obj! {
            "id" => self.id.as_str(), "scene" => self.scene, "kind" => &self.kind,
            "verdict" => self.verdict.name(),
        };
        row.extend(&match &self.found {
            Ok(found) => found.json(),
            Err(error) => obj! { "pixels" => -1, "text" => 0, "error" => error },
        });
        row.set("open", self.open.clone());
        row.set("captureLimit", &self.capture_limit);
        row.set("gap", &self.gap);
        row
    }

    /// The pixels that differ, or -1 for a picture that dui did not draw.
    pub fn pixels(&self) -> i64 {
        self.found.as_ref().map_or(-1, |found| found.pixels as i64)
    }
}

/// The part of a picture the host's picture shows: its top left corner.
fn cropped(picture: Image, width: usize, height: usize) -> Result<Image> {
    if picture.width == width && picture.height == height {
        return Ok(picture);
    }
    if picture.width < width || picture.height < height {
        return Err(format!(
            "dui drew {}x{}, less than the {width}x{height} of the host",
            picture.width, picture.height
        )
        .into());
    }
    let channels = picture.channels;
    let rows = picture.pixels.chunks(picture.width * channels).take(height);
    let pixels = rows.flat_map(|row| row[..width * channels].iter().copied());
    Ok(Image {
        width,
        height,
        channels,
        pixels: pixels.collect(),
    })
}

/// The rect where the toolkit draws a text, one pixel wider on each side. One that is tight
/// around the ink of a text leaves out its faintest pixels, so it gets a point.
struct TextRect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    extents: Extents,
}

impl TextRect {
    fn holds(&self, x: usize, y: usize) -> bool {
        let (x, y) = (x as f64, y as f64);
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// The marks of a comparison. A case that is there for the pixels an edge covers is compared
/// pixel for pixel, and one may ask for a smaller difference of color than the run, for
/// something faint.
pub fn marks_of(one: &Json, ours: &Image, theirs: &Image, color: u8) -> Result<Vec<u8>> {
    let limit = one["limit"].num().map_or(color, |limit| limit as u8);
    if one["exact"].truthy() {
        image::exact_marks(ours, theirs, limit)
    } else {
        image::marks(ours, theirs, limit)
    }
}

impl Run<'_> {
    fn text_rects(&self, one: &Json, ours: &Image, theirs: &Image) -> Result<Vec<TextRect>> {
        let has_texts = ["texts", "content", "slots", "given"];
        if !has_texts.iter().any(|name| one[*name].truthy()) {
            return Ok(Vec::new());
        }
        let frames = text_frames(one, self.margin_of(one), self.scale).into_iter();
        frames
            .map(|frame| {
                let more = if frame.tight { self.scale as f64 } else { 1.0 };
                let (left, top) = (frame.x.floor() - more, frame.y.floor() - more);
                Ok(TextRect {
                    left,
                    top,
                    right: (left + frame.width).ceil() + 2.0 * more,
                    bottom: (top + frame.height).ceil() + 2.0 * more,
                    extents: extents_in(ours, theirs, &frame, self.scale)?,
                })
            })
            .collect()
    }

    /// The faint colors of one case and scene that our picture lacks, of those checked: every
    /// color the host measured at a point and that differs from the window by less than the
    /// limit. A point where the host's own picture does not show it is not checked.
    fn faint_edges(&self, job: &Job, ours: &Image, theirs: &Image) -> Result<(usize, Vec<String>)> {
        let measured = &job.one["scenes"][job.scene]["measured"];
        let window = self.window_of(&job.one, job.scene.starts_with("dark"));
        let window = rgb(window.str().ok_or("a window without a color")?)?;
        let (mut checked, mut missing) = (0, Vec::new());
        for (name, point) in job.one["points"].entries() {
            let Some(value) = measured[name.as_str()]
                .str()
                .filter(|value| value.len() == 7)
            else {
                continue;
            };
            let value = rgb(value)?;
            if spread(value, window) >= i32::from(self.options.color) {
                continue;
            }
            let at = |side: &str| {
                let place = self.margin_of(&job.one) + point[side].number();
                (place * self.scale as f64).floor()
            };
            let (x, y) = (at("x"), at("y"));
            let is_shown = |picture: &Image| {
                let is_inside = x >= 0.0 && y >= 0.0;
                let is_inside = is_inside && x < picture.width as f64 && y < picture.height as f64;
                is_inside && spread(color_at(picture, x as usize, y as usize), value) <= 3
            };
            if !is_shown(theirs) {
                continue;
            }
            checked += 1;
            if !is_shown(ours) {
                missing.push(name.clone());
            }
        }
        Ok((checked, missing))
    }

    /// The texts of a case at whose places dui shows another word than the host, and those where
    /// it shows none. The words that the host records decide, and the shapes of the glyphs where
    /// it records none.
    fn other_words(
        &self,
        root: &Json,
        places: &[Place],
        painted: &[Line],
        (ours, theirs): (&Image, &Image),
    ) -> Result<(Vec<Json>, Vec<Json>)> {
        let ways = ways_to_write(root);
        let (told, guessed): (Vec<&Place>, Vec<&Place>) =
            places.iter().partition(|place| place.is_said);
        let said = compare_words(&told, painted, &ways)?;
        // The other places have the texts of the app in their order, which the shapes confirm.
        let strange = compare_words(&guessed, painted, &ways)?;
        let is_given = |place: &Place| {
            let mut unsure = said.unread.iter().chain(&strange.unread).copied();
            let mut wrong = strange.wrong.iter().map(|one| one.place);
            !unsure.any(|one| std::ptr::eq(one, place))
                && !wrong.any(|one| std::ptr::eq(one, place))
        };
        let mut wrong: Vec<Json> = Vec::new();
        for one in &said.wrong {
            let text = one.place.text.as_str();
            let frame = one.place.frame.json();
            wrong.push(obj! { "text" => text, "ours" => one.ours.as_str(), "frame" => frame });
        }
        if self.host.has_same_faces {
            for place in guessed.iter().chain(&said.unread) {
                let is_given = is_given(place);
                if is_another_text(ours, theirs, &place.frame, self.scale, is_given) {
                    wrong.push(named(&place.text, &place.frame));
                }
            }
        }
        let unread = said
            .unread
            .iter()
            .map(|place| named(&place.text, &place.frame).with("isSaid", place.is_said));
        Ok((wrong, unread.collect()))
    }

    fn compared(&self, job: &Job, root: &Json, report: &Json) -> Result<Comparison> {
        let one = &job.one;
        let theirs = image::read(&job.host)?;
        let ours = cropped(image::read(&job.dui)?, job.width, job.height)?;
        let mut mark = marks_of(one, &ours, &theirs, self.options.color)?;
        // The pixels of a text do not count, but for those that no rasterizer makes.
        let rects = self.text_rects(one, &ours, &theirs)?;
        let edges: HashSet<usize> = rects
            .iter()
            .flat_map(|rect| rect.extents.edge.iter().copied())
            .collect();
        for at in &edges {
            mark[*at] = 1;
        }
        let excused: Vec<&TextRect> = rects.iter().filter(|one| one.extents.wider == 0).collect();
        let is_text = |x: usize, y: usize| {
            !edges.contains(&(y * ours.width + x)) && excused.iter().any(|rect| rect.holds(x, y))
        };
        let frame = &one["geometry"]["frame"];
        let (width, height) = (frame["width"].number(), frame["height"].number());
        let past_window = window_end(&theirs, width, height, self.scale as f64)?;
        let mut found = Comparison::default();
        for at in (0..mark.len()).filter(|at| mark[*at] != 0) {
            let (x, y) = (at % ours.width, at / ours.width);
            if past_window(x, y) {
                found.skipped += 1;
            } else if is_text(x, y) {
                found.text += 1;
            } else {
                found.pixels += 1;
            }
        }
        (found.checked, found.faint_missing) = self.faint_edges(job, &ours, &theirs)?;
        let place = (self.margin_of(one), self.scale);
        let limit = i32::from(self.options.color);
        found.texts = compare_texts(one, root, (&ours, &theirs), place, limit)?;
        let places = text_places(one, place.0, place.1);
        let scale = self.scale as f64;
        let painted: Vec<Line> = report["texts"]
            .items()
            .iter()
            .map(|line| {
                let frame = Frame::of(line);
                Line {
                    node: line["node"].shown(),
                    text: line["text"].shown(),
                    frame: Frame {
                        x: frame.x * scale,
                        y: frame.y * scale,
                        width: frame.width * scale,
                        height: frame.height * scale,
                        ..Frame::default()
                    },
                }
            })
            .collect();
        (found.wrong, found.unread) =
            self.other_words(root, &places, &painted, (&ours, &theirs))?;
        found.heights = compare_heights(&places, &painted, &ours, &theirs);
        let is_left_out = |x: usize, y: usize| past_window(x, y) || is_text(x, y);
        found.solid = solid_difference(&mark, ours.width, self.scale, is_left_out);
        found.faint_fill = faint_fill(&ours, &theirs, self.scale, is_left_out);
        for place in &places {
            if is_lost(&ours, &theirs, &place.frame, self.scale) {
                found.lost.push(place.clone());
            }
            if let Some((dx, dy)) = shift_of(&ours, &theirs, &place.frame, self.scale) {
                let text = place.text.clone();
                found.moved.push(Moved { text, dx, dy });
            }
        }
        // The places begin with the frames of the rects.
        for (rect, place) in rects.iter().zip(&places) {
            if rect.extents.wider != 0 {
                let (text, wider) = (place.text.clone(), rect.extents.wider);
                found.resized.push(Resized { text, wider });
            }
        }
        let issues = report["unrenderable"].items().iter();
        found.unrenderable = issues.map(|issue| (&issue["property"]).into()).collect();
        Ok(found)
    }

    /// What the comparison of one case says. A text that is missing or has another color decides
    /// before the pixels around it do.
    fn verdict_of(&self, job: &Job, found: Option<&Comparison>, open: &[String]) -> Verdict {
        let is_mac = cfg!(target_os = "macos");
        if needs_mac(self.host.is_in_san_francisco(&job.one), &job.one, is_mac) {
            return Verdict::NeedsMac;
        }
        if job.one["captureLimit"].truthy() {
            return Verdict::Limited;
        }
        let Some(found) = found else {
            return Verdict::Error;
        };
        if !found.texts.missing.is_empty() {
            return Verdict::TextMissing;
        }
        if !found.wrong.is_empty() {
            return Verdict::TextWrong;
        }
        if !found.texts.recolored.is_empty() {
            return Verdict::TextColor;
        }
        let frame = &job.one["geometry"]["frame"];
        let near = self.options.near / 100.0;
        let scale = (self.scale * self.scale) as f64;
        let most = near * frame["width"].number() * frame["height"].number() * scale;
        let verdict = if found.pixels as i64 <= self.options.pixels {
            Verdict::Equal
        } else if found.pixels as f64 <= most {
            Verdict::Near
        } else {
            Verdict::Different
        };
        strict_verdict(verdict, &found.rules(&job.id, job.scene, open))
    }

    pub fn compare(&self, job: &Job) -> Result<Row> {
        let model = read(&job.expanded)?;
        let root = &model["components"][0]["root"];
        let shown = &root["children"][0];
        let open = shown["control"].or(&shown["children"][0]["control"])["open"].items();
        let open: Vec<String> = open.iter().map(Json::shown).collect();
        let report = read(&job.report())?;
        let found = if report["error"].truthy() {
            Err(report["error"].clone())
        } else {
            let found = self.compared(job, root, &report);
            Ok(found.map_err(|error| format!("{} ({}): {error}", job.id, job.scene))?)
        };
        Ok(Row {
            id: job.id.clone(),
            scene: job.scene,
            kind: job.one["kind"].clone(),
            verdict: self.verdict_of(job, found.as_ref().ok(), &open),
            found,
            open,
            capture_limit: job.one["captureLimit"].clone(),
            gap: job.one["gap"].clone(),
        })
    }
}

impl Comparison {
    /// What the rules that make a verdict worse look at.
    pub fn rules<'a>(&'a self, id: &'a str, scene: &'a str, open: &'a [String]) -> Found<'a> {
        Found {
            id,
            scene,
            solid: self.solid,
            heights: &self.heights,
            lost: &self.lost,
            faint_fill: self.faint_fill,
            open,
        }
    }
}
