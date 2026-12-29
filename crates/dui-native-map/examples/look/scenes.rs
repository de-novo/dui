//! Merge the active and inactive probes in one pass over each phone scene.
use super::*;

fn same(a: Js, b: Js) -> bool {
    unsafe { equal(a, b) }
}

fn font(phone: Js, mac: Js) -> Js {
    if phone.kind() != 2 || mac.kind() != 2 {
        return phone;
    }
    let a = phone.field("distance");
    let b = mac.field("distance");
    if a == Js::UNDEFINED || b == Js::UNDEFINED || a.n() - b.n() < 0.05 {
        return phone;
    }
    let size = phone.field("fontSize");
    let better = mac.field("fontSize");
    if same(size, better) && same(phone.field("weight"), mac.field("weight")) {
        return phone;
    }
    let out = phone.copy();
    for field in ["fontSize", "weight", "top", "bearing", "distance"] {
        out.write(field, mac.field(field));
    }
    out.write(
        "lineHeight",
        Js::num(round(phone.field("lineHeight").n() / size.n() * better.n())),
    );
    out
}

fn dimmed(phone: Js, active: Js, inactive: Js) -> Js {
    if active == Js::UNDEFINED || inactive == Js::UNDEFINED || same(active, inactive) {
        return phone;
    }
    // A record inherits only the changed color. Avoid serializing both
    // complete measurements when the color is absent or identical.
    if phone.kind() == 2 {
        let color = inactive.field("color");
        if color == Js::UNDEFINED || same(color, active.field("color")) {
            return phone;
        }
        if same(unsafe { stringify(active) }, unsafe { stringify(inactive) }) {
            return phone;
        }
        let out = phone.copy();
        out.write("color", color);
        return out;
    }
    if same(unsafe { stringify(active) }, unsafe { stringify(inactive) }) {
        phone
    } else {
        inactive
    }
}

pub(super) fn merge(phone: Js, mac: Js) -> Js {
    let result = Js::object();
    for (key, dim) in [("light", "light-inactive"), ("dark", "dark-inactive")] {
        let own = phone.field("scenes").field(key);
        let probes = own.field("measured");
        let scenes = mac.field("scenes");
        let active = scenes.field(key).field("measured");
        let inactive = scenes.field(dim).field("measured");
        let update = probes.yes() && active.yes();
        let normal = if update { own.copy() } else { own };
        let other = if inactive.yes() { own.copy() } else { normal };
        let values = Js::object();
        let dimmed_values = Js::object();
        if probes.yes() && (update || inactive.yes()) {
            for name in probes.keys() {
                let first = active.at(name);
                let value = font(probes.at(name), first);
                if update {
                    values.set(name, value)
                }
                if inactive.yes() {
                    dimmed_values.set(name, dimmed(value, first, inactive.at(name)))
                }
            }
        }
        if update {
            normal.write("measured", values);
        }
        if inactive.yes() {
            other.write("measured", dimmed_values);
        }
        result.write(key, normal);
        result.write(dim, other);
    }
    result
}
