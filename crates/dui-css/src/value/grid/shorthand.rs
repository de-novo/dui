//! The `grid` and `grid-template` shorthands and grid area lines.

use super::areas::{
    build_grid_areas_value, is_css_whitespace, parse_css_string_token, trim_css_whitespace_start,
};
use super::lines::{grid_custom_ident, split_grid_line_parts};
use super::tracks::{grid_track, grid_tracks};
use crate::value::length::css_components;
use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

/// Decomposed longhand values for the CSS Grid 1 §7.4 `grid-template` shorthand.
#[derive(Clone, Debug, PartialEq)]
pub struct GridTemplateParts {
    pub columns: V,
    pub rows: V,
    pub areas: V,
}

/// Decomposed longhand values for the CSS Grid 1 §7.5 `grid` shorthand.
#[derive(Clone, Debug, PartialEq)]
pub struct GridShorthandParts {
    pub columns: V,
    pub rows: V,
    pub areas: V,
    pub auto_flow: V,
    pub auto_columns: V,
    pub auto_rows: V,
}

fn has_top_level_brackets(raw: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for c in raw.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '[' | ']' => return true,
            _ => {}
        }
    }
    false
}

fn has_top_level_string(raw: &str) -> bool {
    let mut depth = 0usize;
    let mut escaped = false;
    for c in raw.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '"' | '\'' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

fn consume_track_token(input: &str) -> Result<(&str, &str), &'static str> {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (index, c) in input.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' if depth == 0 => {
                if index == 0 {
                    return Err("Expected track size token in grid-template shorthand");
                }
                return Ok((&input[..index], &input[index..]));
            }
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or("Unbalanced delimiter in grid-template shorthand")?;
            }
            ch if is_css_whitespace(ch) && depth == 0 => {
                return Ok((&input[..index], &input[index..]));
            }
            _ => {}
        }
    }
    if depth != 0 || quote.is_some() || escaped {
        return Err("Unterminated token in grid-template shorthand");
    }
    Ok((input, ""))
}

fn parse_grid_template_axis(raw: &str) -> Result<V, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty track list in grid-template shorthand");
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Ok(V::Keyword {
            value: "none".into(),
        });
    }
    if trimmed.to_ascii_lowercase().starts_with("subgrid")
        || trimmed.to_ascii_lowercase().starts_with("masonry")
    {
        return Err("Unsupported grid-template track list");
    }
    crate::declaration::grid_tracks(&trimmed.to_ascii_lowercase())
        .ok_or("Unsupported track list in grid-template shorthand")
}

/// Decompose the CSS Grid 1 §7.4 `grid-template` shorthand into its three
/// longhands (`grid-template-columns`, `grid-template-rows`, `grid-template-areas`).
pub fn grid_template_shorthand(raw: &str) -> Result<GridTemplateParts, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty grid-template value");
    }
    if trimmed.eq_ignore_ascii_case("none") {
        let none = V::Keyword {
            value: "none".into(),
        };
        return Ok(GridTemplateParts {
            columns: none.clone(),
            rows: none.clone(),
            areas: none,
        });
    }
    if has_top_level_brackets(trimmed) {
        return Err(
            "Explicit bracketed grid line names in grid-template are not representable in the model",
        );
    }
    let parts = split_grid_line_parts(trimmed).ok_or("Invalid grid-template shorthand syntax")?;
    if parts.len() > 2 {
        return Err("Invalid grid-template shorthand syntax");
    }
    let left = parts[0];
    let right = parts.get(1).copied();

    if has_top_level_string(left) {
        // CSS Grid 1 §7.4: `[ <line-names>? <string> <track-size>? <line-names>? ]+ [ / <explicit-track-list> ]?`
        let mut rest = left;
        let mut row_strings = Vec::new();
        let mut row_tracks = Vec::new();
        while !rest.is_empty() {
            rest = trim_css_whitespace_start(rest);
            if rest.is_empty() {
                break;
            }
            let first = rest
                .chars()
                .next()
                .ok_or("Invalid grid-template shorthand syntax")?;
            if !matches!(first, '"' | '\'') {
                return Err("Invalid row track list in grid-template shorthand");
            }
            let (content, tail) = parse_css_string_token(rest)?;
            row_strings.push(content);
            rest = trim_css_whitespace_start(tail);
            if let Some(next) = rest.chars().next()
                && !matches!(next, '"' | '\'')
            {
                let (token, after) = consume_track_token(rest)?;
                let track = grid_track(&token.to_ascii_lowercase())
                    .ok_or("Unsupported row track size in grid-template shorthand")?;
                row_tracks.push(track);
                rest = after;
            } else {
                // CSS Grid 1 §7.4: an omitted `<track-size>` defaults to `auto`.
                row_tracks.push(m::GridTrack::Keyword(m::GridTrackKeyword::Auto));
            }
        }
        let areas = build_grid_areas_value(row_strings, trimmed.len())?;
        let rows = V::Tracks { tracks: row_tracks };
        let columns = match right {
            Some(cols_raw) => grid_tracks(&cols_raw.to_ascii_lowercase())
                .ok_or("Unsupported column track list in grid-template shorthand")?,
            None => V::Keyword {
                value: "none".into(),
            },
        };
        return Ok(GridTemplateParts {
            columns,
            rows,
            areas,
        });
    }

    // CSS Grid 1 §7.4: `<'grid-template-rows'> / <'grid-template-columns'>`
    let Some(cols_raw) = right else {
        return Err("Invalid grid-template shorthand syntax");
    };
    let rows = parse_grid_template_axis(left)?;
    let columns = parse_grid_template_axis(cols_raw)?;
    Ok(GridTemplateParts {
        columns,
        rows,
        areas: V::Keyword {
            value: "none".into(),
        },
    })
}

fn auto_track_list() -> V {
    V::Tracks {
        tracks: vec![m::GridTrack::Keyword(m::GridTrackKeyword::Auto)],
    }
}

fn parse_grid_auto_flow_clause(raw: &str) -> Result<Option<V>, &'static str> {
    let words = css_components(raw.trim()).ok_or("Invalid grid shorthand syntax")?;
    if words.is_empty() {
        return Ok(None);
    }
    let first = words[0].to_ascii_lowercase();
    let second = words.get(1).map(|w| w.to_ascii_lowercase());
    let (prefix_len, dense) = if first == "auto-flow" {
        if second.as_deref() == Some("dense") {
            (2, true)
        } else {
            (1, false)
        }
    } else if first == "dense" && second.as_deref() == Some("auto-flow") {
        (2, true)
    } else {
        return Ok(None);
    };
    if dense {
        return Err("Dense grid auto-flow packing is not representable in the model");
    }
    let remaining = &words[prefix_len..];
    if remaining.is_empty() {
        return Ok(Some(auto_track_list()));
    }
    let joined = remaining.join(" ");
    let tracks = grid_tracks(&joined.to_ascii_lowercase())
        .ok_or("Unsupported auto track list in grid shorthand")?;
    Ok(Some(tracks))
}

/// Decompose the CSS Grid 1 §7.5 `grid` shorthand into all six grid template and
/// auto-placement longhands (`grid-template-columns`, `grid-template-rows`,
/// `grid-template-areas`, `grid-auto-flow`, `grid-auto-columns`, `grid-auto-rows`).
pub fn grid_shorthand(raw: &str) -> Result<GridShorthandParts, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty grid value");
    }
    if has_top_level_brackets(trimmed) {
        return Err(
            "Explicit bracketed grid line names in grid shorthand are not representable in the model",
        );
    }
    if !has_top_level_string(trimmed)
        && let Some(parts) = split_grid_line_parts(trimmed)
        && parts.len() == 2
    {
        let left_auto = parse_grid_auto_flow_clause(parts[0])?;
        let right_auto = parse_grid_auto_flow_clause(parts[1])?;
        match (left_auto, right_auto) {
            (Some(_), Some(_)) => return Err("Invalid grid shorthand syntax"),
            (Some(auto_rows), None) => {
                let columns = parse_grid_template_axis(parts[1])?;
                let none = V::Keyword {
                    value: "none".into(),
                };
                return Ok(GridShorthandParts {
                    columns,
                    rows: none.clone(),
                    areas: none,
                    auto_flow: V::Keyword {
                        value: "row".into(),
                    },
                    auto_columns: auto_track_list(),
                    auto_rows,
                });
            }
            (None, Some(auto_columns)) => {
                let rows = parse_grid_template_axis(parts[0])?;
                let none = V::Keyword {
                    value: "none".into(),
                };
                return Ok(GridShorthandParts {
                    columns: none.clone(),
                    rows,
                    areas: none,
                    auto_flow: V::Keyword {
                        value: "column".into(),
                    },
                    auto_columns,
                    auto_rows: auto_track_list(),
                });
            }
            (None, None) => {}
        }
    }
    let template = grid_template_shorthand(trimmed)?;
    Ok(GridShorthandParts {
        columns: template.columns,
        rows: template.rows,
        areas: template.areas,
        auto_flow: V::Keyword {
            value: "row".into(),
        },
        auto_columns: auto_track_list(),
        auto_rows: auto_track_list(),
    })
}

pub fn grid_area_lines(raw: &str) -> Option<[&str; 4]> {
    let parts = split_grid_line_parts(raw)?;
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    let row_start = parts[0];
    let row_start_omitted = if grid_custom_ident(row_start) {
        row_start
    } else {
        "auto"
    };
    let column_start = parts.get(1).copied().unwrap_or(row_start_omitted);
    let row_end = parts.get(2).copied().unwrap_or(row_start_omitted);
    let column_end = parts
        .get(3)
        .copied()
        .unwrap_or(if grid_custom_ident(column_start) {
            column_start
        } else {
            "auto"
        });
    Some([row_start, column_start, row_end, column_end])
}
