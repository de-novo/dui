//! Which parts of a media panel there is room for, and where they stand, from the left of the
//! element. The widths at which a part appears are measured in Chrome 161, one element for
//! each pixel of width.

/// The part that names a panel's kind and what the page takes out of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Panel {
    Video,
    /// `menu` is the button of further commands.
    Audio {
        menu: bool,
    },
}

/// Where the parts of a panel stand. A part without room is missing.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Places {
    /// The left edge of the triangle.
    pub play: Option<f32>,
    pub time: Option<(&'static str, f32)>,
    /// The ends of the track.
    pub track: Option<(f32, f32)>,
    /// The left edge of the loudspeaker.
    pub volume: Option<f32>,
    pub full_screen: Option<f32>,
    /// The middle of the three dots.
    pub more: Option<f32>,
}

/// From the middle of a button to the left edge of the loudspeaker in it.
const SPEAKER: f32 = 7.5;
/// Narrower panels keep this width and lose their left part.
const LEAST_AUDIO: f32 = 68.0;
const LEAST_VIDEO: f32 = 48.0;
const LENGTH: &str = "0:00 / 0:00";
const START: &str = "0:00";

/// `measure` gives the width of a time.
pub(super) fn places(panel: Panel, width: f32, measure: impl Fn(&str) -> f32) -> Places {
    match panel {
        Panel::Video => video(width),
        Panel::Audio { menu } => audio(width, menu, measure),
    }
}

fn track(from: f32, to: f32) -> Option<(f32, f32)> {
    let from = from.max(0.0);
    (to > from).then_some((from, to))
}

fn video(width: f32) -> Places {
    let shift = (width - LEAST_VIDEO).min(0.0);
    let whole = width - shift;
    let wide = |least: f32| width >= least;
    // The buttons stand at the end, 48 pixels each.
    let sound = if wide(197.0) { 120.0 } else { 72.0 };
    Places {
        play: wide(122.0).then_some(20.7),
        time: wide(245.0).then_some((START, 48.0)),
        track: track(shift + 16.0, shift + whole - 16.0),
        volume: wide(170.0).then_some(width - sound - SPEAKER),
        full_screen: wide(197.0).then_some(width - 78.0),
        more: Some(shift + (whole - 24.0).max(40.0)),
    }
}

fn audio(width: f32, menu: bool, measure: impl Fn(&str) -> f32) -> Places {
    let shift = (width - LEAST_AUDIO).min(0.0);
    let button = if menu { 32.0 } else { 0.0 };
    // Without the menu button there is as much more room for the others.
    let wide = |least: f32| width + 32.0 - button >= least;
    let play = wide(100.0);
    let time = [(211.0, LENGTH), (175.0, START)]
        .into_iter()
        .find(|(least, _)| wide(*least))
        .map(|(_, text)| (text, 47.0));
    let sound = if menu { 143.0 } else { 148.0 };
    let volume = wide(sound);
    let before = match (time, play) {
        (Some((text, x)), _) => x + measure(text),
        (None, true) => 42.0,
        (None, false) => 10.0,
    };
    // The track keeps a margin of 16 pixels at each end, also when it has no length.
    let after = before + 32.0;
    let end = 10.0 + button + if volume { 32.0 } else { 0.0 };
    let volume = volume.then(|| (width - 26.0 - button).max(after + 16.0) - SPEAKER);
    let more = after + 16.0 + if volume.is_some() { 32.0 } else { 0.0 };
    Places {
        play: play.then_some(22.75),
        time,
        track: track(shift + before + 16.0, width - end - 16.0),
        volume,
        full_screen: None,
        more: menu.then(|| shift + (width - shift - 26.0).max(more)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUDIO: Panel = Panel::Audio { menu: true };
    const NO_MENU: Panel = Panel::Audio { menu: false };

    fn at(panel: Panel, width: f32) -> Places {
        places(
            panel,
            width,
            |text| if text == LENGTH { 66.2 } else { 27.2 },
        )
    }

    #[test]
    fn an_audio_panel_gains_its_parts_with_its_width() {
        let shown = |width| {
            let places = at(AUDIO, width);
            let time = places.time.map_or("", |(text, _)| text);
            (places.play.is_some(), places.volume.is_some(), time)
        };
        assert_eq!(shown(99.0), (false, false, ""));
        assert_eq!(shown(100.0), (true, false, ""));
        assert_eq!(shown(142.0), (true, false, ""));
        assert_eq!(shown(143.0), (true, true, ""));
        assert_eq!(shown(175.0), (true, true, START));
        assert_eq!(shown(211.0), (true, true, LENGTH));
    }

    #[test]
    fn the_buttons_push_each_other_out_before_the_track_has_room() {
        let wide = at(AUDIO, 300.0);
        assert_eq!(
            (wide.volume, wide.more, wide.track.map(|track| track.1)),
            (Some(234.5), Some(274.0), Some(210.0))
        );
        let tight = at(AUDIO, 143.0);
        assert_eq!((tight.track, tight.more), (None, Some(122.0)));
        assert_eq!(at(AUDIO, 72.0).more, Some(58.0));
        assert_eq!(at(AUDIO, 40.0).more, Some(30.0));
        assert_eq!(at(AUDIO, 96.0).track, Some((26.0, 38.0)));
        assert_eq!(at(AUDIO, 100.0).track, None);
    }

    #[test]
    fn without_the_menu_the_other_parts_have_its_room() {
        let wide = at(NO_MENU, 300.0);
        assert_eq!((wide.volume, wide.more), (Some(266.5), None));
        assert_eq!(at(NO_MENU, 115.0).volume, None);
        assert_eq!(at(NO_MENU, 116.0).volume, Some(82.5));
        assert_eq!(at(NO_MENU, 143.0).time, Some((START, 47.0)));
        let narrow = at(NO_MENU, 60.0);
        assert_eq!((narrow.volume, narrow.track), (None, Some((18.0, 34.0))));
    }

    #[test]
    fn a_video_panel_gains_its_parts_with_its_width() {
        let shown = |width| {
            let places = at(Panel::Video, width);
            (places.play.is_some(), places.volume, places.time.is_some())
        };
        assert_eq!(shown(121.0), (false, None, false));
        assert_eq!(shown(122.0), (true, None, false));
        assert_eq!(shown(170.0), (true, Some(90.5), false));
        assert_eq!(shown(197.0), (true, Some(69.5), false));
        assert_eq!(shown(245.0), (true, Some(117.5), true));
        let narrow = at(Panel::Video, 44.0);
        assert_eq!(
            (narrow.more, narrow.track),
            (Some(36.0), Some((12.0, 28.0)))
        );
    }
}
