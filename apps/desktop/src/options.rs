//! The command line of the desktop viewer.

use crate::{i18n::UiLang, store};
use std::{iter::Peekable, path::PathBuf, str::FromStr};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewMode {
    Overview,
    Detail,
    Diff,
}

impl ViewMode {
    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "detail" => Self::Detail,
            "diff" => Self::Diff,
            _ => Self::Overview,
        }
    }
}

pub struct LaunchOptions {
    pub dui_home: PathBuf,
    pub project: Option<String>,
    pub run_id: Option<String>,
    pub screen_path: Option<String>,
    pub view: ViewMode,
    pub canvas_diff: bool,
    pub capture_evidence: bool,
    /// Open the detail view at the 1:1 model-card preview (`--full-1x`).
    pub full_1x: bool,
    /// Start on this cell width (`--card-width`) when the run captured it, or at any width
    /// when the run has no captured widths (model cards lay out at any viewport).
    pub card_width: Option<u32>,
    pub dark: bool,
    pub lang: UiLang,
    pub viewport_width: u32,
    pub viewport_height: u32,
    /// Draw this list of models instead of opening a window (`--draw-cards`).
    pub draw_cards: Option<PathBuf>,
    /// Open the verified models of a local replay archive.
    pub replay_view: Option<PathBuf>,
    /// Draw the window offscreen into this PNG (`--snapshot-out`).
    pub snapshot_out: Option<PathBuf>,
    /// How many pictures of the followed screen to draw into PNGs (`--snapshot-pictures`).
    pub snapshot_pictures: usize,
    /// The port of the `dui` that follows the developer's server for this window (`--live`).
    pub live: Option<u16>,
}

impl Default for LaunchOptions {
    fn default() -> Self {
        Self {
            dui_home: store::default_dui_home(),
            project: None,
            run_id: None,
            screen_path: None,
            view: ViewMode::Overview,
            canvas_diff: false,
            capture_evidence: false,
            full_1x: false,
            card_width: None,
            dark: true,
            lang: UiLang::En,
            viewport_width: 1440,
            viewport_height: 900,
            draw_cards: None,
            replay_view: None,
            snapshot_out: None,
            snapshot_pictures: 1,
            live: None,
        }
    }
}

/// Keep `slot` when the command line ends before the value.
fn set<T>(slot: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *slot = value;
    }
}

/// The next argument as a number. Anything else stays for the next flag.
fn number<T: FromStr>(args: &mut Peekable<impl Iterator<Item = String>>) -> Option<T> {
    let value = args.peek()?.parse().ok()?;
    args.next();
    Some(value)
}

/// The port of an address as `dui desktop --server` gives it.
fn live_port(address: &str) -> Option<u16> {
    address.strip_prefix("http://127.0.0.1:")?.parse().ok()
}

impl LaunchOptions {
    /// Read the arguments after the program name. Unknown ones are skipped.
    pub fn parse(args: impl Iterator<Item = String>) -> Self {
        let mut opts = Self::default();
        let mut args = args.peekable();
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--home" => set(&mut opts.dui_home, args.next().map(PathBuf::from)),
                "--project" => set(&mut opts.project, args.next().map(Some)),
                "--run" => set(&mut opts.run_id, args.next().map(Some)),
                "--screen" => set(&mut opts.screen_path, args.next().map(Some)),
                "--view" => set(&mut opts.view, args.next().map(|v| ViewMode::parse(&v))),
                "--canvas-diff" => opts.canvas_diff = true,
                "--capture-evidence" => opts.capture_evidence = true,
                "--full-1x" => opts.full_1x = true,
                "--card-width" => set(&mut opts.card_width, number(&mut args).map(Some)),
                "--theme" => {
                    let light = args.next().map(|v| v.eq_ignore_ascii_case("light"));
                    set(&mut opts.dark, light.map(|light| !light));
                }
                "--lang" => set(&mut opts.lang, args.next().map(|v| UiLang::parse(&v))),
                "--replay-view" => set(&mut opts.replay_view, args.next().map(|v| Some(v.into()))),
                "--draw-cards" => set(&mut opts.draw_cards, args.next().map(|v| Some(v.into()))),
                "--snapshot-out" => {
                    set(&mut opts.snapshot_out, args.next().map(|v| Some(v.into())));
                }
                "--snapshot-pictures" => set(&mut opts.snapshot_pictures, number(&mut args)),
                "--live" => {
                    let address = args.next();
                    opts.live = address.as_deref().and_then(live_port);
                }
                "--width" => set(&mut opts.viewport_width, number(&mut args)),
                "--height" => set(&mut opts.viewport_height, number(&mut args)),
                _ => {}
            }
        }
        opts
    }
}

#[cfg(test)]
mod tests {
    use super::{LaunchOptions, ViewMode};

    fn parse(line: &str) -> LaunchOptions {
        LaunchOptions::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn reads_values_and_switches() {
        let opts = parse("--view detail --full-1x --theme LIGHT --width 390 --run r1 --what");
        assert_eq!(opts.view, ViewMode::Detail);
        assert!(opts.full_1x && !opts.dark);
        assert_eq!((opts.viewport_width, opts.viewport_height), (390, 900));
        assert_eq!(opts.run_id.as_deref(), Some("r1"));
    }

    #[test]
    fn replay_uses_the_supplied_archive_and_window_dimensions() {
        let opts = parse("--replay-view views/first --width 390 --height 844");
        assert_eq!(
            opts.replay_view.as_deref(),
            Some(std::path::Path::new("views/first"))
        );
        assert_eq!((opts.viewport_width, opts.viewport_height), (390, 844));
        assert_eq!(opts.live, None);
    }

    #[test]
    fn follows_only_this_computer() {
        assert_eq!(parse("--live http://127.0.0.1:4100").live, Some(4100));
        assert_eq!(parse("--live http://example.com:4100").live, None);
    }

    #[test]
    fn a_missing_or_wrong_number_keeps_the_default_and_the_next_flag() {
        let opts = parse("--card-width --canvas-diff --width wide --height");
        assert_eq!(opts.card_width, None);
        assert!(opts.canvas_diff);
        assert_eq!((opts.viewport_width, opts.viewport_height), (1440, 900));
    }
}
