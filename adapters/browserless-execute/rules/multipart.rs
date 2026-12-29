//! HTML multipart form data. The host provides ordered string and File
//! handles. Header quoting, line endings and delimiter selection live here.
//! https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#multipart-form-data
use std::cell::RefCell;

const BASE: &str = "----dui-form-boundary";

#[derive(Default)]
struct Form {
    bytes: Vec<u8>,
    starts: Vec<usize>,
}

enum Field {
    Name,
    Filename,
    Value,
}

fn write_field(out: &mut Vec<u8>, input: &str, field: Field) {
    let mut bytes = input.bytes().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            b'\r' | b'\n' => {
                if byte == b'\r' && !matches!(field, Field::Filename) {
                    bytes.next_if_eq(&b'\n');
                }
                out.extend_from_slice(match field {
                    Field::Name => b"%0D%0A",
                    Field::Filename if byte == b'\r' => b"%0D",
                    Field::Filename => b"%0A",
                    Field::Value => b"\r\n",
                });
            }
            b'"' if !matches!(field, Field::Value) => out.extend_from_slice(b"%22"),
            _ => out.push(byte),
        }
    }
}

// Parts end in CRLF, so no match can span two parts. BASE has fixed
// length and the trailing runs are disjoint. Keep scanning every offset:
// a run can also contain the leading hyphens of the next match.
fn extra_hyphens(bytes: &[u8]) -> usize {
    let mut extra = 0;
    for (i, window) in bytes.windows(BASE.len()).enumerate() {
        if window == BASE.as_bytes() {
            let tail = &bytes[i + BASE.len()..];
            let run = tail.iter().take_while(|&&b| b == b'-').count();
            extra = extra.max(run + 1);
        }
    }
    extra
}

impl Form {
    fn begin(&mut self, name: &str) {
        self.starts.push(self.bytes.len());
        self.bytes
            .extend_from_slice(b"Content-Disposition: form-data; name=\"");
        write_field(&mut self.bytes, name, Field::Name);
        self.bytes.push(b'"');
    }

    fn text(&mut self, name: &str, value: &str) {
        self.begin(name);
        self.bytes.extend_from_slice(b"\r\n\r\n");
        write_field(&mut self.bytes, value, Field::Value);
        self.bytes.extend_from_slice(b"\r\n");
    }

    fn file(&mut self, name: &str, filename: &str, mime: &str, data: &[u8]) {
        self.begin(name);
        self.bytes.extend_from_slice(b"; filename=\"");
        write_field(&mut self.bytes, filename, Field::Filename);
        self.bytes.extend_from_slice(b"\"\r\nContent-Type: ");
        let mime = if mime.is_empty() {
            "application/octet-stream"
        } else {
            mime
        };
        self.bytes.extend_from_slice(mime.as_bytes());
        self.bytes.extend_from_slice(b"\r\n\r\n");
        self.bytes.extend_from_slice(data);
        self.bytes.extend_from_slice(b"\r\n");
    }

    fn finish(self) -> Option<(String, Vec<u8>)> {
        let Self { mut bytes, starts } = self;
        let extra = extra_hyphens(&bytes);
        let mut content_type = format!("multipart/form-data; boundary={BASE}");
        content_type.try_reserve_exact(extra).ok()?;
        content_type.extend(std::iter::repeat_n('-', extra));
        let boundary = &content_type.as_bytes()["multipart/form-data; boundary=".len()..];

        // Open space for delimiters backwards, moving each part only once.
        let width = boundary.len().checked_add(4)?;
        let mut end = bytes.len();
        let size = width
            .checked_mul(starts.len().checked_add(1)?)?
            .checked_add(end)?
            .checked_add(2)?;
        bytes.try_reserve_exact(size - end).ok()?;
        bytes.resize(size - width - 2, 0);
        let mut cursor = bytes.len();
        for start in starts.into_iter().rev() {
            cursor -= end - start;
            bytes.copy_within(start..end, cursor);
            cursor -= width;
            let line = &mut bytes[cursor..cursor + width];
            line[..2].copy_from_slice(b"--");
            line[2..width - 2].copy_from_slice(boundary);
            line[width - 2..].copy_from_slice(b"\r\n");
            end = start;
        }
        bytes.extend_from_slice(b"--");
        bytes.extend_from_slice(boundary);
        bytes.extend_from_slice(b"--\r\n");
        Some((content_type, bytes))
    }
}

// One synchronous transfer. The binding resolves the live handles before
// starting, copies each file as bytes and drops the buffers even on failure.
#[derive(Default)]
struct Transfer {
    input: Vec<u8>,
    form: Form,
    output: Option<(String, Vec<u8>)>,
}

impl Transfer {
    fn entry(&mut self, name: usize, filename: usize, mime: usize, file: bool) -> Option<()> {
        let (key, rest) = self.input.split_at_checked(name)?;
        let (label, rest) = rest.split_at_checked(filename)?;
        let (kind, data) = rest.split_at_checked(mime)?;
        let name = std::str::from_utf8(key).ok()?;
        // Percent escapes use at most six bytes per input byte of a name.
        // A line break in a string value can become two bytes. File data
        // never grows. Leave room for the fixed headers of one part.
        let space = name
            .len()
            .checked_mul(6)?
            .checked_add(label.len().checked_mul(3)?)?
            .checked_add(kind.len())?
            .checked_add(data.len().checked_mul(if file { 1 } else { 2 })?)?
            .checked_add(160)?;
        self.form.starts.try_reserve(1).ok()?;
        self.form.bytes.try_reserve(space).ok()?;
        if file {
            self.form.file(
                name,
                std::str::from_utf8(label).ok()?,
                std::str::from_utf8(kind).ok()?,
                data,
            );
        } else {
            if filename != 0 || mime != 0 {
                return None;
            }
            self.form.text(name, std::str::from_utf8(data).ok()?);
        }
        Some(())
    }

    fn result(&self, header: bool) -> &[u8] {
        match &self.output {
            Some((mime, _)) if header => mime.as_bytes(),
            Some((_, bytes)) => bytes,
            None => &[],
        }
    }
}

thread_local! {
    static PARTS:RefCell<Transfer> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_multipart_reset() {
    PARTS.with_borrow_mut(|t| *t = Transfer::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_multipart_buffer(length: usize) -> *mut u8 {
    PARTS.with_borrow_mut(|t| {
        if t.input
            .try_reserve(length.saturating_sub(t.input.len()))
            .is_err()
        {
            return std::ptr::null_mut();
        }
        t.input.resize(length, 0);
        t.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_multipart_entry(
    name: usize,
    filename: usize,
    mime: usize,
    file: bool,
) -> bool {
    PARTS.with_borrow_mut(|t| t.entry(name, filename, mime, file).is_some())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_multipart_finish() -> bool {
    PARTS.with_borrow_mut(|t| {
        t.input = Vec::new();
        t.output = std::mem::take(&mut t.form).finish();
        t.output.is_some()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_multipart_bytes(header: bool) -> *const u8 {
    PARTS.with_borrow(|t| t.result(header).as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_multipart_len(header: bool) -> usize {
    PARTS.with_borrow(|t| t.result(header).len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_checks_lengths_and_utf8_without_converting_file_bytes() {
        dui_multipart_reset();
        assert!(dui_multipart_buffer(usize::MAX).is_null());
        assert!(!dui_multipart_buffer(4).is_null());
        PARTS.with_borrow_mut(|t| t.input.copy_from_slice(b"abx\xff"));
        assert!(!dui_multipart_entry(5, 0, 0, false));
        assert!(!dui_multipart_entry(1, 0, 0, false));
        assert!(!dui_multipart_entry(1, 1, 3, true));
        assert!(dui_multipart_entry(1, 1, 1, true));
        assert!(dui_multipart_finish());
        assert!(dui_multipart_len(true) > 0);
        assert!(!dui_multipart_bytes(false).is_null());
        PARTS.with_borrow(|t| assert!(t.result(false).contains(&255)));
        dui_multipart_reset();
        assert_eq!(dui_multipart_len(false), 0);
        assert_eq!(dui_multipart_len(true), 0);
    }

    #[test]
    fn empty() {
        assert_eq!(
            Form::default().finish().expect("encoded form"),
            (
                "multipart/form-data; boundary=----dui-form-boundary".into(),
                b"------dui-form-boundary--\r\n".to_vec(),
            )
        );
    }

    #[test]
    fn ordered_parts() {
        let mut f = Form::default();
        f.text("a\"\r\n\r\n\n", "é\rx\ny\r\n\"");
        f.file("", "a\r\"\n%", "", &[0, 255, 13]);
        f.text("", "");
        f.file("", "", "x/y", &[]);
        let expected = concat!(
            "------dui-form-boundary\r\n",
            "Content-Disposition: form-data; name=\"a%22%0D%0A%0D%0A%0D%0A\"\r\n\r\n",
            "é\r\nx\r\ny\r\n\"\r\n",
            "------dui-form-boundary\r\n",
            "Content-Disposition: form-data; name=\"\"; filename=\"a%0D%22%0A%\"\r\n",
            "Content-Type: application/octet-stream\r\n\r\n",
        );
        let tail = concat!(
            "\r\n------dui-form-boundary\r\n",
            "Content-Disposition: form-data; name=\"\"\r\n\r\n\r\n",
            "------dui-form-boundary\r\n",
            "Content-Disposition: form-data; name=\"\"; filename=\"\"\r\n",
            "Content-Type: x/y\r\n\r\n\r\n",
            "------dui-form-boundary--\r\n",
        );
        assert_eq!(
            f.finish().expect("encoded form").1,
            [expected.as_bytes(), &[0, 255, 13], tail.as_bytes()].concat()
        );
    }

    #[test]
    fn collisions() {
        let token = format!("x{BASE}-x");
        for i in 0..5 {
            let field = |j| if i == j { token.as_str() } else { "" };
            let mut f = Form::default();
            f.text(field(0), field(1));
            f.file("", field(2), field(3), field(4).as_bytes());
            let (ty, body) = f.finish().expect("encoded form");
            assert_eq!(ty, format!("multipart/form-data; boundary={BASE}--"));
            assert!(body.starts_with(format!("--{BASE}--\r\n").as_bytes()));
            assert!(body.ends_with(format!("--{BASE}----\r\n").as_bytes()));
        }
    }

    #[test]
    fn overlapping_and_long_runs() {
        assert_eq!(extra_hyphens(BASE.as_bytes()), 1);
        assert_eq!(extra_hyphens(format!("{BASE}{BASE}------").as_bytes()), 7);
        let mut f = Form::default();
        f.file(
            "",
            "",
            "",
            format!("\0{BASE}{}", "-".repeat(100_000)).as_bytes(),
        );
        assert_eq!(
            f.finish().expect("encoded form").0,
            format!(
                "multipart/form-data; boundary={BASE}{}",
                "-".repeat(100_001)
            )
        );
    }
}
