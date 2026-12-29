//! The measured cases of one host with the tokens and glyphs that the builders register.
use super::*;
use crate::builders::Measurements;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

/// A token entry can be shared: a color that is said to be like another one follows it.
pub(crate) type Entry = Rc<RefCell<F>>;
type Shared<T> = Rc<RefCell<T>>;

#[derive(Clone)]
pub(crate) struct System {
    pub tokens: F,
    pub window: Pair,
}
#[derive(Clone)]
pub(crate) struct Facts {
    cases: Rc<BTreeMap<String, F>>,
    pub colors: Rc<F>,
    pub spacing: Rc<F>,
    pub system: Option<System>,
    pub ink_of_mac: String,
    tokens: Shared<Vec<(String, Entry)>>,
    inactive: Shared<F>,
    glyphs: Shared<F>,
}
/// How a color of a picture becomes a token.
#[derive(Clone, Copy, Default)]
pub(crate) struct Shade<'a> {
    pub field: Option<&'a str>,
    pub under: Option<&'a Pair>,
    /// The picture has no inactive window, or none that shows the color.
    pub steady: bool,
    /// Never one of the system's colors, even where it looks the same.
    pub apart: bool,
}
impl Shade<'_> {
    pub const COLOR: Self = Shade {
        field: Some("color"),
        under: None,
        steady: false,
        apart: false,
    };
}

pub(crate) fn colors_of(entry: &F) -> Read<Pair> {
    Ok([entry.s("light")?.to_owned(), entry.s("dark")?.to_owned()])
}
fn same_colors(a: &F, b: &F) -> bool {
    SCHEMES.iter().all(|scheme| a.at(scheme) == b.at(scheme))
}
fn colored(colors: &Pair, source: &str) -> F {
    obj! { light: &colors[0], dark: &colors[1], source: source }
}

impl Facts {
    pub fn new(measured: &F, system: Option<System>) -> Self {
        Self {
            cases: Rc::new(measured.at("cases").pairs().iter().cloned().collect()),
            colors: Rc::new(measured.at("colors").clone()),
            spacing: Rc::new(measured.at("system").at("spacing").clone()),
            system,
            ink_of_mac: String::new(),
            tokens: Rc::default(),
            inactive: Rc::new(RefCell::new(obj! {})),
            glyphs: Rc::new(RefCell::new(obj! {})),
        }
    }
    /// The cases of another host that register in the same table.
    pub fn beside(&self, measured: &F, system: System) -> Self {
        let own = Self::new(measured, Some(system));
        Self {
            cases: own.cases,
            colors: own.colors,
            spacing: own.spacing,
            system: own.system,
            ..self.clone()
        }
    }
    pub fn of(&self, id: &str) -> Read<&F> {
        self.cases
            .get(id)
            .ok_or_else(|| format!("no measured case {id}"))
    }
    pub fn has(&self, id: &str) -> bool {
        self.cases.contains_key(id)
    }
    pub fn parts(&self, id: &str) -> Read<&F> {
        Ok(self.of(id)?.at("parts"))
    }
    pub fn frame(&self, id: &str) -> Read<Rect> {
        self.of(id)?.at("geometry").at("frame").rect()
    }
    /// A probe as the picture shows it, or nothing.
    pub fn seen(&self, id: &str, name: &str, scene: &str) -> Read<&F> {
        Ok(self.of(id)?.at("scenes").at(scene).at("measured").at(name))
    }
    /// A probe that must be there, with its own numbers rounded.
    pub fn probe_in(&self, id: &str, name: &str, scene: &str) -> Read<F> {
        let found = self
            .of(id)?
            .at("scenes")
            .at(scene)
            .at("measured")
            .field(name);
        let found = found.ok_or_else(|| format!("{id} has no {name} in {scene}"))?;
        let near = |value: &F| {
            value
                .number()
                .map_or_else(|| value.clone(), |n| F::numeric(round(n)))
        };
        Ok(if found.is_object() {
            F::Record(
                found
                    .pairs()
                    .iter()
                    .map(|(key, value)| (key.clone(), near(value)))
                    .collect(),
            )
        } else {
            near(found)
        })
    }
    pub fn probe(&self, id: &str, name: &str) -> Read<F> {
        self.probe_in(id, name, "light")
    }
    pub fn place(&self, id: &str, name: &str) -> Read<Rect> {
        self.probe(id, name)?.rect()
    }

    pub fn window(&self) -> Read<&Pair> {
        self.system
            .as_ref()
            .map(|system| &system.window)
            .ok_or_else(|| "no system colors".to_owned())
    }
    pub fn system_token(&self, seen: &Pair, under: Option<&Pair>) -> Option<&str> {
        let system = self.system.as_ref()?;
        let base = under.unwrap_or(&system.window);
        let shows = |entry: &F| {
            (0..2).all(|i| {
                let color = channels(entry.string(SCHEMES[i]).unwrap_or("undefined"));
                near(over(color, channels(&base[i])), channels(&seen[i]))
            })
        };
        system
            .tokens
            .pairs()
            .iter()
            .find(|(_, entry)| shows(entry))
            .map(|(key, _)| key.as_str())
    }
    pub fn shade(&self, token: &str, id: &str, name: &str, how: Shade) -> Read<String> {
        let read = |scene: &str| -> Read<String> {
            let seen = self.probe_in(id, name, scene)?;
            let color = how.field.map_or(&seen, |field| seen.at(field));
            color
                .text()
                .map(str::to_owned)
                .ok_or_else(|| format!("{id} has no color of {name} in {scene}"))
        };
        let active = [read("light")?, read("dark")?];
        let inactive = if how.steady {
            active.clone()
        } else {
            [read("light-inactive")?, read("dark-inactive")?]
        };
        let changes = active != inactive;
        if !changes
            && !how.apart
            && let Some(system) = self.system_token(&active, how.under)
        {
            return Ok(format!("${system}"));
        }
        let known = self.token(token).is_some();
        self.add(token, colored(&active, "measured"))?;
        if known && changes != self.inactive.borrow().has(token) {
            return Err(format!("token {token} has two inactive values"));
        }
        if changes {
            let twin = format!("{token}Inactive");
            self.add(&twin, colored(&inactive, "measured"))?;
            self.inactive.borrow_mut().put(token, text(&twin));
        }
        Ok(format!("${token}"))
    }
    /// The color of a probe itself.
    pub fn color(&self, token: &str, id: &str, name: &str) -> Read<String> {
        self.shade(token, id, name, Shade::default())
    }
    /// The color that a probe names beside its place.
    pub fn color_of(&self, token: &str, id: &str, name: &str) -> Read<String> {
        self.shade(token, id, name, Shade::COLOR)
    }
    /// The color that a probe names by this word.
    pub fn color_by(&self, token: &str, id: &str, name: &str, field: &str) -> Read<String> {
        let field = Some(field);
        self.shade(
            token,
            id,
            name,
            Shade {
                field,
                ..Shade::default()
            },
        )
    }
    pub fn color_over(&self, token: &str, id: &str, name: &str, under: &Pair) -> Read<String> {
        self.shade(
            token,
            id,
            name,
            Shade {
                under: Some(under),
                ..Shade::COLOR
            },
        )
    }

    pub fn token(&self, name: &str) -> Option<Entry> {
        self.tokens
            .borrow()
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, entry)| entry.clone())
    }
    pub fn tokens(&self) -> Vec<(String, Entry)> {
        self.tokens.borrow().clone()
    }
    pub fn add(&self, token: &str, entry: F) -> Read<()> {
        self.share(token, Rc::new(RefCell::new(entry)))
    }
    pub fn share(&self, token: &str, entry: Entry) -> Read<()> {
        let mut tokens = self.tokens.borrow_mut();
        let Some((_, known)) = tokens.iter_mut().find(|(key, _)| key == token) else {
            tokens.push((token.to_owned(), entry));
            return Ok(());
        };
        if !same_colors(&known.borrow(), &entry.borrow()) {
            return Err(format!("token {token} has two values"));
        }
        *known = entry;
        Ok(())
    }
    pub fn replace(&self, token: &str, entry: F) {
        for (key, known) in self.tokens.borrow_mut().iter_mut() {
            if key == token {
                *known = Rc::new(RefCell::new(entry.clone()));
            }
        }
    }
    pub fn remove(&self, token: &str) -> Option<Entry> {
        let mut tokens = self.tokens.borrow_mut();
        let at = tokens.iter().position(|(key, _)| key == token)?;
        Some(tokens.remove(at).1)
    }
    pub fn add_pair(&self, token: &str, colors: &Pair, source: &str) -> Read<()> {
        self.add(token, colored(colors, source))
    }
    /// An application replaces this color with a style property of its own.
    pub fn author(&self, token: &str, property: &str) {
        if let Some(entry) = self.token(token) {
            entry.borrow_mut().put("author", text(property));
        }
    }
    pub fn inactive(&self) -> F {
        self.inactive.borrow().clone()
    }
    pub fn has_twin(&self, token: &str, twin: &str) {
        self.inactive.borrow_mut().put(token, text(twin));
    }

    pub fn glyphs(&self) -> F {
        self.glyphs.borrow().clone()
    }
    pub fn has_glyph(&self, name: &str) -> bool {
        self.glyphs.borrow().has(name)
    }
    pub fn draw(&self, name: &str, shape: F) -> Read<()> {
        if self.has_glyph(name) {
            return Err(format!("two glyphs are called {name}"));
        }
        self.glyphs.borrow_mut().put(name, shape);
        Ok(())
    }
    fn system(&self) -> Read<&System> {
        self.system
            .as_ref()
            .ok_or_else(|| "no system colors".to_owned())
    }
}

impl Measurements for Facts {
    fn inactive_token(&self, key: &str, twin: &str) {
        self.has_twin(key, twin);
    }
    fn panel_tint(&self, token: &str, id: &str, name: &str) -> Read<String> {
        let color = self.panel_color(token, id, name, None, true)?;
        self.author(token, "accentColor");
        Ok(color)
    }
    fn panel_color(
        &self,
        token: &str,
        id: &str,
        name: &str,
        field: Option<&str>,
        apart: bool,
    ) -> Read<String> {
        self.shade(
            token,
            id,
            name,
            Shade {
                field,
                apart,
                steady: true,
                under: None,
            },
        )
    }
    fn appkit_window(&self) -> Read<Pair> {
        colors_of(self.colors.at("windowBackgroundColor"))
    }
    fn unique_glyph(&self, key: &str, shape: F) -> Read<()> {
        self.draw(key, shape)
    }
    fn mark_color(&self, token: &str, id: &str, key: &str, under: Option<&F>) -> Read<String> {
        let ground = under.map(colors_of).transpose()?;
        let how = Shade {
            under: ground.as_ref(),
            apart: under.is_none(),
            ..Shade::COLOR
        };
        let color = self.shade(token, id, key, how)?;
        if under.is_none() {
            self.author(token, "accentColor");
        }
        Ok(color)
    }
    fn glyph(&self, key: &str, shape: F) -> Read<()> {
        if self.has_glyph(key) {
            Ok(())
        } else {
            self.draw(key, shape)
        }
    }
    fn system_tint(&self) -> Read<(F, String)> {
        let system = self.system()?;
        Ok((system.tokens.at("tint").clone(), system.window[0].clone()))
    }
    fn decoration_color(&self) -> Read<String> {
        let key = "calendarDecoration";
        let name = self.shade(
            key,
            "calendar.dots",
            "dot.medium",
            Shade {
                apart: true,
                ..Shade::COLOR
            },
        )?;
        let system = self.system()?;
        let fill = system.tokens.at("systemFill");
        let own = self.token(key).ok_or("no calendar decoration")?;
        for (i, scheme) in SCHEMES.into_iter().enumerate() {
            let shown = over(channels(fill.s(scheme)?), channels(&system.window[i]));
            if !near(shown, channels(own.borrow().s(scheme)?)) {
                return Err(format!(
                    "calendarDecoration is not systemFill in the {scheme}"
                ));
            }
        }
        let mut own = own.borrow_mut();
        for part in ["light", "dark", "source"] {
            own.put(part, fill.at(part).clone());
        }
        own.put("author", text("color"));
        Ok(name)
    }
    fn case(&self, id: &str, paths: &[&str]) -> Read<F> {
        self.labeled_case(id, paths, &[])
    }
    fn labeled_case(&self, id: &str, paths: &[&str], labels: &[&str]) -> Read<F> {
        let found = self.of(id)?;
        let mut selected = obj! {};
        for path in paths {
            select(&mut selected, found, path);
        }
        if !labels.is_empty() {
            let wanted = |word: &&F| {
                word.string("text")
                    .is_some_and(|text| labels.contains(&text))
            };
            let words = found.at("parts").at("labels").items().iter().filter(wanted);
            selected.put("parts", obj! { labels: words.cloned().collect::<Vec<_>>() });
        }
        Ok(selected)
    }
    fn color(&self, token: &str, id: &str, probe: &str) -> Read<String> {
        Facts::color(self, token, id, probe)
    }
    fn ink_of_mac(&self) -> Read<String> {
        Ok(self.ink_of_mac.clone())
    }
    fn system_background(&self) -> Read<String> {
        let tokens = &self.system()?.tokens;
        if !tokens.has("label") {
            return Err("the wheel's rows need the label color".to_owned());
        }
        Ok(tokens.at("systemBackground").s("light")?.to_owned())
    }
    fn color_field(&self, token: &str, id: &str, name: &str, field: &str) -> Read<String> {
        self.shade(
            token,
            id,
            name,
            Shade {
                field: Some(field),
                ..Shade::default()
            },
        )
    }
    fn tint(&self, token: &str, id: &str, probe: &str) -> Read<String> {
        let color = self.shade(
            token,
            id,
            probe,
            Shade {
                apart: true,
                ..Shade::default()
            },
        )?;
        self.author(token, "accentColor");
        Ok(color)
    }
    fn add(&self, token: &str, entry: F) -> Read<()> {
        Facts::add(self, token, entry)
    }
    fn ink(&self, token: &str, color: &F) -> Read<String> {
        let system = &self.system()?.tokens;
        if let Some((key, _)) = system
            .pairs()
            .iter()
            .find(|(_, entry)| same_colors(entry, color))
        {
            return Ok(format!("${key}"));
        }
        self.add(token, obj! { _: color, source: "measured" })?;
        Ok(format!("${token}"))
    }
}

/// Copy the value at a path of names, with the records around it.
fn select(into: &mut F, from: &F, path: &str) {
    let (name, rest) = path
        .split_once('/')
        .map_or((path, None), |(name, rest)| (name, Some(rest)));
    let Some(rest) = rest else {
        if let Some(value) = from.field(name) {
            into.put(name, value.clone());
        }
        return;
    };
    let mut inner = into.field(name).cloned().unwrap_or_else(|| obj! {});
    select(&mut inner, from.at(name), rest);
    into.put(name, inner);
}
