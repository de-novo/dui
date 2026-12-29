use crate::whitespace;

pub(super) fn pack(
    name: &str,
    block: u32,
    text: &str,
) -> Result<(Vec<u8>, String, String), String> {
    let mut words = Vec::new();
    let mut comments = Vec::new();
    for (index, line) in text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .lines()
        .enumerate()
    {
        if let Some(comment) = line.trim_start_matches(whitespace).strip_prefix('#') {
            comments.push(
                comment
                    .strip_prefix(whitespace)
                    .unwrap_or(comment)
                    .trim_end_matches(whitespace),
            );
            continue;
        }
        let entry = line
            .split_once('#')
            .map_or(line, |(word, _)| word)
            .trim_matches(whitespace);
        if entry.is_empty() {
            continue;
        }
        let mut word = Vec::new();
        let mut fits = true;
        for ch in entry.chars() {
            let offset = match ch {
                '\u{200c}' => 0x7e,
                '\u{200d}' => 0x7f,
                _ => u32::from(ch).checked_sub(block).ok_or_else(|| {
                    format!(
                        "{name}dict.txt:{}: U+{:x} is outside the block starting at U+{block:04X}",
                        index + 1,
                        u32::from(ch)
                    )
                })?,
            };
            // Check the entire entry for below-block errors even when skipping it.
            if offset < 0x80 {
                word.push(offset as u8);
            } else {
                fits = false;
            }
        }
        if fits {
            words.push(word);
        }
    }
    words.sort_unstable();
    let count = words.len();
    words.dedup();
    let mut bytes = Vec::new();
    let mut previous: &[u8] = &[];
    for word in &words {
        let shared = word
            .iter()
            .zip(previous)
            .take_while(|(a, b)| a == b)
            .count();
        bytes.push(u8::try_from(shared).map_err(|_| format!(
            "{name}dict.txt: shared prefix of {shared} characters exceeds the one-byte limit of 255"
        ))?);
        // Sorted distinct entries always have a nonempty suffix.
        bytes.extend_from_slice(&word[shared..]);
        if let Some(last) = bytes.last_mut() {
            *last |= 0x80;
        }
        previous = word;
    }
    let filename = format!("{name}dict.txt");
    let notice = format!(
        "\n{filename}\n{}\n{}\n",
        "-".repeat(filename.encode_utf16().count()),
        comments.join("\n").trim_matches(whitespace)
    );
    let progress = format!("{name}: {count} words, {} bytes", bytes.len());
    Ok((bytes, notice, progress))
}

#[cfg(test)]
mod tests {
    use super::pack;

    #[test]
    fn sorts_encoded_words_and_counts_duplicates() -> Result<(), String> {
        let (bytes, notice, progress) = pack(
            "thai",
            0xe00,
            "\u{feff}#  ICU  \r\n #\r\n\t#   notice  \r\nกข # inline\r\nข\nก\nกข\nก\u{200d}\nก\u{200c}",
        )?;
        assert_eq!(bytes, [0, 0x81, 1, 0x82, 1, 0xfe, 1, 0xff, 0, 0x82]);
        assert_eq!(notice, "\nthaidict.txt\n------------\nICU\n\n  notice\n");
        assert_eq!(progress, "thai: 6 words, 10 bytes");
        Ok(())
    }

    #[test]
    fn skips_whole_entries_above_block_but_reports_lower_points() -> Result<(), String> {
        let (bytes, notice, progress) = pack("burmese", 0x1000, "\u{107f}\nက\u{1080}\n😀က")?;
        assert_eq!(bytes, [0, 0xff]);
        assert_eq!(notice, "\nburmesedict.txt\n---------------\n\n");
        assert_eq!(progress, "burmese: 1 words, 2 bytes");
        assert!(
            pack("thai", 0xe00, "# header\n😀a").is_err_and(|e| e.contains("thaidict.txt:2: U+61"))
        );
        Ok(())
    }

    #[test]
    fn rejects_prefix_overflow() {
        let prefix = "ก".repeat(256);
        assert!(
            pack("thai", 0xe00, &format!("{prefix}\n{prefix}ข")).is_err_and(|e| e.contains("256"))
        );
    }
}
