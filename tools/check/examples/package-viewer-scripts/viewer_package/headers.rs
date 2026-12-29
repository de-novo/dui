#[derive(Debug, Default)]
pub(super) struct Headers {
    pub(super) content_type: Option<String>,
    pub(super) allow_origin: Option<String>,
    content_length: Option<String>,
}

impl Headers {
    pub(super) fn check_length(&self, actual: usize) -> Result<(), &'static str> {
        if let Some(length) = &self.content_length
            && length != &actual.to_string()
        {
            return Err("Response length mismatch");
        }
        Ok(())
    }
}

fn valid_status(line: &str) -> bool {
    let Some((version, status)) = line.split_once(' ') else {
        return false;
    };
    matches!(version, "HTTP/1.0" | "HTTP/1.1" | "HTTP/2" | "HTTP/3")
        && (status == "200" || status.starts_with("200 "))
        && !status.contains('\r')
}

fn token(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+.^_`|~-".contains(&byte)
}

pub(super) fn parse(bytes: &[u8]) -> Result<Headers, &'static str> {
    let text: String = bytes.iter().copied().map(char::from).collect();
    // Strip CR only when paired with LF, including on an incomplete capture.
    let mut lines = text.split_inclusive('\n').map(|line| {
        line.strip_suffix("\r\n")
            .or_else(|| line.strip_suffix('\n'))
            .unwrap_or(line)
    });
    if !lines.next().is_some_and(valid_status) {
        return Err("Expected a direct 200 response");
    }
    if !text.ends_with('\n') || lines.next_back() != Some("") {
        return Err("Incomplete response headers");
    }

    let mut headers = Headers::default();
    let mut encoding = None;
    for line in lines {
        let malformed = "Malformed or multiple response blocks";
        let (name, value) = line.split_once(':').ok_or(malformed)?;
        if name.is_empty()
            || !name.bytes().all(token)
            || value.bytes().any(|b| matches!(b, 0..=8 | 10..=31 | 127))
        {
            return Err(malformed);
        }
        let field = match name.to_ascii_lowercase().as_str() {
            "location" | "set-cookie" | "content-range" => return Err("Ineligible response"),
            "content-type" => &mut headers.content_type,
            "access-control-allow-origin" => &mut headers.allow_origin,
            "content-length" => &mut headers.content_length,
            "content-encoding" => &mut encoding,
            _ => continue,
        };
        if field.is_some() {
            return Err("Ambiguous response headers");
        }
        *field = Some(value.trim_matches([' ', '\t']).to_owned());
    }
    if encoding.is_some_and(|value| value != "identity") {
        return Err("Expected uncompressed bytes");
    }
    Ok(headers)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn status_and_termination() {
        for version in ["1.0", "1.1", "2", "3"] {
            for reason in ["", " ", " OK", " a\0b"] {
                assert!(parse(format!("HTTP/{version} 200{reason}\r\n\n").as_bytes()).is_ok());
            }
        }
        for status in [
            "HTTP/2.0 200",
            "HTTP/2 302",
            "HTTP/3 2000",
            "HTTP/2 200\tOK",
            "HTTP/1.1 200 x\ry",
        ] {
            assert_eq!(
                parse(format!("{status}\n\n").as_bytes())
                    .expect_err("reject invalid capture headers"),
                "Expected a direct 200 response"
            );
        }
        for tail in ["", "\n", "\r\nX: v\n", "\n\r"] {
            assert_eq!(
                parse(format!("HTTP/2 200{tail}").as_bytes())
                    .expect_err("reject invalid capture headers"),
                "Incomplete response headers"
            );
        }
    }

    #[test]
    fn latin1_and_optional_whitespace() {
        let headers = parse(b"HTTP/2 200\r\nContent-Type:\t \x80:\xff\xa0 \t\nAccess-Control-Allow-Origin: *\r\nX: a\nX: b\nContent-Encoding: identity\n\r\n").expect("valid capture");
        assert_eq!(headers.content_type.as_deref(), Some("\u{80}:ÿ\u{a0}"));
        assert_eq!(headers.allow_origin.as_deref(), Some("*"));
        assert_eq!(headers.check_length(42), Ok(()));
    }

    #[test]
    fn malformed_fields_and_blocks() {
        let error = "Malformed or multiple response blocks";
        for line in ["", ":x", "X :y", "é:x", " folded", "X", "\nHTTP/2 200"] {
            assert_eq!(
                parse(format!("HTTP/2 200\n{line}\n\n").as_bytes())
                    .expect_err("reject invalid capture headers"),
                error
            );
        }
        for byte in (0..=31).chain([127]).filter(|b| *b != 9) {
            let mut input = b"HTTP/2 200\nX:a".to_vec();
            input.push(byte);
            input.extend_from_slice(b"b\n\n");
            assert_eq!(
                parse(&input).expect_err("reject invalid capture headers"),
                error
            );
        }
    }

    #[test]
    fn restricted_fields() {
        for name in ["Location", "Set-Cookie", "Content-Range"] {
            assert_eq!(
                parse(format!("HTTP/2 200\n{name}:\n\n").as_bytes())
                    .expect_err("reject invalid capture headers"),
                "Ineligible response"
            );
        }
        for name in [
            "Content-Type",
            "Access-Control-Allow-Origin",
            "Content-Length",
            "Content-Encoding",
        ] {
            let input = format!("HTTP/2 200\n{name}:\n{}: value\n\n", name.to_lowercase());
            assert_eq!(
                parse(input.as_bytes()).expect_err("reject invalid capture headers"),
                "Ambiguous response headers"
            );
        }
        for value in ["", "Identity", "gzip"] {
            let input = format!("HTTP/2 200\nContent-Encoding: {value}\n\n");
            assert_eq!(
                parse(input.as_bytes()).expect_err("reject invalid capture headers"),
                "Expected uncompressed bytes"
            );
        }
    }

    #[test]
    fn exact_decimal_length() {
        for value in ["7", "07", "+7", "7.0", "", "8"] {
            let input = format!("HTTP/3 200\nContent-Length: {value}\t\n\n");
            let headers = parse(input.as_bytes()).expect("length checked after body read");
            let expected = if value == "7" {
                Ok(())
            } else {
                Err("Response length mismatch")
            };
            assert_eq!(headers.check_length(7), expected);
        }
    }
}
