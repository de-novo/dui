//! A theme can supply a complete scheme, override an enclosing one or
//! derive it from a seed. Keep the names consumed by each scheme.
use super::{F, Tree, bytes, last, look::Looks, merge, name, present, text, tonal, word, written};
use std::sync::LazyLock;

static DATA: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../../rules/input/theme-colors.v1.json"
    ))
});

pub fn rules(platform: &str) -> &'static F {
    DATA.as_ref()
        .map_or(&F::Null, |data| data.at("platforms").at(platform))
}

pub fn tonal_rules() -> &'static F {
    DATA.as_ref().map_or(&F::Null, |data| data.at("tonal"))
}

fn seeded(seed: &F, style: Option<&str>, mode: &str, contrast: &F) -> Option<F> {
    if present(contrast) && contrast.number() != Some(0.) {
        return None;
    }
    let rgb = bytes(&written(seed)?)?;
    tonal::scheme(
        rgb,
        style.map(last).unwrap_or("tonalSpot"),
        mode,
        tonal_rules(),
        |[r, g, b]| F::Text(format!("#{r:02x}{g:02x}{b:02x}")),
    )
}

fn followed(colors: &F, aliases: &F) -> F {
    let mut out = F::object([]);
    for (key, path) in aliases.pairs() {
        if let Some(value) = path.text().and_then(|k| colors.field(k)) {
            out.put(key, value.clone())
        }
    }
    merge(&out, colors)
}

fn completed(colors: &F, aliases: &F) -> F {
    let mut out = F::object([]);
    for (key, _) in aliases.pairs() {
        let mut name = key.as_str();
        for _ in 0..=aliases.pairs().len() {
            if let Some(value) = colors.field(name) {
                out.put(key, value.clone());
                break;
            }
            let Some(next) = aliases.string(name) else {
                break;
            };
            name = next
        }
    }
    merge(&out, colors)
}

#[derive(Clone)]
pub(super) struct Scheme {
    pub mode: String,
    pub colors: F,
    pub read: Vec<String>,
}

pub(super) fn pairs(looks: &[Scheme]) -> F {
    let mut out = F::object([]);
    for scheme in looks {
        for (token, value) in scheme.colors.pairs() {
            let mut pair = out.field(token).cloned().unwrap_or_else(|| F::object([]));
            pair.put(&scheme.mode, value.clone());
            out.put(token, pair);
        }
    }
    out
}

pub fn seed_colors(platform: &str, seed: &F) -> Option<F> {
    let mut looks = vec![];
    for mode in ["light", "dark"] {
        let made = seeded(seed, None, mode, &F::Null)?;
        looks.push(Scheme {
            mode: mode.into(),
            colors: followed(&made, rules(platform).at("follows")),
            read: vec![],
        })
    }
    Some(pairs(&looks))
}

fn given<'a>(object: &'a F, rule: &F, key: &str) -> &'a F {
    rule.string(key).map_or(&F::Null, |k| object.at(k))
}

pub(super) struct Reader<'a> {
    pub rules: &'a F,
    pub tree: &'a Tree<'a>,
    pub looks: &'a Looks,
}

impl Reader<'_> {
    fn scheme(
        &self,
        node: &F,
        around: Option<&Scheme>,
        brightness: Option<&str>,
    ) -> Option<(String, F)> {
        let class = name(node);
        let copy = class.ends_with(".copyWith") || class.ends_with(".copy");
        let maker = if copy {
            &F::Null
        } else {
            self.tree.lookup(self.rules.at("makes"), class)
        };
        if !copy && !present(maker) {
            return None;
        }
        let args = node.at("arguments");
        let mode = args
            .string("brightness")
            .map(last)
            .or_else(|| maker.string("scheme"))
            .or(brightness)
            .or_else(|| around.filter(|_| copy).map(|a| a.mode.as_str()))
            .unwrap_or("light");
        let mut colors = if maker.has("seed") {
            seeded(
                given(args, maker, "seed"),
                given(args, maker, "style").text(),
                mode,
                given(args, maker, "contrast"),
            )?
        } else if copy {
            around
                .map(|a| a.colors.clone())
                .unwrap_or_else(|| F::object([]))
        } else {
            merge(&F::Null, maker.at("colors"))
        };
        for (k, v) in args.pairs() {
            if !present(v)
                || k == "brightness"
                || ["seed", "style", "contrast"]
                    .iter()
                    .any(|key| maker.string(key) == Some(k))
            {
                continue;
            }
            colors.put(
                self.rules.at("names").string(k).unwrap_or(k),
                text(&written(v)?),
            )
        }
        if !copy {
            colors = completed(&colors, self.rules.at("absent"))
        }
        Some((mode.into(), colors))
    }

    pub fn read(&self, theme: &F, class: &str, around: Option<&Scheme>) -> Option<Scheme> {
        if !present(self.rules) {
            return None;
        }
        let node = given(theme, self.rules, "scheme");
        let seed = given(theme, self.rules, "seed");
        let brightness = given(theme, self.rules, "brightness")
            .text()
            .map(last)
            .or_else(|| self.rules.at("themes").string(class));
        let mode = brightness.unwrap_or("light");
        let made = if node.string("type").is_some() {
            self.scheme(node, around, brightness)
        } else if present(seed) {
            seeded(seed, None, mode, &F::Null).map(|colors| (mode.to_owned(), colors))
        } else {
            Some((mode.into(), F::object([])))
        };
        let mut read = vec![];
        let (mode, mut colors) = if let Some((mode, colors)) = made {
            read.extend(
                ["scheme", "seed"]
                    .into_iter()
                    .filter_map(|k| self.rules.string(k))
                    .map(String::from),
            );
            (
                brightness.map_or(mode, String::from),
                followed(&colors, self.rules.at("follows")),
            )
        } else {
            (brightness.unwrap_or_default().into(), F::object([]))
        };
        read.extend(self.rules.string("brightness").map(String::from));
        for key in self.rules.at("own").items().iter().filter_map(F::text) {
            if let Some(color) = written(theme.at(key)) {
                colors.put(key, text(&color));
                read.push(key.into())
            }
        }
        Some(Scheme { mode, colors, read })
    }

    fn color(&self, value: &F, mode: &str) -> Option<String> {
        let rule = self.rules.at("beside");
        let constants = rule.at("constants");
        if let Some(class) = value.string("type") {
            let key = rule.at("dynamic").at(class).string(mode)?;
            return written(value.at("arguments").at(key));
        }
        if let Some(prefix) = constants.string("of")
            && value
                .text()
                .is_some_and(|s| s.starts_with(&format!("{prefix}.")))
        {
            let name = word(value);
            let key = constants.at("same").string(name).unwrap_or(name);
            return written(&text(self.looks.color(rule.string("look")?, key, mode)?));
        }
        written(value)
    }

    pub fn beside(&self, theme: &F, around: &[Scheme]) -> (Vec<Scheme>, Vec<String>) {
        let modes = if let Some(bright) = theme.string("brightness") {
            vec![last(bright)]
        } else if around.is_empty() {
            vec!["light", "dark"]
        } else {
            around.iter().map(|a| a.mode.as_str()).collect()
        };
        let mut read = vec!["brightness".into()];
        let mut looks = modes
            .iter()
            .map(|mode| {
                let colors = around
                    .iter()
                    .find(|a| a.mode == *mode)
                    .map_or_else(|| F::object([]), |a| a.colors.clone());
                Scheme {
                    mode: (*mode).into(),
                    colors,
                    read: vec![],
                }
            })
            .collect::<Vec<_>>();
        for (key, token) in self.rules.at("beside").at("names").pairs() {
            let Some(name) = token.text() else { continue };
            let Some(value) = theme.field(key).filter(|v| present(v)) else {
                continue;
            };
            let Some(colors) = modes
                .iter()
                .map(|mode| self.color(value, mode))
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            read.push(key.clone());
            for (scheme, color) in looks.iter_mut().zip(colors) {
                scheme.colors.put(name, text(&color))
            }
        }
        (looks, read)
    }

    fn taken(&self, look: &str, mode: &str, colors: &F, takes: &F) -> F {
        let mut out = F::object([]);
        for (key, v) in takes.pairs() {
            if let Some(name) = v.text()
                && let Some(color) = colors
                    .string(name)
                    .or_else(|| self.looks.color(look, name, mode))
            {
                out.put(key, text(color))
            }
        }
        out
    }

    pub fn inside(&self, theme: &F, looks: &[Scheme]) -> Option<super::Beside> {
        let rule = self.rules.at("beside").at("inside");
        let key = rule.string("argument")?;
        let look = rule.string("look")?;
        let data = theme.at(key).at("arguments");
        let from = looks
            .iter()
            .map(|s| {
                let colors = if s
                    .read
                    .iter()
                    .any(|n| Some(n.as_str()) == self.rules.string("scheme"))
                {
                    self.taken(look, &s.mode, &s.colors, rule.at("takes"))
                } else {
                    F::object([])
                };
                Scheme {
                    mode: s.mode.clone(),
                    colors,
                    read: vec![],
                }
            })
            .collect::<Vec<_>>();
        let (looks, read) = self.beside(data, &from);
        let unread = data
            .pairs()
            .iter()
            .filter(|(n, _)| !read.contains(n))
            .map(|(k, _)| k.clone())
            .collect();
        Some(super::Beside {
            data: data.clone(),
            looks,
            argument: Some(key.into()),
            unread,
        })
    }

    pub fn outside(&self, theme: &F, looks: &[Scheme]) -> Vec<Scheme> {
        let rule = self.rules.at("beside");
        let look = rule.string("look").unwrap_or_default();
        let mode = theme.string("brightness").map(last).unwrap_or("light");
        let colors = looks
            .iter()
            .find(|s| s.mode == mode)
            .map_or(&F::Null, |s| &s.colors);
        let outside = rule.at("outside");
        let taken = self.taken(look, mode, colors, outside.at("takes"));
        let key = outside.string("seed").unwrap_or_default();
        let value = colors
            .string(key)
            .or_else(|| self.looks.color(look, key, mode))
            .unwrap_or_default();
        let base = seeded(&text(value), None, mode, &F::Null).unwrap_or(F::Null);
        let colors = followed(&merge(&base, &taken), self.rules.at("follows"));
        vec![Scheme {
            mode: mode.into(),
            colors,
            read: vec![],
        }]
    }
}
