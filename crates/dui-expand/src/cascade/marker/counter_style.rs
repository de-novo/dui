//! The predefined styles of CSS Counter Styles 3 and the text they give a value.

const ROMAN_LOWER: &[(i64, &str)] = &[
    (1000, "m"),
    (900, "cm"),
    (500, "d"),
    (400, "cd"),
    (100, "c"),
    (90, "xc"),
    (50, "l"),
    (40, "xl"),
    (10, "x"),
    (9, "ix"),
    (5, "v"),
    (4, "iv"),
    (1, "i"),
];

const ROMAN_UPPER: &[(i64, &str)] = &[
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];

const ARMENIAN_UPPER: &[(i64, &str)] = &[
    (9000, "Ք"),
    (8000, "Փ"),
    (7000, "Ւ"),
    (6000, "Ց"),
    (5000, "Ր"),
    (4000, "Տ"),
    (3000, "Վ"),
    (2000, "Ս"),
    (1000, "Ռ"),
    (900, "Ջ"),
    (800, "Պ"),
    (700, "Չ"),
    (600, "Ո"),
    (500, "Շ"),
    (400, "Ն"),
    (300, "Յ"),
    (200, "Մ"),
    (100, "Ճ"),
    (90, "Ղ"),
    (80, "Ձ"),
    (70, "Հ"),
    (60, "Կ"),
    (50, "Ծ"),
    (40, "Խ"),
    (30, "Լ"),
    (20, "Ի"),
    (10, "Ժ"),
    (9, "Թ"),
    (8, "Ը"),
    (7, "Է"),
    (6, "Զ"),
    (5, "Ե"),
    (4, "Դ"),
    (3, "Գ"),
    (2, "Բ"),
    (1, "Ա"),
];

const ARMENIAN_LOWER: &[(i64, &str)] = &[
    (9000, "ք"),
    (8000, "փ"),
    (7000, "ւ"),
    (6000, "ց"),
    (5000, "ր"),
    (4000, "տ"),
    (3000, "վ"),
    (2000, "ս"),
    (1000, "ռ"),
    (900, "ջ"),
    (800, "պ"),
    (700, "չ"),
    (600, "ո"),
    (500, "շ"),
    (400, "ն"),
    (300, "յ"),
    (200, "մ"),
    (100, "ճ"),
    (90, "ղ"),
    (80, "ձ"),
    (70, "հ"),
    (60, "կ"),
    (50, "ծ"),
    (40, "խ"),
    (30, "լ"),
    (20, "ի"),
    (10, "ժ"),
    (9, "թ"),
    (8, "ը"),
    (7, "է"),
    (6, "զ"),
    (5, "ե"),
    (4, "դ"),
    (3, "գ"),
    (2, "բ"),
    (1, "ա"),
];

const GEORGIAN: &[(i64, &str)] = &[
    (10000, "ჵ"),
    (9000, "ჰ"),
    (8000, "ჯ"),
    (7000, "ჴ"),
    (6000, "ხ"),
    (5000, "ჭ"),
    (4000, "წ"),
    (3000, "ძ"),
    (2000, "ც"),
    (1000, "ჩ"),
    (900, "შ"),
    (800, "ყ"),
    (700, "ღ"),
    (600, "ქ"),
    (500, "ფ"),
    (400, "ჳ"),
    (300, "ტ"),
    (200, "ს"),
    (100, "რ"),
    (90, "ჟ"),
    (80, "პ"),
    (70, "ო"),
    (60, "ჲ"),
    (50, "ნ"),
    (40, "მ"),
    (30, "ლ"),
    (20, "კ"),
    (10, "ი"),
    (9, "თ"),
    (8, "ჱ"),
    (7, "ზ"),
    (6, "ვ"),
    (5, "ე"),
    (4, "დ"),
    (3, "გ"),
    (2, "ბ"),
    (1, "ა"),
];

const HEBREW: &[(i64, &str)] = &[
    (10000, "י׳"),
    (9000, "ט׳"),
    (8000, "ח׳"),
    (7000, "ז׳"),
    (6000, "ו׳"),
    (5000, "ה׳"),
    (4000, "ד׳"),
    (3000, "ג׳"),
    (2000, "ב׳"),
    (1000, "א׳"),
    (400, "ת"),
    (300, "ש"),
    (200, "ר"),
    (100, "ק"),
    (90, "צ"),
    (80, "פ"),
    (70, "ע"),
    (60, "ס"),
    (50, "נ"),
    (40, "מ"),
    (30, "ל"),
    (20, "כ"),
    (19, "יט"),
    (18, "יח"),
    (17, "יז"),
    (16, "טז"),
    (15, "טו"),
    (10, "י"),
    (9, "ט"),
    (8, "ח"),
    (7, "ז"),
    (6, "ו"),
    (5, "ה"),
    (4, "ד"),
    (3, "ג"),
    (2, "ב"),
    (1, "א"),
];

const DECIMAL_DIGITS: &str = "0123456789";

const ARABIC_INDIC_DIGITS: &str = "٠١٢٣٤٥٦٧٨٩";

const BENGALI_DIGITS: &str = "০১২৩৪৫৬৭৮৯";

const CAMBODIAN_DIGITS: &str = "០១២៣៤៥៦៧៨៩";

const CJK_DECIMAL_DIGITS: &str = "〇一二三四五六七八九";

const DEVANAGARI_DIGITS: &str = "०१२३४५६७८९";

const GUJARATI_DIGITS: &str = "૦૧૨૩૪૫૬૭૮૯";

const GURMUKHI_DIGITS: &str = "੦੧੨੩੪੫੬੭੮੯";

const KANNADA_DIGITS: &str = "೦೧೨೩೪೫೬೭೮೯";

const LAO_DIGITS: &str = "໐໑໒໓໔໕໖໗໘໙";

const MALAYALAM_DIGITS: &str = "൦൧൨൩൪൫൬൭൮൯";

const MONGOLIAN_DIGITS: &str = "᠐᠑᠒᠓᠔᠕᠖᠗᠘᠙";

const MYANMAR_DIGITS: &str = "၀၁၂၃၄၅၆၇၈၉";

const ORIYA_DIGITS: &str = "୦୧୨୩୪୫୬୭୮୯";

const PERSIAN_DIGITS: &str = "۰۱۲۳۴۵۶۷۸۹";

const TAMIL_DIGITS: &str = "௦௧௨௩௪௫௬௭௮௯";

const TELUGU_DIGITS: &str = "౦౧౨౩౪౫౬౭౮౯";

const THAI_DIGITS: &str = "๐๑๒๓๔๕๖๗๘๙";

const TIBETAN_DIGITS: &str = "༠༡༢༣༤༥༦༧༨༩";

const LOWER_ALPHA: &str = "abcdefghijklmnopqrstuvwxyz";

const UPPER_ALPHA: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

const LOWER_GREEK: &str = "αβγδεζηθικλμνξοπρστυφχψω";

const HIRAGANA: &str = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわゐゑをん";

const HIRAGANA_IROHA: &str = "いろはにほへとちりぬるをわかよたれそつねならむうゐのおくやまけふこえてあさきゆめみしゑひもせす";

const KATAKANA: &str = "アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヰヱヲン";

const KATAKANA_IROHA: &str = "イロハニホヘトチリヌルヲワカヨタレソツネナラムウヰノオクヤマケフコエテアサキユメミシヱヒモセス";

/// The Ethiopic syllables in the order of the `ha` list (Ready-made Counter Styles §ethiopic).
const ETHIOPIC_HALEHAME: &str = "ሀለሐመሠረሰቀበተኀነአከወዐዘየደገጠጰጸፀፈፐ";

#[derive(Clone, Copy)]
pub(super) enum CounterSystem {
    Cyclic {
        symbol: &'static str,
    },
    Numeric {
        digits: &'static str,
    },
    Alphabetic {
        symbols: &'static str,
    },
    Additive {
        symbols: &'static [(i64, &'static str)],
    },
    Words(crate::cascade::counter_words::Words),
    Ethiopic,
}

#[derive(Clone, Copy)]
pub(super) struct PredefinedCounterStyle {
    pub(super) system: CounterSystem,
    minimum: Option<i64>,
    maximum: Option<i64>,
    suffix: &'static str,
    pad: Option<(usize, &'static str)>,
}

fn alphabetic(mut value: i64, letters: &str) -> Option<String> {
    if value <= 0 {
        return None;
    }
    let letters: Vec<char> = letters.chars().collect();
    let base = letters.len() as i64;
    let mut chars = Vec::new();
    while value > 0 {
        value -= 1;
        chars.push(letters[(value % base) as usize]);
        value /= base;
    }
    chars.reverse();
    Some(chars.into_iter().collect())
}

fn additive(value: i64, symbols: &[(i64, &str)]) -> Option<String> {
    if value == 0 {
        return symbols
            .iter()
            .find(|(weight, _)| *weight == 0)
            .map(|(_, symbol)| (*symbol).to_owned());
    }
    if value < 0 {
        return None;
    }
    let mut remaining = value;
    let mut out = String::new();
    for (weight, symbol) in symbols {
        if *weight == 0 || *weight > remaining {
            continue;
        }
        let repetitions = remaining / *weight;
        for _ in 0..repetitions {
            out.push_str(symbol);
        }
        remaining -= weight * repetitions;
        if remaining == 0 {
            return Some(out);
        }
    }
    None
}

fn numeric_magnitude(value: i64, digits: &str) -> String {
    let digits: Vec<char> = digits.chars().collect();
    let mut out = String::new();
    for digit in value.unsigned_abs().to_string().bytes() {
        out.push(digits[usize::from(digit - b'0')]);
    }
    out
}

fn numeric(value: i64, digits: &str, pad: Option<(usize, &'static str)>) -> String {
    let negative = value < 0;
    let mut out = numeric_magnitude(value, digits);
    if let Some((width, symbol)) = pad {
        let sign_width = usize::from(negative);
        while out.chars().count() + sign_width < width {
            if symbol.is_empty() {
                break;
            }
            out.insert_str(0, symbol);
        }
    }
    if negative {
        out.insert(0, '-');
    }
    out
}

fn decimal_representation(value: i64) -> String {
    value.to_string()
}

pub(super) fn predefined_counter_style(name: &str) -> Option<PredefinedCounterStyle> {
    let numeric_style = |digits| PredefinedCounterStyle {
        system: CounterSystem::Numeric { digits },
        minimum: None,
        maximum: None,
        suffix: ". ",
        pad: None,
    };
    let alphabetic_style = |symbols| PredefinedCounterStyle {
        system: CounterSystem::Alphabetic { symbols },
        minimum: Some(1),
        maximum: None,
        suffix: ". ",
        pad: None,
    };
    let additive_style = |symbols, maximum| PredefinedCounterStyle {
        system: CounterSystem::Additive { symbols },
        minimum: Some(1),
        maximum: Some(maximum),
        suffix: ". ",
        pad: None,
    };
    if let Some((words, suffix)) = crate::cascade::counter_words::words(name) {
        return Some(PredefinedCounterStyle {
            system: CounterSystem::Words(words),
            minimum: None,
            maximum: None,
            suffix,
            pad: None,
        });
    }
    let cyclic = |symbol| PredefinedCounterStyle {
        system: CounterSystem::Cyclic { symbol },
        minimum: None,
        maximum: None,
        suffix: " ",
        pad: None,
    };
    let style = match name {
        "disclosure-open" => cyclic("\u{25be}"),
        "disclosure-closed" => cyclic("\u{25b8}"),
        "ethiopic-numeric" => PredefinedCounterStyle {
            system: CounterSystem::Ethiopic,
            suffix: "/ ",
            ..alphabetic_style("")
        },
        "ethiopic-halehame" => PredefinedCounterStyle {
            suffix: "\u{1366}",
            ..alphabetic_style(ETHIOPIC_HALEHAME)
        },
        "decimal" => numeric_style(DECIMAL_DIGITS),
        "decimal-leading-zero" => PredefinedCounterStyle {
            pad: Some((2, "0")),
            ..numeric_style(DECIMAL_DIGITS)
        },
        "disc" => PredefinedCounterStyle {
            system: CounterSystem::Cyclic { symbol: "\u{2022}" },
            minimum: None,
            maximum: None,
            suffix: " ",
            pad: None,
        },
        "circle" => PredefinedCounterStyle {
            system: CounterSystem::Cyclic { symbol: "\u{25e6}" },
            minimum: None,
            maximum: None,
            suffix: " ",
            pad: None,
        },
        "square" => PredefinedCounterStyle {
            system: CounterSystem::Cyclic { symbol: "\u{25aa}" },
            minimum: None,
            maximum: None,
            suffix: " ",
            pad: None,
        },
        "lower-alpha" | "lower-latin" => alphabetic_style(LOWER_ALPHA),
        "upper-alpha" | "upper-latin" => alphabetic_style(UPPER_ALPHA),
        "lower-greek" => alphabetic_style(LOWER_GREEK),
        "hiragana" => PredefinedCounterStyle {
            suffix: "、",
            ..alphabetic_style(HIRAGANA)
        },
        "hiragana-iroha" => PredefinedCounterStyle {
            suffix: "、",
            ..alphabetic_style(HIRAGANA_IROHA)
        },
        "katakana" => PredefinedCounterStyle {
            suffix: "、",
            ..alphabetic_style(KATAKANA)
        },
        "katakana-iroha" => PredefinedCounterStyle {
            suffix: "、",
            ..alphabetic_style(KATAKANA_IROHA)
        },
        "lower-roman" => additive_style(ROMAN_LOWER, 3999),
        "upper-roman" => additive_style(ROMAN_UPPER, 3999),
        "armenian" | "upper-armenian" => additive_style(ARMENIAN_UPPER, 9999),
        "lower-armenian" => additive_style(ARMENIAN_LOWER, 9999),
        "georgian" => additive_style(GEORGIAN, 19999),
        "hebrew" => additive_style(HEBREW, 10999),
        "arabic-indic" => numeric_style(ARABIC_INDIC_DIGITS),
        "bengali" => numeric_style(BENGALI_DIGITS),
        "cambodian" | "khmer" => numeric_style(CAMBODIAN_DIGITS),
        "cjk-decimal" => PredefinedCounterStyle {
            minimum: Some(0),
            suffix: "、",
            ..numeric_style(CJK_DECIMAL_DIGITS)
        },
        "devanagari" => numeric_style(DEVANAGARI_DIGITS),
        "gujarati" => numeric_style(GUJARATI_DIGITS),
        "gurmukhi" => numeric_style(GURMUKHI_DIGITS),
        "kannada" => numeric_style(KANNADA_DIGITS),
        "lao" => numeric_style(LAO_DIGITS),
        "malayalam" => numeric_style(MALAYALAM_DIGITS),
        "mongolian" => numeric_style(MONGOLIAN_DIGITS),
        "myanmar" => numeric_style(MYANMAR_DIGITS),
        "oriya" => numeric_style(ORIYA_DIGITS),
        "persian" => numeric_style(PERSIAN_DIGITS),
        "tamil" => numeric_style(TAMIL_DIGITS),
        "telugu" => numeric_style(TELUGU_DIGITS),
        "thai" => numeric_style(THAI_DIGITS),
        "tibetan" => numeric_style(TIBETAN_DIGITS),
        _ => return None,
    };
    Some(style)
}

pub(super) fn predefined_counter_text(name: &str, value: i64) -> Option<String> {
    let representation = counter_representation(name, value)?;
    let style = predefined_counter_style(name)?;
    Some(format!("{representation}{}", style.suffix))
}

/// A counter's value in a predefined style, without the prefix and suffix a list marker
/// adds (CSS Counter Styles 3 §2). `None` for a style this does not know.
pub(in crate::cascade) fn counter_representation(name: &str, value: i64) -> Option<String> {
    let style = predefined_counter_style(name)?;
    let in_range = style.minimum.is_none_or(|minimum| value >= minimum)
        && style.maximum.is_none_or(|maximum| value <= maximum);
    Some(if !in_range {
        decimal_representation(value)
    } else {
        match style.system {
            CounterSystem::Cyclic { symbol } => symbol.to_owned(),
            CounterSystem::Words(words) => words
                .write(value)
                .unwrap_or_else(|| numeric(value, CJK_DECIMAL_DIGITS, None)),
            CounterSystem::Ethiopic => crate::cascade::counter_words::ethiopic(value)
                .unwrap_or_else(|| decimal_representation(value)),
            CounterSystem::Numeric { digits } => numeric(value, digits, style.pad),
            CounterSystem::Alphabetic { symbols } => {
                alphabetic(value, symbols).unwrap_or_else(|| decimal_representation(value))
            }
            CounterSystem::Additive { symbols } => {
                additive(value, symbols).unwrap_or_else(|| decimal_representation(value))
            }
        }
    })
}
