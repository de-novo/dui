//! Prefer demonstrated effects. A table entry alone cannot prove an input
//! that still needs a control.
use super::*;
fn lower(p: &str) -> Js {
    match p {
        "Flutter" | "Compose" | "Android" | "GTK" | "WinUI" | "Qt" | "Web" | "iOS" | "macOS" => {
            text(&p.to_ascii_lowercase())
        }
        "ReactNative" => text("react-native"),
        _ => NONE,
    }
}
#[derive(Default)]
struct Parts {
    kind: Option<String>,
    argument: Option<String>,
    call: Option<String>,
    labels: Vec<String>,
}
fn parts(platform: Js, p: &str, path: &str) -> Result<Parts, Js> {
    let mut result = Parts::default();
    match p {
        "Compose" => {
            if let Some((owner, name)) = motion::plain(path).rsplit_once('.')
                && !name.is_empty()
            {
                if owner.ends_with("Kt") {
                    result.kind = Some(name.into())
                } else {
                    result.kind = Some(owner.into());
                    result.argument = Some(name.into())
                }
            }
        }
        "Android" => {
            if let Some(name) = path.strip_prefix("R.attr.") {
                result.kind = Some("*".into());
                result.argument = Some(name.into())
            } else {
                result.kind = Some(path.into())
            }
        }
        "WinUI" => {
            result.kind = Some(path.strip_prefix("Controls.").map_or_else(
                || path.into(),
                |name| format!("Microsoft.UI.Xaml.Controls.{name}"),
            ))
        }
        "GTK" => {
            let mut names = path
                .strip_prefix("Gtk")
                .map_or(path, |v| v.strip_prefix('.').unwrap_or(v))
                .split(['.', ':']);
            result.kind = Some(format!("Gtk{}", names.next().unwrap_or_default()));
            result.argument = names.next().map(str::to_owned)
        }
        _ => {
            if let Some((head, args)) = path.strip_suffix(')').and_then(|v| v.split_once('('))
                && !args.contains(')')
                && let Some((kind, call)) = head.rsplit_once('.')
                && !call.is_empty()
            {
                result.kind = Some(kind.into());
                result.call = Some(call.into());
                let mut fields = args.split(':');
                fields.next_back();
                result.labels = fields.map(str::to_owned).collect()
            } else {
                let last = path.rsplit('.').next().unwrap_or_default();
                if truth(pair(port("bindingFor"), platform, text(path))?)
                    || last.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
                {
                    result.kind = Some(path.into())
                } else {
                    let owner = path.rsplit_once('.').map_or_else(
                        || {
                            let mut c = path.chars();
                            c.next_back();
                            c.as_str()
                        },
                        |(v, _)| v,
                    );
                    result.kind = Some(owner.into());
                    result.argument = Some(last.into())
                }
            }
        }
    }
    Ok(result)
}
fn listed(platform: Js, path: &str) -> Outcome {
    let row = matching(port("inputs"), platform, path);
    if row == NONE {
        return Ok(NONE);
    }
    if row.is("from", "motion") {
        let moving = motion::resolve(platform, path)?;
        if truth(moving) {
            return Ok(moving);
        }
    }
    Ok(object([
        ("verdict", row.field("verdict")),
        ("where", fallback(row.field("where"), || text(""))),
        ("note", fallback(row.field("note"), || text(""))),
    ]))
}
fn unique(out: &mut Vec<String>, s: String) {
    if !s.is_empty() && !out.contains(&s) {
        out.push(s)
    }
}
fn decide(platform: Js, path: &str) -> Outcome {
    let p = string_value(platform);
    let code = lower(&p);
    if p == "Flutter"
        && [
            "material.Icons.",
            "material.AnimatedIcons.",
            "material.PlatformAdaptiveIcons.",
            "cupertino.CupertinoIcons.",
        ]
        .iter()
        .any(|s| path.starts_with(s))
    {
        let icon = triple(
            port("iconSymbol"),
            code,
            text(path),
            object([("apple", boolean(false))]),
        )?;
        if truth(icon) {
            let mut notes = vec![];
            if icon.yes("mirrored") {
                notes.push("mirrored right to left")
            }
            if path.contains("Adaptive") {
                notes.push("another icon on iOS and macOS")
            }
            return Ok(verdict(
                "converted",
                &format!(
                    "`symbol` {}",
                    string_value(icon.field("symbol").field("set"))
                ),
                &notes.join("; "),
            ));
        }
    }
    let row = parts(code, &p, path)?;
    let kind = row.kind.as_deref().map_or(NONE, text);
    let class = row.argument.is_none() && row.call.is_none();
    if class {
        let exact = pair(port("contentRules"), code, kind)?.field("exact");
        if truth(exact) {
            let mut effects = vec![];
            for k in entries(keys(exact)) {
                let rule = get(exact, k);
                if is_object(rule)
                    && let Some(place) = arguments::place(rule)
                {
                    unique(&mut effects, place)
                }
            }
            if !effects.is_empty()
                && !effects.iter().any(|v| {
                    v.starts_with("slot") || v.starts_with("state") || v.starts_with("number")
                })
            {
                return Ok(converted(&effects.join("; ")));
            }
        }
    }
    if p == "Compose" && motion::plain(path) != path && !path.starts_with("UiMedia") {
        return Ok(motion::alias(motion::plain(path)));
    }
    let said = listed(platform, path)?;
    if let Some(arg) = &row.argument {
        let result = arguments::find(code, kind, text(arg), false)?;
        if truth(result) {
            let more = said.is("verdict", "needs-context")
                || said.is("verdict", "needs-control") && said.yes("note");
            return Ok(if more && result.is("verdict", "needs-control") {
                said
            } else {
                result
            });
        }
    }
    let binding = pair(port("bindingFor"), code, kind)?;
    let place = || format!("control {}", string_value(binding.field("kind")));
    if row.call.as_deref() == Some("init") {
        let mut missing = vec![];
        let mut effects = vec![];
        for label in &row.labels {
            let effect = arguments::find(code, kind, text(label), true)?;
            if effect == NONE && !truth(single(port("silent"), text(label))?) {
                missing.push(label.as_str())
            }
            if effect.is("verdict", "converted") && effect.yes("where") {
                unique(&mut effects, string_value(effect.field("where")))
            }
        }
        let known = effects.join("; ");
        if !known.is_empty() && missing.is_empty() {
            return Ok(converted(&known));
        }
        if truth(binding) {
            if !arguments::drawn(binding) {
                return Ok(arguments::missing(binding));
            }
            if missing.is_empty() {
                return Ok(converted(&place()));
            }
        }
        if truth(said) {
            return Ok(said);
        }
        if truth(binding) {
            let mut why = format!("the control table does not read {}", missing.join(", "));
            if !known.is_empty() {
                why.push_str(&format!("; read: {known}"))
            }
            return Ok(verdict("needs-control", &place(), &why));
        }
    }
    if truth(binding) && arguments::drawn(binding) && class {
        return Ok(converted(&place()));
    }
    if truth(said) {
        return Ok(said);
    }
    if let Some(arg) = &row.argument {
        let found = arguments::find(code, kind, text(arg), true)?;
        if truth(found) {
            return Ok(found);
        }
    }
    if !truth(binding) {
        return Ok(NONE);
    }
    if !arguments::drawn(binding) {
        return Ok(arguments::missing(binding));
    }
    if class {
        return Ok(converted(&place()));
    }
    Ok(verdict(
        "needs-control",
        &place(),
        &format!(
            "the control table does not read {}",
            row.argument.or(row.call).unwrap_or_default()
        ),
    ))
}
fn verdict_for(platform: Js, path: &str, before: Js, proof: Js) -> Outcome {
    if proof.yes("where") {
        return Ok(verdict(
            "converted",
            &string_value(proof.field("where")),
            "",
        ));
    }
    let found = decide(platform, path)?;
    let converted = found.is("verdict", "converted");
    let waits = found.is("verdict", "needs-control")
        || (equal(before, text("needs-control")) && (!truth(found) || converted));
    if !waits {
        return Ok(found);
    }
    let why = listed(platform, path)?;
    let said = if converted && !truth(proof) {
        why
    } else {
        NONE
    };
    if said.is("verdict", "needs-context") {
        return Ok(said);
    }
    let place = string_value(fallback(found.field("where"), || text("")));
    let mut reasons = Vec::new();
    if !absent(proof.field("reason")) {
        unique(&mut reasons, string_value(proof.field("reason")))
    } else if converted {
        reasons.push(if said.yes("note") {
            string_value(said.field("note"))
        } else {
            "a table names it, but no case proves the conversion".into()
        })
    } else {
        let look = get(port("bindings"), lower(&string_value(platform))).field("look");
        if truth(look)
            && let Some(kind) = place.strip_prefix("control ")
            && !kind.is_empty()
            && kind.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
            && !arguments::drawn(object([("look", look), ("kind", text(kind))]))
        {
            reasons.push(format!(
                "the {} look has no description of it",
                string_value(look)
            ))
        }
        if found.yes("note") {
            unique(&mut reasons, string_value(found.field("note")))
        }
    }
    if equal(why.field("where"), text(&place))
        && !equal(why.field("note"), found.field("note"))
        && why.yes("note")
    {
        reasons.push(string_value(why.field("note")))
    }
    if reasons.is_empty() {
        reasons.push("no rule of the converter reads it yet".into())
    }
    Ok(verdict("needs-control", &place, &reasons.join("; ")))
}
pub(super) fn rows(values: Js, proven: Js) -> Outcome {
    mapped(values, |_, row| {
        let platform = at(row, 0);
        let path = at(row, 1);
        let proof = pair(port("find"), proven, field_name(platform, "\t", path))?;
        if !proof.yes("where") {
            require_path(platform, path, false)?;
        }
        let value = verdict_for(platform, &string_value(path), at(row, 2), proof)?;
        Ok(list(&[platform, path, value]))
    })
}
