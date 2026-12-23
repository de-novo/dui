//! What playback knows and a source model does not: the time, what has started, and where
//! things are.

use std::collections::BTreeMap;

/// The moment to look at. Everything is an input, so equal moments give equal pictures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moment {
    /// Time since the screen appeared.
    pub time_ms: f64,
    /// When each animation started, by animation id. Without an entry, one that waits for a
    /// trigger has not started and any other one started at time zero.
    pub started: BTreeMap<String, f64>,
    /// Progress of each scroll or view timeline from 0 to 1, by animation id.
    pub progress: BTreeMap<String, f64>,
    /// The boxes of the nodes that change place or size, by node id.
    pub boxes: BTreeMap<String, BoxChange>,
    /// The boxes that layout gives the nodes of `boxes` in the screen of
    /// [`draft`](crate::motion::draft). Without an entry, a node lies at its final place.
    pub laid: BTreeMap<String, LaidOutBox>,
    /// The person asked for less motion.
    pub reduced_motion: bool,
}

/// The laid-out box of one node in the two states of a change, in one coordinate space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxChange {
    pub from: LaidOutBox,
    pub to: LaidOutBox,
}

/// In CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidOutBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
