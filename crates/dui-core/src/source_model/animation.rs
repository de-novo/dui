//! Motion as data: what changes, along which timeline and by which curve (source model §9).
//!
//! [`Animation`] is the union of the platforms' animation inputs. The older [`Motion`] item is
//! its two-endpoint form and converts into it. No renderer reads these types:
//! `crate::motion` turns a model and a time into a model whose values are those at that time.

use super::fill::FillInterpolation;
use super::length::Length;
use super::motion::{Motion, MotionEasing, MotionTrigger, PresencePhase};
use super::number::{is_false, number, optional_number};
use super::property::StyleProperty;
use super::source::Location;
use super::tree::Condition;
use super::value::StyleValue;
use serde::{Deserialize, Serialize};

/// One effect on one node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Animation {
    pub id: String,
    /// The node whose values change.
    pub target: String,
    /// What starts the animation. Absent means it starts with the screen, at time zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<AnimationTrigger>,
    /// When an animation without a trigger starts, on the clock of the screen. Absent is 0.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub start_ms: Option<f64>,
    /// What moves the animation forward. Absent means the clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeline: Option<AnimationTimeline>,
    pub timing: AnimationTiming,
    /// How the values combine with what lies under them. Absent means `replace`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<AnimationComposition>,
    /// Animations of one node apply in ascending order; equal orders apply in list order.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub order: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<AnimationTrack>,
    /// The `keyframes` definition of `builtCssCascade` that gives the tracks. Its values
    /// depend on the cascade, so expansion puts the tracks in its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyframes: Option<String>,
    /// A change of the laid-out box instead of a style value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry: Option<GeometryTransition>,
    /// What the animation does for a person who asked for less motion. Absent means it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduced_motion: Option<AnimationReducedMotion>,
    pub location: Location,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum AnimationTrigger {
    /// The condition becomes true.
    State {
        condition: Condition,
    },
    /// The node appears or goes away.
    Presence {
        phase: PresencePhase,
    },
    Gesture,
    /// The value of a track's property changes. Such an animation declares only how: its
    /// tracks have no keyframes, and the two states of the change give the endpoints.
    Change,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum AnimationTimeline {
    /// The scroll position of a scroller as a fraction of its range.
    Scroll {
        axis: ScrollAxis,
        /// The scrolling node. Absent means the nearest scrolling ancestor.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<TimelineRange>,
    },
    /// How far a node has passed through its scroller: 0 when its first edge enters, 1 when
    /// its last edge has left.
    View {
        axis: ScrollAxis,
        /// The passing node. Absent means the target.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<TimelineRange>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScrollAxis {
    Block,
    Inline,
    X,
    Y,
}

/// The part of a progress timeline the animation spans, as fractions of the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimelineRange {
    #[serde(serialize_with = "number")]
    pub start: f64,
    #[serde(serialize_with = "number")]
    pub end: f64,
}

/// When the animation is active and how its progress runs (Web Animations 1 §4).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimationTiming {
    /// Time before the first iteration. A negative delay starts partway through. The items of
    /// a staggered group each have their own delay.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub delay_ms: Option<f64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub end_delay_ms: Option<f64>,
    /// The length of one iteration. Absent takes the time in which the spring or decay of
    /// `easing` settles, and zero without one.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub duration_ms: Option<f64>,
    /// How fast the box goes from the first to the last value of a `transform` track, in px per
    /// second, for a way that only layout knows. Layout then gives the duration.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iterations: Option<AnimationIterations>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub iteration_start: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<AnimationDirection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<AnimationFill>,
    /// The curve of a whole iteration. Absent means linear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<Easing>,
    /// The curve of the iterations that run backwards, read from their end to their start.
    /// Absent means `easing`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverse_easing: Option<Easing>,
    /// How fast the clock of the animation runs. Absent is 1.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub playback_rate: Option<f64>,
    /// The animation stands at its first moment instead of running.
    #[serde(default, skip_serializing_if = "is_false")]
    pub paused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AnimationIterations {
    Count(#[serde(serialize_with = "number")] f64),
    Endless(EndlessIterations),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EndlessIterations {
    Infinite,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnimationDirection {
    #[default]
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnimationFill {
    #[default]
    None,
    Forwards,
    Backwards,
    Both,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnimationComposition {
    #[default]
    Replace,
    /// The value is appended or added to the one below: a transform list grows.
    Add,
    /// The amounts of the value are added to those below: two translations become one.
    Accumulate,
    /// A clip cuts what the clip below it leaves, as a layer around the element does.
    Intersect,
}

/// The values of one property over one iteration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimationTrack {
    pub property: StyleProperty,
    /// The operations of a `transform` this track writes when other tracks write the rest.
    /// The parts compose as in CSS: the functions apply first, then scale, rotate and
    /// translate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<TransformPart>,
    /// The value of a `part` before any animation. Every other property has its own
    /// declaration for that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<StyleValue>,
    /// In ascending order of offset. Without keyframes the track holds its base.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyframes: Vec<AnimationKeyframe>,
    /// A size that layout gives, such as `auto`, has values between it and a length.
    #[serde(default, skip_serializing_if = "is_false")]
    pub layout_sizes: bool,
    /// Which images of fill layers have something between them. Absent means all: gradients
    /// of one shape blend by their colors, and other images fade over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images: Option<ImageBlend>,
    /// How colors blend. Absent means gamma-encoded sRGB with premultiplied alpha.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpolation: Option<ColorBlend>,
    /// The value changes halfway between two keyframes, though values of its kind could
    /// blend, as CSS says of a grid line.
    #[serde(default, skip_serializing_if = "is_false")]
    pub discrete: bool,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransformPart {
    Translate,
    Rotate,
    Scale,
    Functions,
}

/// The images that blend on a track; the others change halfway.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageBlend {
    /// Two pictures fade over, as CSS backgrounds do.
    Pictures,
    /// None do, as in CSS masks.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ColorBlend {
    pub space: FillInterpolation,
    /// Each channel blends without regard to the alpha channel.
    #[serde(default, skip_serializing_if = "is_false")]
    pub separate_alpha: bool,
    /// The sRGB channels blend raised to this power and are taken back by its inverse, as
    /// Android's `ArgbEvaluator` blends them at 2.2. Only with the space `srgb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gamma: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimationKeyframe {
    /// The fraction of the iteration, from 0 to 1.
    #[serde(serialize_with = "number")]
    pub offset: f64,
    /// Absent means the value the node has without the animation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<StyleValue>,
    /// The curve from this keyframe to the next one. Absent means linear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<Easing>,
    /// Absent means the composition of the animation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<AnimationComposition>,
}

/// How progress follows time. The input runs from 0 to 1 over the segment, except for a
/// spring, which follows the real time of the segment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Easing {
    Linear,
    /// A cubic Bézier curve from (0, 0) to (1, 1) with two control points `x1, y1, x2, y2`.
    CubicBezier {
        points: [f64; 4],
    },
    Steps {
        count: u32,
        position: StepPosition,
    },
    /// Straight lines through the given points, in ascending order of input. Two points with
    /// one input are a jump.
    Points {
        points: Vec<EasingPoint>,
    },
    /// A damped spring that pulls a mass from 0 to 1.
    Spring {
        #[serde(serialize_with = "number")]
        mass: f64,
        #[serde(serialize_with = "number")]
        stiffness: f64,
        #[serde(serialize_with = "number")]
        damping: f64,
        /// The speed at the start, in distances per second.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        velocity: Option<f64>,
        /// The engine moves the spring in whole steps of this length, first its speed and then
        /// its place. Absent means the exact solution.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step_ms: Option<f64>,
    },
    /// Movement that loses speed in proportion to its speed. `rate` is per second.
    Decay {
        #[serde(serialize_with = "number")]
        rate: f64,
    },
    /// The input raised to a power.
    Power {
        #[serde(serialize_with = "number")]
        exponent: f64,
    },
    /// Half a cosine wave from 0 to 1.
    HalfCosine,
    /// A quarter of a circle from 0 to 1 that starts level.
    CircularArc,
    /// Full sine waves that begin and end at 0.
    Cycle {
        #[serde(serialize_with = "number")]
        count: f64,
    },
    /// A fading swing around 1 that begins at 0: `1 − 2^(−10 t) · cos(2π t / period)`. `period`
    /// is the length of one swing as a share of the whole.
    Elastic {
        #[serde(serialize_with = "number")]
        period: f64,
    },
    /// Cubic Bézier curves joined end to end from (0, 0) to (1, 1); each has two control
    /// points and an end point.
    BezierPath {
        segments: Vec<[f64; 6]>,
    },
    /// The curve turned by half a turn: its end behaves like its start.
    Flipped {
        easing: Box<Easing>,
    },
    /// The curve runs only between two inputs and rests before and after.
    Interval {
        #[serde(serialize_with = "number")]
        start: f64,
        #[serde(serialize_with = "number")]
        end: f64,
        easing: Box<Easing>,
    },
    /// The first curve up to the input and output `at`, the second one after it.
    Split {
        #[serde(serialize_with = "number")]
        at: f64,
        first: Box<Easing>,
        second: Box<Easing>,
    },
    /// The straight line repeated `count` times.
    Sawtooth {
        count: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepPosition {
    JumpStart,
    JumpEnd,
    JumpNone,
    JumpBoth,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EasingPoint {
    #[serde(serialize_with = "number")]
    pub input: f64,
    #[serde(serialize_with = "number")]
    pub output: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnimationReducedMotion {
    /// The end state shows at once.
    Finish,
    /// The animation has no effect at all.
    Omit,
}

/// The laid-out box moves or resizes from one state to the other. The boxes are results of
/// layout, so they are given with the time, not stored here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryTransition {
    pub changes: GeometryChange,
    /// The node of the other state whose box this one comes from. Absent means the same node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched: Option<String>,
    /// The size at the start as fractions of the laid-out size, for a node that grows into
    /// view. Absent means the box of the other state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<GeometryFraction>,
    /// The size at the end, for a node that shrinks out of view. Absent means the laid-out box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<GeometryFraction>,
    /// The content is laid out at its full size, and this point of it, in fractions of the
    /// size, stays at the same point of the changing box. Absent means the content is laid
    /// out in the changing box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<GeometryAnchor>,
    /// The content is laid out at its full size and drawn at the size of the changing box.
    /// Absent means the content is laid out in the changing box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaled: Option<GeometryScale>,
    /// The boxes around the node see it at its final size all the way. Absent means that they
    /// see the changing size.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keeps_place: bool,
    /// What the change names has its final value all the way, while the boxes around the node
    /// still change: the place on the screen, or the size that the content is laid out at.
    #[serde(default, skip_serializing_if = "is_false")]
    pub holds: bool,
    /// The content has the layout of the final size all the way, while the box changes around it
    /// (the views of Android, which are laid out once). A box with `clip` keeps the larger of
    /// its two sizes and is cut at the changing one.
    #[serde(default, skip_serializing_if = "is_false")]
    pub keeps_content: bool,
    /// The node that takes the box along at once when it moves itself, as a scroller moves its
    /// content. Only the way within that node is animated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moves_with: Option<String>,
    /// The content is cut at the changing box.
    #[serde(default, skip_serializing_if = "is_false")]
    pub clip: bool,
    /// The content is cut at the changing box, at square corners, as long as the opacity of the
    /// node is below 1: a layer that fades has a picture of its own that is as large as the box.
    #[serde(default, skip_serializing_if = "is_false")]
    pub clips_fading: bool,
    /// The radii of the corners of the cut of `clip`: top left, top right, bottom right and bottom
    /// left. A percentage is of the smaller side of the changing box. Absent means square.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip_radii: Option<[Length; 4]>,
    /// The moving node whose cut applies to this one too, as though this one were painted
    /// inside it (a shared element of Compose within another one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip_within: Option<String>,
    /// The way of the box from one place to the other. Absent means straight lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<GeometryPath>,
}

/// A way other than straight lines at one speed. Both ends come from the layout, so the way is
/// given by how it follows from them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryPath {
    pub curve: PathCurve,
    #[serde(default)]
    pub points: PathPoints,
}

/// Which points of the box take the way. The rest of the box follows from them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PathPoints {
    /// The top left and the bottom right corner, each on a curve of its own.
    #[default]
    Corners,
    /// The two opposite corners whose diagonal points most in the direction of the way.
    FacingCorners,
    /// The centre; the size changes evenly.
    Center,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PathCurve {
    /// A quarter of an ellipse with its axes across and down.
    QuarterEllipse { bend: ArcBend },
    /// The part of a circle that leaves along a wide way, or arrives along a tall one.
    CircleArc,
    /// A curve below the way, as steep as the part of that circle but within these angles in
    /// degrees. Its handles reach half way to where the tangents at both ends meet.
    LimitedArc {
        /// The least angle of a way that is wider than tall.
        #[serde(default, serialize_with = "number")]
        min_across: f64,
        #[serde(default, serialize_with = "number")]
        min_down: f64,
        #[serde(serialize_with = "number")]
        max: f64,
    },
    /// Joined Bézier curves from (0, 0) to (1, 0), turned and scaled onto the way.
    Pattern { segments: Vec<[f64; 6]> },
    /// Straight, with the side in front ahead by a sine and the side behind late by a cosine:
    /// the box grows along its way and shrinks again. It takes no `points`.
    Stretch,
}

/// Which side of the straight line a curve goes along.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArcBend {
    Above,
    Below,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GeometryChange {
    /// The node is drawn on its way; the nodes around it are at their final place.
    Position,
    /// The node takes the changing size in layout, so the nodes around it follow.
    Size,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryAnchor {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
}

/// How content of a fixed size is drawn in a changing box. What is left over lies before and
/// behind the content in the shares `x` and `y`, from the left and from the top.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryScale {
    pub fit: GeometryFit,
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GeometryFit {
    /// As wide as the box, with the ratio of the content.
    Width,
    /// As high as the box, with the ratio of the content.
    Height,
    /// As wide and as high as the box.
    Fill,
    /// The largest that fits in the box.
    Contain,
    /// The smallest that covers the box.
    Cover,
    /// The largest that fits in the box, but not above its full size.
    ScaleDown,
    /// Its full size.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeometryFraction {
    #[serde(serialize_with = "number")]
    pub width: f64,
    #[serde(serialize_with = "number")]
    pub height: f64,
}

impl From<&MotionEasing> for Easing {
    /// The keyword curves are the ones of CSS Easing 1 §2.2.
    fn from(easing: &MotionEasing) -> Self {
        let points = match easing {
            MotionEasing::Linear => return Easing::Linear,
            MotionEasing::Ease => [0.25, 0.1, 0.25, 1.0],
            MotionEasing::EaseIn => [0.42, 0.0, 1.0, 1.0],
            MotionEasing::EaseOut => [0.0, 0.0, 0.58, 1.0],
            MotionEasing::EaseInOut => [0.42, 0.0, 0.58, 1.0],
            MotionEasing::CubicBezier { points } => *points,
        };
        Easing::CubicBezier { points }
    }
}

impl From<&Motion> for Animation {
    /// A motion item holds its endpoints outside its active time, as a `both` fill does.
    fn from(motion: &Motion) -> Self {
        let keyframe = |offset, value: &StyleValue| AnimationKeyframe {
            offset,
            value: Some(value.clone()),
            easing: None,
            composition: None,
        };
        Animation {
            id: motion.id.clone(),
            target: motion.target.clone(),
            trigger: match &motion.trigger {
                MotionTrigger::State { condition } => Some(AnimationTrigger::State {
                    condition: condition.clone(),
                }),
                MotionTrigger::Presence { phase } => {
                    Some(AnimationTrigger::Presence { phase: *phase })
                }
                MotionTrigger::Gesture | MotionTrigger::Scroll => Some(AnimationTrigger::Gesture),
            },
            start_ms: None,
            timeline: None,
            timing: AnimationTiming {
                delay_ms: motion.delay_ms,
                duration_ms: Some(motion.duration_ms),
                iterations: motion.iterations.map(AnimationIterations::Count),
                fill: Some(AnimationFill::Both),
                easing: Some(Easing::from(&motion.easing)),
                ..AnimationTiming::default()
            },
            composition: None,
            order: 0,
            tracks: vec![AnimationTrack {
                property: motion.property,
                part: None,
                base: None,
                keyframes: vec![keyframe(0.0, &motion.from), keyframe(1.0, &motion.to)],
                layout_sizes: false,
                images: None,
                interpolation: None,
                discrete: false,
            }],
            keyframes: None,
            geometry: None,
            reduced_motion: None,
            location: motion.location.clone(),
        }
    }
}
