//! A GPUI cell has one primary attribution. Several hosts can compare the
//! same cell, independently of which input IDs can write the property.
use super::{Cell, Deserialize, Map, Result, Serialize, Set, fs};

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Examples {
    pub chrome: usize,
    pub native_host: usize,
    pub unattributed: usize,
    pub placeholder: usize,
    pub unresolved: usize,
    pub concrete_placeholder: usize,
    pub no_official_proof: usize,
    pub other_unsupported: usize,
    #[serde(skip_serializing_if = "super::is_zero")]
    pub pending_comparison: usize,
}

impl Examples {
    pub fn supported(&self) -> usize {
        self.chrome + self.native_host + self.unattributed
    }

    pub fn unsupported_values(&self) -> usize {
        self.concrete_placeholder
            + self.no_official_proof
            + self.other_unsupported
            + self.pending_comparison
    }

    pub fn add(&mut self, other: &Self) {
        self.chrome += other.chrome;
        self.native_host += other.native_host;
        self.unattributed += other.unattributed;
        self.placeholder += other.placeholder;
        self.unresolved += other.unresolved;
        self.concrete_placeholder += other.concrete_placeholder;
        self.no_official_proof += other.no_official_proof;
        self.other_unsupported += other.other_unsupported;
        self.pending_comparison += other.pending_comparison;
    }

    fn record(&mut self, cell: &Cell, concrete: &mut Set<String>) {
        if cell.status == "supported" {
            let fixture = cell.fixture.as_deref().unwrap_or_default();
            if fixture.starts_with("adapters/render-web/") {
                self.chrome += 1;
            } else if fixture.starts_with("rules/controls/measured/")
                || fixture == crate::column::arrows::FIXTURE
                || fixture == crate::column::apple_controls::FIXTURE
                || fixture == crate::column::apple_controls::BLENDS
                || fixture == crate::column::shape_controls::SHAPES
                || fixture == crate::column::shape_controls::FORMS
                || fixture == crate::column::shape_controls::SCORES
                || fixture == crate::column::apple_safe::DIRECT
                || fixture == crate::column::apple_safe::EDGES
                || fixture == crate::column::apple_safe::METRICS
                || fixture == crate::column::APPLE_METRICS
                || fixture == crate::column::CATALYST_METRICS
                || fixture == crate::column::COMPOSE_METRICS
            {
                self.native_host += 1;
            } else {
                self.unattributed += 1;
            }
        } else if cell.cell.ends_with("=unresolved") {
            self.placeholder += 1;
            self.unresolved += 1;
        } else if cell.reason.as_deref() == Some("placeholder-only") {
            self.placeholder += 1;
            self.concrete_placeholder += 1;
            concrete.insert(cell.cell.clone());
        } else if cell.reason.as_deref() == Some("no-official-renderer-proof") {
            if cell.detail.as_deref() == Some(crate::column::PENDING_COMPARISON) {
                self.pending_comparison += 1;
            } else {
                self.no_official_proof += 1;
            }
        } else {
            self.other_unsupported += 1;
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Verdicts {
    hosts: Map<String, Host>,
    cells: Map<String, String>,
    #[serde(default)]
    series: crate::column::Series,
}

#[derive(Deserialize)]
struct Host {
    host: String,
}

// Prefer a direct comparison over equivalence, then a warning. The order
// only resolves duplicates of the very same (platform, full cell) pair.
#[derive(Eq, PartialEq, Ord, PartialOrd, Copy, Clone)]
enum Finding {
    NoEffect,
    Unequal,
    Equivalent,
    Direct,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Comparisons {
    direct: usize,
    equivalent: usize,
    no_visible_effect: usize,
    unequal: usize,
}

impl Comparisons {
    fn record(&mut self, finding: Finding) {
        match finding {
            Finding::Direct => self.direct += 1,
            Finding::Equivalent => self.equivalent += 1,
            Finding::NoEffect => self.no_visible_effect += 1,
            Finding::Unequal => self.unequal += 1,
        }
    }
}

fn platform(host: &str) -> Result<&'static str> {
    Ok(match host.split('-').next() {
        Some("mac" | "swiftui")
            if matches!(
                host,
                crate::column::apple_controls::APPKIT
                    | crate::column::apple_controls::CLIPS
                    | crate::column::apple_controls::LAYERS
                    | crate::column::shape_controls::TILES
                    | crate::column::shape_controls::LINES
                    | crate::column::apple_safe::SAFE
                    | crate::column::apple_safe::OVERLAY
            ) =>
        {
            "macOS"
        }
        Some("mac") if host == crate::column::arrows::HOST => {
            "Mac Catalyst detached custom Background triangle"
        }
        Some("mac") if host == crate::column::CATALYST_HOST => "Mac Catalyst attributed text",
        Some("android") => "Android",
        Some("compose") => "Compose",
        Some("flutter") => "Flutter",
        Some("gtk") => "GTK",
        Some("gpui") if host == crate::gpui_style::HOST => "GPUI",
        Some("uikit" | "iphone") => "iOS",
        Some("appkit") => "macOS",
        // SwiftUI is shared with iOS. Only the listed hosts run on macOS.
        Some("swiftui") if matches!(host, "swiftui-corners" | "swiftui-stripes") => "macOS",
        _ => return Err(format!("unclassified GPUI host {host}").into()),
    })
}

#[derive(Default)]
pub(super) struct Evidence {
    pub examples: Map<String, Examples>,
    pub concrete_placeholders: Set<String>,
    pub comparisons: Map<String, Map<String, Comparisons>>,
    pub platforms: Map<String, Comparisons>,
    pub raw: Comparisons,
    pub distinct_cells: Comparisons,
    pub variants: usize,
}

impl Evidence {
    pub fn read(cells: &[Cell]) -> Result<Self> {
        crate::column::style_ledger(false)?;
        let path = "adapters/render-gpui/fixtures/platform-verdicts.json";
        Self::collect(cells, serde_json::from_slice(&fs::read(path)?)?)
    }

    pub fn collect(cells: &[Cell], verdicts: Verdicts) -> Result<Self> {
        let mut evidence = Self {
            variants: verdicts.hosts.len(),
            ..Self::default()
        };
        let mut known = Set::new();
        for cell in cells {
            if let Some((name, _)) = cell
                .cell
                .strip_prefix("style.")
                .and_then(|s| s.split_once('='))
            {
                known.insert(cell.cell.as_str());
                evidence
                    .examples
                    .entry(name.into())
                    .or_default()
                    .record(cell, &mut evidence.concrete_placeholders);
            }
        }
        let mut best = Map::new();
        for (key, note) in &verdicts.cells {
            let (variant, cell) = key
                .split_once(' ')
                .ok_or_else(|| format!("invalid host verdict {key}"))?;
            let host = verdicts
                .hosts
                .get(variant)
                .ok_or_else(|| format!("unknown host variant {variant}"))?;
            if !known.contains(cell) {
                return Err(format!("unknown GPUI cell {cell} in {variant}").into());
            }
            let finding = if note.starts_with("shown in ") {
                Finding::Direct
            } else if note.starts_with("same picture as the proven ") {
                Finding::Equivalent
            } else if note.starts_with("no visible effect in ") {
                Finding::NoEffect
            } else if note.starts_with("used only where the pictures are not equal: ") {
                Finding::Unequal
            } else {
                return Err(format!("unknown verdict for {key}: {note}").into());
            };
            evidence.raw.record(finding);
            // Keep the original observation above. Only completed series
            // contribute positive comparisons to the platform and global totals.
            let finding =
                if crate::column::incomplete_series(&verdicts.series, &host.host, cell).is_some() {
                    Finding::Unequal
                } else {
                    finding
                };
            let entry = best.entry((platform(&host.host)?, cell)).or_insert(finding);
            *entry = (*entry).max(finding);
        }
        let mut distinct = Map::new();
        for ((source, cell), finding) in best {
            let overall = distinct.entry(cell).or_insert(finding);
            *overall = (*overall).max(finding);
            let (key, _) = cell["style.".len()..]
                .split_once('=')
                .ok_or("missing value")?;
            evidence
                .comparisons
                .entry(key.into())
                .or_default()
                .entry(source.into())
                .or_default()
                .record(finding);
            evidence
                .platforms
                .entry(source.into())
                .or_default()
                .record(finding);
        }
        for finding in distinct.into_values() {
            evidence.distinct_cells.record(finding);
        }
        Ok(evidence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};

    #[test]
    fn custom_background_offsets_stay_out_of_system_host_counts() -> Result {
        let cells: Vec<Cell> = from_value(json!([
            {"cell":"style.popoverArrowOffset=length:dp","status":"supported","fixture":crate::column::arrows::FIXTURE},
            {"cell":"style.popoverArrowOffset=inherit","status":"supported","fixture":crate::column::arrows::FIXTURE}
        ]))?;
        let evidence = Evidence::collect(
            &cells,
            from_value(json!({
                "hosts":{"custom":{"host":crate::column::arrows::HOST}},
                "cells":{"custom style.popoverArrowOffset=length:dp":"shown in top-given",
                "custom style.popoverArrowOffset=inherit":"same picture as the proven top-given with 14 dp"}
            }))?,
        )?;
        assert_eq!(evidence.examples["popoverArrowOffset"].native_host, 2);
        assert_eq!(evidence.platforms.len(), 1);
        let custom = &evidence.platforms["Mac Catalyst detached custom Background triangle"];
        assert_eq!((custom.direct, custom.equivalent), (1, 1));
        Ok(())
    }

    #[test]
    fn catalyst_equivalence_is_separate_from_ios_and_macos() -> Result {
        let cells: Vec<Cell> = from_value(json!([
            {"cell":"style.fixedGlyphAdvance=length:ch","status":"supported","fixture":crate::column::CATALYST_METRICS}
        ]))?;
        let evidence = Evidence::collect(
            &cells,
            from_value(json!({
                "hosts":{"control":{"host":crate::column::CATALYST_HOST}},
                "cells":{"control style.fixedGlyphAdvance=length:ch":"same picture as the proven fixedGlyphAdvance (light) with 24 dp"}
            }))?,
        )?;
        assert_eq!(evidence.examples["fixedGlyphAdvance"].native_host, 1);
        assert_eq!(evidence.platforms.len(), 1);
        let host = &evidence.platforms["Mac Catalyst attributed text"];
        assert_eq!((host.direct, host.equivalent), (0, 1));
        assert_eq!(
            (evidence.raw.direct, evidence.distinct_cells.equivalent),
            (0, 1)
        );
        assert!(platform("mac-catalyst").is_err());
        Ok(())
    }

    #[test]
    fn clip_observations_keep_each_platform_and_one_cell() -> Result {
        use crate::column::shape_controls::{LINES, SHAPES, TILES};
        let cells: Vec<Cell> = from_value(json!([
            {"cell":"style.overflowClipRadius=length:dp","status":"supported","fixture":SHAPES}
        ]))?;
        let evidence = Evidence::collect(
            &cells,
            from_value(json!({
                "hosts":{"a":{"host":"android-shapes"},"s":{"host":TILES}},
                "cells":{"a style.overflowClipRadius=length:dp":"shown in Android",
                         "s style.overflowClipRadius=length:dp":"shown in SwiftUI"}
            }))?,
        )?;
        assert_eq!(evidence.raw.direct, 2);
        assert_eq!(evidence.platforms["Android"].direct, 1);
        assert_eq!(evidence.platforms["macOS"].direct, 1);
        assert_eq!(evidence.distinct_cells.direct, 1);
        assert_eq!(evidence.examples["overflowClipRadius"].native_host, 1);
        assert_eq!(platform(LINES)?, "macOS");
        Ok(())
    }

    #[test]
    fn compose_attributes_only_the_measured_sdk_input() -> Result {
        let cells: Vec<Cell> = from_value(json!([
            {"cell":"style.listMarkerGap=length:ch","status":"supported","fixture":crate::column::COMPOSE_METRICS},
            {"cell":"style.listMarkerGap=length:ex","status":"supported","fixture":".github/pr-evidence/compose-style-controls/results/replay.json"}
        ]))?;
        let evidence = Evidence::collect(&cells, from_value(json!({"hosts":{},"cells":{}}))?)?;
        let examples = &evidence.examples["listMarkerGap"];
        assert_eq!(examples.native_host, 1);
        assert_eq!(examples.unattributed, 1);
        Ok(())
    }

    #[test]
    fn pending_comparison_has_its_own_attribution() -> Result {
        let cell: Cell = from_value(json!({"cell":"style.a=x","status":"unsupported",
            "reason":"no-official-renderer-proof","detail":crate::column::PENDING_COMPARISON}))?;
        let mut one = Examples::default();
        one.record(&cell, &mut Set::new());
        let mut total = Examples::default();
        total.add(&one);
        assert_eq!(total.pending_comparison, 1);
        assert_eq!(total.unsupported_values(), 1);
        assert_eq!(
            total.supported() + total.no_official_proof + total.other_unsupported,
            0
        );
        Ok(())
    }

    #[test]
    fn only_the_measured_apple_sample_is_an_attributed_native_fixture() -> Result {
        let cells: Vec<Cell> = from_value(json!([
            {"cell":"style.opticalInsetTop=length:ch","status":"supported","fixture":crate::column::APPLE_METRICS},
            {"cell":"style.opticalInsetTop=length:ex","status":"supported","fixture":".github/pr-evidence/apple-metrics/other.json"}
        ]))?;
        let evidence = Evidence::collect(&cells, from_value(json!({"hosts":{},"cells":{}}))?)?;
        let examples = &evidence.examples["opticalInsetTop"];
        assert_eq!(examples.native_host, 1);
        assert_eq!(examples.unattributed, 1);
        Ok(())
    }

    #[test]
    fn incomplete_controls_keep_the_raw_match_without_platform_credit() -> Result {
        let cells: Vec<Cell> = from_value(json!([
            {"cell":"style.a=x","status":"unsupported","reason":"no-official-renderer-proof"}
        ]))?;
        let evidence = Evidence::collect(
            &cells,
            from_value(json!({
                "hosts":{"appkit":{"host":"appkit"},"appkit@2x":{"host":"appkit"}},
                "cells":{"appkit style.a=x":"shown in narrow",
                         "appkit@2x style.a=x":"used only where the pictures are not equal: wide"},
                "series":{"appkit style.a=x":{"narrow":"equal","wide":"different"}}
            }))?,
        )?;
        assert_eq!(evidence.raw.direct, 1);
        assert_eq!(evidence.platforms["macOS"].direct, 0);
        assert_eq!(evidence.distinct_cells.unequal, 1);
        Ok(())
    }

    #[test]
    fn table_variants_keep_both_swiftui_gaps_and_one_appkit_reset() -> Result {
        let cells: Vec<Cell> = from_value(json!([
            {"cell":"style.rowStripeColor=auto","status":"supported"},
            {"cell":"style.rowStripeColor=none","status":"supported"}
        ]))?;
        let evidence = Evidence::collect(
            &cells,
            from_value(json!({
                "hosts":{
                    "appkit-values-stripes":{"host":"appkit-values-stripes"},
                    "swiftui-stripes":{"host":"swiftui-stripes"}
                },
                "cells":{
                    "appkit-values-stripes style.rowStripeColor=none":"shown in reset",
                    "swiftui-stripes style.rowStripeColor=none":"used only where the pictures are not equal: off",
                    "swiftui-stripes style.rowStripeColor=auto":"used only where the pictures are not equal: on"
                }
            }))?,
        )?;
        assert_eq!(evidence.raw.unequal, 2);
        assert_eq!(evidence.platforms["macOS"].direct, 1);
        assert_eq!(evidence.platforms["macOS"].unequal, 1);
        assert_eq!(evidence.distinct_cells.direct, 1);
        Ok(())
    }

    #[test]
    fn swiftui_corners_supersede_an_invisible_mac_example_once_across_scales() -> Result {
        let cells: Vec<Cell> = from_value(json!([
            {"cell":"style.cornerTopRightShape=continuous","status":"supported","fixture":"rules/controls/measured/swiftui-corners.v1.json"}
        ]))?;
        let evidence = Evidence::collect(
            &cells,
            from_value(json!({
                "hosts":{
                    "appkit":{"host":"appkit"},
                    "swiftui-corners":{"host":"swiftui-corners"},
                    "swiftui-corners@2x":{"host":"swiftui-corners"}
                },
                "cells":{
                    "appkit style.cornerTopRightShape=continuous":"no visible effect in menu",
                    "swiftui-corners style.cornerTopRightShape=continuous":"shown in desktop",
                    "swiftui-corners@2x style.cornerTopRightShape=continuous":"shown in mobile"
                }
            }))?,
        )?;
        assert_eq!(evidence.raw.direct, 2);
        assert_eq!(evidence.raw.no_visible_effect, 1);
        assert_eq!(evidence.platforms["macOS"].direct, 1);
        assert_eq!(evidence.platforms["macOS"].no_visible_effect, 0);
        assert_eq!(evidence.distinct_cells.direct, 1);
        assert!(platform("swiftui-unknown").is_err());
        Ok(())
    }

    #[test]
    fn preserves_spaces_and_counts_one_global_cell_across_host_variants() -> Result {
        let cells: Vec<Cell> = from_value(json!([
            {"cell":"style.scrollEdgeLine=start end","status":"supported","fixture":"rules/controls/measured/android-layouts.v1.json"},
            {"cell":"style.scrollEdgeLine=none","status":"unsupported","reason":"no-official-renderer-proof"}
        ]))?;
        let evidence = Evidence::collect(
            &cells,
            from_value(json!({
                "hosts":{"android-layouts":{"host":"android-layouts"},"android":{"host":"android"},"uikit":{"host":"uikit"},"uikit@2x":{"host":"uikit"}},
                "cells":{
                    "android-layouts style.scrollEdgeLine=start end":"shown in example",
                    "android style.scrollEdgeLine=start end":"same picture as the proven example",
                    "uikit style.scrollEdgeLine=start end":"same picture as the proven other",
                    "uikit@2x style.scrollEdgeLine=start end":"same picture as the proven other",
                    "android style.scrollEdgeLine=none":"no visible effect in example",
                    "uikit style.scrollEdgeLine=none":"used only where the pictures are not equal: other"
                }
            }))?,
        )?;
        assert_eq!(evidence.examples["scrollEdgeLine"].supported(), 1);
        assert_eq!(evidence.raw.equivalent, 3);
        assert_eq!(evidence.distinct_cells.direct, 1);
        assert_eq!(evidence.distinct_cells.equivalent, 0);
        assert_eq!(evidence.distinct_cells.unequal, 1);
        assert_eq!(evidence.distinct_cells.no_visible_effect, 0);
        assert_eq!(evidence.platforms["Android"].direct, 1);
        assert_eq!(evidence.platforms["Android"].equivalent, 0);
        assert_eq!(evidence.platforms["iOS"].equivalent, 1);
        assert_eq!(evidence.platforms["Android"].no_visible_effect, 1);
        assert_eq!(evidence.platforms["iOS"].unequal, 1);
        Ok(())
    }
}
