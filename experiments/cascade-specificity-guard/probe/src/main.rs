mod stock {
    include!("../../stock.rs");
    pub fn call(sel: &str) -> Option<u32> {
        simple_selector_weight(sel)
    }
}
mod candidate {
    include!("../../candidate.rs");
    pub fn call(sel: &str) -> Option<u32> {
        simple_selector_weight(sel)
    }
}
mod guard {
    include!("../../guard.rs");
    pub fn call(sel: &str) -> Option<u32> {
        simple_selector_weight(sel)
    }
}

use std::env;
use std::fs;
use std::process::ExitCode;

fn body_lines(src: &str, name: &str) -> usize {
    let marker = format!("fn {name}");
    let start = src.find(&marker).expect(name);
    let brace = start + src[start..].find('{').expect("{");
    let bytes = src.as_bytes();
    let mut depth = 0usize;
    let mut end = brace;
    for (i, byte) in bytes.iter().enumerate().skip(brace) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    end = i;
                    break;
                }
            }
            _ => {}
        }
    }
    src[brace + 1..end]
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count()
}

fn file_lines(src: &str) -> usize {
    src.lines().filter(|line| !line.trim().is_empty()).count()
}

fn opt(value: Option<u32>) -> String {
    match value {
        Some(weight) => format!("Some({weight})"),
        None => "None".to_string(),
    }
}

fn classes(count: usize) -> String {
    let mut text = String::with_capacity(count.saturating_mul(3));
    for index in 0..count {
        if index > 0 {
            text.push(' ');
        }
        text.push_str(".c");
    }
    text
}

fn tags(count: usize) -> String {
    let mut text = String::with_capacity(count.saturating_mul(2));
    for index in 0..count {
        if index > 0 {
            text.push(' ');
        }
        text.push('d');
    }
    text
}

struct Api {
    parse: u64,
    specificity: u64,
}

fn api_weight(sel: &str, api: &mut Api) -> (Option<u32>, Option<[u8; 3]>) {
    api.parse += 1;
    let Some(parsed) = simplecss::Selector::parse(sel) else {
        return (None, None);
    };
    api.specificity += 1;
    let spec = parsed.specificity();
    let packed = u32::from(spec[0]) << 20 | u32::from(spec[1]) << 10 | u32::from(spec[2]);
    (Some(packed), Some(spec))
}

fn tokens(sel: &str) -> String {
    let mut parts = Vec::new();
    for token in simplecss::SelectorTokenizer::from(sel) {
        match token {
            Ok(token) => parts.push(format!("{token:?}")),
            Err(error) => {
                parts.push(format!("Err({error:?})"));
                break;
            }
        }
        if parts.len() == 8 {
            parts.push("…".to_string());
            break;
        }
    }
    if parts.is_empty() {
        "[]".to_string()
    } else {
        parts.join(" ")
    }
}

fn json_escape(text: &str) -> String {
    let mut out = String::new();
    for char in text.chars() {
        match char {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn main() -> ExitCode {
    let stock_src = include_str!("../../stock.rs");
    let candidate_src = include_str!("../../candidate.rs");
    let guard_src = include_str!("../../guard.rs");
    let mut api = Api {
        parse: 0,
        specificity: 0,
    };
    let mut rows = Vec::new();
    let named: &[(&str, &str)] = &[
        ("supported-descendant", "div .card"),
        ("supported-child", "section > .card"),
        ("supported-universal-child", "* > .card"),
        ("supported-class", ".card"),
        ("supported-tag", "div"),
        ("supported-universal", "*"),
        ("sibling", ".missing + .card"),
        ("malformed-gtgt", "div>>.card"),
        ("malformed-spaced-gt", "div > > .card"),
        ("malformed-leading-gt", ">div"),
        ("malformed-trailing-gt", "div>"),
        ("malformed-gt-only", ">"),
        ("empty", ""),
        ("spaces", "   "),
        ("ident-leading-digit", "1div"),
        ("ident-digit-descendant", "1div .card"),
        ("ident-dash", "-card"),
        ("ident-double-dash", "--card"),
        ("ident-underscore", "_card"),
        ("compound-tag-class", "div.card"),
        ("compound-two-classes", ".card.card"),
        ("comma-list", "div, .card"),
        ("brace", "div{"),
    ];
    for (label, selector) in named {
        let stock = stock::call(selector);
        let adapted = candidate::call(selector);
        let guarded = guard::call(selector);
        let (packed, spec) = api_weight(selector, &mut api);
        if adapted != packed {
            eprintln!("candidate diverged from Selector::specificity for {label}");
            return ExitCode::from(2);
        }
        let spec = match spec {
            Some([a, b, c]) => format!("[{a},{b},{c}]"),
            None => "None".to_string(),
        };
        rows.push(format!(
            "{{\"label\":\"{}\",\"selector\":\"{}\",\"stock\":\"{}\",\"candidate\":\"{}\",\"guard\":\"{}\",\"specificity\":\"{}\",\"tokens\":\"{}\"}}",
            label,
            json_escape(selector),
            opt(stock),
            opt(adapted),
            opt(guarded),
            spec,
            json_escape(&tokens(selector)),
        ));
    }

    let alphabet: &[char] = &[' ', '*', '.', '#', '>', '+', 'a', '1', '-', '_', ',', '{'];
    let mut shortest_candidate: Option<(usize, String, Option<u32>, Option<u32>)> = None;
    let mut shortest_guard: Option<(usize, String, Option<u32>, Option<u32>)> = None;
    let mut scanned = 0u64;
    let mut candidate_diffs = 0u64;
    let mut guard_diffs = 0u64;
    let mut current = vec![String::new()];
    for length in 0..=4 {
        let mut next = Vec::new();
        for prefix in &current {
            let choices: &[&str] = if length == 0 { &[""] } else { &[] };
            if length == 0 {
                let selector = "";
                scanned += 1;
                let stock = stock::call(selector);
                let adapted = candidate::call(selector);
                let (packed, _) = api_weight(selector, &mut api);
                if adapted != packed {
                    eprintln!("scan candidate diverged");
                    return ExitCode::from(2);
                }
                let guarded = guard::call(selector);
                if stock != adapted {
                    candidate_diffs += 1;
                    if shortest_candidate.is_none() {
                        shortest_candidate = Some((selector.len(), selector.to_string(), stock, adapted));
                    }
                }
                if stock != guarded {
                    guard_diffs += 1;
                    if shortest_guard.is_none() {
                        shortest_guard = Some((selector.len(), selector.to_string(), stock, guarded));
                    }
                }
                let _ = choices;
            } else {
                for ch in alphabet {
                    let selector = format!("{prefix}{ch}");
                    next.push(selector.clone());
                    scanned += 1;
                    let stock = stock::call(&selector);
                    let adapted = candidate::call(&selector);
                    let (packed, _) = api_weight(&selector, &mut api);
                    if adapted != packed {
                        eprintln!("scan candidate diverged at {selector:?}");
                        return ExitCode::from(2);
                    }
                    let guarded = guard::call(&selector);
                    if stock != adapted {
                        candidate_diffs += 1;
                        if shortest_candidate
                            .as_ref()
                            .is_none_or(|(len, text, _, _)| selector.len() < *len || (selector.len() == *len && selector < *text))
                        {
                            shortest_candidate = Some((selector.len(), selector.clone(), stock, adapted));
                        }
                    }
                    if stock != guarded {
                        guard_diffs += 1;
                        if shortest_guard
                            .as_ref()
                            .is_none_or(|(len, text, _, _)| selector.len() < *len || (selector.len() == *len && selector < *text))
                        {
                            shortest_guard = Some((selector.len(), selector.clone(), stock, guarded));
                        }
                    }
                }
            }
        }
        if length > 0 {
            current = next;
        }
    }

    let mut class_first_diff = None;
    for count in 1..=300 {
        let selector = classes(count);
        let stock = stock::call(&selector);
        let adapted = candidate::call(&selector);
        let (packed, spec) = api_weight(&selector, &mut api);
        if adapted != packed {
            eprintln!("class chain diverged at {count}");
            return ExitCode::from(2);
        }
        if stock != adapted {
            class_first_diff = Some((count, opt(stock), opt(adapted), spec));
            break;
        }
    }
    let mut low = 1usize;
    let mut high = 5_000_000usize;
    let class_stock_none = if stock::call(&classes(high)).is_some() {
        None
    } else {
        while low < high {
            let mid = low + (high - low) / 2;
            if stock::call(&classes(mid)).is_none() {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        let selector = classes(low);
        let adapted = candidate::call(&selector);
        let (packed, spec) = api_weight(&selector, &mut api);
        if adapted != packed {
            eprintln!("overflow chain diverged");
            return ExitCode::from(2);
        }
        Some((low, opt(adapted), spec))
    };
    let tag_255 = tags(255);
    let tag_256 = tags(256);
    let (tag_255_packed, tag_255_spec) = api_weight(&tag_255, &mut api);
    let (tag_256_packed, tag_256_spec) = api_weight(&tag_256, &mut api);
    if candidate::call(&tag_255) != tag_255_packed
        || candidate::call(&tag_256) != tag_256_packed
    {
        eprintln!("tag chain diverged");
        return ExitCode::from(2);
    }

    let spec_text = |spec: Option<[u8; 3]>| match spec {
        Some([a, b, c]) => format!("\"[{a},{b},{c}]\""),
        None => "\"None\"".to_string(),
    };
    let pair = |found: &Option<(usize, String, Option<u32>, Option<u32>)>| match found {
        Some((len, text, stock, adapted)) => format!(
            "{{\"len\":{len},\"selector\":\"{}\",\"stock\":\"{}\",\"other\":\"{}\"}}",
            json_escape(text),
            opt(*stock),
            opt(*adapted)
        ),
        None => "null".to_string(),
    };
    let class_diff = match class_first_diff {
        Some((count, stock, adapted, spec)) => format!(
            "{{\"count\":{count},\"stock\":\"{stock}\",\"candidate\":\"{adapted}\",\"specificity\":{}}}",
            spec_text(spec)
        ),
        None => "null".to_string(),
    };
    let class_none = match class_stock_none {
        Some((count, adapted, spec)) => format!(
            "{{\"count\":{count},\"stock\":\"None\",\"candidate\":\"{adapted}\",\"specificity\":{}}}",
            spec_text(spec)
        ),
        None => "null".to_string(),
    };
    let out = format!(
        "{{\n  \"stockBodyLines\": {},\n  \"candidateBodyLines\": {},\n  \"guardBodyLines\": {},\n  \"stockFileLines\": {},\n  \"candidateFileLines\": {},\n  \"guardFileLines\": {},\n  \"parseCalls\": {},\n  \"specificityCalls\": {},\n  \"scanned\": {},\n  \"candidateDiffs\": {},\n  \"guardDiffs\": {},\n  \"alphabet\": \"{}\",\n  \"maxLen\": 4,\n  \"shortestCandidate\": {},\n  \"shortestGuard\": {},\n  \"classFirstDiff\": {},\n  \"classStockNone\": {},\n  \"tag255\": {{\"stock\":\"{}\",\"candidate\":\"{}\",\"specificity\":{}}},\n  \"tag256\": {{\"stock\":\"{}\",\"candidate\":\"{}\",\"specificity\":{}}},\n  \"named\": [\n    {}\n  ]\n}}\n",
        body_lines(stock_src, "simple_selector_weight"),
        body_lines(candidate_src, "simple_selector_weight"),
        body_lines(guard_src, "simple_selector_weight"),
        file_lines(stock_src),
        file_lines(candidate_src),
        file_lines(guard_src),
        api.parse,
        api.specificity,
        scanned,
        candidate_diffs,
        guard_diffs,
        alphabet.iter().collect::<String>(),
        pair(&shortest_candidate),
        pair(&shortest_guard),
        class_diff,
        class_none,
        opt(stock::call(&tag_255)),
        opt(tag_255_packed),
        spec_text(tag_255_spec),
        opt(stock::call(&tag_256)),
        opt(tag_256_packed),
        spec_text(tag_256_spec),
        rows.join(",\n    "),
    );
    let path = env::args().nth(1).unwrap_or_else(|| "probe.json".to_string());
    fs::write(&path, &out).expect("write");
    println!("{path}");
    ExitCode::SUCCESS
}
