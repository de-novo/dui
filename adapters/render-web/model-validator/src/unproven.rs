//! The cells that no picture of Chrome proves (`unproven-cells.json`), each group with its
//! reason:
//!
//! - `withoutProofProperties` and `withoutProofCells` have no CSS counterpart or no visible
//!   drawing. They get no fixture; the `unresolved` cell keeps its placeholder like every
//!   other property's.
//! - `unparsedByChrome` holds the exact CSS declaration that Chrome does not parse for a
//!   value. They get no fixture either. `gpui-pictures unparsed` asks Chrome again in
//!   CI: one that parses a declaration fails, and the cell returns to a table that proves it.
//! - `pendingComparisons` keep their fixtures for the picture check. Until a direct
//!   comparison, the presence of a scene proves neither a match nor a failure.
//! - `assertionFailed` have a fixture that CSS cannot draw, so its reference page shows
//!   something else. The check confirms that they still differ.
use crate::{Result, cells::Cell};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub struct Unproven {
    properties: BTreeSet<String>,
    cells: BTreeSet<String>,
    unparsed: BTreeMap<String, Value>,
    failing: BTreeSet<String>,
    pending: BTreeSet<String>,
}

/// Cells of a length in percent where the property has no base for a percentage.
const PERCENT_WITHOUT_BASE: [&str; 11] = [
    "borderWidth",
    "borderTopWidth",
    "borderRightWidth",
    "borderBottomWidth",
    "borderLeftWidth",
    "backdropBlur",
    "shadowX",
    "shadowY",
    "shadowBlur",
    "shadowSpread",
    "elevation",
];

pub fn percent_without_base(cell: &Cell) -> bool {
    cell.property.as_deref().is_some_and(|property| {
        PERCENT_WITHOUT_BASE.contains(&property)
            && cell.id == format!("style.{property}=length:percent")
    })
}

fn names(groups: &Value, key: &str) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    for group in groups.as_array().ok_or("a list of groups is missing")? {
        for name in group[key].as_array().ok_or("a group has no names")? {
            out.insert(name.as_str().ok_or("a name is not text")?.to_owned());
        }
    }
    Ok(out)
}

impl Unproven {
    pub fn load() -> Result<Self> {
        let lists: Value = serde_json::from_str(include_str!("../unproven-cells.json"))?;
        let unparsed = lists["unparsedByChrome"]
            .as_object()
            .ok_or("the unparsed declarations are missing")?;
        Ok(Self {
            properties: names(&lists["withoutProofProperties"], "properties")?,
            cells: names(&lists["withoutProofCells"], "cells")?,
            unparsed: unparsed.clone().into_iter().collect(),
            pending: names(&lists["pendingComparisons"], "cells")?,
            failing: names(&lists["assertionFailed"], "cells")?,
        })
    }

    /// The `[property, value]` of CSS that Chrome does not parse for a cell.
    pub fn unparsed(&self, cell: &str) -> Option<&Value> {
        self.unparsed.get(cell)
    }

    /// Whether the cell gets no fixture. A property that refuses `inherit` has none for it.
    pub fn skips_fixture(&self, cell: &Cell, takes_inherit: bool) -> bool {
        let listed = cell.kind() != "unresolved"
            && (cell
                .property
                .as_ref()
                .is_some_and(|property| self.properties.contains(property))
                || self.cells.contains(&cell.id)
                || self.unparsed.contains_key(&cell.id));
        listed || (cell.kind() == "inherit" && !takes_inherit)
    }

    /// Why a cell is unsupported, if it is.
    pub fn reason(&self, cell: &Cell, takes_inherit: bool) -> Option<&'static str> {
        if self.skips_fixture(cell, takes_inherit) {
            Some("no-official-renderer-proof")
        } else if percent_without_base(cell) || cell.kind() == "unresolved" {
            Some("placeholder-only")
        } else if self.failing.contains(&cell.id) {
            Some("assertion-failed")
        } else if self.pending.contains(&cell.id) {
            Some("no-official-renderer-proof")
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_value_names_the_exact_declaration_chrome_does_not_parse() {
        let unproven = Unproven::load().expect("the lists load");
        let declaration = |cell: &str| unproven.unparsed(cell).map(ToString::to_string);
        assert_eq!(
            declaration("style.cornerTopLeftShape=continuous").as_deref(),
            Some(r#"["corner-top-left-shape","continuous"]"#)
        );
        assert_eq!(
            declaration("style.offsetPositionY=auto").as_deref(),
            Some(r#"["offset-position","normal auto"]"#)
        );
        assert_eq!(
            declaration("style.textFit=per-line").as_deref(),
            Some(r#"["text-fit","per-line"]"#)
        );
        assert_eq!(declaration("style.textBoxEdge=text alphabetic"), None);
    }

    #[test]
    fn pending_insets_keep_their_fixtures_without_claiming_a_comparison() -> crate::Result<()> {
        let lists = Unproven::load()?;
        for edge in ["Start", "End"] {
            let property = format!("textDecorationInset{edge}");
            let mut cell = Cell::named(format!("style.{property}=length:px"));
            cell.property = Some(property);
            cell.value = serde_json::json!({"kind":"length","unit":"px"});
            assert!(!lists.skips_fixture(&cell, true));
            assert_eq!(
                lists.reason(&cell, true),
                Some("no-official-renderer-proof")
            );
            cell.id = cell.id.replace("length:px", "unresolved");
            cell.value = serde_json::json!({"kind":"unresolved"});
            assert_eq!(lists.reason(&cell, true), Some("placeholder-only"));
        }
        let mut adjacent = Cell::named("style.textDecorationThickness=length:px".into());
        adjacent.property = Some("textDecorationThickness".into());
        adjacent.value = serde_json::json!({"kind":"length","unit":"px"});
        assert_eq!(lists.reason(&adjacent, true), None);
        Ok(())
    }

    #[test]
    fn pending_cells_are_distinct_and_keep_their_fixtures() -> crate::Result<()> {
        let lists = Unproven::load()?;
        let data: Value = serde_json::from_str(include_str!("../unproven-cells.json"))?;
        let mut seen = BTreeSet::new();
        for group in data["pendingComparisons"]
            .as_array()
            .expect("pending groups")
        {
            for entry in group["cells"].as_array().expect("pending cells") {
                let id = entry.as_str().expect("cell id");
                assert!(seen.insert(id), "duplicate pending cell {id}");
            }
        }
        for (property, count) in [
            ("textDecorationInsetStart", 37),
            ("textDecorationInsetEnd", 37),
            ("textEmphasisMark", 14),
            ("textEmphasisColor", 4),
            ("textEmphasisPosition", 6),
            ("verticalGlyphOrientation", 5),
            ("combinedUprightText", 4),
            ("fontPalette", 5),
            ("fontSizeAdjust", 5),
            ("fontSizeAdjustMetric", 7),
            ("fontSynthesisSmallCaps", 4),
            ("marginTrim", 5),
            ("balancedLineCount", 3),
            ("baselineSource", 5),
            ("embeddedContentSizing", 7),
        ] {
            let prefix = format!("style.{property}=");
            let mut checked = 0;
            for id in seen.iter().copied().filter(|id| id.starts_with(&prefix)) {
                assert!(!id.ends_with("=unresolved"), "{id}");
                let mut cell = Cell::named(id.to_owned());
                cell.property = Some(property.to_owned());
                assert!(!lists.skips_fixture(&cell, true), "{id}");
                assert_eq!(
                    lists.reason(&cell, true),
                    Some("no-official-renderer-proof"),
                    "{id}"
                );
                checked += 1;
            }
            assert_eq!(checked, count, "{property}");
            let mut placeholder = Cell::named(format!("{prefix}unresolved"));
            placeholder.property = Some(property.to_owned());
            placeholder.value = serde_json::json!({"kind":"unresolved"});
            assert!(!lists.skips_fixture(&placeholder, true));
            assert_eq!(lists.reason(&placeholder, true), Some("placeholder-only"));
        }
        Ok(())
    }
}
