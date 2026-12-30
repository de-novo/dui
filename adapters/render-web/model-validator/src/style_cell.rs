//! One style cell: its scene with the tested and contrast values, its views and assertions.
use crate::{
    Result,
    cells::{Acceptance, Cell},
    drawn::{Drawn, VIEWS, View, baseline_scene, input, region_equal, regions_differ},
    fixture::model,
    markup::stage_html,
    replaced::{pixel_assertions, reference_geometry},
    rows::{self, Row},
    scene::{SceneNode, decl},
    scenes::{fit_scene, scene_for, structured_inheritance},
    test_values::{contrast, representative, row_contrast, tested, tested_row},
};
use serde_json::{Value, json};

/// What the adapter maps for a property.
fn mapping(property: &str) -> String {
    let own = match property {
        "direction" => {
            "adapter maps row/column/row-reverse/column-reverse to flex direction and overlay to a single-cell grid"
        }
        "gridColumnMinimum" => {
            "adapter expands the neutral auto-fit minimum or single track to grid-template-columns"
        }
        "dotRadius" | "dotColor" | "tileWidth" | "tileHeight" => {
            "adapter composes the neutral dot pattern as a radial-gradient tile"
        }
        "shadowX" | "shadowY" | "shadowBlur" | "shadowSpread" | "shadowColor" => {
            "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent"
        }
        "writingDirection" => {
            "adapter maps the neutral writing direction to the CSS direction property"
        }
        "listStyleType" => {
            "adapter draws the expanded marker content and counter identity as a ::marker; cyclic symbolic identities use the browser's UA-chosen symbolic geometry rather than the source declaration"
        }
        "listStylePosition" => {
            "adapter positions the expanded ::marker inside or outside from marker evidence rather than passing through the source declaration"
        }
        "columnCount" | "columnWidth" | "columnFill" => {
            "adapter manually places proven whole block children in multi-column containers and leaves fragmentation unresolved"
        }
        "columnSpan" => {
            "adapter exposes column spanning on children; span-all fragmentation stays explicitly unresolved"
        }
        "breakInside" => {
            "adapter uses break avoidance as evidence that a multicol child is whole; breakable content stays explicitly unresolved"
        }
        "maxLines" => {
            "adapter draws maxLines with the legacy vertical -webkit-box clamp (CSS Overflow 4 §webkit-line-clamp) and clips block-axis overflow"
        }
        "blockEllipsis" => {
            "adapter draws an ellipsis with the legacy clamp, and a clamp without one with a block size of `maxLines` lines"
        }
        "inlineTruncation" => {
            "adapter maps the neutral inline truncation mode to CSS text-overflow"
        }
        "lineSpacing" => {
            "adapter implements extra line spacing in addition to lineHeight when CSS has no separate property"
        }
        "transform" => {
            "adapter emits transform operations in reverse CSS order so the model order is the visible operation order"
        }
        "clipShape" => {
            "adapter serializes the neutral clip shape back to the CSS clip-path basic shape it means; a multi-shape intersection is reported unsupported instead of drawn unclipped"
        }
        "fillPaint" => {
            "adapter writes the model fill paint as the CSS fill property; markup presentation attributes never reach the reconstructed element"
        }
        "strokePaint" => {
            "adapter writes the model stroke paint as the CSS stroke property; markup presentation attributes never reach the reconstructed element"
        }
        "strokeDashArray" => {
            "adapter serializes the neutral dash pattern as the space-separated CSS stroke-dasharray list it means"
        }
        "replacedContentFit" => {
            "adapter serializes the neutral replaced-content fit to object-fit only when the natural dimensions needed by the fit are proven; otherwise the fit is unresolved"
        }
        "replacedContentPosition" => {
            "adapter serializes the neutral two-axis replaced-content position to object-position after the fit is proven"
        }
        _ => {
            return format!(
                "CSS property mapping implemented by adapters/render-web/src/browser/ for {property}"
            );
        }
    };
    own.to_owned()
}

/// Whether the cell also asserts that its value changes what Chrome paints.
fn shows_a_difference(property: &str, cell: &Cell) -> bool {
    match property {
        "textDecorationThickness" => {
            cell.value["keyword"] == "auto" || cell.value["keyword"] == "from-font"
        }
        "borderSpacing" => cell.kind() != "inherit",
        "backgroundClip"
        | "overflowWrap"
        | "scrollbarWidth"
        | "scrollbarColor"
        | "scrollbarGutter"
        | "tableLayout"
        | "replacedContentFit"
        | "replacedContentPosition"
        | "gridAutoFlow"
        | "gridAutoColumns"
        | "gridAutoRows"
        | "wordBreak" => true,
        _ => false,
    }
}

/// The scene of the percentage cell of a table row.
fn percent_scene<'a>(cell: &Cell, row: Option<&'a Row>) -> Option<&'a (SceneNode, i32)> {
    let percent = cell.kind() == "length" && cell.value["unit"] == "percent";
    row.filter(|_| percent)?.percent_scene.as_ref()
}

fn assertions(
    property: &str,
    cell: &Cell,
    row: Option<&Row>,
    structured: bool,
) -> Result<Vec<Value>> {
    let mut equal = region_equal();
    let percent = percent_scene(cell, row);
    if percent.is_some() {
        equal["tolerance"] = json!(0);
    }
    let mut out = vec![equal];
    // A table row is proved only where its value changes what Chrome paints.
    if structured || row.is_some() || shows_a_difference(property, cell) {
        let mut differ = regions_differ();
        let least = structured.then_some(256);
        if let Some(least) = least.or(percent.map(|(_, least)| *least)) {
            differ["minDifferentPixels"] = json!(least);
        }
        out.push(differ);
    }
    out.extend(pixel_assertions(property, cell)?);
    Ok(out)
}

/// The value of the token cell and of the parent in the inherit cell.
fn shown(property: &str, row: Option<&Row>) -> Result<Value> {
    row.map_or_else(|| representative(property), |row| Ok(row.value.clone()))
}

/// The scene of a property with the contrast before the tested value.
fn contrast_scene(
    cell: &Cell,
    property: &str,
    test: &Value,
    accepted: &Acceptance,
    row: Option<&Row>,
) -> Result<SceneNode> {
    let (mut scene, contrast) = match row {
        Some(row) => {
            let percent = percent_scene(cell, Some(row)).map(|(scene, _)| scene);
            let scene = percent.unwrap_or(&row.scene).clone();
            (scene, row_contrast(property, test, row))
        }
        None => (
            scene_for(property, test)?,
            contrast(property, test, accepted)?,
        ),
    };
    fit_scene(&mut scene, property, &cell.value)?;
    scene.each_target(&mut |node| node.style.push(decl(property, contrast.clone())));
    if cell.kind() == "inherit" {
        let parent = scene
            .find_mut(&|node| {
                let boxes = node.generated_boxes.iter().map(|(_, child)| child);
                node.children.iter().chain(boxes).any(|child| child.target)
            })
            .ok_or_else(|| format!("no inherit parent for {}", cell.id))?;
        parent.style.push(decl(property, shown(property, row)?));
    }
    Ok(scene)
}

pub fn draw(cell: &Cell, property: &str, accepted: &Acceptance) -> Result<Drawn> {
    let row = rows::find(property)?;
    let test = match row {
        Some(row) => tested_row(property, cell, row)?,
        None => tested(property, cell)?,
    };
    let structured = structured_inheritance(property).filter(|_| cell.kind() == "inherit");
    let is_structured = structured.is_some();
    let mut scene = match structured {
        Some(scene) => scene,
        None => contrast_scene(cell, property, &test, accepted, row)?,
    };
    scene.each_target(&mut |node| node.style.push(decl(property, test.clone())));
    let replaced = ["replacedContentFit", "replacedContentPosition"].contains(&property);
    let own = if replaced || row.is_some_and(|row| row.loads_images) {
        input(&[("assetBaseUrl", json!("https://fixture.invalid/"))])
    } else {
        input(&[])
    };
    let reference = stage_html(&scene, "reference")?;
    let baseline = stage_html(&baseline_scene(&scene), "baseline")?;
    let assertions = assertions(property, cell, row, is_structured)?;
    let views: Vec<Value> = VIEWS
        .into_iter()
        .map(|size| {
            View {
                input: &own,
                reference: &reference,
                baseline: &baseline,
                actions: &[],
                assertions: assertions.clone(),
            }
            .at(size)
        })
        .collect();
    let mut spec = json!({ "cell": cell.id });
    if is_structured {
        spec["requireResolved"] = json!(true);
    }
    spec["input"] = own;
    if let Some(geometry) = reference_geometry(property, cell)? {
        spec["referenceGeometry"] = geometry;
    }
    spec["views"] = views.into();
    match property {
        // Scroll-indicator effects are invisible in the default capture browser: it hides
        // scrollbars, which also zeroes every classic gutter. These cells capture in a browser
        // launched with classic scrollbars instead, where the modeled values paint and reserve
        // gutter space exactly as the reference CSS does.
        "scrollbarWidth" | "scrollbarColor" | "scrollbarGutter" => {
            spec["capture"] = json!({ "scrollbarType": "classic" });
        }
        // Chrome rasterizes a blur of the backdrop by page position: it samples the page
        // around the box at its place, so the reference and the baseline are captured in turn
        // where the target is.
        "backdropBlur" => spec["capture"] = json!({ "stagesInTurn": true }),
        _ if row.is_some_and(|row| row.stages_in_turn) => {
            spec["capture"] = json!({ "stagesInTurn": true });
        }
        _ => {}
    }
    let token = (cell.kind() == "token").then(|| shown(property, row));
    Ok(Drawn {
        model: model(&scene, token.transpose()?),
        spec,
        mapping: row.map_or_else(|| mapping(property), |row| row.mapping.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cells;

    /// The reference substitutes the parent's literal. Its baseline must remove only the
    /// child's declaration, with no earlier declaration left behind.
    #[test]
    fn structured_inheritance_has_a_literal_reference_and_an_omission_control() -> Result<()> {
        let derived = cells::derive()?;
        for (property, css) in [
            ("transform", "transform: translate(12px, 6px)"),
            (
                "fillLayers",
                "background-image: linear-gradient(90deg, #15457b, #12ad92)",
            ),
            ("filter", "filter: invert(1)"),
            (
                "maskLayers",
                "mask-image: linear-gradient(90deg, #000000, #00000000)",
            ),
            ("gridAutoRows", "grid-auto-rows: 18px 32px"),
            ("gridAutoColumns", "grid-auto-columns: 22px 46px"),
            ("gridTemplateRows", "grid-template-rows: 14px 38px"),
            ("gridTemplateColumns", "grid-template-columns: 34px 52px"),
        ] {
            let id = format!("style.{property}=inherit");
            let cell = derived.cells.iter().find(|cell| cell.id == id);
            let cell = cell.ok_or("the cell is missing")?;
            let drawn = draw(cell, property, &derived.acceptance[property])?;
            let values = |node: &Value| -> Vec<Value> {
                let style = node["style"].as_array().into_iter().flatten();
                style
                    .filter(|entry| entry["property"] == property)
                    .map(|entry| entry["value"].clone())
                    .collect()
            };
            let parent = &drawn.model["components"][0]["root"]["children"][0];
            assert_eq!(values(parent).len(), 1, "{id}");
            assert_eq!(
                values(&parent["children"][0]),
                [json!({ "kind": "keyword", "value": "inherit" })],
                "{id}"
            );
            let views = drawn.spec["views"].as_array().ok_or("no views")?;
            assert_eq!(views.len(), 2);
            for view in views {
                let count = |stage: &str| {
                    let html = view[stage].as_str().unwrap_or_default();
                    html.matches(css).count()
                };
                assert_eq!(
                    (count("referenceHtml"), count("baselineHtml")),
                    (2, 1),
                    "{id}"
                );
                assert_eq!(view["assertions"][0]["tolerance"], 2);
                assert_eq!(view["assertions"][1]["minDifferentPixels"], 256);
            }
        }
        Ok(())
    }

    /// A percentage of a divider's cap is of the gap it crosses, with nothing else at either
    /// end of the divider.
    #[test]
    fn cap_percentages_have_a_crossing_gap_and_an_isolated_end() -> Result<()> {
        let derived = cells::derive()?;
        for (axis, places, least) in [
            ("column", [[2, 1], [2, 2]], 24),
            ("row", [[1, 2], [2, 2]], 36),
        ] {
            for end in ["Start", "End"] {
                let property = format!("{axis}DividerInsetCap{end}");
                let id = format!("style.{property}=length:percent");
                let cell = derived.cells.iter().find(|cell| cell.id == id);
                let cell = cell.ok_or("the cell is missing")?;
                let drawn = draw(cell, &property, &derived.acceptance[&property])?;
                let grid = &drawn.model["components"][0]["root"]["children"][0];
                let place = |item: usize, property: &str| -> Option<&Value> {
                    let style = grid["children"][item]["style"].as_array()?;
                    let entry = style.iter().find(|entry| entry["property"] == property)?;
                    entry["value"].get("value")
                };
                for (item, [row, column]) in places.into_iter().enumerate() {
                    assert_eq!(place(item, "gridRowStart"), Some(&json!(row)), "{id}");
                    assert_eq!(place(item, "gridColumnStart"), Some(&json!(column)), "{id}");
                }
                let css = format!("{axis}-rule-inset-cap-{}: 30%; ", end.to_lowercase());
                for view in drawn.spec["views"].as_array().ok_or("no views")? {
                    let html = |stage: &str| view[stage].as_str().unwrap_or_default();
                    let reference = html("referenceHtml");
                    assert!(reference.contains(&css), "{id}");
                    assert_eq!(
                        reference.replacen(&css, "", 1),
                        html("baselineHtml"),
                        "{id}"
                    );
                    assert!(html("baselineHtml").contains(&css.replace("30%", "60%")));
                    for axis in ["row", "column"] {
                        assert!(
                            reference.contains(&format!("{axis}-rule-visibility-items: between"))
                        );
                        assert!(reference.contains(&format!("{axis}-rule-break: intersection")));
                    }
                    assert_eq!(view["assertions"][0]["tolerance"], 0);
                    assert_eq!(view["assertions"][1]["minDifferentPixels"], least);
                }
            }
        }
        Ok(())
    }
}
