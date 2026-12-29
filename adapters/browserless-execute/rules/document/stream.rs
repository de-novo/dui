//! Each Blob reader keeps its own offset. The host copies the selected
//! range before enqueueing it, since the consumer can detach the buffer.
#[unsafe(no_mangle)]
pub extern "C" fn dui_stream_end(offset: usize, length: usize) -> usize {
    offset.saturating_add(65_536).min(length)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn range_ends_at_eof_and_never_wraps() {
        assert_eq!(dui_stream_end(0, 0), 0);
        assert_eq!(dui_stream_end(0, 65_536), 65_536);
        assert_eq!(dui_stream_end(65_536, 65_537), 65_537);
        assert_eq!(dui_stream_end(65_537, 65_537), 65_537);
        assert_eq!(dui_stream_end(usize::MAX - 1, usize::MAX), usize::MAX);
    }
}
