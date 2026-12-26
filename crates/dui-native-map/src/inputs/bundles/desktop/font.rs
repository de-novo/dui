//! Public Pango FontDescription.from_string and FontMask. Sizes in a
//! description record use Pango units. Textual sizes use points unless marked px.
//! https://docs.gtk.org/Pango/type_func.FontDescription.from_string.html
//! https://docs.gtk.org/Pango/flags.FontMask.html
use super::{F, insert};
use crate::constructors::gtk;

fn option(word: &str) -> Option<(&'static str, F)> {
    let plain = word.to_ascii_lowercase().replace('-', "");
    if let Some(n) = gtk::weight(&plain) {
        return Some(("weight", F::numeric(n)));
    }
    let (key, value) = match plain.as_str() {
        "regular" => return Some(("weight", F::numeric(400.))),
        "normal" | "roman" => ("style", "normal"),
        "italic" => ("style", "italic"),
        "oblique" => ("style", "oblique"),
        "smallcaps" => ("variant", "small-caps"),
        "allsmallcaps" => ("variant", "all-small-caps"),
        "petitecaps" => ("variant", "petite-caps"),
        "allpetitecaps" => ("variant", "all-petite-caps"),
        "unicase" => ("variant", "unicase"),
        "titlecaps" => ("variant", "title-caps"),
        "ultracondensed" => ("stretch", "ultra-condensed"),
        "extracondensed" => ("stretch", "extra-condensed"),
        "condensed" => ("stretch", "condensed"),
        "semicondensed" => ("stretch", "semi-condensed"),
        "semiexpanded" => ("stretch", "semi-expanded"),
        "expanded" => ("stretch", "expanded"),
        "extraexpanded" => ("stretch", "extra-expanded"),
        "ultraexpanded" => ("stretch", "ultra-expanded"),
        _ => return None,
    };
    Some((key, F::Text(value.into())))
}

fn string(value: &F) -> Option<F> {
    let raw = value.text()?.trim();
    if raw.contains(['@', '#']) || raw.is_empty() {
        return None;
    }
    let mut words: Vec<_> = raw.split_whitespace().collect();
    let last = *words.last()?;
    let px = last.strip_suffix("px");
    let size = gtk::decimal(px.unwrap_or(last));
    if size.is_some() {
        words.pop();
    } else if last.trim_start_matches(['-', '+']).parse::<f64>().is_ok()
        || px.is_some_and(|n| n.parse::<f64>().is_ok())
    {
        return None;
    }
    let mut end = words.len();
    while end > 0 && option(words[end - 1]).is_some() {
        end -= 1;
    }
    let mut out = F::object([]);
    if end > 0 {
        let tail = words[end - 1].to_ascii_lowercase().replace('-', "");
        if matches!(
            tail.as_str(),
            "notrotated"
                | "south"
                | "upsidedown"
                | "north"
                | "rotatedleft"
                | "east"
                | "rotatedright"
                | "west"
                | "withcolor"
                | "withoutcolor"
        ) || gtk::decimal(tail.strip_suffix("px").unwrap_or(&tail)).is_some()
        {
            return None;
        }
        let list = words[..end].join(" ");
        let family = list.strip_suffix(',').unwrap_or(&list);
        if family.split(',').any(|part| part.trim().is_empty()) {
            return None;
        }
        insert(&mut out, "family", F::Text(family.into()))?;
    }
    for word in &words[end..] {
        let (key, member) = option(word)?;
        insert(&mut out, key, member)?;
    }
    if let Some(size) = size {
        if !size.is_finite() {
            return None;
        }
        if px.is_some() {
            absolute(&mut out, size)?;
        } else {
            insert(&mut out, "size-points", F::numeric(size))?;
        }
    }
    Some(out)
}

pub(super) fn absolute(out: &mut F, pixels: f64) -> Option<()> {
    insert(out, "size", F::numeric(pixels))?;
    let mut member = out.at("size").clone();
    member.put("unit", F::Text("px".into()));
    out.put("size", member);
    Some(())
}

const FIELDS: [&str; 6] = ["family", "style", "variant", "weight", "stretch", "size"];

fn weight(value: &F) -> Option<F> {
    if let Some(n) = value.number() {
        return (n.fract() == 0. && (100.0..=1000.).contains(&n)).then(|| value.clone());
    }
    let name = value.text()?;
    let name = name
        .strip_prefix("PANGO_WEIGHT_")
        .or_else(|| name.strip_prefix("Pango.Weight."))
        .unwrap_or(name);
    let word = name.to_ascii_lowercase();
    let n = match word.as_str() {
        "normal" => 400.,
        "ultraheavy" => 1000.,
        "thin" | "ultralight" | "light" | "semilight" | "book" | "medium" | "semibold" | "bold"
        | "ultrabold" | "heavy" => gtk::weight(&word)?,
        _ => return None,
    };
    Some(F::numeric(n))
}

pub(super) fn members(value: &F) -> Option<F> {
    if value.text().is_some() {
        return string(value);
    }
    let mut out = F::object([]);
    let mut seen = 0u32;
    let mask = match value.field("set_fields") {
        Some(v) => {
            let n = v.number()?;
            if n.fract() != 0. || !(1.0..=63.).contains(&n) {
                return None;
            }
            n as u32
        }
        None => 63,
    };
    for (name, member) in value.pairs() {
        if name == "set_fields"
            || (name == "size_is_absolute" && matches!(member, F::Bool(_)) && value.has("size"))
        {
            continue;
        }
        let bit = 1 << FIELDS.iter().position(|&key| key == name.as_str())?;
        if mask & bit == 0 {
            continue;
        }
        seen |= bit;
        let v = match name.as_str() {
            "weight" => weight(member)?,
            "family" if member.text()?.trim().is_empty() => return None,
            "size" if member.number()?.fract() != 0. || member.number()? < 0. => return None,
            "size" if value.at("size_is_absolute") == &F::Bool(true) => {
                absolute(&mut out, member.number()? / 1024.)?;
                continue;
            }
            _ => member.clone(),
        };
        insert(&mut out, name, v)?;
    }
    (seen != 0 && (!value.has("set_fields") || seen == mask)).then_some(out)
}

pub(super) fn field(name: &str, value: &F) -> Option<F> {
    let record = members(&F::object([(name, value.clone())]))?;
    record.at(name).field("value").cloned()
}
