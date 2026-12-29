//! Flutter 3.50.4, packages/flutter/lib/src/material. A control reads the
//! closest component theme as a whole (*Theme.of), then resolves its members
//! against the widget. Keep the SDK argument and its source in the host until
//! it reaches the existing leaf converter and part/state rules.
//!
//! See button_style_button.dart (effectiveValue and effectiveIconColor),
//! input_decorator.dart (InputDecoration.applyDefaults), chip.dart
//! (RawChip.build) and choice_chip.dart (ChoiceChip.build).
use super::F;
use serde::Serialize;
use serde_json::Value;

#[cfg(test)]
mod appearance_tests;
mod borders;
mod cupertino;
mod sliders;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Button(&'static str),
    Chip,
    Field,
}

use Family::{Button, Chip, Field};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    App,
    Local,
    Adjusted,
    Widget,
}
use Layer::{Adjusted, App, Local, Widget};

struct Receiver<'a> {
    family: Family,
    class: &'a str,
    icon: bool,
}

fn receiver(node: &F) -> Option<Receiver<'_>> {
    let name = node.string("type")?.strip_prefix("material.")?;
    let class = name.split('.').next()?;
    let kind = node.string("kind")?;
    let family = match (kind, name) {
        ("button", "ElevatedButton" | "ElevatedButton.icon") => Button("ElevatedButton"),
        (
            "button",
            "FilledButton" | "FilledButton.icon" | "FilledButton.tonal" | "FilledButton.tonalIcon",
        ) => Button("FilledButton"),
        ("button", "OutlinedButton" | "OutlinedButton.icon") => Button("OutlinedButton"),
        ("button", "TextButton" | "TextButton.icon") => Button("TextButton"),
        (
            "icon-button",
            "IconButton" | "IconButton.filled" | "IconButton.filledTonal" | "IconButton.outlined",
        ) => Button("IconButton"),
        (
            "chip",
            "Chip"
            | "RawChip"
            | "InputChip"
            | "ActionChip"
            | "ChoiceChip"
            | "FilterChip"
            | "ActionChip.elevated"
            | "ChoiceChip.elevated"
            | "FilterChip.elevated",
        ) => Chip,
        ("text-field", "TextField" | "TextFormField" | "InputDecorator") => Field,
        _ => return None,
    };
    Some(Receiver {
        family,
        class,
        icon: class == "IconButton"
            || (node.at("hasIcon") == &F::Bool(true)
                && (name.ends_with(".icon") || name.ends_with(".tonalIcon"))),
    })
}

// Each receiver has its own inherited theme. An unrelated theme cannot
// supply even a leaf with an identical spelling.
fn bundle(path: &str, receiver: &Receiver<'_>) -> Option<(Family, Layer, bool)> {
    let (owner, field) = path.split_once('.')?;
    let (family, layer) = match (owner, field) {
        ("ThemeData", "chipTheme") => (Chip, App),
        ("ChipTheme", "data") => (Chip, Local),
        ("ThemeData", "inputDecorationTheme") => (Field, App),
        ("InputDecorationTheme", "data") => (Field, Local),
        ("TextField" | "InputDecorator", "decoration") => (Field, Widget),
        ("ButtonStyleButton", "style") => (receiver.family, Widget),
        ("IconButton", "style") => (Button("IconButton"), Widget),
        _ => {
            for (class, app) in [
                ("TextButton", "textButtonTheme"),
                ("ElevatedButton", "elevatedButtonTheme"),
                ("FilledButton", "filledButtonTheme"),
                ("OutlinedButton", "outlinedButtonTheme"),
                ("IconButton", "iconButtonTheme"),
            ] {
                if owner == "ThemeData" && field == app {
                    return Some((Button(class), App, true));
                }
                if owner.strip_suffix("Theme") == Some(class) && field == "data" {
                    return Some((Button(class), Local, true));
                }
                if owner.strip_suffix("ThemeData") == Some(class) && field == "style" {
                    return Some((Button(class), Local, false));
                }
            }
            return None;
        }
    };
    Some((family, layer, false))
}

#[derive(Clone, Debug, Serialize)]
pub struct Pick {
    index: usize,
    path: String,
    // Named argument keys, from the outer holder to the selected member.
    keys: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    replacement: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    without: Option<&'static str>,
}

impl Pick {
    fn new(index: usize, path: &str) -> Self {
        Self {
            index,
            path: path.into(),
            keys: vec![],
            problem: None,
            replacement: None,
            without: None,
        }
    }

    fn invalid(mut self, reason: &'static str) -> Self {
        self.problem = Some(reason);
        self
    }
}

#[derive(Default, Serialize)]
pub struct Styles {
    facts: Vec<Pick>,
    arguments: BTreeMap<String, Value>,
}

impl Pick {
    fn argument<'a>(&self, facts: &'a [F]) -> &'a F {
        self.keys
            .iter()
            .fold(&facts[self.index], |arg, k| arg.at("value").at(k))
    }

    fn child(&self, key: &str, path: String) -> Self {
        let mut keys = self.keys.clone();
        keys.push(key.to_owned());
        Self {
            index: self.index,
            path,
            keys,
            problem: None,
            replacement: None,
            without: None,
        }
    }
}

fn flutter_path(fact: &F) -> Option<&str> {
    if fact.string("platform") != Some("Flutter") || fact.has("on") {
        return None;
    }
    fact.string("path")
}

pub fn control_styles(node: &F) -> Option<Styles> {
    let mut styles = match (node.string("kind")?, node.string("type")?) {
        ("slider", "material.Slider") => sliders::select(node, false)?,
        ("range-slider", "material.RangeSlider") => sliders::select(node, true)?,
        (
            "button",
            "cupertino.CupertinoButton"
            | "cupertino.CupertinoButton.filled"
            | "cupertino.CupertinoButton.tinted",
        ) => cupertino::select(node)?,
        _ => Styles {
            facts: material_styles(node)?,
            ..Styles::default()
        },
    };
    styles.facts.sort_by_key(|p| p.index);
    Some(styles)
}

struct Member<'a> {
    pick: Pick,
    name: &'a str,
    state: Option<&'a str>,
    layer: Layer,
}

fn argument(arg: &F) -> bool {
    arg.has("value")
        && arg
            .pairs()
            .iter()
            .all(|(k, _)| matches!(k.as_str(), "value" | "unit" | "problem"))
}

fn dimension(value: &F) -> Option<f64> {
    let number = if argument(value)
        && !value.has("problem")
        && (!value.has("unit") || value.string("unit") == Some("dp"))
    {
        value.at("value")
    } else {
        value
    };
    number.number().filter(|n| n.is_finite() && *n >= 0.)
}

fn absent(arg: &F) -> bool {
    if arg.has("unit") || arg.has("problem") {
        return false;
    }
    let value = arg.at("value");
    if value.has("type") {
        let mut fact = arg.clone();
        fact.put("platform", F::Text("Flutter".into()));
        return crate::inputs::every_state(fact).field("value") == Some(&F::Null);
    }
    arg.field("value") == Some(&F::Null)
}

fn direct<'a>(path: &'a str, receiver: &Receiver<'_>) -> Option<(Layer, &'a str)> {
    let (owner, name) = path.split_once('.')?;
    let layer = match receiver.family {
        Button(_) if owner == "ButtonStyle" => Widget,
        Button("IconButton")
            if owner == "IconButton"
                && matches!(name, "iconSize" | "padding" | "alignment" | "color") =>
        {
            return Some((
                Adjusted,
                if name == "color" {
                    "foregroundColor"
                } else {
                    name
                },
            ));
        }
        Chip if owner == receiver.class => Widget,
        Chip if owner == "ChipThemeData" => Local,
        Field if owner == "InputDecoration" => Widget,
        Field if matches!(owner, "InputDecorationThemeData" | "InputDecorationTheme") => Local,
        Button(_) | Chip | Field => return None,
    };
    Some((layer, name))
}

fn members<'a>(receiver: &Receiver<'_>, facts: &'a [F]) -> Option<(Vec<Member<'a>>, Vec<Pick>)> {
    let mut members = vec![];
    let mut rest = vec![];
    let mut found = false;
    let mut local = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for (index, fact) in facts.iter().enumerate().rev() {
        let path = fact.string("path").unwrap_or_default();
        let pick = Pick::new(index, path);
        let Some(key) = path
            .strip_prefix("material.")
            .filter(|_| fact.string("platform") == Some("Flutter") && !fact.has("on"))
        else {
            rest.push(pick);
            continue;
        };
        let state = fact.string("state");
        let Some((family, layer, wrapped)) = bundle(key, receiver) else {
            if let Some((layer, name)) = direct(key, receiver) {
                found |= receiver.family == Field && borders::typed(name, fact);
                if seen.insert((path, state)) && !absent(fact) {
                    if layer == Local {
                        local.insert(state);
                    }
                    members.push(Member {
                        pick,
                        name,
                        state,
                        layer,
                    });
                }
            } else {
                rest.push(pick);
            }
            continue;
        };
        found = true;
        let matches_widget = match key {
            "TextField.decoration" => receiver.class == "TextField",
            "InputDecorator.decoration" => receiver.class == "InputDecorator",
            "ButtonStyleButton.style" => {
                matches!(receiver.family, Button(class) if class != "IconButton")
            }
            _ => true,
        };
        if family != receiver.family || !matches_widget {
            rest.push(pick.invalid("The Flutter style does not belong to this control"));
            continue;
        }
        if !seen.insert((path, state)) || absent(fact) {
            continue;
        }
        let mut value = fact.at("value");
        if !value.is_object() || fact.has("unit") || fact.has("problem") {
            rest.push(pick.invalid("Invalid Flutter control style"));
            continue;
        }
        if layer == Local {
            local.insert(state);
        }
        if wrapped {
            if value.pairs().iter().any(|(k, _)| k != "style") {
                rest.push(pick.invalid("Unknown Flutter button theme member"));
                continue;
            }
            let Some(arg) = value.field("style") else {
                continue;
            };
            if absent(arg) {
                continue;
            }
            if !argument(arg)
                || arg.has("unit")
                || arg.has("problem")
                || !arg.at("value").is_object()
            {
                rest.push(pick.invalid("Invalid Flutter button theme style"));
                continue;
            }
            value = arg.at("value");
        }
        let owner = match family {
            Button(_) => "ButtonStyle",
            Chip => "ChipThemeData",
            Field if layer == Widget => "InputDecoration",
            Field => "InputDecorationThemeData",
        };
        for (name, arg) in value.pairs().iter().rev() {
            let mut leaf = Pick::new(index, &format!("material.{owner}.{name}"));
            if !argument(arg) || name.is_empty() || name.contains(['.', '/']) {
                rest.push(Pick::new(index, path).invalid("Invalid Flutter control style member"));
                continue;
            }
            if absent(arg) {
                continue;
            }
            if wrapped {
                leaf.keys.push("style".into())
            }
            leaf.keys.push(name.clone());
            members.push(Member {
                pick: leaf,
                name,
                state,
                layer,
            });
        }
    }
    if !found {
        return None;
    }
    members.retain(|m| m.layer != App || !(local.contains(&None) || local.contains(&m.state)));
    members.reverse();
    rest.reverse();
    Some((members, rest))
}

/// The widget writes individual values over its chosen theme. A chip's
/// label is merged, so the theme still supplies its other text properties.
fn material_styles(node: &F) -> Option<Vec<Pick>> {
    let receiver = receiver(node)?;
    let facts = node.at("facts").items();
    let (members, mut out) = members(&receiver, facts)?;
    // A null TextField.decoration removes the InputDecorator altogether.
    if receiver.class == "TextField"
        && (node.at("decorationRemoved") == &F::Bool(true)
            || facts
                .iter()
                .rev()
                .find(|f| {
                    f.string("platform") == Some("Flutter")
                        && f.string("path") == Some("material.TextField.decoration")
                        && !f.has("on")
                })
                .is_some_and(absent))
    {
        return Some(out);
    }
    let merges =
        |name: &str, layer| receiver.family == Chip && layer == Widget && name == "labelStyle";
    let mut winners: BTreeMap<_, usize> = BTreeMap::new();
    for (index, member) in members.iter().enumerate() {
        let key = (member.name, member.state, merges(member.name, member.layer));
        if winners
            .get(&key)
            .is_none_or(|&old| members[old].layer <= member.layer)
        {
            winners.insert(key, index);
        }
    }
    // ButtonStyleButton considers both icon colors before either foreground.
    // IconButton.build first merges its own arguments with the widget style
    // and promotes that foreground to an icon color (icon_button.dart:740).
    let mut icons = BTreeSet::new();
    if receiver.icon {
        for (&(name, state, _), &index) in &winners {
            if name != "foregroundColor" {
                continue;
            }
            let icon = winners.get(&("iconColor", state, false)).copied();
            if icon.is_none_or(|i| {
                receiver.class == "IconButton"
                    && members[index].layer >= Adjusted
                    && members[i].layer < Adjusted
            }) {
                icons.insert(index);
            }
        }
    }
    for (i, member) in members.into_iter().enumerate() {
        let Member {
            pick,
            name,
            state,
            layer,
        } = member;
        let slot = merges(name, layer);
        if winners.get(&(name, state, slot)) != Some(&i) {
            continue;
        }
        if receiver.family == Chip
            && name == "secondaryLabelStyle"
            && (receiver.class != "ChoiceChip"
                || winners.contains_key(&("labelStyle", state, true)))
        {
            continue;
        }
        if name == "iconColor"
            && winners
                .get(&("foregroundColor", state, false))
                .is_some_and(|j| icons.contains(j))
        {
            continue;
        }
        if icons.contains(&i) {
            let mut icon = Pick::new(pick.index, "material.ButtonStyle.iconColor");
            icon.keys.clone_from(&pick.keys);
            out.push(icon);
        }
        if receiver.family == Field && borders::typed(name, pick.argument(facts)) {
            out.push(borders::resolved(pick, facts, node));
        } else {
            out.push(pick)
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn fact(path: &str, value: Value) -> Value {
        json!({"platform":"Flutter","path":format!("material.{path}"),"value":value})
    }

    fn selected(kind: &str, class: &str, facts: Vec<Value>) -> Vec<Pick> {
        let node: F = serde_json::from_value(json!({
            "kind":kind,"type":format!("material.{class}"),"facts":facts,"hasIcon":true
        }))
        .expect("control");
        control_styles(&node).expect("control style").facts
    }

    fn style(size: i32) -> Value {
        json!({"textStyle":{"value":{"fontSize":{"value":size,"unit":"dp"}}}})
    }

    #[test]
    fn a_selected_state_property_keeps_its_typed_value_and_unit() {
        let db = crate::inputs::INPUTS.as_ref().expect("native inputs");
        for size in [0, 16, 25] {
            let theme = fact(
                "ThemeData.iconButtonTheme",
                json!({"style":{"value":{"iconSize":{"value":{
                    "type":"widgets.WidgetStatePropertyAll","arguments":{"value":{"value":size,"unit":"dp"}}
                }}}}}),
            );
            let picks = selected("icon-button", "IconButton", vec![theme.clone()]);
            let [pick] = picks.as_slice() else {
                panic!("one icon size")
            };
            let arg = pick
                .keys
                .iter()
                .fold(&theme, |value, key| &value["value"][key.as_str()]);
            let fact: F = serde_json::from_value(
                json!({"platform":"Flutter","path":pick.path,"value":arg["value"]}),
            )
            .expect("icon size");
            let leaves = db.expand(&db.resolve(&[fact], &F::Null));
            let [leaf] = leaves.as_slice() else {
                panic!("one icon leaf")
            };
            assert_eq!(leaf.string("on"), Some("icon"));
            assert_eq!(leaf.at("value").number(), Some(f64::from(size)));
            assert_eq!(leaf.string("unit"), Some("dp"));
            assert_eq!(
                db.lookup(&format!("Flutter/{}", pick.path)).2,
                "Flutter/widgets.Icon.size"
            );
        }
    }

    #[test]
    fn closest_theme_replaces_the_whole_app_theme_then_the_widget_replaces_one_member() {
        let app = fact(
            "ThemeData.textButtonTheme",
            json!({"style":{"value":style(20)}}),
        );
        let theme = fact(
            "TextButtonTheme.data",
            json!({"style":{"value":{
                "iconSize":{"value":18,"unit":"dp"},"textStyle":{"value":{"fontWeight":{"value":700}}}
            }}}),
        );
        let own = fact("ButtonStyleButton.style", style(13));
        let picks = selected("button", "TextButton.icon", vec![own, app.clone(), theme]);
        assert_eq!(picks.len(), 2);
        assert_eq!(picks[0].index, 0);
        assert_eq!(picks[0].path, "material.ButtonStyle.textStyle");
        assert_eq!(picks[0].keys, ["textStyle"]);
        assert_eq!(picks[1].index, 2);
        assert_eq!(picks[1].keys, ["style", "iconSize"]);
        let empty = fact("TextButtonTheme.data", json!({}));
        assert!(selected("button", "TextButton", vec![app, empty]).is_empty());
    }

    #[test]
    fn removed_values_restore_the_theme_and_a_state_is_a_separate_choice() {
        let theme = fact("FilledButtonThemeData.style", style(18));
        let mut pressed = fact("ButtonStyle.textStyle", json!({"fontWeight":{"value":600}}));
        pressed["state"] = json!("pressed");
        let earlier = fact("ButtonStyleButton.style", style(21));
        for value in [
            Value::Null,
            json!({"type":"widgets.WidgetStatePropertyAll","arguments":{"value":{"value":null}}}),
        ] {
            let removed = fact(
                "ButtonStyleButton.style",
                json!({"textStyle":{"value":value}}),
            );
            let picks = selected(
                "button",
                "FilledButton.tonal",
                vec![earlier.clone(), theme.clone(), pressed.clone(), removed],
            );
            assert_eq!(picks.iter().map(|p| p.index).collect::<Vec<_>>(), [1, 2]);
        }
    }

    #[test]
    fn wrong_or_missing_receiver_and_malformed_members_cannot_supply_a_style() {
        let theme = fact(
            "ThemeData.outlinedButtonTheme",
            json!({"style":{"value":style(19)}}),
        );
        for node in [
            json!({"kind":"button"}),
            json!({"kind":"button","type":"app.OutlinedButton"}),
            json!({"kind":"chip","type":"material.OutlinedButton"}),
        ] {
            let mut node = node;
            node["facts"] = json!([theme]);
            assert!(
                control_styles(&serde_json::from_value(node).expect("invalid context")).is_none()
            );
        }
        let bad = fact("ButtonStyleButton.style", json!({"textStyle":42}));
        let other = selected("button", "ElevatedButton", vec![theme, bad]);
        assert_eq!(other.len(), 2);
        assert!(
            other
                .iter()
                .all(|p| p.problem.is_some() && p.keys.is_empty())
        );
    }

    #[test]
    fn icon_button_promotes_its_foreground_before_the_theme_unlike_an_ordinary_button() {
        for (kind, class, owner, winner) in [
            ("button", "TextButton.icon", "ButtonStyleButton", 1),
            ("icon-button", "IconButton", "IconButton", 0),
        ] {
            let style = fact(
                &format!("{owner}.style"),
                json!({"foregroundColor":{"value":[1,2,3,255]}}),
            );
            let theme = fact(
                &format!("{}ThemeData.style", class.split('.').next().expect("class")),
                json!({"iconColor":{"value":[4,5,6,255]}}),
            );
            let picks = selected(kind, class, vec![style, theme]);
            let icons: Vec<_> = picks
                .iter()
                .filter(|p| p.path == "material.ButtonStyle.iconColor")
                .collect();
            assert_eq!(icons.len(), 1);
            assert_eq!(icons[0].index, winner);
        }
    }

    #[test]
    fn chip_labels_merge_and_the_secondary_label_is_exclusive_to_a_choice() {
        let theme = fact(
            "ThemeData.chipTheme",
            json!({
                "labelStyle":{"value":{"fontSize":{"value":17,"unit":"dp"}}},
                "secondaryLabelStyle":{"value":{"fontWeight":{"value":700}}}
            }),
        );
        let choice = selected("chip", "ChoiceChip", vec![theme.clone()]);
        assert_eq!(choice.len(), 2);
        let filter = selected("chip", "FilterChip", vec![theme.clone()]);
        assert_eq!(filter.len(), 1);
        assert_eq!(filter[0].keys, ["labelStyle"]);
        let own = fact("ChoiceChip.labelStyle", json!({"fontWeight":{"value":400}}));
        let picks = selected("chip", "ChoiceChip", vec![theme, own]);
        assert_eq!(picks.len(), 2);
        assert_eq!(picks[0].path, "material.ChipThemeData.labelStyle");
        assert_eq!(picks[1].path, "material.ChoiceChip.labelStyle");
    }

    #[test]
    fn a_null_member_inherits_but_a_null_decoration_removes_the_decorator() {
        let theme = fact(
            "ThemeData.inputDecorationTheme",
            json!({"prefixStyle":{"value":{"fontWeight":{"value":700}}}}),
        );
        let unset = fact(
            "TextField.decoration",
            json!({"prefixStyle":{"value":null}}),
        );
        let picks = selected("text-field", "TextField", vec![theme.clone(), unset]);
        assert_eq!(picks.len(), 1);
        assert_eq!(
            picks[0].path,
            "material.InputDecorationThemeData.prefixStyle"
        );
        let removed = fact("TextField.decoration", Value::Null);
        assert!(selected("text-field", "TextField", vec![theme, removed]).is_empty());
    }
}
