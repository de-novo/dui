//! What a picture may not count as, however few of its pixels differ: a part of it that is wrong
//! as a whole, a text with another number of lines or far from its place, a fill of a slightly
//! other color, and a variant that the look does not know. And what a run reports of all that.
use super::{
    Result,
    heights::Heights,
    json::{Json, obj},
    order,
    solids::{FaintFill, SOLID_POINTS},
    texts::Place,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Equal,
    Near,
    Different,
    TextMissing,
    TextWrong,
    TextColor,
    /// A picture that is right by chance, or whose host could not show all of it.
    Limited,
    /// A picture whose texts are in a font that only macOS has.
    NeedsMac,
    Error,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Verdict::Equal => "equal",
            Verdict::Near => "near",
            Verdict::Different => "different",
            Verdict::TextMissing => "textMissing",
            Verdict::TextWrong => "textWrong",
            Verdict::TextColor => "textColor",
            Verdict::Limited => "limited",
            Verdict::NeedsMac => "needsMac",
            Verdict::Error => "error",
        }
    }
}

/// What the rules look at.
#[derive(Clone, Copy, Debug)]
pub struct Found<'a> {
    pub id: &'a str,
    pub scene: &'a str,
    /// The side in points of the largest square that differs.
    pub solid: f64,
    pub heights: &'a Heights,
    /// The texts that are not found near their places.
    pub lost: &'a [Place],
    pub faint_fill: Option<FaintFill>,
    /// What the look leaves open.
    pub open: &'a [String],
}

/// What dui says when a control has a variant that its look has no word for (`draw.rs`).
const UNDESCRIBED: &str = "The look does not describe the variant ";
/// The same of a size, which changes no verdict and is counted only.
const UNSIZED: &str = "The look does not describe the size ";

/// The verdict of a comparison after the rules that only make it worse; `verdict` is what the
/// number of pixels says. A variant that no look describes is drawn like the plain control, so
/// that its picture is right by chance.
pub fn strict_verdict(verdict: Verdict, found: &Found<'_>) -> Verdict {
    let is_wrong =
        !found.heights.other.is_empty() || !found.lost.is_empty() || found.solid >= SOLID_POINTS;
    if verdict == Verdict::Different || is_wrong {
        return Verdict::Different;
    }
    if found.open.iter().any(|what| what.starts_with(UNDESCRIBED)) {
        return Verdict::Limited;
    }
    if verdict == Verdict::Equal && found.faint_fill.is_some_and(|fill| fill.is_fault) {
        return Verdict::Near;
    }
    verdict
}

/// The lines and numbers of a comparison that these rules add to its report.
pub fn report_strict(rows: &[Found<'_>], host: &str) -> Vec<String> {
    let named = |list: &dyn Fn(&Found<'_>) -> Vec<String>| -> Vec<String> {
        let lines = rows.iter().flat_map(|row| {
            let name = format!("{host} {} ({})", row.id, row.scene);
            let found = list(row).into_iter();
            found.map(move |what| format!("{name} {what}"))
        });
        lines.collect()
    };
    let lost = named(&|row| {
        let texts = row.lost.iter();
        texts
            .map(|place| format!("\"{}\": not found near its place", place.text))
            .collect()
    });
    let heights = named(&|row| {
        let others = row.heights.other.iter();
        others
            .map(|one| {
                format!(
                    "\"{}\": another number of lines ({} px high, the host's {})",
                    one.place.text, one.ours, one.host
                )
            })
            .collect()
    });
    let solids = named(&|row| {
        let is_solid = row.solid >= SOLID_POINTS;
        let line = is_solid.then(|| format!("a square of {} pt differs", row.solid));
        line.into_iter().collect()
    });
    let fills = named(&|row| {
        let line = row.faint_fill.map(|fill| {
            format!(
                "faint fill: a square of {} pt at {},{} is over {} steps off",
                fill.side, fill.x, fill.y, fill.over
            )
        });
        line.into_iter().collect()
    });
    let is_fault = |row: &&Found<'_>| row.faint_fill.is_some_and(|fill| fill.is_fault);
    let faults = rows.iter().filter(is_fault).count();
    let is_unsized = |row: &&Found<'_>| row.open.iter().any(|what| what.starts_with(UNSIZED));
    let numbers = [
        format!(
            "{} texts not found near their places, {} with another number of lines, {} solid parts that differ",
            lost.len(),
            heights.len(),
            solids.len()
        ),
        format!(
            "{faults} faint fills, {} more by few steps, which change no verdict",
            fills.len() - faults
        ),
        format!(
            "{} pictures of a size that the look does not describe",
            rows.iter().filter(is_unsized).count()
        ),
    ];
    [lost, heights, solids, fills, numbers.to_vec()].concat()
}

/// Whether a picture can be judged on a Mac only. Apple's San Francisco is a part of macOS and
/// cannot be installed elsewhere, so another system draws its texts in another face, with other
/// widths. Such a picture is neither equal nor different, and not a part of the total.
pub fn needs_mac(is_in_san_francisco: bool, one: &Json, is_mac: bool) -> bool {
    !is_mac && is_in_san_francisco && !one["parts"]["labels"].items().is_empty()
}

/// The last lines of a run: the verdicts of the judged pictures, and how many were left to a Mac.
pub fn report_total(verdicts: &[Verdict]) -> Vec<String> {
    let mut count = obj! {};
    let mut left = 0;
    for verdict in verdicts {
        if *verdict == Verdict::NeedsMac {
            left += 1;
            continue;
        }
        let known = count[verdict.name()].num().unwrap_or(0.0);
        count.set(verdict.name(), known + 1.0);
    }
    let all = verdicts.len();
    let mac = (left > 0).then(|| format!("{left} of {all} pictures need a Mac, because their texts are in San Francisco; they are not judged here"));
    let total = format!("{} pictures: {}", all - left, count.text());
    mac.into_iter().chain([total]).collect()
}

/// The cases of a host that a comparison leaves out, by reason. A case that is not drawn has no
/// picture that could be wrong, so without these lines it would pass unseen.
#[derive(Debug, Default)]
pub struct LeftOut(Vec<(String, Vec<String>)>);

impl LeftOut {
    /// Adds a case with the reason that keeps it out, if there is one. `scenes` are those of
    /// which the host has a picture.
    pub fn check(
        &mut self,
        id: &str,
        one: &Json,
        is_compared: bool,
        is_drawn: bool,
        scenes: &[&str],
    ) {
        let measured = one["scenes"]
            .entries()
            .iter()
            .map(|(name, _)| name.as_str());
        let missing: Vec<&str> = measured.filter(|name| !scenes.contains(name)).collect();
        let reason = if !is_compared {
            "not compared with this host".into()
        } else if !is_drawn {
            "no look draws the kind".into()
        } else if scenes.is_empty() {
            "no picture of the host".into()
        } else if !missing.is_empty() {
            format!("no picture of the host in {}", missing.join(", "))
        } else {
            return;
        };
        match self.0.iter_mut().find(|(known, _)| *known == reason) {
            Some((_, ids)) => ids.push(id.into()),
            None => self.0.push((reason, vec![id.into()])),
        }
    }

    /// A line for every reason, with all the cases.
    pub fn report(&self, host: &str) -> Vec<String> {
        let line = |(reason, ids): &(String, Vec<String>)| {
            let count = ids.len();
            format!(
                "{host}: {count} cases left out, {reason}: {}",
                ids.join(", ")
            )
        };
        self.0.iter().map(line).collect()
    }
}

/// What a kind of control has of each verdict, and how much of it could not be checked.
#[derive(Debug, Default)]
pub struct Count {
    pub verdicts: Vec<Verdict>,
    pub unchecked: f64,
    pub heights: usize,
    pub text: usize,
    pub faint: usize,
    pub faint_missing: usize,
}

impl Count {
    fn line(&self, kind: &str) -> String {
        let of = |verdict| self.verdicts.iter().filter(|one| **one == verdict).count();
        let more: String = [
            (Verdict::TextMissing, "with a missing text"),
            (Verdict::TextWrong, "with another text"),
            (Verdict::TextColor, "with a text in another color"),
            (Verdict::Limited, "limited"),
            (Verdict::NeedsMac, "need a Mac"),
            (Verdict::Error, "errors"),
        ]
        .into_iter()
        .filter(|(verdict, _)| of(*verdict) > 0)
        .map(|(verdict, what)| format!(", {} {what}", of(verdict)))
        .collect();
        let mut line = format!(
            "{kind}: {} equal, {} near, {} different{more}; text differs in {}",
            of(Verdict::Equal),
            of(Verdict::Near),
            of(Verdict::Different),
            self.text
        );
        if self.faint > 0 {
            let shown = self.faint - self.faint_missing;
            line += &format!("; faint edges {shown}/{}", self.faint);
        }
        if self.unchecked > 0.0 {
            line += &format!("; {} texts without a recorded place", self.unchecked);
        }
        if self.heights > 0 {
            line += &format!("; {} texts whose height is not checked", self.heights);
        }
        line
    }
}

/// A line for each kind of control, by name.
pub fn report_kinds(mut kinds: Vec<(String, Count)>) -> Vec<String> {
    kinds.sort_by(|(a, _), (b, _)| order::by_name(a, b));
    kinds.iter().map(|(kind, count)| count.line(kind)).collect()
}

/// The three channels of a color such as `#1a2b3c`.
pub fn rgb(hex: &str) -> Result<[i32; 3]> {
    let channel = |at: usize| -> Result<i32> {
        let digits = hex
            .get(at..at + 2)
            .ok_or("a color without three channels")?;
        Ok(i32::from_str_radix(digits, 16)?)
    };
    Ok([channel(1)?, channel(3)?, channel(5)?])
}
