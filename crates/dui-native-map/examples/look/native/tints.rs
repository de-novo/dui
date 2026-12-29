//! The colors of a look as shades of the tint of an application, from pictures of an application
//! with a tint of its own.
use super::*;

fn refs(pair: &Pair) -> [&str; 2] {
    pair.each_ref().map(String::as_str)
}

/// Writes every color that follows the tint as a share of a base color over a ground. `bases` are the
/// tint and its twin in an inactive window.
pub(crate) fn shade(colors: &mut F, tints: &F, bases: [&str; 2], window: &str) -> Read<()> {
    let (app, seen) = tints.pairs().first().ok_or("missing tint")?;
    let known = |colors: &F, name: &str| {
        facts::colors_of(colors.at(name)).map_err(|error| format!("{name}: {error}"))
    };
    let tinted = [known(colors, bases[0])?, known(colors, bases[1])?];
    let windows = known(colors, window)?;
    for (token, own) in seen.pairs() {
        if !colors.has(token) || bases.contains(&token.as_str()) {
            continue;
        }
        let (usual, own) = (known(colors, token)?, facts::colors_of(own)?);
        let count = if token.ends_with("Inactive") { 2 } else { 1 };
        let found = (0..count).rev().find_map(|at| {
            tint::pair(
                bases[at],
                refs(&tinted[at]),
                app,
                refs(&usual),
                refs(&own),
                refs(&windows),
            )
        });
        if let Some(shades) = found {
            let source = colors.at(token).at("source").clone();
            colors.put(
                token,
                obj! { light: &shades[0], dark: &shades[1], source: source },
            );
        } else if own.iter().all(|color| color == app) {
            let next = obj! { _: colors.at(token), author: "accentColor" };
            colors.put(token, next);
        }
    }
    Ok(())
}
