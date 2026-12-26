use super::{F, Input, includes, short};

pub(super) struct Target<'a> {
    pub name: &'a str,
    pub icon: Option<bool>,
    share: Option<f64>,
}

impl<'a> Target<'a> {
    /// A target may restrict the slot content or use a fraction of its ink.
    pub fn read(text: &'a str) -> Self {
        let (target, icon) = text
            .split_once(':')
            .map_or((text, None), |(name, only)| (name, Some(only == "icon")));
        let (name, share) = target
            .split_once('/')
            .map_or((target, None), |(name, n)| (name, n.parse().ok()));
        Self { name, icon, share }
    }

    pub fn dress(&self, style: &[F], rule: &F) -> Vec<F> {
        let property = rule.string("property");
        style
            .iter()
            .filter_map(|one| {
                let key = one.string("property")?;
                let value = one.at("value");
                let color = value.string("kind") == Some("color");
                if (property.is_some() && !color) || Some(key) == rule.string("without") {
                    return None;
                }
                let mut result = one.clone();
                if property.is_some()
                    || matches!(
                        key,
                        "accentColor" | "controlThumbColor" | "controlTrackColor"
                    )
                {
                    result.put("property", F::Text(property.unwrap_or("background").into()));
                }
                if color
                    && let Some(share) = self.share
                    && let Some(hex) = value.string("value")
                    && let Some(rgb) = hex.get(..7)
                {
                    let alpha = u8::from_str_radix(&hex[7..], 16).unwrap_or(255);
                    let faded = (f64::from(alpha) * share).round() as u8;
                    let mut ink = value.clone();
                    ink.put("value", F::Text(format!("{rgb}{faded:02x}")));
                    result.put("value", ink);
                }
                Some(result)
            })
            .collect()
    }
}

/// A complete replacement text style resets omitted properties before
/// applying its own declarations. Resets keep the first declaration's origin.
pub(super) fn whole(input: &Input) -> Vec<F> {
    let style = input.one.at("style").items();
    let mut result = Vec::new();
    if let Some(first) = style.first()
        && let Some((_, rule)) = input
            .platform
            .at("texts")
            .pairs()
            .iter()
            .rev()
            .find(|(_, r)| includes(r.at("inputs"), short(input.path)))
    {
        for (key, value) in rule.at("style").pairs() {
            if style.iter().any(|d| d.string("property") == Some(key)) {
                continue;
            }
            let length = matches!(key.as_str(), "fontSize" | "letterSpacing");
            let kind = if length {
                "length"
            } else if value.text().is_some() {
                "keyword"
            } else {
                "number"
            };
            let mut data = F::object([("kind", F::Text(kind.into())), ("value", value.clone())]);
            if length {
                data.put("unit", F::Text("dp".into()))
            }
            let mut decl = F::object([("property", F::Text(key.clone())), ("value", data)]);
            decl.assign("from", first.field("from"));
            result.push(decl);
        }
    }
    result.extend_from_slice(style);
    result
}
