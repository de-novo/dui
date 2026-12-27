//! Resolved properties of a single Qt Quick or WinUI object. The frozen
//! inventories identify these receivers by type. Their fields are the
//! public property names, never a search for a matching leaf on another type.
//! A raw member carries its SDK unit. A wrapped dp or em member records
//! a measured model length. The environment can supply qtVersion,
//! logicalDotsPerInchY and devicePixelRatio, or windowsAppSdkVersion,
//! requestedTheme and themeDictionaries. Missing metrics stay unresolved.
//! https://doc.qt.io/qt-6/qtquick-qmlmodule.html
//! https://learn.microsoft.com/windows/windows-app-sdk/api/winrt/microsoft.ui.xaml.controls?view=windows-app-sdk-1.8
use super::F;
use crate::inputs::declarations::defining_rule;

mod gradient;
mod paint;
mod qt;
#[cfg(test)]
mod tests;
mod win;

fn field(value: F) -> F {
    F::object([("value", value)])
}

fn length(value: f64, unit: &str) -> F {
    F::object([("value", F::numeric(value)), ("unit", F::Text(unit.into()))])
}

fn unpack(v: &F) -> Option<(&F, Option<&str>)> {
    if let Some(value) = v.field("value") {
        let unit = match v.field("unit") {
            Some(unit) => Some(unit.text()?),
            None => None,
        };
        if v.pairs().len() != 1 + usize::from(unit.is_some()) {
            return None;
        }
        return Some((value, unit));
    }
    Some((v, None))
}

fn insert(out: &mut F, key: &str, value: F) -> Option<()> {
    if out.has(key) {
        return None;
    }
    out.put(key, value);
    Some(())
}

struct Control<'a> {
    name: &'a str,
    qt: bool,
    env: &'a F,
    writes: &'a [F],
}

impl Control<'_> {
    fn accepts(&self, owner: &F) -> bool {
        let Some(owner) = owner.text() else {
            return false;
        };
        if self.qt {
            owner.strip_prefix("QtQuick.").unwrap_or(owner) == self.name
        } else {
            owner
                .strip_prefix("Microsoft.UI.Xaml.Controls.")
                .or_else(|| owner.strip_prefix("Controls."))
                .unwrap_or(owner)
                == self.name
        }
    }

    fn member(&self, key: &str, arg: &F) -> Option<F> {
        let (v, unit) = unpack(arg)?;
        let write = self.writes.iter().find(|w| {
            w.string("field") == Some(key)
                || w.at("fields")
                    .pairs()
                    .iter()
                    .any(|(_, name)| name.text() == Some(key))
        })?;
        let kind = write.string("kind")?;
        match kind {
            "dp" | "positiveDp" | "signedDp" => {
                if unit.is_some_and(|u| u != "dp") {
                    return None;
                }
                let n = v.number()?;
                if kind == "positiveDp" && n <= 0. || kind == "dp" && n < 0. {
                    return None;
                }
                Some(length(n, "dp"))
            }
            "length" if key == "CharacterSpacing" => win::tracking(v, unit),
            "lengthOrNumber" if key == "lineHeight" && unit == Some("dp") => {
                Some(length(v.number()?, "dp"))
            }
            _ if unit.is_some() => None,
            "rgba" => paint::color(v, self).map(field),
            "axisGradient" => gradient::read(v, self).map(field),
            "fontWeight" => if self.qt {
                qt::weight(v)
            } else {
                win::weight(v)
            }
            .map(field),
            "family" if !self.qt => win::family(v).map(field),
            "keyword" if !self.qt => {
                let value = win::keyword(key, v)?;
                write.at("values").has(value.text()?).then(|| field(value))
            }
            "keyword" if matches!(key, "smooth" | "font.bold" | "font.italic") => {
                matches!(v, F::Bool(_)).then(|| field(v.clone()))
            }
            "keyword" => write.at("values").has(v.text()?).then(|| field(v.clone())),
            "combination" => matches!(v, F::Bool(_)).then(|| field(v.clone())),
            "fontFeatures" | "fontAxes" => qt::settings(kind, v).map(field),
            "positiveInteger" | "lengthOrNumber" => v.number().map(|_| field(v.clone())),
            "family" => v.text().map(|_| field(v.clone())),
            _ => None,
        }
    }
}

fn properties(fact: &F, id: &str) -> Option<F> {
    let (prefix, name) = id.split_once('.')?;
    let control = Control {
        name,
        qt: prefix == "Qt/QtQuick",
        env: fact.at("environment"),
        writes: defining_rule(id)?.writes.as_deref()?,
    };
    if !control.qt
        && control
            .env
            .field("windowsAppSdkVersion")
            .is_some_and(|v| v.text() != Some("1.8"))
    {
        return None;
    }
    if fact.field("owner").is_some_and(|o| !control.accepts(o)) {
        return None;
    }
    let value = fact.field("value")?;
    if !value.is_object() {
        return None;
    }
    let fields = if control.qt {
        qt::members(value, &control)?
    } else {
        win::members(value, &control)?
    };
    let mut out = F::object([]);
    for (key, arg) in fields.pairs() {
        insert(&mut out, key, control.member(key, arg)?)?;
    }
    Some(out)
}

pub(super) fn prepare(fact: &mut F, id: &str) {
    if let Some(members) = properties(fact, id) {
        fact.put("value", members);
    } else {
        fact.assign("value", None);
        fact.put(
            "problem",
            F::Text(format!(
                "Unsupported receiver, property, measurement or value for {id}"
            )),
        );
    }
}
