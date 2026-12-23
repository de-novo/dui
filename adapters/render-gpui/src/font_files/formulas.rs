//! The tables of a face that say how formulas are set in it, kept apart from the font file.

use super::sfnt;
use dui_layout::{
    math_font::{MathConstants, PlainFont},
    math_sign::{Sign, SignAxis, SignGlyph, SignPart, SignVariant},
};
use ttf_parser::{Face, GlyphId, RawFaceTables, math};

/// What setting a formula reads of one face.
#[derive(Debug)]
pub(crate) struct FormulaFace {
    tables: Vec<(&'static [u8; 4], Vec<u8>)>,
}

/// The tables read here. The first three are in every font.
const TABLES: [&[u8; 4]; 6] = [b"head", b"hhea", b"maxp", b"OS/2", b"post", b"MATH"];

impl FormulaFace {
    /// `data` is a font file or collection, `index` the face in it.
    pub(crate) fn read(data: &[u8], index: u32) -> Option<Self> {
        let all = sfnt::Tables::read(data, index as usize).ok()?;
        let tables = TABLES
            .into_iter()
            .filter_map(|tag| Some((tag, all.get(tag)?.to_vec())))
            .collect();
        Some(Self { tables })
    }

    fn table(&self, tag: &[u8; 4]) -> Option<&[u8]> {
        self.tables
            .iter()
            .find(|(own, _)| *own == tag)
            .map(|(_, bytes)| bytes.as_slice())
    }

    fn face(&self) -> Option<Face<'_>> {
        Face::from_raw_tables(RawFaceTables {
            head: self.table(b"head")?,
            hhea: self.table(b"hhea")?,
            maxp: self.table(b"maxp")?,
            os2: self.table(b"OS/2"),
            post: self.table(b"post"),
            math: self.table(b"MATH"),
            ..Default::default()
        })
        .ok()
    }

    /// The constants of the face at a font size. `x_height` is that of the font in px.
    pub(crate) fn constants(&self, size: f64, x_height: f64) -> Option<MathConstants> {
        let face = self.face()?;
        let px = |units: i16| f64::from(units) * size / f64::from(face.units_per_em());
        if let Some(constants) = face.tables().math.and_then(|math| math.constants) {
            return Some(from_table(constants, &|value| px(value.value), px));
        }
        Some(MathConstants::without_table(PlainFont {
            size,
            underline_thickness: face
                .underline_metrics()
                .map_or(0.0, |line| px(line.thickness)),
            x_height,
        }))
    }

    /// The forms the face has for a glyph along an axis at a font size. `ink` tells a glyph's
    /// advance and the edges of its ink in px.
    pub(crate) fn sign(
        &self,
        glyph: u16,
        axis: SignAxis,
        size: f64,
        ink: &dyn Fn(u16) -> Option<SignGlyph>,
    ) -> Option<Sign> {
        let face = self.face()?;
        let px = |units: f64| units * size / f64::from(face.units_per_em());
        let table = face.tables().math;
        let leans = table
            .and_then(|math| math.glyph_info)
            .and_then(|info| info.italic_corrections);
        let drawn = |id: GlyphId| {
            let lean = leans.and_then(|leans| leans.get(id));
            Some(SignGlyph {
                italic: lean.map_or(0.0, |lean| px(f64::from(lean.value))),
                ..ink(id.0)?
            })
        };
        let base = drawn(GlyphId(glyph))?;
        let forms = table.and_then(|math| math.variants).and_then(|variants| {
            let along = match axis {
                SignAxis::Block => variants.vertical_constructions,
                SignAxis::Inline => variants.horizontal_constructions,
            };
            Some((along.get(GlyphId(glyph))?, variants.min_connector_overlap))
        });
        let Some((forms, overlap)) = forms else {
            return Some(Sign {
                base,
                ..Sign::default()
            });
        };
        let variants = forms.variants.into_iter().map(|variant| {
            Some(SignVariant {
                glyph: drawn(variant.variant_glyph)?,
                reach: px(f64::from(variant.advance_measurement)),
            })
        });
        let parts = forms
            .assembly
            .into_iter()
            .flat_map(|assembly| assembly.parts);
        let parts = parts.map(|part| {
            Some(SignPart {
                glyph: drawn(part.glyph_id)?,
                start: px(f64::from(part.start_connector_length)),
                end: px(f64::from(part.end_connector_length)),
                reach: px(f64::from(part.full_advance)),
                extender: part.part_flags.extender(),
            })
        });
        Some(Sign {
            base,
            grows: true,
            variants: variants.collect::<Option<_>>()?,
            parts: parts.collect::<Option<_>>()?,
            overlap: px(f64::from(overlap)),
            italic: forms.assembly.map_or(0.0, |assembly| {
                px(f64::from(assembly.italics_correction.value))
            }),
        })
    }
}

fn from_table(
    table: math::Constants<'_>,
    px: &dyn Fn(math::MathValue<'_>) -> f64,
    units: impl Fn(i16) -> f64,
) -> MathConstants {
    // A scale of zero is one the font does not give.
    let percent = |value: i16, otherwise: f64| match value {
        0 => otherwise,
        value => f64::from(value) / 100.0,
    };
    MathConstants {
        from_table: true,
        script_scale: percent(table.script_percent_scale_down(), 0.71),
        script_script_scale: percent(table.script_script_percent_scale_down(), 0.5041),
        display_operator_min_height: units(
            i16::try_from(table.display_operator_min_height()).unwrap_or(i16::MAX),
        ),
        axis_height: px(table.axis_height()),
        accent_base_height: px(table.accent_base_height()),
        subscript_shift_down: px(table.subscript_shift_down()),
        subscript_top_max: px(table.subscript_top_max()),
        subscript_baseline_drop_min: px(table.subscript_baseline_drop_min()),
        superscript_shift_up: px(table.superscript_shift_up()),
        superscript_shift_up_cramped: px(table.superscript_shift_up_cramped()),
        superscript_bottom_min: px(table.superscript_bottom_min()),
        superscript_baseline_drop_max: px(table.superscript_baseline_drop_max()),
        sub_superscript_gap_min: px(table.sub_superscript_gap_min()),
        superscript_bottom_max_with_subscript: px(table.superscript_bottom_max_with_subscript()),
        space_after_script: px(table.space_after_script()),
        overbar_vertical_gap: px(table.overbar_vertical_gap()),
        overbar_extra_ascender: px(table.overbar_extra_ascender()),
        underbar_vertical_gap: px(table.underbar_vertical_gap()),
        underbar_extra_descender: px(table.underbar_extra_descender()),
        upper_limit_gap_min: px(table.upper_limit_gap_min()),
        upper_limit_baseline_rise_min: px(table.upper_limit_baseline_rise_min()),
        lower_limit_gap_min: px(table.lower_limit_gap_min()),
        lower_limit_baseline_drop_min: px(table.lower_limit_baseline_drop_min()),
        stack_top_shift_up: px(table.stack_top_shift_up()),
        stack_top_display_style_shift_up: px(table.stack_top_display_style_shift_up()),
        stack_bottom_shift_down: px(table.stack_bottom_shift_down()),
        stack_bottom_display_style_shift_down: px(table.stack_bottom_display_style_shift_down()),
        stack_gap_min: px(table.stack_gap_min()),
        stack_display_style_gap_min: px(table.stack_display_style_gap_min()),
        stretch_stack_top_shift_up: px(table.stretch_stack_top_shift_up()),
        stretch_stack_bottom_shift_down: px(table.stretch_stack_bottom_shift_down()),
        stretch_stack_gap_above_min: px(table.stretch_stack_gap_above_min()),
        stretch_stack_gap_below_min: px(table.stretch_stack_gap_below_min()),
        fraction_numerator_shift_up: px(table.fraction_numerator_shift_up()),
        fraction_numerator_display_style_shift_up: px(
            table.fraction_numerator_display_style_shift_up()
        ),
        fraction_denominator_shift_down: px(table.fraction_denominator_shift_down()),
        fraction_denominator_display_style_shift_down: px(
            table.fraction_denominator_display_style_shift_down()
        ),
        fraction_numerator_gap_min: px(table.fraction_numerator_gap_min()),
        fraction_num_display_style_gap_min: px(table.fraction_num_display_style_gap_min()),
        fraction_rule_thickness: px(table.fraction_rule_thickness()),
        fraction_denominator_gap_min: px(table.fraction_denominator_gap_min()),
        fraction_denom_display_style_gap_min: px(table.fraction_denom_display_style_gap_min()),
        radical_vertical_gap: px(table.radical_vertical_gap()),
        radical_display_style_vertical_gap: px(table.radical_display_style_vertical_gap()),
        radical_rule_thickness: px(table.radical_rule_thickness()),
        radical_extra_ascender: px(table.radical_extra_ascender()),
        radical_kern_before_degree: px(table.radical_kern_before_degree()),
        radical_kern_after_degree: px(table.radical_kern_after_degree()),
        radical_degree_bottom_raise: f64::from(table.radical_degree_bottom_raise_percent()) / 100.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_with_a_math_table_gives_its_constants() {
        let file = include_bytes!("../../../render-web/fixtures/cell-fonts/cell-math.ttf");
        let face = FormulaFace::read(file, 0).expect("tables");
        let constants = face.constants(20.0, 10.0).expect("constants");
        // Chrome 161 raises a superscript by 12px, or by 4px cramped, at this size.
        assert!(constants.from_table);
        assert_eq!(constants.superscript_shift_up, 12.0);
        assert_eq!(constants.superscript_shift_up_cramped, 4.0);
        assert_eq!(constants.script_scale, 0.7);
    }

    #[test]
    fn a_face_without_one_gives_the_values_of_its_other_tables() {
        let file = include_bytes!("../../../render-web/fixtures/cell-fonts/cell-boxes.ttf");
        let face = FormulaFace::read(file, 0).expect("tables");
        let constants = face.constants(20.0, 9.0).expect("constants");
        assert!(!constants.from_table);
        assert_eq!(constants.script_scale, 0.71);
        // Measured in Chrome 161: scripts by the x-height, the space by the font size.
        assert_eq!(constants.superscript_shift_up, 9.0);
        assert_eq!(constants.subscript_shift_down, 4.5);
        assert_eq!(constants.space_after_script, 4.0);
    }
}
