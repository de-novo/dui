use std::collections::BTreeSet;

pub(super) struct Report {
    pub(super) code: u8,
    pub(super) markdown: String,
}

pub(super) fn verdict(code: u8) -> &'static str {
    match code {
        5 => "New verification regressions",
        2 => "Inconclusive",
        _ => "No new verification regressions",
    }
}

fn escaped(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace(['\r', '\n'], " ")
}

fn report(code: u8, body: &str) -> Report {
    Report {
        code,
        markdown: format!("# {}\n\n{body}\n", verdict(code)),
    }
}

pub(super) fn failed(error: &str) -> Report {
    report(2, &escaped(error))
}

pub(super) fn compare(
    base: &BTreeSet<String>,
    head: &BTreeSet<String>,
    base_sha: &str,
    head_sha: &str,
    mut pair: impl FnMut(&str) -> Result<(u8, String), String>,
) -> Report {
    let mut sections = vec![format!("Base `{base_sha}` · Head `{head_sha}`")];
    let mut paths: Vec<_> = base.union(head).collect();
    // JavaScript sorts strings by UTF-16 code unit.
    paths.sort_unstable_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut code = 0;
    let mut shared = false;
    for path in paths {
        let label = format!("<code>{}</code>", escaped(path));
        if !base.contains(path) || !head.contains(path) {
            let side = if base.contains(path) { "base" } else { "head" };
            sections.push(format!("{label} — present only on the {side} commit."));
            continue;
        }
        shared = true;
        let (status, detail) =
            pair(path).unwrap_or_else(|error| (2, format!("<code>{}</code>", escaped(&error))));
        code = code.max(status);
        let prefix = if status == 2 { "Inconclusive — " } else { "" };
        sections.push(format!("### {label}\n\n{prefix}{detail}"));
    }
    if !shared {
        code = 2;
        sections.push("Inconclusive — no shared web capture projects.".into());
    }
    report(code, &sections.join("\n\n"))
}

pub(super) fn visible(markdown: &str) -> String {
    const LIMIT: usize = 1_000_000;
    if markdown.len() <= LIMIT {
        return markdown.to_owned();
    }
    // Match Buffer.toString("utf8") when the prefix ends inside a character.
    let prefix = String::from_utf8_lossy(&markdown.as_bytes()[..LIMIT]);
    format!("{prefix}\n\nFull report in the job log.\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continues_in_utf16_order_and_keeps_regressions() {
        let paths = BTreeSet::from(["<&>", "😀", "\u{e000}", "z"].map(String::from));
        let result = compare(&paths, &paths, "a", "b", |path| match path {
            "<&>" => Err("Error: <&>\r\n!".into()),
            "z" => Ok((5, "**diff**".into())),
            "😀" => Ok((2, "missing".into())),
            _ => Ok((0, "ok".into())),
        });
        assert_eq!(result.code, 5);
        assert_eq!(
            result.markdown,
            concat!(
                "# New verification regressions\n\nBase `a` · Head `b`\n\n",
                "### <code>&lt;&amp;&gt;</code>\n\nInconclusive — <code>Error: &lt;&amp;&gt;  !</code>\n\n",
                "### <code>z</code>\n\n**diff**\n\n",
                "### <code>😀</code>\n\nInconclusive — missing\n\n",
                "### <code>\u{e000}</code>\n\nok\n"
            )
        );
    }

    #[test]
    fn absence_is_informational_unless_nothing_is_shared() {
        let base = BTreeSet::from(["a".into()]);
        let mut head = BTreeSet::from(["b".into()]);
        let result = compare(&base, &head, "1", "2", |_| unreachable!());
        assert_eq!(result.code, 2);
        assert_eq!(
            result.markdown,
            concat!(
                "# Inconclusive\n\nBase `1` · Head `2`\n\n",
                "<code>a</code> — present only on the base commit.\n\n",
                "<code>b</code> — present only on the head commit.\n\n",
                "Inconclusive — no shared web capture projects.\n"
            )
        );
        head.insert("a".into());
        let clean = compare(&base, &head, "1", "2", |_| Ok((0, "ok".into())));
        assert_eq!(clean.code, 0);
        assert!(
            clean
                .markdown
                .starts_with("# No new verification regressions\n")
        );
        assert_eq!(
            failed("Error: <x>").markdown,
            "# Inconclusive\n\nError: &lt;x&gt;\n"
        );
    }

    #[test]
    fn summary_limit_counts_bytes() {
        let prefix = "a".repeat(999_999);
        let exact = format!("{prefix}x");
        assert_eq!(visible(&exact), exact);
        assert_eq!(
            visible(&format!("{prefix}é")),
            format!("{prefix}�\n\nFull report in the job log.\n")
        );
    }
}
