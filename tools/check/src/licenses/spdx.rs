//! Evaluate the SPDX subset found in Cargo and npm metadata. Evaluate both operands
//! even after a match so a malformed alternative cannot bypass validation.
const ALLOWED: &[&str] = &[
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "Unicode-3.0",
    "CC0-1.0",
    "0BSD",
];

struct Parser<'a> {
    text: &'a str,
    tokens: std::iter::Peekable<std::str::SplitWhitespace<'a>>,
    allowed: &'a [&'a str],
}

type Parsed = std::result::Result<bool, String>;

impl<'a> Parser<'a> {
    fn next(&mut self) -> std::result::Result<&'a str, String> {
        self.tokens
            .next()
            .ok_or_else(|| format!("unexpected end of license expression '{}'", self.text))
    }
    fn atom(&mut self) -> Parsed {
        match self.next()? {
            "(" => {
                let result = self.or()?;
                if self.next()? != ")" {
                    return Err(format!("unbalanced parentheses in '{}'", self.text));
                }
                Ok(result)
            }
            token @ ("AND" | "OR" | "WITH" | ")") => {
                Err(format!("unexpected '{token}' in '{}'", self.text))
            }
            id => {
                if self.tokens.next_if_eq(&"WITH").is_some() {
                    self.next()?;
                }
                Ok(self.allowed.contains(&id))
            }
        }
    }
    fn and(&mut self) -> Parsed {
        let mut ok = self.atom()?;
        while self.tokens.next_if_eq(&"AND").is_some() {
            ok &= self.atom()?;
        }
        Ok(ok)
    }
    fn or(&mut self) -> Parsed {
        let mut ok = self.and()?;
        while self.tokens.next_if_eq(&"OR").is_some() {
            ok |= self.and()?;
        }
        Ok(ok)
    }
}

fn matches(text: &str, allowed: &[&str]) -> Parsed {
    let normalized = text
        .replace('/', " OR ")
        .replace('(', " ( ")
        .replace(')', " ) ");
    let mut parser = Parser {
        text,
        tokens: normalized.split_whitespace().peekable(),
        allowed,
    };
    let ok = parser.or()?;
    if parser.tokens.next().is_some() {
        return Err(format!("trailing tokens in '{text}'"));
    }
    Ok(ok)
}

pub(super) fn needs_exception(license: Option<&str>, exception: Option<&str>) -> Parsed {
    let text = license
        .filter(|s| !s.trim().is_empty())
        .ok_or("has no SPDX license field")?;
    if matches(text, ALLOWED).map_err(|e| format!(": {e}"))? {
        return Ok(false);
    }
    if let Some(id) = exception
        && matches(text, &[id])?
    {
        return Ok(true);
    }
    Err(format!("is '{text}', outside the allowlist"))
}

#[test]
fn precedence_exceptions_and_invalid_input() {
    for text in ALLOWED.iter().copied().chain([
        "MIT OR GPL-3.0",
        "GPL-3.0 OR MIT AND Apache-2.0",
        "(MIT OR Apache-2.0) AND Unicode-3.0",
        "((BSD-2-Clause OR MIT) AND ISC)",
        "MIT/Apache-2.0",
        "Apache-2.0 WITH LLVM-exception OR MIT",
    ]) {
        assert_eq!(matches(text, ALLOWED), Ok(true), "{text}");
    }
    for text in [
        "MIT AND GPL-3.0",
        "(MIT OR GPL-3.0) AND MPL-2.0",
        "MIT AND GPL-3.0 OR MPL-2.0",
        "GPL-2.0 WITH Classpath-exception-2.0",
    ] {
        assert_eq!(matches(text, ALLOWED), Ok(false), "{text}");
    }
    for text in [
        "(MIT OR Apache-2.0",
        "MIT OR",
        "MIT Apache-2.0",
        "",
        "SEE LICENSE IN LICENSE",
    ] {
        assert!(matches(text, ALLOWED).is_err(), "{text}");
    }
}
