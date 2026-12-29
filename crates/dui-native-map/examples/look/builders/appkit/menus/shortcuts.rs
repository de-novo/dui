use super::*;
const SHORTCUT: &str = "menu-shortcut";
const BADGE: &str = "menu-badge";
pub(super) struct Along {
    pub start: f64,
    pub column: f64,
    pub level: f64,
    pub submenu: f64,
    pub key_end: f64,
    pub badge_end: f64,
    signs: f64,
    key: f64,
    key_gap: f64,
    badge_gap: f64,
}
impl Along {
    pub fn read(f: &impl Measurements) -> Read<Self> {
        let x = |id, i| value(title(f, id, i)?.at("frame"), "x");
        let start = x(MENU, 0)?;
        let copy = width(f, "menu-icon-state")? - x("menu-icon-state", 0)? - start;
        let paste = width(f, "menu-separator")? - start - start;
        let character = title(f, SHORTCUT, 1)?;
        let key = value(character.at("frame"), "width")?;
        let signs = value(title(f, SHORTCUT, 2)?.at("frame"), "width")?;
        let key_end = width(f, SHORTCUT)? - value(character.at("frame"), "x")? - key;
        let badge = sample(f, BADGE, "badge1")?;
        let w = width(f, BADGE)?;
        let badge_end = round(w - value(&badge, "x")? - value(&badge, "width")?);
        let column = x("menu-states", 0)?;
        Ok(Self {
            start,
            column,
            level: x("menu-level", 1)? - start,
            submenu: start + width(f, "menu-submenu")? - width(f, MENU)?,
            signs,
            key,
            key_end,
            key_gap: width(f, HIGHLIGHT)? - column - copy - signs - key - key_end,
            badge_end,
            badge_gap: round(w - start - paste - value(&badge, "width")? - badge_end),
        })
    }
    pub fn badge(&self, f: &impl Measurements) -> Read<F> {
        let h = value(&sample(f, BADGE, "badge0")?, "height")?;
        let label = title(f, BADGE, 1)?;
        let font = label
            .at("runs")
            .items()
            .first()
            .ok_or("missing badge font")?
            .at("font");
        let style = F::object([
            ("marginStart", number(self.badge_gap)),
            ("height", number(h)),
            ("borderRadius", number(h / 2.)),
            ("paddingX", number(8.)),
            ("alignItems", text("center")),
            ("textWidthRounding", text("none")),
            ("fontSize", font.at("pointSize").clone()),
            ("fontWeight", font.at("weight").clone()),
            ("background", ink(f, "menuBadge", BADGE, "badge0")?),
        ]);
        Ok(F::object([
            ("name", text("badge")),
            ("source", text("measured")),
            ("only", words(&["slot:badge"])),
            ("style", style),
            ("slot", text("badge")),
        ]))
    }
    pub fn keys(&self, f: &impl Measurements) -> Read<[F; 2]> {
        let color = token(&title(f, SHORTCUT, 1)?)?;
        let part = |name: &str, mut style: F| -> Read<F> {
            style.put("color", color.clone());
            Ok(F::object([
                ("name", text(name)),
                ("source", text("measured")),
                ("only", words(&[&format!("slot:{name}")])),
                ("style", style),
                ("when", list(inks(f)?)),
                ("slot", text(name)),
            ]))
        };
        let signs = F::object([
            ("marginStart", number(self.key_gap)),
            ("shrink", number(0.)),
            ("minWidth", number(self.signs)),
            ("paddingX", number(2.)),
            ("justifyContent", text("end")),
            ("letterSpacing", number(1.13)),
            ("textWidthRounding", text("none")),
        ]);
        let key = F::object([
            ("shrink", number(0.)),
            ("minWidth", number(self.key)),
            ("paddingEnd", number(4.)),
        ]);
        Ok([part("shortcut-modifiers", signs)?, part("shortcut", key)?])
    }
}
