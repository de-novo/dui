//! What a font says about setting formulas: the constants of its OpenType `MATH` table and
//! the values a font without that table is given instead (MathML Core §5.1 and §5.2).

/// The layout constants of a font at one font size, in px. The two script scales are parts of
/// the font size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MathConstants {
    /// Whether the font has a `MATH` table.
    pub from_table: bool,
    pub script_scale: f64,
    pub script_script_scale: f64,
    pub display_operator_min_height: f64,
    pub axis_height: f64,
    pub accent_base_height: f64,
    pub subscript_shift_down: f64,
    pub subscript_top_max: f64,
    pub subscript_baseline_drop_min: f64,
    pub superscript_shift_up: f64,
    pub superscript_shift_up_cramped: f64,
    pub superscript_bottom_min: f64,
    pub superscript_baseline_drop_max: f64,
    pub sub_superscript_gap_min: f64,
    pub superscript_bottom_max_with_subscript: f64,
    pub space_after_script: f64,
    pub overbar_vertical_gap: f64,
    pub overbar_extra_ascender: f64,
    pub underbar_vertical_gap: f64,
    pub underbar_extra_descender: f64,
    pub upper_limit_gap_min: f64,
    pub upper_limit_baseline_rise_min: f64,
    pub lower_limit_gap_min: f64,
    pub lower_limit_baseline_drop_min: f64,
    pub stack_top_shift_up: f64,
    pub stack_top_display_style_shift_up: f64,
    pub stack_bottom_shift_down: f64,
    pub stack_bottom_display_style_shift_down: f64,
    pub stack_gap_min: f64,
    pub stack_display_style_gap_min: f64,
    pub stretch_stack_top_shift_up: f64,
    pub stretch_stack_bottom_shift_down: f64,
    pub stretch_stack_gap_above_min: f64,
    pub stretch_stack_gap_below_min: f64,
    pub fraction_numerator_shift_up: f64,
    pub fraction_numerator_display_style_shift_up: f64,
    pub fraction_denominator_shift_down: f64,
    pub fraction_denominator_display_style_shift_down: f64,
    pub fraction_numerator_gap_min: f64,
    pub fraction_num_display_style_gap_min: f64,
    pub fraction_rule_thickness: f64,
    pub fraction_denominator_gap_min: f64,
    pub fraction_denom_display_style_gap_min: f64,
    pub radical_vertical_gap: f64,
    pub radical_display_style_vertical_gap: f64,
    pub radical_rule_thickness: f64,
    pub radical_extra_ascender: f64,
    pub radical_kern_before_degree: f64,
    pub radical_kern_after_degree: f64,
    /// A part of the height of the root.
    pub radical_degree_bottom_raise: f64,
}

/// The values of a font without a `MATH` table that stand in for its constants, in px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlainFont {
    pub size: f64,
    /// `post.underlineThickness`.
    pub underline_thickness: f64,
    /// The x-height as the lengths in `ex` count it.
    pub x_height: f64,
}

impl MathConstants {
    /// No font at all: every length is zero.
    pub const NONE: Self = Self {
        from_table: false,
        script_scale: 0.0,
        script_script_scale: 0.0,
        display_operator_min_height: 0.0,
        axis_height: 0.0,
        accent_base_height: 0.0,
        subscript_shift_down: 0.0,
        subscript_top_max: 0.0,
        subscript_baseline_drop_min: 0.0,
        superscript_shift_up: 0.0,
        superscript_shift_up_cramped: 0.0,
        superscript_bottom_min: 0.0,
        superscript_baseline_drop_max: 0.0,
        sub_superscript_gap_min: 0.0,
        superscript_bottom_max_with_subscript: 0.0,
        space_after_script: 0.0,
        overbar_vertical_gap: 0.0,
        overbar_extra_ascender: 0.0,
        underbar_vertical_gap: 0.0,
        underbar_extra_descender: 0.0,
        upper_limit_gap_min: 0.0,
        upper_limit_baseline_rise_min: 0.0,
        lower_limit_gap_min: 0.0,
        lower_limit_baseline_drop_min: 0.0,
        stack_top_shift_up: 0.0,
        stack_top_display_style_shift_up: 0.0,
        stack_bottom_shift_down: 0.0,
        stack_bottom_display_style_shift_down: 0.0,
        stack_gap_min: 0.0,
        stack_display_style_gap_min: 0.0,
        stretch_stack_top_shift_up: 0.0,
        stretch_stack_bottom_shift_down: 0.0,
        stretch_stack_gap_above_min: 0.0,
        stretch_stack_gap_below_min: 0.0,
        fraction_numerator_shift_up: 0.0,
        fraction_numerator_display_style_shift_up: 0.0,
        fraction_denominator_shift_down: 0.0,
        fraction_denominator_display_style_shift_down: 0.0,
        fraction_numerator_gap_min: 0.0,
        fraction_num_display_style_gap_min: 0.0,
        fraction_rule_thickness: 0.0,
        fraction_denominator_gap_min: 0.0,
        fraction_denom_display_style_gap_min: 0.0,
        radical_vertical_gap: 0.0,
        radical_display_style_vertical_gap: 0.0,
        radical_rule_thickness: 0.0,
        radical_extra_ascender: 0.0,
        radical_kern_before_degree: 0.0,
        radical_kern_after_degree: 0.0,
        radical_degree_bottom_raise: 0.0,
    };

    /// The constants of a font without a `MATH` table. MathML Core §5.1 names a fallback for
    /// each; Chrome 161 takes other values for the script shifts, the accent height and the two
    /// gaps after `space`, measured with Arial and Times New Roman at several sizes.
    pub fn without_table(font: PlainFont) -> Self {
        let rule = font.underline_thickness;
        let x_height = font.x_height;
        let space = (font.size / 5.0).floor();
        Self {
            from_table: false,
            script_scale: 0.71,
            script_script_scale: 0.5041,
            axis_height: x_height / 2.0,
            accent_base_height: x_height / 2.0,
            subscript_shift_down: x_height / 2.0,
            subscript_baseline_drop_min: x_height / 2.0,
            subscript_top_max: x_height * 4.0 / 5.0,
            superscript_shift_up: x_height,
            superscript_shift_up_cramped: x_height,
            superscript_baseline_drop_max: x_height / 2.0,
            superscript_bottom_min: x_height / 4.0,
            sub_superscript_gap_min: space,
            superscript_bottom_max_with_subscript: x_height * 4.0 / 5.0,
            space_after_script: space,
            stack_gap_min: 3.0 * rule,
            stack_display_style_gap_min: 7.0 * rule,
            overbar_vertical_gap: 3.0 * rule,
            overbar_extra_ascender: rule,
            underbar_vertical_gap: 3.0 * rule,
            underbar_extra_descender: rule,
            fraction_numerator_gap_min: rule,
            fraction_num_display_style_gap_min: 3.0 * rule,
            fraction_rule_thickness: rule,
            fraction_denominator_gap_min: rule,
            fraction_denom_display_style_gap_min: 3.0 * rule,
            radical_vertical_gap: 1.25 * rule,
            radical_display_style_vertical_gap: rule + x_height / 4.0,
            radical_rule_thickness: rule,
            radical_extra_ascender: rule,
            radical_kern_before_degree: font.size * 5.0 / 18.0,
            radical_kern_after_degree: -font.size * 10.0 / 18.0,
            radical_degree_bottom_raise: 0.6,
            ..Self::NONE
        }
    }
}

/// The text of a token as the glyphs draw it, in px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MathInk {
    /// How far the ink reaches above the baseline.
    pub ascent: f64,
    /// How far the ink reaches below the baseline.
    pub descent: f64,
}
