//! What a written answer has for a body.
use super::utf16;
mod served;

/// HEAD keeps the content type of a present entity but never exposes it.
#[unsafe(no_mangle)]
pub extern "C" fn dui_http_entity(status: f64, defined: bool, head: bool) -> u32 {
    if !defined || matches!(status, 204. | 205. | 304.) {
        0
    } else if head {
        1
    } else {
        2
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bodiless_responses() {
        for code in [204., 205., 304.] {
            assert_eq!(dui_http_entity(code, true, false), 0)
        }
        assert_eq!(dui_http_entity(200., true, true), 1);
        assert_eq!(dui_http_entity(404., true, false), 2);
    }
}
