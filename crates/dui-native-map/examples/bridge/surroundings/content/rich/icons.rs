//! Resolve only published names, code points and settled drawing endpoints.
use super::*;
fn none() -> Js {
    port("none")
}
fn own_key(data: Js, key: Js) -> Js {
    if truth(data) && own(data, key) {
        get(data, key)
    } else {
        NONE
    }
}
fn table(name: &str) -> Outcome {
    single(port("table"), text(name))
}
fn index(data: Js, style: &str) -> Option<u32> {
    (0..length(data.field("styles"))).find(|&i| equal(at(data.field("styles"), i), text(style)))
}
fn symbol(set: Js, name: Js, mirrored: bool) -> Js {
    object([
        ("symbol", object([("set", set), ("name", name)])),
        ("mirrored", boolean(mirrored)),
    ])
}
fn point(data: Js, key: Js, style: u32) -> Option<u32> {
    let code = own_key(data.field("symbols"), key);
    let code = if code == NONE {
        own_key(data.field("icons"), key)
    } else {
        code
    };
    if !is_string(code) {
        return None;
    }
    let codes = string_value(code);
    let value = if codes.contains(' ') {
        codes.split(' ').nth(style as usize)?
    } else {
        &codes
    };
    u32::from_str_radix(value, 16).ok()
}
fn glyph(data: Js, key: Js, style: u32, name: Js, families: Js, mirrored: bool) -> Outcome {
    let Some(p) = point(data, key, style) else {
        return Ok(none());
    };
    let c = single(port("point"), numeric(f64::from(p)))?;
    let out = symbol(data.field("set"), name, mirrored);
    set(
        out.field("symbol"),
        text("glyph"),
        object([("character", c), ("families", families)]),
    );
    Ok(out)
}
fn word(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn compose(name: &str) -> Outcome {
    let data = table("material-icons")?;
    let name = name
        .strip_prefix("androidx.compose.material.icons.Icons.")
        .or_else(|| name.strip_prefix("Icons."))
        .unwrap_or(name);
    let mirrored = name.starts_with("AutoMirrored.");
    let Some((style, id)) = name
        .strip_prefix("AutoMirrored.")
        .unwrap_or(name)
        .split_once('.')
    else {
        return Ok(none());
    };
    if !matches!(
        style,
        "Default" | "Filled" | "Outlined" | "Rounded" | "Sharp" | "TwoTone"
    ) || !word(id)
    {
        return Ok(none());
    }
    let cache = port("cache");
    let mut names = cache.field("compose");
    if names == NONE {
        names = fresh();
        for icon in data.field("icons").fields() {
            let mut key = string_value(icon).replace('_', "").to_ascii_lowercase();
            if key.starts_with(|c: char| c.is_ascii_digit()) {
                key.insert(0, '_')
            }
            define(names, text(&key), icon)
        }
        set(cache, text("compose"), names)
    }
    let key = own_key(names, text(&id.to_ascii_lowercase()));
    if key == NONE {
        return Ok(none());
    }
    let style = if style == "Default" {
        "filled".to_owned()
    } else {
        style.to_ascii_lowercase()
    };
    let Some(i) = index(data, &style) else {
        return Ok(none());
    };
    glyph(
        data,
        key,
        i,
        field_name(text(&style), "/", key),
        list(&[at(data.field("fonts"), i)]),
        mirrored,
    )
}
fn animated(name: Js, options: Js) -> Outcome {
    let data = table("flutter-animated-icons")?;
    let icon = own_key(data.field("icons"), name);
    if icon == NONE {
        return Ok(none());
    }
    let progress = fallback(options.field("progress"), || numeric(0.));
    let paths = get(
        object([("0", icon.field("start")), ("1", icon.field("end"))]),
        progress,
    );
    if !truth(paths) {
        return Ok(none());
    }
    let size = icon.field("size");
    let out = symbol(data.field("set"), name, icon.yes("mirrored"));
    set(
        out.field("symbol"),
        text("drawing"),
        object([
            ("width", at(size, 0)),
            ("height", at(size, 1)),
            ("paths", paths),
        ]),
    );
    Ok(out)
}
fn mirrored(data: Js, name: &str) -> bool {
    let raw = data.field("mirrored");
    is_string(raw) && string_value(raw).split(' ').any(|s| s == name)
}
fn flutter(name: &str, options: Js) -> Outcome {
    let input = name
        .strip_prefix("material.")
        .or_else(|| name.strip_prefix("cupertino."))
        .unwrap_or(name);
    let Some((owner, icon)) = input.rsplit_once('.') else {
        return Ok(none());
    };
    if !word(icon) {
        return Ok(none());
    }
    if owner == "AnimatedIcons" {
        return animated(text(icon), options);
    }
    if owner == "CupertinoIcons" {
        let data = table("cupertino-icons")?;
        let family = at(data.field("fonts"), 0);
        let package = field_name(text("packages"), "/", data.field("package"));
        return glyph(
            data,
            text(icon),
            0,
            text(icon),
            list(&[family, field_name(package, "/", family)]),
            mirrored(data, icon),
        );
    }
    let (base, suffix) = icon
        .rsplit_once('_')
        .filter(|(_, s)| matches!(*s, "outlined" | "rounded" | "sharp"))
        .unwrap_or((icon, ""));
    let key = match owner {
        "Icons" => base,
        "Icons.adaptive" | "PlatformAdaptiveIcons" if options.field("apple") != NONE => {
            match (base, options.yes("apple")) {
                ("arrow_back", true) => "arrow_back_ios",
                ("arrow_forward", true) => "arrow_forward_ios",
                ("arrow_back" | "arrow_forward", false) => base,
                ("flip_camera", false) => "flip_camera_android",
                ("flip_camera", true) => "flip_camera_ios",
                ("more", false) => "more_vert",
                ("more", true) => "more_horiz",
                ("share", false) => "share",
                ("share", true) => "ios_share",
                _ => return Ok(none()),
            }
        }
        _ => return Ok(none()),
    };
    let data = table("flutter-material-icons")?;
    let i = index(data, suffix).unwrap_or(0);
    let full = format!("{key}{}", &icon[base.len()..]);
    glyph(
        data,
        text(key),
        i,
        text(&full),
        list(&[at(data.field("fonts"), i)]),
        mirrored(data, &full),
    )
}
pub(super) fn read(set: Js, name: Js, options: Js) -> Outcome {
    if !is_string(name) {
        return Ok(none());
    }
    let id = string_value(name);
    match string_value(set).as_str() {
        "flutter" => flutter(&id, options),
        "compose" => compose(&id),
        "segoe" => {
            let data = table("segoe-icons")?;
            glyph(data, name, 0, name, data.field("fonts"), false)
        }
        "material-symbols" => {
            let data = table("material-symbols")?;
            let style = options.field("style");
            let style = if style == NONE {
                "outlined".to_owned()
            } else if is_string(style) {
                string_value(style)
            } else {
                return Ok(none());
            };
            let Some(i) = index(data, &style) else {
                return Ok(none());
            };
            glyph(
                data,
                name,
                0,
                name,
                list(&[at(data.field("fonts"), i)]),
                false,
            )
        }
        "sf-symbols"
            if !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.') =>
        {
            Ok(symbol(set, name, false))
        }
        "freedesktop"
            if !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) =>
        {
            Ok(symbol(set, name, false))
        }
        _ => Ok(none()),
    }
}
