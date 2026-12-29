//! Android RelativeLayout applies adjacent edges before aligned edges,
//! then parent rules. Replacing a side never changes its position.
use super::*;
const SIDES: [&str; 6] = ["left", "right", "start", "end", "top", "bottom"];
const BASE: &str = "layout_alignBaseline";
const RULES: [(&str, usize, usize); 12] = [
    ("layout_toLeftOf", 1, 0),
    ("layout_toRightOf", 0, 1),
    ("layout_toStartOf", 3, 2),
    ("layout_toEndOf", 2, 3),
    ("layout_above", 5, 4),
    ("layout_below", 4, 5),
    ("layout_alignLeft", 0, 0),
    ("layout_alignRight", 1, 1),
    ("layout_alignStart", 2, 2),
    ("layout_alignEnd", 3, 3),
    ("layout_alignTop", 4, 4),
    ("layout_alignBottom", 5, 5),
];
pub(super) fn names() -> F {
    F::List(
        RULES
            .iter()
            .map(|r| text(r.0))
            .chain([text(BASE)])
            .collect(),
    )
}
struct Layout<'a> {
    facts: &'a F,
    dir: Option<&'a str>,
}
impl<'a> Layout<'a> {
    fn new(v: &'a F) -> Self {
        Self {
            facts: v.at("facts"),
            dir: v
                .string("direction")
                .filter(|d| matches!(*d, "ltr" | "rtl")),
        }
    }
    fn physical(&self, i: usize) -> usize {
        match (i, self.dir) {
            (2 | 3, Some(d)) => (i - 2) ^ usize::from(d == "rtl"),
            _ => i,
        }
    }
    fn margin(&self, i: usize) -> Option<f64> {
        let keys = [
            "marginLeft",
            "marginRight",
            "marginStart",
            "marginEnd",
            "marginTop",
            "marginBottom",
        ];
        let mut names = vec![
            "margin",
            if i >= 4 {
                "marginVertical"
            } else {
                "marginHorizontal"
            },
        ];
        if i < 4 && self.dir.is_some() {
            let place = self.physical(i);
            names.push(keys[if self.physical(2) == place { 2 } else { 3 }]);
            names.push(keys[place]);
        } else {
            names.push(keys[i]);
        }
        if let Some(item) = names.into_iter().find_map(|k| self.facts.field(k)) {
            if item.has("unit") && item.string("unit") != Some("dp") {
                return None;
            }
            return item.at("value").number();
        }
        let offset = if i < 2 { 2 } else { 0 };
        if self.dir.is_none()
            && i < 4
            && (self.facts.has(keys[offset]) || self.facts.has(keys[offset + 1]))
        {
            return None;
        }
        Some(0.)
    }
    fn flag(&self, name: &str) -> bool {
        yes(self.facts.at(name), "value")
    }
    fn parent(&self, i: usize) -> Option<String> {
        Some(moved(i, format!("parent.{}", SIDES[i]), self.margin(i)?))
    }
    fn complete(
        &self,
        placed: &[(usize, String)],
        vertical: bool,
        out: &mut Vec<String>,
    ) -> Option<()> {
        let set: Vec<_> = placed
            .iter()
            .filter_map(|(i, _)| ((*i >= 4) == vertical).then_some(*i))
            .collect();
        let size = self
            .facts
            .at(if vertical { "height" } else { "width" })
            .string("value");
        let fills = matches!(size, Some("match_parent" | "fill_parent"));
        let first = if vertical {
            4
        } else if self.dir.is_some() {
            0
        } else {
            2
        };
        if set.is_empty() {
            if fills {
                for i in [first, first + 1] {
                    out.push(format!("{} = {}", SIDES[i], self.parent(i)?));
                }
            } else if self.flag(if vertical {
                "centerVertical"
            } else {
                "centerHorizontal"
            }) || self.flag("centerInParent")
            {
                let axis = if vertical { "y" } else { "x" };
                out.push(format!("center-{axis} = parent.center-{axis}"));
            } else {
                let i = if !vertical && self.dir == Some("rtl") {
                    1
                } else {
                    first
                };
                out.push(format!("{} = {}", SIDES[i], self.parent(i)?));
            }
        } else if set.len() == 1 && (fills || size == Some("wrap_content")) {
            let i = set[0] ^ 1;
            let op = if fills {
                "="
            } else if i % 2 == 1 {
                "<="
            } else {
                ">="
            };
            out.push(format!("{} {op} {}", SIDES[i], self.parent(i)?));
        }
        Some(())
    }
}
fn moved(i: usize, base: String, amount: f64) -> String {
    if amount == 0. {
        return base;
    }
    let sign = if (amount < 0.) ^ (i % 2 == 1) {
        "-"
    } else {
        "+"
    };
    format!("{base} {sign} {}", js_text(six_decimals(amount.abs())))
}
pub(super) fn margins(v: &F) -> F {
    let layout = Layout::new(v);
    F::List(
        (0..6)
            .map(|i| layout.margin(i).map_or(F::Null, n))
            .collect(),
    )
}
pub(super) fn constraint(v: &F) -> Option<F> {
    let layout = Layout::new(v);
    let rules = v.at("rules").items();
    let has = |k: &str| rules.iter().any(|r| r.string("name") == Some(k));
    let mut placed: Vec<(usize, String)> = vec![];
    let mut put = |i: usize, s: String| {
        if let Some(pair) = placed.iter_mut().find(|p| p.0 == i) {
            pair.1 = s;
        } else {
            placed.push((i, s));
        }
    };
    for (idx, (name, side, other)) in RULES.iter().copied().enumerate() {
        if matches!(idx, 0 | 1) && (has("layout_toStartOf") || has("layout_toEndOf")) {
            continue;
        }
        if matches!(idx, 6 | 7) && (has("layout_alignStart") || has("layout_alignEnd")) {
            continue;
        }
        for r in rules.iter().filter(|r| r.string("name") == Some(name)) {
            let amount = layout.margin(side)?
                + if side == other {
                    0.
                } else {
                    r.at("margins").at(SIDES[other]).number()?
                };
            if !amount.is_finite() {
                return None;
            }
            let i = layout.physical(side);
            put(
                i,
                moved(
                    i,
                    format!("#{}.{}", r.string("id")?, SIDES[layout.physical(other)]),
                    amount,
                ),
            );
        }
    }
    let parents = [
        "alignParentLeft",
        "alignParentRight",
        "alignParentStart",
        "alignParentEnd",
        "alignParentTop",
        "alignParentBottom",
    ];
    let first = if layout.flag(parents[2]) || layout.flag(parents[3]) {
        2
    } else {
        0
    };
    for side in [4, 5, first, first + 1] {
        if layout.flag(parents[side]) {
            let i = layout.physical(side);
            put(
                i,
                moved(i, format!("parent.{}", SIDES[i]), layout.margin(side)?),
            );
        }
    }
    let baseline = rules.iter().find(|r| r.string("name") == Some(BASE));
    if baseline.is_some() {
        placed.retain(|(i, _)| *i < 4);
    }
    let mut lines: Vec<_> = placed
        .iter()
        .map(|(i, s)| format!("{} = {s}", SIDES[*i]))
        .collect();
    layout.complete(&placed, false, &mut lines)?;
    if let Some(b) = baseline {
        lines.push(format!("baseline = #{}.baseline", b.string("id")?));
    } else {
        layout.complete(&placed, true, &mut lines)?;
    }
    let result = lines.join(", ");
    (!result.contains("NaN") && !result.contains("undefined")).then(|| text(result))
}

// A whole-layout caller also needs the unquoted constraint for children
// without a sibling rule. Only a declared group writes this model property.
pub(super) fn edges(v: &F) -> Option<F> {
    let rules = v.at("rules").items();
    if rules.is_empty()
        || rules
            .iter()
            .any(|r| r.string("id").is_none() || r.at("margins") == &F::Null)
    {
        return None;
    }
    let constraint = constraint(v)?;
    let value = constraint.text().filter(|s| !s.is_empty())?;
    Some(F::List(vec![declaration(
        "edgeConstraint",
        "keyword",
        text(format!("\"{value}\"")),
    )]))
}
