//! Counter styles that write numbers out in words: Chinese, Japanese and Korean (CSS Counter
//! Styles 3 §6.2 and §7.1) and Ethiopic numbers (§7.2).

/// How one of the East Asian styles writes a number up to 9999.
#[derive(Clone, Copy, Debug)]
pub(super) struct Words {
    zero: &'static str,
    digits: [&'static str; 9],
    /// The signs for 10, 100 and 1000.
    units: [&'static str; 3],
    negative: &'static str,
    /// Whether a single ten, hundred or thousand goes without the digit one.
    bare_units: bool,
    /// Chinese numbers name the zeros between other digits.
    names_zeros: bool,
}

const INFORMAL: [&str; 9] = ["一", "二", "三", "四", "五", "六", "七", "八", "九"];

/// The words of a counter style and the suffix of its list markers.
pub(super) fn words(name: &str) -> Option<(Words, &'static str)> {
    let chinese = |zero, digits, units, negative| Words {
        zero,
        digits,
        units,
        negative,
        bare_units: false,
        names_zeros: true,
    };
    let other = |zero, digits, units, negative, bare_units| Words {
        zero,
        digits,
        units,
        negative,
        bare_units,
        names_zeros: false,
    };
    Some(match name {
        "simp-chinese-informal" => (
            chinese("零", INFORMAL, ["十", "百", "千"], "负"),
            "、",
        ),
        "simp-chinese-formal" => (
            chinese(
                "零",
                ["壹", "贰", "叁", "肆", "伍", "陆", "柒", "捌", "玖"],
                ["拾", "佰", "仟"],
                "负",
            ),
            "、",
        ),
        "trad-chinese-informal" | "cjk-ideographic" => (
            chinese("零", INFORMAL, ["十", "百", "千"], "負"),
            "、",
        ),
        "trad-chinese-formal" => (
            chinese(
                "零",
                ["壹", "貳", "參", "肆", "伍", "陸", "柒", "捌", "玖"],
                ["拾", "佰", "仟"],
                "負",
            ),
            "、",
        ),
        "japanese-informal" => (
            other("〇", INFORMAL, ["十", "百", "千"], "マイナス", true),
            "、",
        ),
        "japanese-formal" => (
            other(
                "零",
                ["壱", "弐", "参", "四", "伍", "六", "七", "八", "九"],
                ["拾", "百", "阡"],
                "マイナス",
                false,
            ),
            "、",
        ),
        "korean-hangul-formal" => (
            other(
                "영",
                ["일", "이", "삼", "사", "오", "육", "칠", "팔", "구"],
                ["십", "백", "천"],
                "마이너스  ",
                false,
            ),
            ", ",
        ),
        "korean-hanja-informal" => (
            other("零", INFORMAL, ["十", "百", "千"], "마이너스  ", true),
            ", ",
        ),
        "korean-hanja-formal" => (
            other(
                "零",
                ["壹", "貳", "參", "四", "五", "六", "七", "八", "九"],
                ["拾", "百", "仟"],
                "마이너스  ",
                false,
            ),
            ", ",
        ),
        _ => return None,
    })
}

impl Words {
    /// The representation of a value, or `None` outside -9999 to 9999.
    pub fn write(self, value: i64) -> Option<String> {
        if value.unsigned_abs() > 9999 {
            return None;
        }
        if value == 0 {
            return Some(self.zero.to_owned());
        }
        let magnitude = value.unsigned_abs();
        let mut out = String::new();
        let mut skipped = false;
        for (place, unit) in [(1000, 3), (100, 2), (10, 1), (1, 0)] {
            let digit = usize::try_from(magnitude / place % 10).ok()?;
            if digit == 0 {
                skipped = !out.is_empty();
                continue;
            }
            if skipped && self.names_zeros {
                out.push_str(self.zero);
            }
            skipped = false;
            // §7.1: an informal Chinese number from 10 to 19 starts with the ten.
            let informal_ten =
                self.names_zeros && self.units[0] == "十" && place == 10 && magnitude < 20;
            let bare = digit == 1 && unit > 0 && (self.bare_units || informal_ten);
            if !bare {
                out.push_str(self.digits[digit - 1]);
            }
            if unit > 0 {
                out.push_str(self.units[unit - 1]);
            }
        }
        if value < 0 {
            out.insert_str(0, self.negative);
        }
        Some(out)
    }
}

/// `ethiopic-numeric` (CSS Counter Styles 3 §7.2) for values from 1.
pub(super) fn ethiopic(value: i64) -> Option<String> {
    const TENS: [&str; 10] = ["", "፲", "፳", "፴", "፵", "፶", "፷", "፸", "፹", "፺"];
    const UNITS: [&str; 10] = ["", "፩", "፪", "፫", "፬", "፭", "፮", "፯", "፰", "፱"];
    if value < 1 {
        return None;
    }
    if value == 1 {
        return Some("፩".to_owned());
    }
    let mut groups = Vec::new();
    let mut rest = value;
    while rest > 0 {
        groups.push(usize::try_from(rest % 100).ok()?);
        rest /= 100;
    }
    let mut out = String::new();
    let highest = groups.len() - 1;
    for (index, group) in groups.into_iter().enumerate().rev() {
        let odd = index % 2 == 1;
        let bare = group == 0 || group == 1 && (odd || index == highest);
        if !bare {
            out.push_str(TENS[group / 10]);
            out.push_str(UNITS[group % 10]);
        }
        if odd && group != 0 {
            out.push('፻');
        }
        if !odd && index > 0 {
            out.push('፼');
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn east_asian_numbers_follow_the_counter_styles_specification() {
        // CSS Counter Styles 3 §6.2 and the tables of §7.1.1 and §7.1.2.
        for (name, value, text) in [
            ("simp-chinese-informal", 10, "十"),
            ("simp-chinese-informal", 11, "十一"),
            ("simp-chinese-informal", 21, "二十一"),
            ("simp-chinese-informal", 110, "一百一十"),
            ("simp-chinese-informal", 6000, "六千"),
            ("simp-chinese-informal", 6001, "六千零一"),
            ("simp-chinese-informal", 6010, "六千零一十"),
            ("simp-chinese-formal", 11, "壹拾壹"),
            ("simp-chinese-informal", -3, "负三"),
            ("trad-chinese-formal", 203, "貳佰零參"),
            ("cjk-ideographic", 100, "一百"),
            ("cjk-ideographic", 0, "零"),
            ("japanese-informal", 1111, "千百十一"),
            ("japanese-informal", 2020, "二千二十"),
            ("japanese-formal", 1111, "壱阡壱百壱拾壱"),
            ("korean-hangul-formal", 1005, "일천오"),
            ("korean-hanja-informal", 1005, "千五"),
            ("korean-hanja-formal", 11, "壹拾壹"),
        ] {
            let (words, _) = words(name).expect(name);
            assert_eq!(words.write(value).as_deref(), Some(text), "{name} {value}");
        }
        let (chinese, _) = words("cjk-ideographic").expect("style");
        assert_eq!(chinese.write(10_000), None);
    }

    #[test]
    fn ethiopic_numbers_follow_the_counter_styles_specification() {
        // The examples of CSS Counter Styles 3 §7.2.
        for (value, text) in [
            (1, "፩"),
            (10, "፲"),
            (100, "፻"),
            (78_010_092, "፸፰፻፩፼፺፪"),
            (780_100_000_092, "፸፰፻፩፼፼፺፪"),
        ] {
            assert_eq!(ethiopic(value).as_deref(), Some(text), "{value}");
        }
        assert_eq!(ethiopic(0), None);
    }
}
